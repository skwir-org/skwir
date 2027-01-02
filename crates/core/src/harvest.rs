//! The harvest (ADR-089, ADR-092): what reads the files in scope once, for
//! every index that wants them, in Skwir's own run, never in a daemon.
//!
//! An index of what files hold (the trigram index of `content:`, vectors)
//! is an [`Indexer`], registered by the plugin that keeps it and withdrawn
//! with it. The plugin that owns the harvest's settings (`index`) starts a
//! [`Run`]: every root of its [`Scope`] is walked, every file an indexer
//! wants is stat-ed and compared with what was read of it before (a record
//! kept per root in the cache), and what is new or changed is read once
//! ([`crate::fields::Fields::answer_all_held`]) for the keys every indexer
//! asks, in batches, the [`Pace`] asked before each. What went is
//! forgotten. A file not read (too large, a read that failed) is counted
//! unread with its reason and read again at the next run, never kept as
//! empty.
//!
//! What a root's index can be trusted for is said in core's words
//! ([`crate::coverage::Proof`]): checked at the time its last whole run
//! began, as of that time once read back before this session's run ends,
//! not covered before any run; the folders left out are its holes. Every
//! index is an accelerator (`docs/invariants/indexes.md`): what an index
//! says nothing of, a search walks.
//!
//! Everything here blocks: a run is on a thread of its own, at the
//! system's lowest priority where the plugin set one, cancelled by its
//! token between files.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use parking_lot::{Mutex, RwLock};

use crate::cache::CacheSlot;
use crate::cancel::CancelToken;
use crate::coverage::{Hole, Proof, Why};
use crate::entry::{EntryId, EntryKind, Value};
use crate::fields::{Fields, Identity};
use crate::permissions::Privacy;
use crate::preview::Held;
use crate::registry::{Contributions, OwnerGate};
use crate::walks::LeftOut;

mod rooted;

pub use rooted::{HOLDS, RootIndex, Rooted, Unwritten};

/// Files read at most between two looks at the [`Pace`].
pub const BATCH_FILES: usize = 64;
/// Bytes read at most between two looks at the [`Pace`].
pub const BATCH_BYTES: u64 = 32 << 20;
/// How long a batch reads at most before the [`Pace`] is looked at again
/// (the file under way finished first): a file read by a helper (a PDF)
/// costs a process, and 64 of them seconds, longer than the pace's quiet
/// after an input, which would then pass unseen.
pub const BATCH_TIME: Duration = Duration::from_millis(250);
/// How long a paused harvest waits before asking the pace again.
const PAUSED_FOR: Duration = Duration::from_millis(500);
/// Files handed between two writes of a root's record, so a run cut short
/// keeps most of what it read: 32 full batches, as often as a run of quick
/// files wrote it when a batch was bounded by its count alone. Counted in
/// files, never in batches: a batch of slow files may be one file
/// ([`BATCH_TIME`]), and each write is the whole record (some 25 bytes and
/// the path of every file of the root) and a checkpoint of every index (a
/// segment of the index of contents), which 32 batches of one file each
/// would make every 8 s of reading.
const SAVE_FILES: usize = 32 * BATCH_FILES;
/// How long a run reads, at most, between two writes of a root's record,
/// however few files it handed: a run of slow files (a PDF read by a
/// helper, 100 to 150 ms) reaches [`SAVE_FILES`] only after minutes, all
/// of it read again where the run is cut short; at most twice a minute,
/// what a write costs stays small beside what was read meanwhile.
const SAVE_READING: Duration = Duration::from_secs(30);

/// What an indexer takes of a file's text as the harvest reads it, piece
/// by piece, never held whole ([`Indexer::text_sink`]): a text file is then
/// read to its end, whatever its length up to the scope's largest file.
pub trait TextSink: Send {
    /// The next piece of the text, in order: whole characters, never one
    /// split between two pieces.
    fn piece(&mut self, text: &str);
    /// Every piece was handed: what the indexer is handed of the file with
    /// its batch ([`Harvested::streamed`]), made of what the pieces held.
    fn finish(self: Box<Self>) -> Arc<dyn Any + Send + Sync>;
}

/// A file as an indexer is handed it: where it is under its root, its
/// identity, and the facts read of it, by key.
#[derive(Clone, Debug)]
pub struct Harvested {
    /// Its path, absolute.
    pub path: PathBuf,
    pub identity: Identity,
    /// The answers of the keys its indexers asked: `None` where the file
    /// says nothing of one (no text).
    pub fields: Vec<(&'static str, Option<Value>)>,
    /// Where its text was read as a stream (`keys::TEXT`, then among
    /// `fields` only where an indexer takes it whole: its first
    /// `fields::TEXT_MAX`): what each indexer's sink made of it, by the
    /// indexer's id ([`TextSink::finish`]).
    pub streamed: Vec<(&'static str, Arc<dyn Any + Send + Sync>)>,
}

impl Harvested {
    /// What the sink of the indexer `id` made of the file's text, where it
    /// was read as a stream ([`Indexer::text_sink`]).
    pub fn streamed(&self, id: &str) -> Option<&(dyn Any + Send + Sync)> {
        self.streamed
            .iter()
            .find(|(by, _)| *by == id)
            .map(|(_, made)| &**made)
    }

    /// The answer of `key`, when it was asked.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.fields
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| v.as_ref())
    }
}

/// One index fed by the harvest. Registered by a plugin, withdrawn with
/// it. Its calls block, on the harvest's thread.
pub trait Indexer: Send + Sync {
    fn id(&self) -> &'static str;
    /// Advanced when what it wants or keeps of a file changes (its layout):
    /// part of the scope's fingerprint, so a run after a change walks, as
    /// no journal tells it.
    fn version(&self) -> u32 {
        1
    }
    /// The field keys it needs of a file (`keys::TEXT`…).
    fn keys(&self) -> &'static [&'static str];
    /// Cheap, from the name and size alone (no read): whether it wants
    /// the facts of a file.
    fn wants(&self, name: &OsStr, size: u64) -> bool;
    /// Take a batch read under `root`: files new or changed since it last
    /// had them.
    ///
    /// # Errors
    /// When it could not keep them: they are read again at the next run.
    fn index(&self, root: &Path, batch: &[Harvested], cancel: &CancelToken) -> anyhow::Result<()>;
    /// Where it takes the text (`keys::TEXT`) of a file it wants piece by
    /// piece as it is read, rather than whole: a sink for one file, made
    /// before it is read. A file is read so where an indexer that wants its
    /// text takes it so and its reader hands it so
    /// (`FieldProvider::stream_held`: a text file's bytes, to their end,
    /// where the text field keeps `fields::TEXT_MAX` of them); the indexer
    /// is then handed it with what its sink made ([`Harvested::streamed`]).
    /// `None` (the default): its text is handed whole, among
    /// [`Harvested::fields`]: from the same read where another streams it,
    /// its first `fields::TEXT_MAX`, as the field holds it.
    fn text_sink(&self) -> Option<Box<dyn TextSink>> {
        None
    }
    /// Let go of files that went from under `root` (absolute paths).
    fn forget(&self, root: &Path, paths: &[PathBuf]);
    /// A file of `root` renamed or moved within it by one of Skwir's
    /// plans: what it holds of it is the file's still.
    fn rename(&self, root: &Path, from: &Path, to: &Path) {
        self.forget(root, &[from.to_owned()]);
        let _ = to;
    }
    /// Whether [`rename`](Self::rename) keeps what it holds of a file at
    /// its new path (the default lets go of it): only where every indexer
    /// does, the harvest's record follows a rename, and the file is not
    /// read again.
    fn follows_renames(&self) -> bool {
        false
    }
    /// What it may still take under its cap; zero stops the harvest
    /// reading for it (said on the Index page). Asked before each batch,
    /// and once more after what may make room: the roots told as a run
    /// begins (what it keeps of a root no longer read let go of), each
    /// root's run ended (merged), a root or a drive forgotten. So an index
    /// that says beside its room whether it is full (`SettingSpec::warning`)
    /// hears room made otherwise than by its cap, though no batch follows.
    fn room_left(&self) -> u64 {
        u64::MAX
    }
    /// Make durable what it was handed under `root` so far: asked before
    /// the harvest saves its record mid-run; an error makes the run not
    /// whole and the batches since the last checkpoint are read again.
    ///
    /// # Errors
    /// When what it was handed is not kept yet (a write that failed).
    fn checkpoint(&self, _root: &Path) -> anyhow::Result<()> {
        Ok(())
    }
    /// A run over `root` ended, whole or not: what its record says now.
    /// An index writes out what it holds here. Not told of a run whose root
    /// was forgotten meanwhile (here or by another Skwir), whose record is
    /// not saved: what it holds of the root is let go of unwritten.
    fn ended(&self, _root: &Path, _status: &Status) {}
    /// Whether it still holds what it was handed under `root`: an index
    /// found damaged, or deleted with the cache, says no, and the next run
    /// reads every file of the root again for every index.
    fn holds(&self, _root: &Path) -> bool {
        true
    }
    /// The roots in scope, told as a run begins, before any root is read:
    /// what an index records of the roots it opens in the run
    /// ([`InScope::kept_for`]). Where [`InScope::sweeps`] (the run holds
    /// the user's lock, one run at a time for a user), it lets go of what
    /// it keeps for a root no longer read, as [`InScope::lets_go`] says,
    /// never while a search holds it or it writes (one open and idle is let
    /// go of first).
    fn roots(&self, _scope: &InScope) {}
    /// The drive `owner` names `volume` is no longer kept, by its owner's
    /// word ([`Harvest::forget_asked`]): what it keeps for that drive, under
    /// any key and wherever it was mounted, let go of.
    fn forget_asked(&self, _owner: &str, _volume: &str, _named: &[PathBuf]) {}
    /// The drive at `root` went, or another is there now: what it holds
    /// open of `root` let go of (kept for that drive, never handed to the
    /// next).
    fn let_go(&self, _root: &Path) {}
}

/// Why a harvest does not read now (the [`Pace`]'s answer), said on the
/// Index page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paused {
    /// The user used the window (or the session) lately.
    Input,
    /// The machine is busy (its load).
    Busy,
    /// On battery.
    Battery,
    /// The system is short of memory.
    Memory,
    /// No sign of the user can be read without a window: nothing is read
    /// (ADR-089, 4). Final: the run ends.
    NoIdleSignal,
    /// Indexing was turned off, or a window took the harvest over. Final.
    Off,
    /// The user paused it (`index.pause`) until resumed.
    User,
}

impl Paused {
    /// Whether the run ends rather than waits.
    pub fn ends(self) -> bool {
        matches!(self, Paused::NoIdleSignal | Paused::Off)
    }
}

/// When the harvest may read (ADR-092, 2): asked before every batch.
pub trait Pace: Send + Sync {
    /// `Ok` to read a batch now; else why not.
    ///
    /// # Errors
    /// Why the harvest waits, or ends.
    fn may_read(&self) -> Result<(), Paused>;
}

/// A pace that always reads: tests, and an index built because the user
/// asked for it now.
pub struct Always;

impl Pace for Always {
    fn may_read(&self) -> Result<(), Paused> {
        Ok(())
    }
}

/// Where the harvest reads (ADR-092, 1).
pub struct Scope {
    /// The roots: the XDG user folders by default (`index.roots`).
    pub roots: Vec<PathBuf>,
    /// Whether hidden entries are read (off by default).
    pub hidden: bool,
    /// Past it a file is not read: counted unread (`index.max_mb`).
    pub max_bytes: u64,
    /// What the exclusions keep from the index (`exclusions::Role::Index`,
    /// with what is always left out: a trash, a mount below a root).
    pub left_out: Arc<LeftOut>,
    /// The folders that are private (ADR-044): never entered.
    pub privacy: Privacy,
}

/// Markers a folder holds to be left out of every desktop's index, beside
/// `CACHEDIR.TAG` (read by the exclusions, `exclusions::is_cache`).
const MARKERS: [&str; 3] = [".noindex", ".nomedia", ".trackerignore"];

impl Scope {
    /// Why `dir`, a folder found below `root`, is not entered; `None`
    /// where it is.
    fn leaves_out(&self, below: &crate::walks::Below, dir: &Path) -> Option<Why> {
        if self.privacy.holds(dir) {
            return Some(Why::Private);
        }
        if below.leaves_out(dir) || crate::exclusions::is_cache(dir) {
            return Some(Why::Excluded);
        }
        if MARKERS.iter().any(|marker| dir.join(marker).exists()) {
            return Some(Why::Excluded);
        }
        None
    }

    /// Why `root` itself is not read, as a folder below it would not be:
    /// private (it or a folder above it), named by what the exclusions keep
    /// from the index, a cache, or holding a marker. `None` where it is.
    fn leaves_out_root(&self, root: &Path) -> Option<Why> {
        if self.privacy.holds(root) {
            return Some(Why::Private);
        }
        if self.left_out.names(root)
            || crate::exclusions::is_cache(root)
            || MARKERS.iter().any(|marker| root.join(marker).exists())
        {
            return Some(Why::Excluded);
        }
        None
    }
}

/// A root's state: what its last runs read, and how far it can be
/// trusted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub proof: Proof,
    /// The folders below it left out, and why.
    pub holes: Vec<Hole>,
    /// Files read, and those not read (too large, a read that failed,
    /// read by a provider that answers otherwise since and not yet again).
    pub read: u64,
    pub unread: u64,
    /// Why it waits, while it does.
    pub paused: Option<Paused>,
    /// Whether a run reads it now.
    pub running: bool,
    /// Whether its last run stopped learning, every index past its room
    /// (`Indexer::room_left`): what was not read then is counted unread,
    /// and what it proved before is as of then (said on the Index page).
    /// Kept in the root's record.
    pub full: bool,
    /// The files below it its runs could not read (too large, a read that
    /// failed, a provider's new version not read yet), sorted: what [`Status::unread_below`] counts. The files a
    /// full index never read are not among them (`full` says it).
    unread_files: Vec<PathBuf>,
    /// The indexes handed every file its proof stands for: one that came
    /// since (its plugin turned on) is not among them until a run is whole.
    indexers: Vec<String>,
}

impl Status {
    /// Whether the index `id` holds every file the root's proof stands
    /// for: an index's answers rest on the proof only then.
    pub fn holds_all(&self, id: &str) -> bool {
        self.indexers.iter().any(|held| held == id)
    }

    /// How many of the root's files at or below `path` could not be read
    /// (too large, a read that failed). Those a full index never read are
    /// not counted ([`Status::full`]).
    pub fn unread_below(&self, path: &Path) -> u64 {
        self.unread_files_below(path).len() as u64
    }

    /// The root's files at or below `path` that could not be read, as
    /// [`Status::unread_below`] counts them: what an index's answer holds
    /// nothing of, so a search by content greps them itself, as a walk
    /// would.
    pub fn unread_files_below(&self, path: &Path) -> &[PathBuf] {
        let from = self
            .unread_files
            .partition_point(|file| file.as_path() < path);
        let len = self.unread_files[from..]
            .iter()
            .take_while(|file| file.starts_with(path))
            .count();
        &self.unread_files[from..from + len]
    }
}

impl Status {
    fn not_covered() -> Self {
        Status {
            proof: Proof::NotCovered(Why::Unread),
            holes: Vec::new(),
            read: 0,
            unread: 0,
            paused: None,
            running: false,
            full: false,
            unread_files: Vec::new(),
            indexers: Vec::new(),
        }
    }
}

/// What a run did, for its caller (`index.build`, `skwir index`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// Files read now, and those found unread.
    pub read: u64,
    pub unread: u64,
    /// Files let go of, gone from under their root.
    pub forgotten: u64,
    /// Whether every root was walked and read to its end.
    pub whole: bool,
    /// Why it stopped before its end, when the pace ended it.
    pub ended_by: Option<Paused>,
}

/// What a run is given.
pub struct Run<'a> {
    pub scope: &'a Scope,
    pub fields: &'a Fields,
    /// Where each root's record is kept (the `index` plugin's namespace).
    pub slot: &'a CacheSlot,
    pub pace: &'a dyn Pace,
    pub cancel: &'a CancelToken,
    /// The names indexes whose journal of a root, where one follows it,
    /// stands for a walk of it (`docs/invariants/indexes.md`,
    /// "Freshness"); `None`, every root is walked.
    pub names: Option<&'a crate::names::NameIndexes>,
    /// The one root of the scope to read now (Index Now on one folder);
    /// `None`, every root. The scope stays whole: what the indexes keep for
    /// the other roots is theirs still ([`Indexer::roots`]).
    pub only: Option<&'a Path>,
}

/// The indexers, and what each root's runs found.
pub struct Harvest {
    indexers: Contributions<Arc<dyn Indexer>>,
    /// Which owners are on: one turned off asks nothing more (an answer
    /// that comes after).
    gate: Arc<OwnerGate>,
    status: RwLock<HashMap<PathBuf, Status>>,
    /// Roots others asked to have read, by owner: a drive whose names the
    /// user asked to have indexed (one answer covers its contents too),
    /// with its identity as the owner spells it.
    asked: RwLock<Vec<(Arc<str>, Vec<(PathBuf, String)>)>>,
    /// The mount each drive asked was at as its owner was asked
    /// (`fs::reach::Mount::id`), by path: another there since, or none,
    /// and the drive is withdrawn until its owner says again.
    asked_mounts: RwLock<HashMap<PathBuf, u64>>,
    /// The drives each owner's own word forgot, by identity: what alone
    /// lets a drive's index go.
    forgotten: RwLock<Vec<Forgets>>,
    /// What owners will have done as each run begins ([`Harvest::before_run`]).
    #[allow(clippy::type_complexity)] // an owner and its hook
    before: Mutex<Vec<(Arc<str>, Arc<dyn Fn() + Send + Sync>)>>,
    /// The roots the settings name ([`Harvest::settings_roots`]): never
    /// forgotten for a drive's sake.
    named: RwLock<Vec<PathBuf>>,
    /// How long a root's last walk stands for one, in seconds (a day; tests
    /// say otherwise).
    walks_every: std::sync::atomic::AtomicU64,
    /// Where the roots' records are kept, as last read back or run: what a
    /// drive forgotten by its owner is let go of from
    /// ([`Harvest::forget_asked`]).
    slot: Mutex<Option<CacheSlot>>,
    /// One run at a time in this process.
    running: Mutex<()>,
    /// What Skwir's plans changed under each root since its last run
    /// began, in the order told ([`Harvest::observe`]): done to the root's
    /// record as the next run begins ([`Plans`]).
    plans: Mutex<HashMap<PathBuf, Plans>>,
    /// How long a run's check proves its root ([`Harvest::proves_for`]).
    proves_for: Mutex<Duration>,
    /// The roots of the scope, as last read back or run.
    roots: RwLock<Vec<PathBuf>>,
}

/// How long a check proves its root until the owner of the runs says
/// ([`Harvest::proves_for`]).
const PROVES_FOR: Duration = Duration::from_mins(30);

/// How long a root's last walk stands for one where its journal is read:
/// past it, the run walks (`docs/invariants/indexes.md`, "Freshness"), for
/// what no journal and no fingerprint tells (the type database updated).
const WALK_EVERY: Duration = Duration::from_hours(24);

/// Folders walked between two looks at the [`Pace`].
const WALK_FOLDERS: usize = 256;

/// The drives an owner's own word forgot, by identity: what alone lets
/// a drive's index go ([`InScope::lets_go`]).
#[derive(Clone, Debug)]
struct Forgets {
    owner: Arc<str>,
    ids: Vec<String>,
}

/// The key of a drive's root ([`Harvest::key_of`]): of its identity as its
/// owner spells it, never of where or as what device it is mounted, so the
/// drive keeps one index wherever it is plugged. Shaped as [`root_key`]'s
/// (the identity is hashed, never written as it is).
pub fn volume_key(id: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"volume:");
    hasher.update(id.as_bytes());
    hasher.finalize().to_hex()[..32].to_owned()
}

/// What tells the mount at `point` from another made there since
/// (`fs::reach::Mount::id`); none where no mount is there. From the
/// table in memory, read again when stale.
pub fn mount_id(point: &Path) -> Option<u64> {
    crate::fs::reach::points()
        .into_iter()
        .find(|mount| mount.point == point)
        .map(|mount| mount.id)
}

/// The key of `root` where `asked` names it a drive and `named` (the
/// settings' roots) does not: [`volume_key`] of its identity; else
/// [`root_key`] (stat-ed).
fn key_in(
    root: &Path,
    asked: &[(Arc<str>, Vec<(PathBuf, String)>)],
    named: &[PathBuf],
) -> Option<String> {
    if !named.iter().any(|named| named == root)
        && let Some(id) = asked
            .iter()
            .flat_map(|(_, roots)| roots)
            .find(|(path, _)| path == root)
            .map(|(_, id)| id)
    {
        return Some(volume_key(id));
    }
    root_key(root)
}

/// The changes of Skwir's plans kept per root between two runs, in order;
/// past them, the folders they changed, as many ([`Plans`]); past those,
/// every file of the root is read again.
const TOLD_KEPT: usize = 4096;

impl Harvest {
    pub fn gated(gate: Arc<OwnerGate>) -> Self {
        Harvest {
            indexers: Contributions::gated(Arc::clone(&gate)),
            gate,
            status: RwLock::default(),
            asked: RwLock::default(),
            asked_mounts: RwLock::default(),
            forgotten: RwLock::default(),
            before: Mutex::default(),
            named: RwLock::default(),
            walks_every: std::sync::atomic::AtomicU64::new(WALK_EVERY.as_secs()),
            slot: Mutex::default(),
            running: Mutex::new(()),
            plans: Mutex::default(),
            proves_for: Mutex::new(PROVES_FOR),
            roots: RwLock::default(),
        }
    }

    pub fn register(&self, owner: &str, indexer: Arc<dyn Indexer>) {
        self.indexers.add(owner, indexer);
    }

    pub fn unregister_owner(&self, owner: &str) {
        self.indexers.remove_owner(owner);
        self.asked.write().retain(|(o, _)| &**o != owner);
        self.forgotten
            .write()
            .retain(|forgets| &*forgets.owner != owner);
        self.before.lock().retain(|(o, _)| &**o != owner);
    }

    /// The roots `owner` asks to have read beside the settings' (a drive
    /// the user said yes to, ADR-092, 1: one indexed and mounted), each
    /// with the drive's identity as the owner spells it, in place of those
    /// it asked before, and every drive it keeps (`kept`: mounted or not,
    /// by identity); withdrawn with it. A drive's root is keyed by its
    /// identity ([`volume_key`]); what the indexes keep for a drive goes
    /// once its owner keeps it no more ([`InScope::lets_go`]), or by its
    /// owner's word ([`Harvest::forget_asked`]).
    pub fn ask_roots(
        &self,
        owner: &str,
        roots: Vec<(PathBuf, String)>,
        mounts: Vec<(PathBuf, u64)>,
        forgotten: Vec<String>,
    ) {
        let moved: Vec<PathBuf> = {
            let mut asked = self.asked.write();
            // Turned off since: what it answers now asks nothing.
            if !self.gate.is_open(owner) {
                return;
            }
            let before: Vec<(PathBuf, String)> = asked
                .iter()
                .filter(|(o, _)| &**o == owner)
                .flat_map(|(_, roots)| roots.iter().cloned())
                .collect();
            asked.retain(|(o, _)| &**o != owner);
            // A path no longer asked, or asked for another drive now.
            let now: HashMap<&Path, &str> = roots
                .iter()
                .map(|(path, id)| (path.as_path(), id.as_str()))
                .collect();
            let was: HashMap<&Path, &str> = before
                .iter()
                .map(|(path, id)| (path.as_path(), id.as_str()))
                .collect();
            // Newly asked: what was known of the path is another's.
            let mut moved: Vec<PathBuf> = roots
                .iter()
                .filter(|(path, _)| !was.contains_key(path.as_path()))
                .map(|(path, _)| path.clone())
                .collect();
            moved.extend(
                before
                    .iter()
                    .filter(|(path, id)| now.get(path.as_path()) != Some(&id.as_str()))
                    .map(|(path, _)| path.clone()),
            );
            {
                let mut asked_mounts = self.asked_mounts.write();
                for (path, _) in &before {
                    asked_mounts.remove(path);
                }
                asked_mounts.extend(mounts);
            }
            if !roots.is_empty() {
                asked.push((owner.into(), roots));
            }
            moved
        };
        self.forgets(owner, forgotten);
        let named = self.named.read().clone();
        for root in moved.iter().filter(|root| !named.contains(root)) {
            self.let_go_of(root);
        }
    }

    /// What is known of `root`, a path whose drive went or is another now:
    /// its proof (another drive's), what plans changed under it, and what
    /// the indexes hold open of it, let go of.
    fn let_go_of(&self, root: &Path) {
        self.plans.lock().remove(root);
        if let Some(s) = self.status.write().get_mut(root) {
            let running = s.running;
            *s = Status::not_covered();
            s.running = running;
        }
        for indexer in self.indexers.all() {
            indexer.let_go(root);
        }
    }

    /// The drives `owner`'s own word forgot (by identity), in place of
    /// those it said before: what alone lets a drive's index go.
    pub fn forgets(&self, owner: &str, ids: Vec<String>) {
        let mut all = self.forgotten.write();
        if !self.gate.is_open(owner) {
            return;
        }
        all.retain(|forgets| &*forgets.owner != owner);
        if !ids.is_empty() {
            all.push(Forgets {
                owner: owner.into(),
                ids,
            });
        }
    }

    /// The drives `owner` said were forgotten ([`Harvest::forgets`]).
    pub fn forgotten_by(&self, owner: &str) -> Vec<String> {
        self.forgotten
            .read()
            .iter()
            .find(|forgets| &*forgets.owner == owner)
            .map(|forgets| forgets.ids.clone())
            .unwrap_or_default()
    }

    /// What `owner` will have done as each run begins, before the roots
    /// are taken (another Skwir's word on its drives read in); withdrawn
    /// with it.
    pub fn before_run(&self, owner: &str, hook: Arc<dyn Fn() + Send + Sync>) {
        let mut hooks = self.before.lock();
        hooks.retain(|(o, _)| &**o != owner);
        hooks.push((owner.into(), hook));
    }

    /// The owners that ask roots or said what they forgot, sorted: what a
    /// plugin turned off leaves nothing of.
    pub fn owners(&self) -> Vec<Arc<str>> {
        let mut owners: Vec<Arc<str>> = self
            .asked
            .read()
            .iter()
            .map(|(owner, _)| Arc::clone(owner))
            .chain(
                self.forgotten
                    .read()
                    .iter()
                    .map(|forgets| Arc::clone(&forgets.owner)),
            )
            .chain(
                self.before
                    .lock()
                    .iter()
                    .map(|(owner, _)| Arc::clone(owner)),
            )
            .collect();
        owners.sort_unstable();
        owners.dedup();
        owners
    }

    /// The identity `root` is asked by, where a drive is.
    fn asked_id(&self, root: &Path) -> Option<String> {
        self.asked
            .read()
            .iter()
            .flat_map(|(_, roots)| roots)
            .find(|(path, _)| path == root)
            .map(|(_, id)| id.clone())
    }

    /// The key that names `root`'s record and its indexes' folders: a
    /// drive an owner asks (and the settings do not name) by its identity
    /// ([`volume_key`], never stat-ed); another by its folder as its file
    /// is kept ([`root_key`]); `None` where that cannot be stat-ed.
    pub fn key_of(&self, root: &Path) -> Option<String> {
        if !self.named.read().iter().any(|named| named == root)
            && let Some(id) = self.asked_id(root)
            && self.mounted_as_asked(root)
        {
            return Some(volume_key(&id));
        }
        root_key(root)
    }

    /// Whether the mount at `root` is the one there as its owner was asked
    /// (none recorded: nothing to tell, as in a test): another made there
    /// since (a drive put there while no engine answers), or none, and the
    /// drive asked is withdrawn until its owner says again.
    fn mounted_as_asked(&self, root: &Path) -> bool {
        let Some(&asked) = self.asked_mounts.read().get(root) else {
            return true;
        };
        mount_id(root) == Some(asked)
    }

    /// The roots the settings name (the rest of a scope's roots are drives
    /// others asked): what forgetting a drive never forgets, as one of them.
    pub fn settings_roots(&self, roots: Vec<PathBuf>) {
        *self.named.write() = roots;
    }

    /// The drive `owner` names `volume` no longer kept, by its owner's
    /// word (a drive's index forgotten): first withdrawn from what it asks
    /// and keeps, under one lock (a run beginning meanwhile reads it no
    /// more); then its record and count of forgets under its key (a run of
    /// it under way, here or in another Skwir, keeps nothing), and what
    /// every index and the records keep for it, under any key, let go of;
    /// never a root the settings name. Reads and writes files: on a worker.
    pub fn forget_asked(&self, owner: &str, volume: &str) {
        let at: Vec<PathBuf> = {
            let mut asked = self.asked.write();
            let mut at = Vec::new();
            for (_, roots) in asked.iter_mut().filter(|(o, _)| &**o == owner) {
                roots.retain(|(path, id)| {
                    let goes = id == volume;
                    if goes {
                        at.push(path.clone());
                    }
                    !goes
                });
            }
            asked.retain(|(_, roots)| !roots.is_empty());
            at
        };
        // Forgotten: what is left of it under any key goes at the next run.
        {
            let mut all = self.forgotten.write();
            match all.iter_mut().find(|forgets| &*forgets.owner == owner) {
                Some(forgets) if forgets.ids.iter().any(|id| id == volume) => {}
                Some(forgets) => forgets.ids.push(volume.to_owned()),
                None => all.push(Forgets {
                    owner: owner.into(),
                    ids: vec![volume.to_owned()],
                }),
            }
        }
        let named = self.named.read().clone();
        let slot = self.slot.lock().clone();
        if let Some(slot) = &slot {
            let key = volume_key(volume);
            note_forgotten(slot, &key);
            Record::remove(slot, &key);
        }
        for root in at.iter().filter(|root| !named.contains(root)) {
            self.plans.lock().remove(root);
            if let Some(s) = self.status.write().get_mut(root) {
                let running = s.running;
                *s = Status::not_covered();
                s.running = running;
            }
        }
        for indexer in self.indexers.all() {
            indexer.forget_asked(owner, volume, &named);
            // Room made (`Indexer::room_left`).
            indexer.room_left();
        }
        if let Some(slot) = &slot {
            forget_records_of(slot, owner, volume, &named);
        }
    }

    /// How long a root's last walk stands for one (a day).
    #[cfg(test)]
    fn walks_every(&self, long: Duration) {
        self.walks_every
            .store(long.as_secs(), std::sync::atomic::Ordering::Relaxed);
    }

    /// Every root asked by others, in the order asked.
    pub fn asked_roots(&self) -> Vec<PathBuf> {
        let asked = self.asked.read();
        let mut roots: Vec<PathBuf> = Vec::new();
        for (root, _) in asked.iter().flat_map(|(_, roots)| roots) {
            if !roots.contains(root) {
                roots.push(root.clone());
            }
        }
        roots
    }

    pub fn ids(&self) -> Vec<&'static str> {
        self.indexers.all().iter().map(|i| i.id()).collect()
    }

    /// Whether any index is fed by the harvest: none, and a run reads
    /// nothing.
    pub fn has_indexers(&self) -> bool {
        !self.indexers.all().is_empty()
    }

    /// How long a run's check proves its root: nothing tells the harvest
    /// of what other programs change between its runs, so past it a root
    /// is as of its check, which a search walks (ADR-090, 3). The owner of
    /// the runs says it from their pace (twice their interval).
    pub fn proves_for(&self, long: Duration) {
        *self.proves_for.lock() = long;
    }

    /// `status` as it stands now: a check older than
    /// [`proves_for`](Self::proves_for) (or of a time the clock is behind)
    /// proves nothing more, as of then.
    fn now(&self, mut status: Status) -> Status {
        if let Proof::Checked { at } = status.proof {
            let long = *self.proves_for.lock();
            if at.elapsed().map_or(true, |age| age > long) {
                status.proof = Proof::AsOf { at: Some(at) };
            }
        }
        status
    }

    /// What is known of `root`: as of its record's time where one was read
    /// back ([`Harvest::read_back`]) and no run of this session ended, not
    /// covered where none was; a check proves for a while
    /// ([`proves_for`](Self::proves_for)).
    pub fn status(&self, root: &Path) -> Status {
        let status = self
            .status
            .read()
            .get(root)
            .cloned()
            .unwrap_or_else(Status::not_covered);
        self.now(status)
    }

    /// The files of `root` at or below `path` its runs could not read
    /// ([`Status::unread_files_below`]), copied alone: what a search by
    /// content asks of it at each lookup, not the rest of its status.
    pub fn unread_files_below(&self, root: &Path, path: &Path) -> Vec<PathBuf> {
        self.status
            .read()
            .get(root)
            .map_or_else(Vec::new, |status| status.unread_files_below(path).to_vec())
    }

    /// The root of the scope `path` is under, with its status as the index
    /// `id` may rest on it: what a search below a root asks of the index
    /// that answers it. Its proof is the root's only where that index
    /// holds every file it stands for (`Status::holds_all`); an index
    /// catching up (its plugin turned on since, or one that lost what it
    /// held) proves nothing until a run is whole.
    pub fn covering(&self, id: &str, path: &Path) -> Option<(PathBuf, Status)> {
        let covering = self
            .status
            .read()
            .iter()
            .filter(|(root, _)| path.starts_with(root))
            .max_by_key(|(root, _)| root.as_os_str().len())
            .map(|(root, status)| (root.clone(), status.clone()));
        covering.map(|(root, status)| {
            let mut status = self.now(status);
            if !status.holds_all(id) {
                status.proof = Proof::NotCovered(Why::Unread);
            }
            (root, status)
        })
    }

    /// Forget what is known of every root but `roots` (a root taken out of
    /// the settings), and read back what the records of `roots` say, as
    /// of when they were made: a start, before any run.
    pub fn read_back(&self, roots: &[PathBuf], slot: &CacheSlot) {
        *self.slot.lock() = Some(slot.clone());
        roots.clone_into(&mut self.roots.write());
        let mut status = self.status.write();
        status.retain(|root, _| roots.contains(root));
        for root in roots {
            if status
                .get(root)
                .is_some_and(|s| s.running || s.proof.proves())
            {
                continue;
            }
            let Some(record) = self.key_of(root).and_then(|key| Record::load(slot, &key)) else {
                status.insert(root.clone(), Status::not_covered());
                continue;
            };
            status.insert(root.clone(), record.status_as_of(root));
        }
    }

    /// The roots of the scope, as last read back ([`Harvest::read_back`])
    /// or run: those whose indexes are the harvest's.
    pub fn roots(&self) -> Vec<PathBuf> {
        self.roots.read().clone()
    }

    /// Forget a root: its record and what every index holds of it. A run
    /// of it under way, in this Skwir or another, keeps nothing it read:
    /// told first (`forgotten`), it saves no record and proves nothing.
    /// Reads and writes files, and waits for the indexes: on a worker.
    pub fn forget_root(&self, root: &Path, slot: &CacheSlot) {
        if let Some(key) = self.key_of(root) {
            note_forgotten(slot, &key);
            Record::remove(slot, &key);
        }
        self.plans.lock().remove(root);
        for indexer in self.indexers.all() {
            indexer.forget(root, &[root.to_owned()]);
            // Room made (`Indexer::room_left`).
            indexer.room_left();
        }
        // A root it knows (one taken out of the scope since is not put
        // back).
        if let Some(s) = self.status.write().get_mut(root) {
            let running = s.running;
            *s = Status::not_covered();
            s.running = running;
        }
    }

    /// What Skwir's own plans changed under a root (`Executor::observe`):
    /// a file renamed or moved within its root is the indexes' still;
    /// one trashed, deleted or moved out, or into a package (ADR-158), is
    /// let go of. A file written is read again at the next run (its
    /// version moved).
    pub fn observe(&self, changes: &[crate::op::Change]) {
        use crate::op::Change;
        let roots: Vec<PathBuf> = self.status.read().keys().cloned().collect();
        let under = |path: &Path| roots.iter().find(|root| path.starts_with(root)).cloned();
        let indexers = self.indexers.all();
        let told: ToldTo = indexers.iter().map(Arc::downgrade).collect();
        for change in changes {
            match change {
                Change::Rename { from, to } | Change::Move { from, to } => {
                    // Into a package, or a folder made one by its new name,
                    // which no run enters (ADR-158): let go of. A file keeps
                    // its name's meaning: a package is a folder.
                    let into_package = |root: &PathBuf| {
                        crate::package::above(root, to).is_some()
                            || (to.file_name().is_some_and(crate::package::named)
                                && std::fs::symlink_metadata(to).is_ok_and(|m| m.is_dir()))
                    };
                    let to_root = under(to).filter(|root| !into_package(root));
                    match (under(from), to_root) {
                        (Some(a), Some(b)) if a == b => {
                            for indexer in &indexers {
                                indexer.rename(&a, from, to);
                            }
                            if let (Ok(from), Ok(to)) = (from.strip_prefix(&a), to.strip_prefix(&a))
                                && !from.as_os_str().is_empty()
                            {
                                self.plans.lock().entry(a).or_default().moved(
                                    from.to_owned(),
                                    to.to_owned(),
                                    Arc::clone(&told),
                                );
                            }
                        }
                        (Some(a), _) => {
                            for indexer in &indexers {
                                indexer.forget(&a, std::slice::from_ref(from));
                            }
                            self.forgotten_by_plan(&a, from, &told);
                        }
                        _ => {}
                    }
                }
                Change::Trash { path } | Change::Delete { path } | Change::Remove { path } => {
                    if let Some(root) = under(path) {
                        for indexer in &indexers {
                            indexer.forget(&root, std::slice::from_ref(path));
                        }
                        self.forgotten_by_plan(&root, path, &told);
                    }
                }
                // Two files that took each other's names: what was read of
                // each is the other's now, which the record could take for
                // its own (the same size and time): both let go of, read
                // again.
                Change::Swap { a, b } => {
                    for path in [a, b] {
                        if let Some(root) = under(path) {
                            for indexer in &indexers {
                                indexer.forget(&root, std::slice::from_ref(path));
                            }
                            self.forgotten_by_plan(&root, path, &told);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Read every root of the scope as the run says: walk, compare with
    /// what was read before, read what is new or changed in batches, let
    /// go of what went. One run at a time: a second waits for the first.
    pub fn run(&self, run: &Run<'_>) -> Summary {
        let _one = self.running.lock();
        let mut summary = Summary {
            whole: true,
            ..Summary::default()
        };
        // One run at a time for a user too (ADR-089, 4): a window's and a
        // windowless one share the records. Waited for as the pace says,
        // so a run without a window that a window's run holds up ends.
        let theirs = match wait_for_lock(run) {
            Ok(lock) => lock,
            Err(ended) => {
                summary.whole = false;
                summary.ended_by = ended;
                return summary;
            }
        };
        {
            let mut roots = self.roots.write();
            for root in &run.scope.roots {
                if !roots.contains(root) {
                    roots.push(root.clone());
                }
            }
        }
        let indexers = self.indexers.all();
        if indexers.is_empty() {
            return summary;
        }
        *self.slot.lock() = Some(run.slot.clone());
        // The roots in scope, told to every index first; what they keep for
        // roots no longer read is let go of under the user's lock alone:
        // where it could not be made, another Skwir's run may be writing
        // there. Snapshot first: the scope stats every root, never under a
        // lock others take.
        // What owners do first (another Skwir's word on its drives read in,
        // a drive forgotten since withdrawn), on this thread, under no lock
        // of the harvest's lists (the user's run lock held).
        let before = self.asked.read().clone();
        let hooks: Vec<Arc<dyn Fn() + Send + Sync>> = self
            .before
            .lock()
            .iter()
            .map(|(_, hook)| Arc::clone(hook))
            .collect();
        for hook in hooks {
            hook();
        }
        let asked = self.asked.read().clone();
        let forgets = self.forgotten.read().clone();
        let named = self.named.read().clone();
        let mut scope = InScope::with_named(&run.scope.roots, asked, named);
        scope.forgets = forgets;
        // A drive asked as the run's roots were taken and withdrawn since:
        // never read, as no settings' root.
        scope.withdrawn = before
            .iter()
            .flat_map(|(_, roots)| roots)
            .map(|(path, _)| path.clone())
            .filter(|path| scope.asked_id(path).is_none() && !scope.in_settings(path))
            .collect();
        scope.sweeps = theirs.is_some();
        for indexer in &indexers {
            indexer.roots(&scope);
            // What it let go of is room made, though this run may hand it
            // nothing (`Indexer::room_left`).
            indexer.room_left();
        }
        if scope.sweeps {
            forget_records_out_of(run.slot, &scope);
        }
        let read = run
            .scope
            .roots
            .iter()
            .filter(|root| run.only.is_none_or(|only| only == root.as_path()));
        for root in read {
            if run.cancel.is_cancelled() {
                summary.whole = false;
                break;
            }
            if self.read_no_more(&scope, root) {
                continue;
            }
            let ended = self.run_root(run, root, &indexers, &scope, &mut summary);
            if let Some(paused) = ended {
                summary.whole = false;
                summary.ended_by = Some(paused);
                break;
            }
        }
        if run.cancel.is_cancelled() {
            summary.whole = false;
        }
        summary
    }

    /// Let go of the indexers of a run that were withdrawn since it began
    /// (their plugin turned off), and say in the record that its files went
    /// to the others alone, so one that comes back is handed every file:
    /// whether any was.
    fn withdrawn(&self, indexers: &mut Vec<Arc<dyn Indexer>>, record: &mut Record) -> bool {
        let now = self.indexers.all();
        let before = indexers.len();
        indexers.retain(|i| now.iter().any(|n| Arc::ptr_eq(n, i)));
        if indexers.len() == before {
            return false;
        }
        // Those that held every file still do; one handed the root's
        // files in this run holds them only once the run is whole.
        record
            .indexers
            .retain(|id| indexers.iter().any(|i| i.id() == id));
        true
    }

    /// What a run of `root` took of [`Harvest::plans`] and wrote no record
    /// of (it ended before), kept again before what was told since: unless
    /// the root was let go of meanwhile (forgotten, its drive gone or
    /// another), whose record is no more, or another drive's.
    fn put_back(&self, scope: &InScope, root: &Path, plans: Plans) {
        if self.read_no_more(scope, root) {
            return;
        }
        let mut all = self.plans.lock();
        let mut plans = plans;
        if let Some(since) = all.remove(root) {
            plans.then(since);
        }
        all.insert(root.to_owned(), plans);
    }

    /// Note that the indexes `told` forgot `path` under `root` for one of
    /// Skwir's plans ([`Harvest::plans`]).
    fn forgotten_by_plan(&self, root: &Path, path: &Path, told: &ToldTo) {
        let Ok(rel) = path.strip_prefix(root) else {
            return;
        };
        self.plans
            .lock()
            .entry(root.to_owned())
            .or_default()
            .forgot(rel.to_owned(), Arc::clone(told));
    }

    /// Whether `root` is read no more in this run: a drive withdrawn
    /// before the run's roots were read (`InScope::withdrawn`); a drive
    /// asked as the run began whose owner asks it no more, or asks another
    /// drive at that path now (forgotten, unplugged, another put at its
    /// mount point), unless the settings name it.
    fn read_no_more(&self, scope: &InScope, root: &Path) -> bool {
        if scope.withdrawn.iter().any(|withdrawn| withdrawn == root) {
            return true;
        }
        match scope.asked_id(root) {
            Some(was) if !scope.in_settings(root) => {
                self.asked_id(root).as_deref() != Some(was.as_str()) || !self.mounted_as_asked(root)
            }
            _ => false,
        }
    }

    fn set_status(&self, root: &Path, change: impl FnOnce(&mut Status)) {
        let mut status = self.status.write();
        let status = status
            .entry(root.to_owned())
            .or_insert_with(Status::not_covered);
        change(status);
    }

    /// One root's run; `Some` where the pace ended it.
    fn run_root(
        &self,
        run: &Run<'_>,
        root: &Path,
        indexers: &[Arc<dyn Indexer>],
        scope: &InScope,
        summary: &mut Summary,
    ) -> Option<Paused> {
        let began = SystemTime::now();
        // Its key as the run's scope says (a drive's by its identity, for
        // the whole run): none where it cannot be stat-ed, as one that
        // cannot be listed.
        let Some(key) = scope.key_of(root) else {
            self.set_status(root, |s| {
                s.running = false;
                s.proof = Proof::NotCovered(Why::Gone);
            });
            return None;
        };
        // Asked before the record is read: a forget from now on is seen.
        let forgets = forgotten(run.slot, &key);
        let plans = self.plans.lock().remove(root).unwrap_or_default();
        let mut record = Record::load(run.slot, &key).unwrap_or_default();
        // What root it is of, as this run's scope says: a record of a root no
        // longer read is let go of by the same rule as the indexes' folders.
        record.root = Some(scope.kept_for(root));
        // What Skwir's plans changed since, in the order they did: a file
        // renamed is what was read of it still, where every index kept it
        // (one moved before where an index catching up went from after it
        // is read again); one let go of is not said read, so what is there
        // again (an Undo, the same file) is read again. Kept again where
        // this run writes no record.
        let planned = plans.apply(&mut record, indexers);
        // Every file read again for every index where the record does not
        // say what its files were read with (a layout before).
        let mut ids: Vec<String> = indexers.iter().map(|i| i.id().to_owned()).collect();
        ids.sort_unstable();
        let providers = providers_of(run.fields, indexers);
        let anew = record.providers.is_none();
        if anew {
            record.files.clear();
            record.checked = None;
            record.indexers.clear();
            record.catching.clear();
        }
        // Every index asked, never skipped for another reason: one that no
        // longer holds what it was handed (damaged, deleted) empties itself
        // as it answers, which a run must find done, and catches up as one
        // that came since.
        let held: Vec<&str> = indexers
            .iter()
            .filter(|i| i.holds(root))
            .map(|i| i.id())
            .collect();
        // An index gone since holds nothing more; one that came since (its
        // plugin turned on) is handed every file the others hold, read for
        // its own keys alone, and holds them once a run is whole: the
        // others are read nothing again for it. Where one ended before, the
        // next goes on from the last file it made durable.
        record.indexers.retain(|id| held.contains(&id.as_str()));
        record
            .catching
            .retain(|(id, _)| held.contains(&id.as_str()) && !record.indexers.contains(id));
        if record.files.is_empty() {
            record.indexers.clone_from(&ids);
            record.catching.clear();
        }
        let came: Vec<(&'static str, Option<PathBuf>)> = indexers
            .iter()
            .map(|i| i.id())
            .filter(|id| !record.indexers.iter().any(|holds| holds == id))
            .map(|id| {
                let from = record
                    .catching
                    .iter()
                    .find(|(by, _)| by == id)
                    .map(|(_, last)| last.clone());
                (id, from)
            })
            .collect();
        // Whether `rel` is still to hand to the index `id` catching up.
        let catches = |id: &str, rel: &Path| {
            came.iter()
                .any(|(by, from)| *by == id && from.as_deref().is_none_or(|last| rel > last))
        };
        // A provider of what they ask answering in another version than
        // it did, come or gone since: the files it answers are read again,
        // the rest kept, and meanwhile said not read.
        let staled = stale_in(&mut record, run.fields, indexers, &providers);
        record.providers = Some(providers);
        self.set_status(root, |s| {
            if anew || !came.is_empty() || staled + planned > 0 || !s.proof.answers() {
                *s = record.status_as_of(root);
            }
            s.running = true;
            s.paused = None;
        });
        // What is there now: walked as the pace says, as a batch is read.
        let pace = || {
            wait_for(run.pace, run.cancel, |p| {
                self.set_status(root, |s| s.paused = p);
            })
        };
        // The root's journal, where a names index follows it: what changed
        // since the last whole run, read in place of a walk where it is
        // every change, the scope is the one that run read and the root was
        // walked within a day; and the mark the next run asks from, taken
        // before anything is read.
        let fingerprint = scope_fingerprint(run.scope, run.fields, indexers);
        let every =
            Duration::from_secs(self.walks_every.load(std::sync::atomic::Ordering::Relaxed));
        let walked_lately = walked_within(record.walked, began, every);
        // An index catching up is handed what the walk finds: a journal's
        // changes alone would hand it nothing else.
        let kept = record
            .mark
            .take()
            .filter(|_| !anew && came.is_empty() && record.scope == fingerprint && walked_lately);
        let real_root = crate::os_path::canonical(root).ok();
        let (next_mark, journal) = run
            .names
            .filter(|_| real_root.is_some())
            .and_then(|names| follow(names, root, kept.as_ref(), run.cancel))
            .map_or((None, None), |(mark, journal)| (Some(mark), journal));
        // Whether the journal stood for the walk: a whole run that walked
        // says when, which the next runs ask.
        let mut by_journal = false;
        let walked =
            match pace() {
                Ok(()) => {
                    let followed = journal.as_ref().zip(real_root.as_deref()).and_then(
                        |(journal, real_root)| {
                            walk_journal(
                                run.scope, root, real_root, indexers, journal, &record, run.cancel,
                                &pace,
                            )
                        },
                    );
                    by_journal = followed.is_some();
                    match followed {
                        Some(walked) => Some(walked),
                        None => walk(run.scope, root, indexers, run.cancel, &pace),
                    }
                }
                Err(why) => Some(Walked {
                    ended: Some(why),
                    ..Walked::default()
                }),
            };
        let Some(mut walked) = walked else {
            self.put_back(scope, root, plans);
            self.set_status(root, |s| {
                s.running = false;
                s.proof = Proof::NotCovered(Why::Gone);
            });
            return None;
        };
        if run.cancel.is_cancelled() || walked.ended.is_some() {
            self.put_back(scope, root, plans);
            self.set_status(root, |s| {
                s.running = false;
                s.paused = None;
            });
            summary.whole = false;
            return walked.ended.filter(|why| why.ends());
        }
        // Forgotten, or another drive at its path, while it was walked:
        // nothing of the walk is taken (what went is no drive's going), and
        // nothing is known of it.
        if forgotten(run.slot, &key) != forgets || self.read_no_more(scope, root) {
            self.set_status(root, |s| *s = Status::not_covered());
            summary.whole = false;
            return None;
        }
        // What went: what the journal says, or what the walk did not find.
        let gone: Vec<PathBuf> = match walked.gone.take() {
            Some(gone) => gone,
            None => record
                .files
                .keys()
                .filter(|rel| !walked.files.contains_key(*rel))
                .cloned()
                .collect(),
        };
        if !gone.is_empty() {
            let paths: Vec<PathBuf> = gone.iter().map(|rel| root.join(rel)).collect();
            for indexer in indexers {
                indexer.forget(root, &paths);
            }
            for rel in &gone {
                record.files.remove(rel);
            }
            summary.forgotten += gone.len() as u64;
        }
        // Forgets handed to the indexes: made durable before a record that
        // no longer names those files is saved.
        let mut forgot = !gone.is_empty();
        // An index that came with nothing to go on from, though it holds
        // what runs handed it before (its plugin turned on again, or absent
        // from a run since: what went meanwhile was never told it), is
        // handed every file: what it holds of the root goes first, so that
        // nothing gone stays in it.
        for indexer in indexers {
            let id = indexer.id();
            if held.contains(&id) && came.iter().any(|(by, from)| *by == id && from.is_none()) {
                indexer.forget(root, std::slice::from_ref(&root.to_path_buf()));
                forgot = true;
            }
        }
        // What is to read: new, changed, or not read before, for every
        // index; and what the others hold, for the indexes that came alone.
        let mut to_read: Vec<(&PathBuf, &Found, bool)> = walked
            .files
            .iter()
            .filter_map(|(rel, found)| {
                let again = record.files.get(rel).is_none_or(|kept| {
                    kept.version != found.version() || kept.state != State::Read
                });
                let behind = came.iter().any(|(id, _)| catches(id, rel));
                (again || behind).then_some((rel, found, !again))
            })
            .collect();
        to_read.sort_by(|a, b| a.0.cmp(b.0));
        let mut ended = None;
        let mut saves = Saves::default();
        let mut at = 0;
        // The files handed to the indexes since they last made what they
        // hold durable (`Indexer::checkpoint`): what the record may not
        // say read before they did.
        let mut handed: Vec<PathBuf> = Vec::new();
        // An index could not keep what it was handed: the run is not whole.
        let mut lost = false;
        // Every index past its room: nothing more is read.
        let mut full = false;
        // The indexes past their room while another has room, each with
        // where in the run's order it went ([`leave`]): handed nothing
        // more, and holding every file no more.
        let mut left: Vec<(&'static str, usize)> = Vec::new();
        // Forgotten since it began, here or in another Skwir: nothing it
        // read is kept, its record nor its proof.
        let mut dropped = false;
        // The indexes handed what is read: one withdrawn meanwhile (its
        // plugin turned off) is handed nothing more.
        let mut indexers: Vec<Arc<dyn Indexer>> = indexers.to_vec();
        while at < to_read.len() && ended.is_none() {
            if run.cancel.is_cancelled() {
                break;
            }
            if let Err(paused) = wait_for(run.pace, run.cancel, |p| {
                self.set_status(root, |s| s.paused = p);
            }) {
                ended = Some(paused);
                break;
            }
            if self.withdrawn(&mut indexers, &mut record) {
                lost = true;
                if indexers.is_empty() {
                    break;
                }
            }
            // Every index past its room (`Indexer::room_left`): the run
            // stops learning. One past its room while another has some
            // leaves the run there, and goes on from there once room is
            // made, as one that came.
            {
                let staying: Vec<&Arc<dyn Indexer>> = indexers
                    .iter()
                    .filter(|i| !left.iter().any(|(id, _)| *id == i.id()))
                    .collect();
                let roomless: Vec<&'static str> = staying
                    .iter()
                    .filter(|i| i.room_left() == 0)
                    .map(|i| i.id())
                    .collect();
                if roomless.len() == staying.len() {
                    full = true;
                    break;
                }
                for id in roomless {
                    left.push((id, at));
                    record.indexers.retain(|held| held != id);
                    self.set_status(root, |s| s.indexers.retain(|held| held != id));
                }
            }
            // Before a batch is read, as after: forgotten, or another drive
            // at its path.
            if forgotten(run.slot, &key) != forgets || self.read_no_more(scope, root) {
                dropped = true;
                break;
            }
            // A batch: files up to its count, its bytes or its time. Each is
            // read for the keys of the indexes that want it, never opened
            // where they ask none (an index of names); one it could not read
            // is handed to those alone, with nothing read of it.
            let mut handing = Handing::default();
            let mut bytes = 0;
            let reading = Instant::now();
            while at < to_read.len()
                && handing.len() < BATCH_FILES
                && bytes < BATCH_BYTES
                && reading.elapsed() < BATCH_TIME
            {
                // A file is passed once it is done with: a cancel before
                // it, or within its read, leaves it to the next run (and an
                // index catching up goes on before it).
                if run.cancel.is_cancelled() {
                    break;
                }
                let (rel, found, only_came) = to_read[at];
                at += 1;
                let path = root.join(rel);
                let Some(name) = path.file_name() else {
                    continue;
                };
                let wanting: Vec<Arc<dyn Indexer>> = indexers
                    .iter()
                    .filter(|i| !left.iter().any(|(id, _)| *id == i.id()))
                    .filter(|i| !only_came || catches(i.id(), rel))
                    .filter(|i| i.wants(name, found.identity.1))
                    .cloned()
                    .collect();
                if wanting.is_empty() {
                    continue;
                }
                let file_keys = keys_of(&wanting);
                // Whether the indexes may hold what was read of it before:
                // where nothing can be read of it now, they let go of it.
                let held = record
                    .files
                    .get(rel)
                    .is_some_and(|kept| matches!(kept.state, State::Read | State::Stale));
                let harvested = |fields, streamed| Harvested {
                    path: path.clone(),
                    identity: found.identity,
                    fields,
                    streamed,
                };
                // Whether a reader declined it, its fallback asked.
                let mut fell_back = false;
                let state = if file_keys.is_empty() {
                    handing.read(harvested(Vec::new(), Vec::new()), &wanting, only_came);
                    handed.push(rel.clone());
                    State::Read
                } else if found.size > run.scope.max_bytes {
                    handing.unread(harvested(Vec::new(), Vec::new()), &wanting, only_came, held);
                    State::TooLarge
                } else {
                    bytes += found.size;
                    let takers = takers(&wanting, &path, found.identity.1);
                    match read_one(
                        run.fields,
                        &path,
                        found.identity,
                        &file_keys,
                        takers,
                        &pace,
                        run.cancel,
                    ) {
                        Ok(Some(read)) => {
                            fell_back = read.fell_back;
                            handing.read(
                                harvested(read.fields, read.streamed),
                                &wanting,
                                only_came,
                            );
                            handed.push(rel.clone());
                            State::Read
                        }
                        Ok(None) if run.cancel.is_cancelled() => {
                            at -= 1;
                            break;
                        }
                        Ok(None) => {
                            handing.unread(
                                harvested(Vec::new(), Vec::new()),
                                &wanting,
                                only_came,
                                held,
                            );
                            State::Failed
                        }
                        // The pace ended the run within the file: not
                        // reached, said nothing of.
                        Err(paused) => {
                            at -= 1;
                            ended = Some(paused);
                            break;
                        }
                    }
                };
                // Read for the indexes that came alone: what the others
                // hold of it stands, unless it could not be read again (too
                // large now, a read that failed), which the indexes catching
                // up do not hold: not read, so a search reads it, and read
                // again for every index at the next run.
                if only_came && state == State::Read {
                    continue;
                }
                record.files.insert(
                    rel.clone(),
                    Kept {
                        version: found.version(),
                        state,
                        fell_back,
                    },
                );
            }
            // Forgotten while it was read (a drive's index, its owner's
            // word), or another drive at its path now: nothing of it is
            // handed, so no index is made again, nor the other's under its
            // key.
            if forgotten(run.slot, &key) != forgets || self.read_no_more(scope, root) {
                dropped = true;
                break;
            }
            // What an index held of a file it can have nothing of now goes,
            // made durable before the record says the file not read.
            let staying = || {
                indexers
                    .iter()
                    .filter(|i| !left.iter().any(|(id, _)| *id == i.id()))
            };
            for indexer in staying() {
                let paths = handing.let_go_by(indexer.as_ref());
                if !paths.is_empty() {
                    indexer.forget(root, &paths);
                    forgot = true;
                }
            }
            if !handing.is_empty() {
                let mut kept = true;
                for indexer in staying() {
                    let wanted = handing.to(indexer.as_ref());
                    if wanted.is_empty() {
                        continue;
                    }
                    if let Err(error) = indexer.index(root, &wanted, run.cancel) {
                        tracing::warn!(%error, indexer = indexer.id(), "an index did not take a batch");
                        kept = false;
                    }
                }
                if !kept {
                    // Read again at the next run; not proved meanwhile.
                    lost = true;
                    for h in handing.files() {
                        if let Ok(rel) = h.path.strip_prefix(root) {
                            record.files.remove(rel);
                        }
                    }
                }
            }
            let (read, unread) = record.counts();
            self.set_status(root, |s| {
                s.read = read;
                s.unread = unread;
            });
            if saves.due(handing.len(), reading.elapsed()) {
                lost |= !checkpoint(&indexers, root, &mut record, &mut handed, &mut forgot);
                if !lost {
                    caught_up_to(
                        &mut record,
                        &came,
                        to_read[..at].last().map(|(rel, ..)| *rel),
                    );
                }
                leave(&mut record, &left, &to_read);
                // Nor written where the drive at its path went or is another
                // now (its index let go of while the batch was handed), as
                // before a batch: what the record would say read, the index
                // let go of may never have written.
                if self.read_no_more(scope, root)
                    || !save_unless_forgotten(&mut record, run.slot, &key, forgets)
                {
                    dropped = true;
                    break;
                }
            }
        }
        // The record never says read what an index has not made durable.
        lost |= !checkpoint(&indexers, root, &mut record, &mut handed, &mut forgot);
        if !lost {
            caught_up_to(
                &mut record,
                &came,
                to_read[..at].last().map(|(rel, ..)| *rel),
            );
        }
        let whole = at >= to_read.len()
            && !run.cancel.is_cancelled()
            && ended.is_none()
            && !lost
            && !dropped;
        if whole {
            record.checked = Some(began);
            // The indexes that came hold every file now.
            let mut held: Vec<String> = indexers.iter().map(|i| i.id().to_owned()).collect();
            held.sort_unstable();
            record.indexers = held;
            record.catching.clear();
            // The next run asks the journal from here; a run not whole
            // leaves files unread the journal will not name: walked again.
            record.mark = next_mark;
            record.scope = fingerprint;
            if !by_journal {
                record.walked = Some(began);
            }
        } else {
            summary.whole = false;
        }
        leave(&mut record, &left, &to_read);
        let (read, unread) = record.counts();
        summary.read += to_read.iter().take(at).count() as u64;
        summary.unread += unread;
        record.holes = walked.holes;
        record.full = full;
        // Nor saved where the drive at its path went or is another now.
        dropped = dropped
            || self.read_no_more(scope, root)
            || !save_unless_forgotten(&mut record, run.slot, &key, forgets);
        if dropped {
            summary.whole = false;
        }
        let status = {
            let mut status = self.status.write();
            let status = status
                .entry(root.to_owned())
                .or_insert_with(Status::not_covered);
            status.running = false;
            status.paused = None;
            if dropped {
                // Forgotten, here or by another Skwir: nothing known.
                *status = Status::not_covered();
            } else {
                status.read = read;
                status.unread = unread;
                status.holes.clone_from(&record.holes);
                status.full = full;
                status.unread_files = record.unread_files(root);
                status.indexers.clone_from(&record.indexers);
                if whole {
                    status.proof = proved(root, &record.holes, began);
                } else if full {
                    // What it did not read since stays out of every index: what
                    // the root's last whole run proved is as of then
                    // (`docs/invariants/indexes.md`: a root over its room
                    // lowers the proof at once), and the files it never read
                    // are unread.
                    status.unread += to_read[at..]
                        .iter()
                        .filter(|(rel, _, _)| !record.files.contains_key(*rel))
                        .count() as u64;
                    if let Proof::Checked { at: checked } = status.proof {
                        status.proof = Proof::AsOf { at: Some(checked) };
                    }
                }
            }
            status.clone()
        };
        // A run whose root was forgotten saves nothing: the indexes are
        // not told to write what they hold of it.
        if !dropped {
            for indexer in &indexers {
                indexer.ended(root, &status);
                // What its end merged is room made (`Indexer::room_left`).
                indexer.room_left();
            }
        }
        ended
    }
}

/// Ask every indexer to make durable what it was handed under `root`
/// ([`Indexer::checkpoint`]), before the record says those files were read:
/// where one cannot, the files handed since the last checkpoint are taken
/// out of the record, to be read again at the next run. Whether every
/// indexer could.
fn checkpoint(
    indexers: &[Arc<dyn Indexer>],
    root: &Path,
    record: &mut Record,
    handed: &mut Vec<PathBuf>,
    forgot: &mut bool,
) -> bool {
    if handed.is_empty() && !*forgot {
        return true;
    }
    *forgot = false;
    let mut kept = true;
    for indexer in indexers {
        if let Err(error) = indexer.checkpoint(root) {
            tracing::warn!(%error, indexer = indexer.id(), "an index did not keep what it was handed");
            kept = false;
        }
    }
    if !kept {
        for rel in handed.iter() {
            record.files.remove(rel);
        }
    }
    handed.clear();
    kept
}

/// Notes that the indexes catching up (`came`) were handed, and made
/// durable, every file up to `last` (the last file of the run's order
/// reached): the next run goes on after it. Never back: the run's order
/// holds the files read again for every index wherever they are, so a run
/// that ends among those before where an index went says nothing of what
/// it held after them.
fn caught_up_to(
    record: &mut Record,
    came: &[(&'static str, Option<PathBuf>)],
    last: Option<&PathBuf>,
) {
    let Some(last) = last else {
        return;
    };
    for (id, _) in came {
        if !record.indexers.iter().any(|holds| holds == id) {
            match record.catching.iter_mut().find(|(by, _)| by == id) {
                Some((_, at)) => {
                    if *last > *at {
                        at.clone_from(last);
                    }
                }
                None => record.catching.push(((*id).to_owned(), last.clone())),
            }
        }
    }
}

/// What the indexes that left the run (`left`: each past its room while
/// another had room, with where in the run's order it went) hold, in the
/// record: not every file, and every file before the first said read they
/// were not handed, from where the next run goes on for them, as for an
/// index that came ([`Record::catching`]). Back where it must be: what
/// comes after is said read for the others. What the record says not read
/// is read again for every index anyway. Asked before the record is
/// written, after what they were handed is made durable ([`checkpoint`]).
fn leave(
    record: &mut Record,
    left: &[(&'static str, usize)],
    to_read: &[(&PathBuf, &Found, bool)],
) {
    for (id, at) in left {
        record.indexers.retain(|held| held != id);
        record.catching.retain(|(by, _)| by != id);
        let missed = to_read
            .iter()
            .skip(*at)
            .map(|(rel, ..)| *rel)
            .find(|rel| record.files.get(*rel).is_some_and(Kept::is_read));
        let last = match missed {
            Some(missed) => record
                .files
                .range::<Path, _>((
                    std::ops::Bound::Unbounded,
                    std::ops::Bound::Excluded(missed.as_path()),
                ))
                .next_back(),
            None => record.files.iter().next_back(),
        };
        // None before it: every file read again for it.
        if let Some((last, _)) = last {
            record.catching.push(((*id).to_owned(), last.clone()));
        }
    }
}

/// What a batch hands to the indexes, and to which.
#[derive(Default)]
struct Handing {
    /// Read for every index that wants it: handed to each.
    every: Vec<Harvested>,
    /// To be read for every index that wants it, and nothing could be (too
    /// large, a read that failed): handed unread to every index of names
    /// that wants it.
    unread: Vec<Harvested>,
    /// For the indexes catching up alone (the others hold it): handed to
    /// those it names alone, those it was read for, or those of names among
    /// them where nothing could be read. Never to another catching up that
    /// holds it already, which would take what was read for others' keys as
    /// what it read: no text, and its own let go of.
    caught: Vec<(Harvested, Vec<&'static str>)>,
    /// What nothing could be read of for the indexes that read what a file
    /// holds and want it (too large now, a read that failed): what they hold
    /// of it from before, let go of, as the record says it not read.
    let_go: Vec<(PathBuf, Vec<&'static str>)>,
}

impl Handing {
    fn len(&self) -> usize {
        self.every.len() + self.unread.len() + self.caught.len()
    }

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// A file read for the keys of `wanting`, the indexes that want it:
    /// where `only_came`, those catching up alone.
    fn read(&mut self, file: Harvested, wanting: &[Arc<dyn Indexer>], only_came: bool) {
        if only_came {
            let ids = wanting.iter().map(|i| i.id()).collect();
            self.caught.push((file, ids));
        } else {
            self.every.push(file);
        }
    }

    /// A file nothing could be read of for `wanting` (too large, a read
    /// that failed): handed unread to the indexes of names among them; let
    /// go of by the others where they may hold what was read of it before
    /// (`held`).
    fn unread(
        &mut self,
        file: Harvested,
        wanting: &[Arc<dyn Indexer>],
        only_came: bool,
        held: bool,
    ) {
        let reading: Vec<&'static str> = wanting
            .iter()
            .filter(|i| !i.keys().is_empty())
            .map(|i| i.id())
            .collect();
        if held && !reading.is_empty() {
            self.let_go.push((file.path.clone(), reading));
        }
        if !only_came {
            self.unread.push(file);
            return;
        }
        let names: Vec<&'static str> = wanting
            .iter()
            .filter(|i| i.keys().is_empty())
            .map(|i| i.id())
            .collect();
        if !names.is_empty() {
            self.caught.push((file, names));
        }
    }

    /// What `indexer` is handed of the batch.
    fn to(&self, indexer: &dyn Indexer) -> Vec<Harvested> {
        let id = indexer.id();
        let names = indexer.keys().is_empty();
        self.every
            .iter()
            .chain(self.unread.iter().filter(|_| names))
            .chain(
                self.caught
                    .iter()
                    .filter(|(_, ids)| ids.contains(&id))
                    .map(|(file, _)| file),
            )
            .filter(|file| {
                file.path
                    .file_name()
                    .is_some_and(|name| indexer.wants(name, file.identity.1))
            })
            .cloned()
            .collect()
    }

    /// What `indexer` lets go of in the batch.
    fn let_go_by(&self, indexer: &dyn Indexer) -> Vec<PathBuf> {
        let id = indexer.id();
        self.let_go
            .iter()
            .filter(|(_, ids)| ids.contains(&id))
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// Every file of the batch.
    fn files(&self) -> impl Iterator<Item = &Harvested> {
        self.every
            .iter()
            .chain(&self.unread)
            .chain(self.caught.iter().map(|(file, _)| file))
    }
}

/// When a run writes its root's record again: what it handed, and how long
/// it read, since the last ([`SAVE_FILES`], [`SAVE_READING`]).
#[derive(Default)]
struct Saves {
    files: usize,
    reading: Duration,
}

impl Saves {
    /// A batch of `files` handed after reading for `took`: whether the
    /// record is written now.
    fn due(&mut self, files: usize, took: Duration) -> bool {
        self.files += files;
        self.reading += took;
        let due = self.files >= SAVE_FILES || self.reading >= SAVE_READING;
        if due {
            *self = Saves::default();
        }
        due
    }
}

/// What a whole run that began `at` proves of `root`: checked then, or
/// nothing where all of it is left out (one hole at the root), and why.
fn proved(root: &Path, holes: &[Hole], at: SystemTime) -> Proof {
    holes
        .iter()
        .find(|hole| hole.path == root)
        .map_or(Proof::Checked { at }, |hole| Proof::NotCovered(hole.why))
}

/// Where how many times the root keyed `key` was forgotten is kept,
/// beside its record: every Skwir of the user reads it.
fn forgets_file(slot: &CacheSlot, key: &str) -> PathBuf {
    slot.folder("harvest").join(format!("{key}.forgets"))
}

/// How many times the root keyed `key` was forgotten
/// ([`Harvest::forget_root`]): a run that began at another count keeps
/// nothing it read.
fn forgotten(slot: &CacheSlot, key: &str) -> u64 {
    std::fs::read(forgets_file(slot, key))
        .ok()
        .and_then(|bytes| <[u8; 8]>::try_from(bytes.as_slice()).ok())
        .map_or(0, u64::from_le_bytes)
}

/// Count one more forget of the root keyed `key`, before its record goes.
fn note_forgotten(slot: &CacheSlot, key: &str) {
    let file = forgets_file(slot, key);
    let count = forgotten(slot, key).wrapping_add(1);
    let write = || -> std::io::Result<()> {
        use std::io::Write as _;
        let folder = file.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(folder)?;
        let mut staged = tempfile::NamedTempFile::new_in(folder)?;
        staged.write_all(&count.to_le_bytes())?;
        crate::fs::file::take_place(staged, &file)
    };
    if let Err(error) = write() {
        tracing::debug!(%error, "a forget of a harvested root not counted");
    }
}

/// Save `root`'s record unless the root was forgotten since its run began
/// (`forgets`: the count then), asked again once it is written, so a
/// forget between the two takes it away. Whether it is kept.
fn save_unless_forgotten(record: &mut Record, slot: &CacheSlot, key: &str, forgets: u64) -> bool {
    if forgotten(slot, key) != forgets {
        return false;
    }
    record.save(slot, key);
    if forgotten(slot, key) != forgets {
        Record::remove(slot, key);
        return false;
    }
    true
}

/// What Skwir's plans changed under a root since its last run began
/// ([`Harvest::observe`]), kept for its record: done to it in the order
/// told as the next run begins ([`Plans::apply`]), and kept again where
/// that run writes no record ([`Harvest::put_back`]).
#[derive(Debug, Default)]
struct Plans {
    /// The changes told, in order, up to [`TOLD_KEPT`]: what was let go of
    /// at a path, then something moved there, is not what was read of it.
    in_order: Vec<Planned>,
    /// What changed past those: the paths each change left or took (a
    /// move's two), never followed, what is at or below them read again
    /// ([`Files::mark_stale_below`]). Past [`TOLD_KEPT`] paths, the folders
    /// that hold them stand for them, up to the root's own: every file.
    /// None below another.
    beyond: BTreeSet<PathBuf>,
}

/// The indexes a change was told to ([`Harvest::observe`]): those
/// registered then. One registered anew since (its plugin turned off and
/// on, what it held open unwritten let go of) is none of them.
type ToldTo = Arc<[std::sync::Weak<dyn Indexer>]>;

/// A change of one of Skwir's plans under a root, its paths under it, and
/// the indexes it was told to.
#[derive(Debug)]
enum Planned {
    /// Renamed or moved within the root.
    Moved {
        from: PathBuf,
        to: PathBuf,
        told: ToldTo,
    },
    /// Let go of by the indexes: trashed, deleted, moved out of the root,
    /// one of two swapped.
    Forgot { path: PathBuf, told: ToldTo },
}

impl Plans {
    /// Whether a change told now is kept in order: none once one went past
    /// them, which is done after them.
    fn in_order(&self) -> bool {
        self.in_order.len() < TOLD_KEPT && self.beyond.is_empty()
    }

    /// `from` renamed or moved to `to`, told to `told`.
    fn moved(&mut self, from: PathBuf, to: PathBuf, told: ToldTo) {
        if self.in_order() {
            self.in_order.push(Planned::Moved { from, to, told });
        } else {
            self.beyond(from);
            self.beyond(to);
        }
    }

    /// `path` let go of by `told`.
    fn forgot(&mut self, path: PathBuf, told: ToldTo) {
        if self.in_order() {
            self.in_order.push(Planned::Forgot { path, told });
        } else {
            self.beyond(path);
        }
    }

    /// `path` changed past what is kept in order: its files read again.
    /// Past [`TOLD_KEPT`] paths, each stands for its folder, until half as
    /// many are left, so a path costs its depth at most.
    fn beyond(&mut self, path: PathBuf) {
        use std::ops::Bound;
        if path.ancestors().any(|above| self.beyond.contains(above)) {
            return;
        }
        let below: Vec<PathBuf> = self
            .beyond
            .range::<Path, _>((Bound::Excluded(path.as_path()), Bound::Unbounded))
            .take_while(|below| below.starts_with(&path))
            .cloned()
            .collect();
        for below in &below {
            self.beyond.remove(below);
        }
        self.beyond.insert(path);
        if self.beyond.len() <= TOLD_KEPT {
            return;
        }
        // The deepest stand for their folders first.
        while self.beyond.len() > TOLD_KEPT / 2 {
            let deepest = self
                .beyond
                .iter()
                .map(|path| path.components().count())
                .max()
                .unwrap_or(0);
            if deepest == 0 {
                break;
            }
            let lifted: BTreeSet<PathBuf> = self
                .beyond
                .iter()
                .map(|path| {
                    if path.components().count() == deepest {
                        path.parent().unwrap_or(Path::new("")).to_owned()
                    } else {
                        path.clone()
                    }
                })
                .collect();
            // In order, what is below a folder comes right after it.
            let mut outermost = BTreeSet::new();
            let mut last: Option<PathBuf> = None;
            for path in lifted {
                if last.as_ref().is_some_and(|last| path.starts_with(last)) {
                    continue;
                }
                last = Some(path.clone());
                outermost.insert(path);
            }
            self.beyond = outermost;
        }
    }

    /// `later`'s changes, told after these.
    fn then(&mut self, later: Plans) {
        for planned in later.in_order {
            match planned {
                Planned::Moved { from, to, told } => self.moved(from, to, told),
                Planned::Forgot { path, told } => self.forgot(path, told),
            }
        }
        for path in later.beyond {
            self.beyond(path);
        }
    }

    /// Do them to `record`, in order, for the run's `indexers`: a move told
    /// to every one of them followed where each follows renames (keeps
    /// what it holds of a file at its new name), else both its paths let
    /// go of; what was let go of no longer said read, so what is there
    /// again (an Undo, the same file) is read again. A change one of them
    /// was not told (registered anew since, or not then: what it holds
    /// there is as before), and what changed past those kept, marked to
    /// read again: what went of it is told gone to the indexes as the run
    /// finds it gone. How many files it marked.
    fn apply(&self, record: &mut Record, indexers: &[Arc<dyn Indexer>]) -> usize {
        let follows = indexers.iter().all(|i| i.follows_renames());
        let run: Vec<std::sync::Weak<dyn Indexer>> = indexers.iter().map(Arc::downgrade).collect();
        let to_all = |told: &ToldTo| {
            run.iter()
                .all(|i| told.iter().any(|t| std::sync::Weak::ptr_eq(t, i)))
        };
        let mut marked = 0;
        for planned in &self.in_order {
            match planned {
                Planned::Moved { from, to, told } if to_all(told) => {
                    if follows {
                        follow_move(record, from, to);
                    } else {
                        forget_in_record(record, from);
                        forget_in_record(record, to);
                    }
                }
                Planned::Forgot { path, told } if to_all(told) => forget_in_record(record, path),
                Planned::Moved { from, to, .. } => {
                    marked += record
                        .files
                        .mark_stale_below([from.as_path(), to.as_path()]);
                }
                Planned::Forgot { path, .. } => {
                    marked += record.files.mark_stale_below([path.as_path()]);
                }
            }
        }
        marked
            + record
                .files
                .mark_stale_below(self.beyond.iter().map(PathBuf::as_path))
    }
}

/// Follow, in the record, what one of Skwir's plans renamed or moved
/// within its root (`from`, `to`, under the root): what was read of a file
/// or of a folder's files is theirs at their new path, unless something
/// was read there since. One moved from after where an index catching up
/// went to at or before it (`Record::catching`) was never handed to that
/// index, and would not be after it: it is taken out of the record, so
/// read again for every index.
fn follow_move(record: &mut Record, from: &Path, to: &Path) {
    use std::ops::Bound;
    let under: Vec<PathBuf> = record
        .files
        .range::<Path, _>((Bound::Included(from), Bound::Unbounded))
        .take_while(|(rel, _)| rel.starts_with(from))
        .map(|(rel, _)| rel.clone())
        .collect();
    for old in under {
        let Ok(rest) = old.strip_prefix(from) else {
            continue;
        };
        let new = if rest.as_os_str().is_empty() {
            to.to_owned()
        } else {
            to.join(rest)
        };
        let Some(kept) = record.files.remove(&old) else {
            continue;
        };
        let behind = record
            .catching
            .iter()
            .any(|(_, last)| old > *last && new <= *last);
        if !behind {
            record.files.insert_absent(new, kept);
        }
    }
}

/// Take out of the record what it says of `path` (under the root), a file
/// or a folder and what was below it.
fn forget_in_record(record: &mut Record, path: &Path) {
    use std::ops::Bound;
    let under: Vec<PathBuf> = record
        .files
        .range::<Path, _>((Bound::Included(path), Bound::Unbounded))
        .take_while(|(rel, _)| rel.starts_with(path))
        .map(|(rel, _)| rel.clone())
        .collect();
    for rel in under {
        record.files.remove(&rel);
    }
}

/// What names `root` in the cache, for its record and its indexes: its
/// folder as its file is kept (`FileId::kept_as`), so a root moved keeps
/// them (`docs/invariants/indexes.md`, "Formats"). `None` where it cannot
/// be stat-ed.
pub fn root_key(root: &Path) -> Option<String> {
    let id = crate::fs::stat::id_of(root)?;
    Some(blake3::hash(&id.kept_as(root)).to_hex()[..32].to_owned())
}

/// `root_key` of `path`, unless it is on a remote, which is never stat-ed
/// for it here: a server that stops answering would hold the run.
fn key_unless_remote(path: &Path) -> Option<String> {
    crate::fs::reach::of(path)
        .is_none()
        .then(|| root_key(path))
        .flatten()
}

/// What an index keeps beside what it holds of a root, in the root's
/// folder ([`KeptFor::FILE`]), and what a root's record says of it: the
/// root's path, who asked it and, for a drive, its identity. A folder or
/// a record is named by its root's key ([`Harvest::key_of`]): a settings'
/// root's by its folder ([`root_key`], which needs it stat-ed), a drive's
/// by its identity ([`volume_key`], never stat-ed). This tells one whose
/// root is no longer read from one whose root cannot be stat-ed now, a
/// drive's keyed otherwise (an old copy) from its own, as
/// [`InScope::lets_go`] asks, and finds a drive's under every key when its
/// owner forgets it ([`Harvest::forget_asked`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFor {
    /// The root, as the scope named it when a run last opened it.
    pub path: PathBuf,
    /// The owner that asked it beside the settings' ([`Harvest::ask_roots`]:
    /// a drive kept); `None` for the settings' own.
    pub asked_by: Option<String>,
    /// The drive's identity as its owner spells it, where an owner asked
    /// it (`None` in a file of the layout before).
    pub volume: Option<String>,
}

impl KeptFor {
    /// Its file's name in an index's folder.
    pub const FILE: &'static str = "root";
    const MAGIC: &'static [u8; 8] = b"SKWROOT2";
    /// The layout before: no `volume`.
    const MAGIC_BEFORE: &'static [u8; 8] = b"SKWROOT1";
    /// More than any path and owner take.
    const MOST: u64 = 1 << 20;

    /// What `folder` says of its root; `None` where it says nothing
    /// (written by 0.9.0, unreadable, damaged).
    pub fn read(folder: &Path) -> Option<KeptFor> {
        let bytes = crate::fs::file::read_regular(&folder.join(Self::FILE), Self::MOST).ok()?;
        let (rest, volumes) = match bytes.strip_prefix(Self::MAGIC.as_slice()) {
            Some(rest) => (rest, true),
            None => (bytes.strip_prefix(Self::MAGIC_BEFORE.as_slice())?, false),
        };
        let mut at = Reader { bytes: rest };
        let kept = Self::take(&mut at, volumes)?;
        at.bytes.is_empty().then_some(kept)
    }

    /// Whether it is the drive `owner` names `volume`.
    pub fn is_of(&self, owner: &str, volume: &str) -> bool {
        self.asked_by.as_deref() == Some(owner) && self.volume.as_deref() == Some(volume)
    }

    fn put(&self, out: &mut Vec<u8>) {
        put_text(out, self.asked_by.as_deref());
        put_text(out, self.volume.as_deref());
        put_bytes(out, self.path.as_os_str().as_encoded_bytes());
    }

    /// As [`KeptFor::put`] wrote it; without `volume` in the layout before.
    fn take(at: &mut Reader<'_>, volumes: bool) -> Option<KeptFor> {
        let asked_by = take_text(at).ok()?;
        let volume = if volumes { take_text(at).ok()? } else { None };
        let path = os_path(at.bytes()?);
        Some(KeptFor {
            path,
            asked_by,
            volume,
        })
    }

    /// Write it in `folder` (which exists), in place of what was there,
    /// whole: staged beside it as `.tmp-…`, what an index's folder lets go
    /// of where it is left.
    ///
    /// # Errors
    /// Where it could not be written.
    pub fn write(&self, folder: &Path) -> std::io::Result<()> {
        use std::io::Write as _;
        let mut out = Vec::with_capacity(64);
        out.extend_from_slice(Self::MAGIC);
        self.put(&mut out);
        let mut staged = tempfile::Builder::new()
            .prefix(".tmp-")
            .tempfile_in(folder)?;
        staged.write_all(&out)?;
        crate::fs::file::take_place(staged, &folder.join(Self::FILE))
    }
}

/// A text or none, as a record keeps it: a mark, then the text.
fn put_text(out: &mut Vec<u8>, text: Option<&str>) {
    match text {
        Some(text) => {
            out.push(1);
            put_bytes(out, text.as_bytes());
        }
        None => out.push(0),
    }
}

/// A text or none as [`put_text`] keeps it; `Err` where damaged.
fn take_text(at: &mut Reader<'_>) -> Result<Option<String>, ()> {
    match at.u8().ok_or(())? {
        0 => Ok(None),
        1 => at
            .bytes()
            .and_then(|bytes| String::from_utf8(bytes.to_vec()).ok())
            .map(Some)
            .ok_or(()),
        _ => Err(()),
    }
}

/// The roots in scope as a run begins, told to every index
/// ([`Indexer::roots`]): what it records of a root it opens
/// ([`InScope::kept_for`]), and, under the user's lock alone
/// ([`InScope::sweeps`]), what it lets go of ([`InScope::lets_go`]).
#[derive(Clone, Debug, Default)]
pub struct InScope {
    /// The run's roots, and the drives others asked that are not below one
    /// of them (one below is read as that root's, never a root itself).
    roots: Vec<PathBuf>,
    /// The drives others asked, by owner, each with its identity.
    asked: Vec<(Arc<str>, Vec<(PathBuf, String)>)>,
    /// The drives each owner's own word forgot.
    forgets: Vec<Forgets>,
    /// The drives asked as the run's roots were taken, withdrawn since:
    /// never read in it.
    withdrawn: Vec<PathBuf>,
    /// The roots the settings name.
    named: Vec<PathBuf>,
    /// The keys of the roots in scope ([`Harvest::key_of`]): a drive's of
    /// its identity, never stat-ed; another's where it can be stat-ed now
    /// (remotes are not stat-ed for it).
    live: std::collections::HashSet<String>,
    /// Whether the run holds the user's lock: only then is anything let go
    /// of.
    sweeps: bool,
}

impl InScope {
    /// The scope of `roots` (a run's, the settings' and the drives asked)
    /// and of what `asked` asks, by owner: every root's key (a drive's of
    /// its identity, another stat-ed, but a remote). Blocks: on the
    /// harvest's thread, never under a lock others take.
    pub fn new(roots: &[PathBuf], asked: Vec<(Arc<str>, Vec<(PathBuf, String)>)>) -> InScope {
        InScope::with_named(roots, asked, Vec::new())
    }

    /// [`InScope::new`], the settings naming `named` (keyed by their
    /// folder, never as a drive's): every root stat-ed once.
    pub fn with_named(
        roots: &[PathBuf],
        asked: Vec<(Arc<str>, Vec<(PathBuf, String)>)>,
        named: Vec<PathBuf>,
    ) -> InScope {
        let mut scope = InScope {
            roots: roots.to_vec(),
            asked,
            forgets: Vec::new(),
            withdrawn: Vec::new(),
            named,
            live: std::collections::HashSet::new(),
            sweeps: true,
        };
        for (root, _) in scope.asked.iter().flat_map(|(_, roots)| roots) {
            if !roots.iter().any(|read| root.starts_with(read)) && !scope.roots.contains(root) {
                scope.roots.push(root.clone());
            }
        }
        scope.live_again();
        scope
    }

    /// The keys of the roots in scope, worked out again.
    fn live_again(&mut self) {
        self.live = self
            .roots
            .iter()
            .filter(|root| crate::fs::reach::of(root).is_none())
            .filter_map(|root| key_in(root, &self.asked, &self.named))
            .collect();
    }

    /// The same, `owner`'s own word having forgotten the drives `ids`.
    #[must_use]
    pub fn forgot(mut self, owner: &str, ids: Vec<String>) -> InScope {
        self.forgets.retain(|forgets| &*forgets.owner != owner);
        self.forgets.push(Forgets {
            owner: owner.into(),
            ids,
        });
        self
    }

    /// The identity `root` is asked by, where a drive is.
    pub fn asked_id(&self, root: &Path) -> Option<String> {
        self.asked
            .iter()
            .flat_map(|(_, roots)| roots)
            .find(|(path, _)| path == root)
            .map(|(_, id)| id.clone())
    }

    /// The same, the settings naming `roots` (keyed by their folder, never
    /// as a drive's).
    #[must_use]
    pub fn named(mut self, roots: Vec<PathBuf>) -> InScope {
        self.named = roots;
        self.live_again();
        self
    }

    /// Whether what the indexes keep for roots no longer read may be let go
    /// of now: the run holds the user's lock.
    pub fn sweeps(&self) -> bool {
        self.sweeps
    }

    /// Whether `path` is a root in scope: one of the run's or a drive
    /// asked. A folder below one is not: only a root has an index of its
    /// own.
    pub fn names(&self, path: &Path) -> bool {
        self.roots.iter().any(|root| root == path)
    }

    /// Whether the settings name `path` as a root.
    pub fn in_settings(&self, path: &Path) -> bool {
        self.named.iter().any(|root| root == path)
    }

    /// Whether `key` is the key of a root in scope (a drive's, or another's
    /// that can be stat-ed now).
    pub fn is_live(&self, key: &str) -> bool {
        self.live.contains(key)
    }

    /// The key of `root` as this scope names it ([`Harvest::key_of`]).
    pub fn key_of(&self, root: &Path) -> Option<String> {
        key_in(root, &self.asked, &self.named)
    }

    /// What the index of `root` records of it ([`KeptFor`]): its path, and
    /// the owner that asked it and the drive's identity, where one did and
    /// the settings do not name it.
    pub fn kept_for(&self, root: &Path) -> KeptFor {
        let asked = (!self.in_settings(root))
            .then(|| {
                self.asked.iter().find_map(|(owner, roots)| {
                    roots
                        .iter()
                        .find(|(asked, _)| asked == root)
                        .map(|(_, volume)| (owner.to_string(), volume.clone()))
                })
            })
            .flatten();
        KeptFor {
            path: root.to_owned(),
            asked_by: asked.as_ref().map(|(owner, _)| owner.clone()),
            volume: asked.map(|(_, volume)| volume),
        }
    }

    /// Whether an index's folder (or a record) named `key`, which says
    /// `kept` of its root, is to be removed. Never a root's in scope (its
    /// key, whatever it says), nor one that says nothing (made by 0.9.0:
    /// each index says what of those it removes).
    ///
    /// A drive's (`asked_by`) is keyed by its identity ([`volume_key`]):
    /// one keyed otherwise (by a device number, before; or with no
    /// identity) is an old copy, let go of; one keyed so goes only on a
    /// forget: its owner's own word forgot it ([`Harvest::forgets`]), or at
    /// once ([`Harvest::forget_asked`]). Never because a list lacks it (an
    /// answer, a state that could not be read, a view not yet merged).
    ///
    /// Another goes where the root it names is out of scope (no root of
    /// the run nor a drive asked: a former root now below a root included,
    /// whose index is never opened again), or in scope with a key that can
    /// be computed and is another (another folder there now). A remote's
    /// path is never stat-ed: kept in scope. Stats paths: on the harvest's
    /// thread.
    pub fn lets_go(&self, key: &str, kept: Option<&KeptFor>) -> bool {
        if self.live.contains(key) {
            return false;
        }
        let Some(kept) = kept else {
            return false;
        };
        if let Some(owner) = &kept.asked_by {
            let Some(volume) = kept.volume.as_ref().filter(|v| volume_key(v) == key) else {
                return true;
            };
            return self
                .forgets
                .iter()
                .any(|forgets| *forgets.owner == **owner && forgets.ids.contains(volume));
        }
        !self.names(&kept.path) || key_unless_remote(&kept.path).is_some_and(|now| now != key)
    }
}

/// Lower the calling thread to the system's lowest priority (ADR-092, 3):
/// what a harvest's thread does first, so the user's work goes first. A
/// thread of its own, which keeps it until it ends: on Linux its niceness,
/// which the disk's best-effort class follows too; on macOS the background
/// quality of service, which throttles its disk reads too; on Windows its
/// background mode, which lowers its processor, disk and memory priority.
pub fn lower_this_thread() {
    #[cfg(target_os = "linux")]
    if let Err(error) = rustix::process::setpriority_process(Some(rustix::thread::gettid()), 19) {
        tracing::debug!(%error, "the harvest's thread kept its priority");
    }
    #[cfg(target_os = "macos")]
    {
        // SAFETY: the calling thread's own class; no pointer.
        #[allow(unsafe_code)] // The thread's quality of service.
        let set = unsafe {
            libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_BACKGROUND, 0)
        };
        if set != 0 {
            tracing::debug!(error = set, "the harvest's thread kept its priority");
        }
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
        };
        // SAFETY: the calling thread's pseudo handle, valid while it runs.
        #[allow(unsafe_code)] // The thread's background mode.
        let set = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
        if set == 0 {
            tracing::debug!(
                error = %std::io::Error::last_os_error(),
                "the harvest's thread kept its priority"
            );
        }
    }
}

/// The lock one run at a time for a user holds (another Skwir's run, a
/// window's or one without), waited for while the run's pace lets it go
/// on: `Ok(None)` where it cannot be made (the run goes on alone); `Err`
/// with the pace's reason where it ends the run, `Err(None)` cancelled.
fn wait_for_lock(run: &Run<'_>) -> Result<Option<std::fs::File>, Option<Paused>> {
    let folder = run.slot.folder("harvest");
    let opened = std::fs::create_dir_all(&folder).and_then(|()| {
        std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join("run.lock"))
    });
    let Ok(file) = opened else {
        return Ok(None);
    };
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(std::fs::TryLockError::WouldBlock) => {}
            Err(std::fs::TryLockError::Error(_)) => return Ok(None),
        }
        if let Err(why) = run.pace.may_read()
            && why.ends()
        {
            return Err(Some(why));
        }
        if rest(run.cancel) {
            return Err(None);
        }
    }
}

/// Wait [`PAUSED_FOR`], or less where `cancel` is cancelled meanwhile:
/// whether it was.
fn rest(cancel: &CancelToken) -> bool {
    cancel.is_cancelled()
        || cancel
            .subscribe()
            .receiver()
            .recv_timeout(PAUSED_FOR)
            .is_ok()
}

/// Wait while the pace says to, telling `paused` each time it changes;
/// the pace's answer where it ends the run, or a cancel.
fn wait_for(
    pace: &dyn Pace,
    cancel: &CancelToken,
    paused: impl Fn(Option<Paused>),
) -> Result<(), Paused> {
    let mut told = None;
    loop {
        match pace.may_read() {
            Ok(()) => {
                if told.is_some() {
                    paused(None);
                }
                return Ok(());
            }
            Err(why) if why.ends() => {
                paused(Some(why));
                return Err(why);
            }
            Err(why) => {
                if told != Some(why) {
                    paused(Some(why));
                    told = Some(why);
                }
                if rest(cancel) {
                    return Err(Paused::Off);
                }
            }
        }
    }
}

/// Who takes a file's text ([`takers`]).
struct Takers {
    /// The sinks of the indexers that take it piece by piece.
    sinks: Vec<(&'static str, Box<dyn TextSink>)>,
    /// Whether one takes it whole: where it is read as a stream, it is
    /// handed the first [`crate::fields::TEXT_MAX`] of it, as the field
    /// holds a text.
    whole: bool,
}

/// Who takes the text of the file at `path` (`size` bytes): the sinks of
/// the indexers that want it piece by piece ([`Indexer::text_sink`]), and
/// whether one wants it whole.
fn takers(indexers: &[Arc<dyn Indexer>], path: &Path, size: u64) -> Takers {
    let mut takers = Takers {
        sinks: Vec::new(),
        whole: false,
    };
    let Some(name) = path.file_name() else {
        return takers;
    };
    for indexer in indexers {
        if !indexer.keys().contains(&crate::entry::keys::TEXT) || !indexer.wants(name, size) {
            continue;
        }
        match indexer.text_sink() {
            Some(sink) => takers.sinks.push((indexer.id(), sink)),
            None => takers.whole = true,
        }
    }
    takers
}

/// What [`read_one`] read of a file.
struct Read {
    /// The answers of the keys asked (its text not among them where it
    /// was read as a stream).
    fields: Vec<(&'static str, Option<Value>)>,
    /// What each sink made of its text, where it was read as a stream.
    streamed: Vec<(&'static str, Arc<dyn Any + Send + Sync>)>,
    /// Whether the reader of a key asked declined it, its fallback asked
    /// ([`Kept::fell_back`]).
    fell_back: bool,
}

/// Read the facts `keys` of one file: once, what was held handed to every
/// provider, its text (`keys::TEXT`) handed to the `takers`' sinks piece by
/// piece where its reader reads it so, and its first `fields::TEXT_MAX` kept
/// for those that take it whole, from the same read; `pace` asked every
/// [`BATCH_BYTES`] of it, as between two batches. `Ok(None)` where any
/// answer is missing (a read that failed, a cancel): read again at the next
/// run. `Err` with the pace's answer where it ended the run within the file.
fn read_one(
    fields: &Fields,
    path: &Path,
    identity: Identity,
    keys: &[&'static str],
    takers: Takers,
    pace: &dyn Fn() -> Result<(), Paused>,
    cancel: &CancelToken,
) -> Result<Option<Read>, Paused> {
    use crate::entry::keys::TEXT;
    use crate::fields::TEXT_MAX;
    let Ok(held) = Held::open(path, crate::preview::WHOLE) else {
        return Ok(None);
    };
    let held = Arc::new(held);
    let Takers { mut sinks, whole } = takers;
    let mut fell_back = Vec::new();
    if sinks.is_empty() || !keys.contains(&TEXT) {
        let (answers, _) = fields.answer_held_noting_fallbacks(
            keys,
            &held,
            identity,
            None,
            &mut fell_back,
            cancel,
        );
        let fields = keys
            .iter()
            .zip(answers)
            .map(|(key, answer)| answer.map(|value| (*key, value)))
            .collect::<Option<Vec<_>>>();
        return Ok(fields.map(|fields| Read {
            fields,
            streamed: Vec::new(),
            fell_back: !fell_back.is_empty(),
        }));
    }
    // Why the pace ended the run within the file; the read stopped then.
    let mut ended = None;
    // What an indexer that takes the text whole is handed: its first
    // `TEXT_MAX`, cut at a character's boundary, as `fields::text_of` cuts.
    let mut kept = String::new();
    // Once a piece was cut (the field's end within it), nothing more: a
    // later piece's first characters would fit in what is left.
    let mut kept_all = false;
    let reading = cancel.child();
    let (answers, streamed) = {
        let mut since = 0u64;
        let mut text = |piece: &str| {
            for (_, sink) in &mut sinks {
                sink.piece(piece);
            }
            if whole && !kept_all {
                let end = piece.floor_char_boundary(TEXT_MAX - kept.len());
                kept.push_str(&piece[..end]);
                kept_all = end < piece.len();
            }
            since += piece.len() as u64;
            if since >= BATCH_BYTES && ended.is_none() {
                since = 0;
                if let Err(why) = pace() {
                    ended = Some(why);
                    reading.cancel();
                }
            }
        };
        fields.answer_held_noting_fallbacks(
            keys,
            &held,
            identity,
            Some((TEXT, &mut text)),
            &mut fell_back,
            &reading,
        )
    };
    if let Some(why) = ended {
        return Err(why);
    }
    let Some(answers) = answers.into_iter().collect::<Option<Vec<_>>>() else {
        return Ok(None);
    };
    let mut read = Read {
        fields: Vec::with_capacity(keys.len()),
        streamed: Vec::new(),
        fell_back: !fell_back.is_empty(),
    };
    for (key, answer) in keys.iter().zip(answers) {
        match answer {
            // Its text, every piece handed: what each sink made of it, and
            // its first `TEXT_MAX` for those that take it whole.
            Some(_) if streamed && *key == TEXT => {
                read.streamed = std::mem::take(&mut sinks)
                    .into_iter()
                    .map(|(id, sink)| (id, sink.finish()))
                    .collect();
                if whole {
                    read.fields
                        .push((key, crate::fields::own_text(&std::mem::take(&mut kept))));
                }
            }
            // None (blank, what was handed let go of), or read whole.
            answer => read.fields.push((key, answer)),
        }
    }
    Ok(Some(read))
}

/// A file found by the walk.
struct Found {
    identity: Identity,
    size: u64,
}

impl Found {
    fn version(&self) -> (u64, u64) {
        (self.identity.1, self.identity.2)
    }
}

/// What a walk of a root found.
#[derive(Default)]
struct Walked {
    /// The files some indexer wants, by their path under the root: every
    /// one of the root after a walk, those to consider after a journal.
    files: BTreeMap<PathBuf, Found>,
    holes: Vec<Hole>,
    /// Why the pace ended it before its end: then it is no walk of the
    /// root, and nothing is taken as gone.
    ended: Option<Paused>,
    /// Where the root's journal stood for a walk ([`walk_journal`]): the
    /// files of the record that went, which a walk tells by its files
    /// alone (`None`).
    gone: Option<Vec<PathBuf>>,
}

/// Walk `root`: every folder the scope enters, every file an indexer
/// wants stat-ed, `pace` asked every [`WALK_FOLDERS`] folders (it waits
/// as it says, or ends the walk). `None` where the root itself cannot be
/// listed.
fn walk(
    scope: &Scope,
    root: &Path,
    indexers: &[Arc<dyn Indexer>],
    cancel: &CancelToken,
    pace: &dyn Fn() -> Result<(), Paused>,
) -> Option<Walked> {
    if let Some(hole) = root_hole(scope, root) {
        return Some(Walked {
            holes: vec![hole],
            ..Walked::default()
        });
    }
    let below = scope.left_out.below(root, true);
    let mut walked = Walked::default();
    let folders = match list_folder(scope, &below, root, root, indexers, &mut walked) {
        Ok(folders) => folders,
        Err(error) => {
            tracing::debug!(%error, "a root not listed");
            return None;
        }
    };
    walk_from(
        scope,
        &below,
        root,
        folders,
        indexers,
        cancel,
        pace,
        &mut walked,
    );
    Some(walked)
}

/// What leaves all of `root` out, as one hole: a remote, never read
/// unasked (`docs/invariants/remote.md`); a root asked as every folder
/// below it is (`docs/invariants/indexes.md`, "Scope").
fn root_hole(scope: &Scope, root: &Path) -> Option<Hole> {
    if crate::fs::reach::of(root).is_some() {
        return Some(Hole {
            path: root.to_owned(),
            why: Why::NetworkMount,
        });
    }
    scope.leaves_out_root(root).map(|why| Hole {
        path: root.to_owned(),
        why,
    })
}

/// Walk `folders` (below `root`, each entered) and what they hold, into
/// `walked`: a folder that cannot be listed is a hole. Whether it went to
/// its end (not cancelled, nor ended by the pace, which `walked` says).
#[allow(clippy::too_many_arguments)] // one walk's state, passed down
fn walk_from(
    scope: &Scope,
    below: &crate::walks::Below,
    root: &Path,
    mut folders: Vec<PathBuf>,
    indexers: &[Arc<dyn Indexer>],
    cancel: &CancelToken,
    pace: &dyn Fn() -> Result<(), Paused>,
    walked: &mut Walked,
) -> bool {
    let mut listed_since = 0;
    while let Some(folder) = folders.pop() {
        if cancel.is_cancelled() {
            return false;
        }
        listed_since += 1;
        if listed_since == WALK_FOLDERS {
            listed_since = 0;
            if let Err(why) = pace() {
                walked.ended = Some(why);
                return false;
            }
        }
        match list_folder(scope, below, root, &folder, indexers, walked) {
            Ok(inside) => folders.extend(inside),
            Err(error) => walked.holes.push(Hole {
                path: folder,
                why: why_of(&error),
            }),
        }
    }
    true
}

/// List `folder` (below `root`, or the root): each file an indexer wants,
/// stat-ed, into `walked`; each folder the scope leaves out, a hole there;
/// the folders to enter, returned (a package is none, nor a hole).
fn list_folder(
    scope: &Scope,
    below: &crate::walks::Below,
    root: &Path,
    folder: &Path,
    indexers: &[Arc<dyn Indexer>],
    walked: &mut Walked,
) -> std::io::Result<Vec<PathBuf>> {
    let dir = crate::fs::Dir::open(folder)?;
    let names = dir.read()?;
    let mut inside = Vec::new();
    for listed in names {
        let Ok(listed) = listed else {
            continue;
        };
        let hidden = listed.hidden || listed.name.as_encoded_bytes().starts_with(b".");
        if hidden && !scope.hidden {
            continue;
        }
        let path = folder.join(&listed.name);
        match listed.kind {
            EntryKind::Directory => {
                if let Some(why) = scope.leaves_out(below, &path) {
                    walked.holes.push(Hole { path, why });
                } else if !below.is_package(&path) {
                    // A package is a file as shown, with nothing to read
                    // as one (ADR-158): never entered, no hole.
                    inside.push(path);
                }
            }
            EntryKind::File => {
                if below.leaves_out_file(&path) {
                    continue;
                }
                let mut entry =
                    crate::Entry::new(EntryId::UNKNOWN, listed.name.clone(), EntryKind::File);
                if !crate::fs::stat::stat_entry(&dir, &mut entry) || entry.kind != EntryKind::File {
                    continue;
                }
                let Some(identity) = crate::fields::identity_of_entry(&entry) else {
                    continue;
                };
                let size = identity.1;
                if !indexers.iter().any(|i| i.wants(&listed.name, size)) {
                    continue;
                }
                if let Ok(rel) = path.strip_prefix(root) {
                    walked
                        .files
                        .insert(rel.to_owned(), Found { identity, size });
                }
            }
            // A link's own entry is not read, nor a special file.
            _ => {}
        }
    }
    Ok(inside)
}

/// What a scope reads, as a number: a run whose scope says otherwise than
/// the last whole run's walks, its journal standing for none. It holds
/// what decides what a walk reads and no journal tells: the exclusions
/// kept from the index, privacy (the encrypted volumes open among the
/// roots too), hidden entries, the largest file, the
/// field providers that answer what is read and their versions, the
/// indexes fed and theirs ([`Indexer::version`]), and Skwir's own version.
fn scope_fingerprint(scope: &Scope, fields: &Fields, indexers: &[Arc<dyn Indexer>]) -> u64 {
    // Those the indexes ask alone: what else a file is asked, a search's or
    // the window's, changes nothing a walk reads.
    let providers = providers_of(fields, indexers);
    let mut fed: Vec<(&'static str, u32)> =
        indexers.iter().map(|i| (i.id(), i.version())).collect();
    fed.sort_unstable();
    let mut hasher = blake3::Hasher::new();
    hasher.update(env!("CARGO_PKG_VERSION").as_bytes());
    hasher.update(&[0]);
    hasher.update(&scope.left_out.fingerprint().to_le_bytes());
    hasher.update(&scope.privacy.rule().fingerprint().to_le_bytes());
    // Those that hold a root or are in one: another drive opened changes
    // nothing a walk reads.
    let mut volumes = scope.privacy.volumes();
    volumes.retain(|at| {
        scope
            .roots
            .iter()
            .any(|root| at.starts_with(root) || root.starts_with(at))
    });
    volumes.sort_unstable();
    for at in volumes {
        hasher.update(at.as_os_str().as_encoded_bytes());
        hasher.update(&[0]);
    }
    hasher.update(&[u8::from(scope.hidden)]);
    hasher.update(&scope.max_bytes.to_le_bytes());
    for (id, version) in providers {
        hasher.update(id.as_bytes());
        hasher.update(&[0]);
        hasher.update(&version.to_le_bytes());
    }
    // Apart from the providers: one id in both lists is two things.
    hasher.update(&[1]);
    for (id, version) in fed {
        hasher.update(id.as_bytes());
        hasher.update(&[0]);
        hasher.update(&version.to_le_bytes());
    }
    let hash = hasher.finalize();
    let mut first = [0; 8];
    first.copy_from_slice(&hash.as_bytes()[..8]);
    u64::from_le_bytes(first)
}

/// Whether a root last walked at `walked` was walked within `every` of
/// `now`, by the wall clock: never walked, a time ahead of `now` (a clock
/// gone back) or one past `every` is not, and the run walks.
fn walked_within(walked: Option<SystemTime>, now: SystemTime, every: Duration) -> bool {
    walked
        .and_then(|walked| now.duration_since(walked).ok())
        .is_some_and(|age| age < every)
}

/// The providers of the keys `indexers` ask, with their versions, sorted:
/// what a record says its files were read with.
fn providers_of(fields: &Fields, indexers: &[Arc<dyn Indexer>]) -> Vec<(String, u32)> {
    let mut keys: Vec<&'static str> = indexers.iter().flat_map(|i| i.keys()).copied().collect();
    keys.sort_unstable();
    keys.dedup();
    let mut providers: Vec<(String, u32)> = fields
        .versions_of(&keys)
        .into_iter()
        .map(|(id, version)| (id.to_owned(), version))
        .collect();
    providers.sort_unstable();
    providers
}

/// The keys `indexers` ask, each once, in their order.
fn keys_of(indexers: &[Arc<dyn Indexer>]) -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = Vec::new();
    for key in indexers.iter().flat_map(|i| i.keys()) {
        if !keys.contains(key) {
            keys.push(key);
        }
    }
    keys
}

/// Marks [`State::Stale`] the files `record` says read whose provider
/// answers now in another version than the record's files were read with,
/// or came since (`now` against the record's [`providers_of`]): each file's
/// provider is the one a read of its name chooses ([`Fields::answerer`]),
/// so a provider's new version reads again only what it answers, never
/// every file. A provider gone since leaves what it answered to the
/// fallback, or to none: the files the fallback answers now, or none, are
/// read again too. A file whose reader declined it ([`Kept::fell_back`])
/// was answered by the fallback: read again where the fallback answers
/// otherwise, or any provider went. A record that does not say what its
/// files were read with marks nothing: the run reads every file anew. How
/// many it marked.
fn stale_in(
    record: &mut Record,
    fields: &Fields,
    indexers: &[Arc<dyn Indexer>],
    now: &[(String, u32)],
) -> usize {
    let Some(before) = record.providers.as_deref() else {
        return 0;
    };
    let was: HashMap<&str, u32> = before.iter().map(|(id, v)| (id.as_str(), *v)).collect();
    let moved: HashSet<&str> = now
        .iter()
        .filter(|(id, version)| was.get(id.as_str()) != Some(version))
        .map(|(id, _)| id.as_str())
        .collect();
    let is: HashSet<&str> = now.iter().map(|(id, _)| id.as_str()).collect();
    let gone = was.keys().any(|id| !is.contains(id));
    if moved.is_empty() && !gone {
        return 0;
    }
    let keys = keys_of(indexers);
    record.files.mark_stale(|rel, kept| {
        let Some(name) = rel.file_name() else {
            return false;
        };
        let fell_back = || {
            gone || keys.iter().any(|key| {
                fields
                    .fallback_answerer(key, name)
                    .is_some_and(|fallback| moved.contains(fallback.id()))
            })
        };
        keys.iter().any(|key| match fields.answerer(key, name) {
            Some(provider) => moved.contains(provider.id()) || (gone && provider.fallback(key)),
            None => gone,
        }) || (kept.fell_back && fell_back())
    })
}

/// Changes a journal may tell for a run to read them in place of a walk:
/// past them the walk answers sooner.
const JOURNAL_MAX: usize = 20_000;

/// A names index's journal of `root` (`names::Session::changes`), followed
/// on what already runs (`NameIndexes::follow`, nothing started): the mark
/// the next run asks from, taken before anything is read, and, where
/// `kept` (the last whole run's mark) is that index's and its journal says
/// every change since, the journal. `None` where no index follows the
/// root.
fn follow(
    names: &crate::names::NameIndexes,
    root: &Path,
    kept: Option<&crate::names::Mark>,
    cancel: &CancelToken,
) -> Option<(crate::names::Mark, Option<crate::names::Journal>)> {
    use crate::names::Since;
    let (index, opened) = names.follow(root, kept.map(|m| m.by.as_str()), cancel)?;
    let mut session = opened.session;
    // A barrier first: what the index heard and has not applied yet is in
    // the journal asked after it. One that fails, and the root is walked.
    if let Some(mark) = kept.filter(|m| m.by == index.id())
        && session
            .sync()
            .is_some_and(|coverage| coverage.names.proves())
        && let Some(Since::Journal(journal)) = session.changes(Some(mark))
    {
        let next = journal.mark.clone();
        return Some((next, journal.complete().then_some(journal)));
    }
    // None kept, too old, or failed: a mark from now, before the walk.
    match session.changes(None)? {
        Since::Journal(journal) => Some((journal.mark, None)),
        Since::TooOld => None,
    }
}

/// What a run of `root` read where its journal is followed, as the walk
/// would read it ([`walk`]): the folders the journal names, each listed
/// (the folder holding what changed alone: its files stat-ed, its
/// subfolders asked whether they are left out), those made, moved in,
/// not covered by the journal, or left out until now, walked whole; and
/// the record's files the last runs could not read, stat-ed again. What
/// the record holds below a folder gone, left out or walked anew is let go
/// of. `None` where the journal cannot stand for a walk: the root itself
/// (or a folder above it) came, went or is covered no more, or it tells
/// more than [`JOURNAL_MAX`] changes.
///
/// `real_root` is the root's real path, which the journal names.
#[allow(clippy::too_many_arguments)] // one walk's state, passed down
fn walk_journal(
    scope: &Scope,
    root: &Path,
    real_root: &Path,
    indexers: &[Arc<dyn Indexer>],
    journal: &crate::names::Journal,
    record: &Record,
    cancel: &CancelToken,
    pace: &dyn Fn() -> Result<(), Paused>,
) -> Option<Walked> {
    use crate::names::Change;
    if journal.changes.len() > JOURNAL_MAX || root_hole(scope, root).is_some() {
        return None;
    }
    // A real path as the root names it.
    let under = |real: &Path| {
        real.strip_prefix(real_root).ok().map(|rest| {
            if rest.as_os_str().is_empty() {
                root.to_owned()
            } else {
                root.join(rest)
            }
        })
    };
    // The folders to read: (folder, whole).
    let mut seeds: Vec<(PathBuf, bool)> = Vec::new();
    for change in &journal.changes {
        let (noted, whole) = match change {
            Change::NotCovered(hole) => (&hole.path, true),
            Change::Added(n) => (&n.path, n.kind == EntryKind::Directory),
            Change::Removed(n) | Change::Changed(n) => (&n.path, false),
        };
        if real_root.starts_with(noted) {
            // The root itself changed alone (an entry made in it): it is
            // listed. Came, went or not covered: walked.
            if matches!(change, Change::Changed(_)) && noted == real_root {
                seeds.push((root.to_owned(), false));
                continue;
            }
            return None;
        }
        let Some(path) = under(noted) else {
            continue;
        };
        if whole {
            seeds.push((path.clone(), true));
        } else if let Change::Changed(n) = change
            && n.kind == EntryKind::Directory
        {
            // Its own state may leave it out, or let it in.
            seeds.push((path.clone(), false));
        }
        // The folder holding it lists what came, went or changed.
        if let Some(parent) = path.parent() {
            seeds.push((parent.to_owned(), false));
        }
    }
    // What the journal does not cover is walked whole each time.
    for hole in &journal.holes {
        if real_root.starts_with(&hole.path) {
            return None;
        }
        if let Some(path) = under(&hole.path) {
            seeds.push((path, true));
        }
    }
    // Each folder once, whole where any asks it, those below one walked
    // whole read with it; in order, so a folder left out now is seen
    // before what is below it.
    seeds.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    seeds.dedup_by(|later, kept| later.0 == kept.0);
    let mut whole_above: Option<PathBuf> = None;
    seeds.retain(|(path, whole)| {
        if whole_above
            .as_ref()
            .is_some_and(|above| path.starts_with(above))
        {
            return false;
        }
        if *whole {
            whole_above = Some(path.clone());
        }
        true
    });

    let below = scope.left_out.below(root, true);
    let rel_of = |path: &Path| path.strip_prefix(root).ok().map(Path::to_path_buf);
    let mut walked = Walked::default();
    let mut holes: Vec<Hole> = record.holes.clone();
    // The folders asked whether they are hidden, each once (a dot, or on
    // Windows the mark a listing tells).
    let mut marked = HashMap::new();
    let mut gone: std::collections::BTreeSet<PathBuf> = std::collections::BTreeSet::new();
    // What the record holds at or below `folder`, let go of, and the holes
    // there: what it holds is read anew, or nothing of it.
    let let_go = |folder: &Path,
                  gone: &mut std::collections::BTreeSet<PathBuf>,
                  holes: &mut Vec<Hole>,
                  walked: &mut Walked| {
        holes.retain(|hole| !hole.path.starts_with(folder));
        let Some(rel) = rel_of(folder) else {
            return;
        };
        walked.files.retain(|file, _| !file.starts_with(&rel));
        gone.extend(
            record
                .files
                .range::<Path, _>((
                    std::ops::Bound::Included(rel.as_path()),
                    std::ops::Bound::Unbounded,
                ))
                .take_while(|(file, _)| file.starts_with(&rel))
                .map(|(file, _)| file.clone()),
        );
    };
    for (folder, whole) in seeds {
        if cancel.is_cancelled() {
            return Some(walked);
        }
        if !folder.starts_with(root)
            || (!scope.hidden && crate::fs::hidden::within(&folder, root, &mut marked))
            || below.package_above(&folder).is_some()
            || (folder != root && below.is_package(&folder))
            || holes
                .iter()
                .any(|hole| folder != hole.path && folder.starts_with(&hole.path))
        {
            // Below a folder that stays left out, in a package, hidden:
            // nothing of it is read.
            continue;
        }
        let was_hole = holes.iter().any(|hole| hole.path == folder);
        let left = if folder == root {
            None
        } else {
            scope.leaves_out(&below, &folder)
        };
        if let Some(why) = left {
            let_go(&folder, &mut gone, &mut holes, &mut walked);
            holes.push(Hole { path: folder, why });
            continue;
        }
        match std::fs::symlink_metadata(&folder) {
            Ok(meta) if meta.is_dir() => {}
            // Gone, or no folder now: nothing of it is read.
            Ok(_) => {
                let_go(&folder, &mut gone, &mut holes, &mut walked);
                continue;
            }
            Err(error) => {
                let_go(&folder, &mut gone, &mut holes, &mut walked);
                if error.kind() != std::io::ErrorKind::NotFound {
                    holes.push(Hole {
                        path: folder,
                        why: why_of(&error),
                    });
                }
                continue;
            }
        }
        if whole || was_hole {
            let_go(&folder, &mut gone, &mut holes, &mut walked);
            let went = walk_from(
                scope,
                &below,
                root,
                vec![folder],
                indexers,
                cancel,
                pace,
                &mut walked,
            );
            holes.append(&mut walked.holes);
            if !went {
                return Some(walked);
            }
            continue;
        }
        // The folder alone: its files, and whether each folder in it is
        // left out now, or entered where it was not.
        let mut listing = Walked::default();
        let inside = match list_folder(scope, &below, root, &folder, indexers, &mut listing) {
            Ok(inside) => inside,
            Err(error) => {
                let_go(&folder, &mut gone, &mut holes, &mut walked);
                holes.push(Hole {
                    path: folder,
                    why: why_of(&error),
                });
                continue;
            }
        };
        let Some(rel) = rel_of(&folder) else {
            continue;
        };
        let entered: std::collections::HashSet<&OsStr> =
            inside.iter().filter_map(|path| path.file_name()).collect();
        // The holes in it as it says now: one of its own folders left out
        // is as listed, one below a folder still entered stays, one below a
        // folder gone goes with it.
        holes.retain(|hole| {
            let Ok(rest) = hole.path.strip_prefix(&folder) else {
                return true;
            };
            let mut parts = rest.components();
            match (parts.next(), parts.next()) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(first), Some(_)) => entered.contains(first.as_os_str()),
            }
        });
        for hole in &listing.holes {
            let_go(&hole.path, &mut gone, &mut holes, &mut walked);
        }
        holes.append(&mut listing.holes);
        // What the record holds in it that it no longer does: a file not
        // listed, what was in a folder gone (or a package, a file now).
        for (file, _) in record
            .files
            .range::<Path, _>((
                std::ops::Bound::Included(rel.as_path()),
                std::ops::Bound::Unbounded,
            ))
            .take_while(|(file, _)| file.starts_with(&rel))
        {
            let Ok(rest) = file.strip_prefix(&rel) else {
                continue;
            };
            let mut parts = rest.components();
            let (Some(first), more) = (parts.next(), parts.next().is_some()) else {
                continue;
            };
            let lost = if more {
                !entered.contains(first.as_os_str())
            } else {
                !listing.files.contains_key(file)
            };
            if lost {
                gone.insert(file.clone());
            }
        }
        walked.files.append(&mut listing.files);
        // A folder left out until now, and entered: walked whole.
        let opened: Vec<PathBuf> = inside
            .into_iter()
            .filter(|path| record.holes.iter().any(|hole| hole.path == *path))
            .collect();
        if !opened.is_empty() {
            for path in &opened {
                let_go(path, &mut gone, &mut holes, &mut walked);
            }
            let went = walk_from(
                scope,
                &below,
                root,
                opened,
                indexers,
                cancel,
                pace,
                &mut walked,
            );
            holes.append(&mut walked.holes);
            if !went {
                return Some(walked);
            }
        }
    }
    // What the last runs could not read (too large, a read that failed):
    // looked at again, as a walk would.
    for (file, kept) in &record.files {
        if kept.state == State::Read || gone.contains(file) || walked.files.contains_key(file) {
            continue;
        }
        let path = root.join(file);
        let held = holes.iter().any(|hole| path.starts_with(&hole.path));
        let found = (!held)
            .then(|| std::fs::symlink_metadata(&path).ok())
            .flatten()
            .filter(std::fs::Metadata::is_file)
            .and_then(|_| crate::fields::identity_of(&path))
            .filter(|identity| {
                path.file_name()
                    .is_some_and(|name| indexers.iter().any(|i| i.wants(name, identity.1)))
            });
        match found {
            Some(identity) => {
                walked.files.insert(
                    file.clone(),
                    Found {
                        identity,
                        size: identity.1,
                    },
                );
            }
            None => {
                gone.insert(file.clone());
            }
        }
    }
    gone.retain(|file| !walked.files.contains_key(file));
    walked.gone = Some(gone.into_iter().collect());
    walked.holes = holes;
    Some(walked)
}

/// Why a folder could not be listed.
fn why_of(error: &std::io::Error) -> Why {
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => Why::Denied,
        std::io::ErrorKind::NotFound => Why::Gone,
        _ => Why::Failed(error.raw_os_error().unwrap_or(0)),
    }
}

/// What was read of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Read,
    /// Past the scope's largest file.
    TooLarge,
    /// Its read failed: read again at the next run.
    Failed,
    /// Read by a provider whose version moved since ([`stale_in`]): read
    /// again by the run, and until then counted as not read, so a search
    /// resting on the index reads it as the walk would.
    Stale,
}

impl State {
    fn byte(self) -> u8 {
        match self {
            State::Read => 0,
            State::TooLarge => 1,
            State::Failed => 2,
            State::Stale => 3,
        }
    }

    fn of(byte: u8) -> Option<State> {
        Some(match byte {
            0 => State::Read,
            1 => State::TooLarge,
            2 => State::Failed,
            3 => State::Stale,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct Kept {
    version: (u64, u64),
    state: State,
    /// Whether the reader its name chose declined it ([`NotMine`]) for a
    /// key asked, and the fallback answered: read again once the fallback
    /// answers otherwise ([`stale_in`]). Not said before layout 10.
    ///
    /// [`NotMine`]: crate::fields::NotMine
    fell_back: bool,
}

impl Kept {
    fn is_read(&self) -> bool {
        self.state == State::Read
    }
}

/// The files of a root's record, by path under the root, and how many of
/// them were read, kept as they change: a run says its counts after every
/// batch, which a count over every file would make quadratic in the files
/// of the root (AGENTS.md, "Scale"). Read as the map it holds; changed
/// only through its methods, which keep the count and what changed since
/// the record was last written ([`Record::save`] appends only that).
#[derive(Default)]
struct Files {
    map: BTreeMap<PathBuf, Kept>,
    /// How many of `map`'s files are [`State::Read`].
    read: u64,
    /// The paths changed since the record was last written; `None` where
    /// it is to be written whole: never written, cleared, or changed in
    /// more than half its files (appending them would cost about as much).
    changed: Option<std::collections::BTreeSet<PathBuf>>,
}

impl std::ops::Deref for Files {
    type Target = BTreeMap<PathBuf, Kept>;

    fn deref(&self) -> &Self::Target {
        &self.map
    }
}

impl<'a> IntoIterator for &'a Files {
    type Item = (&'a PathBuf, &'a Kept);
    type IntoIter = std::collections::btree_map::Iter<'a, PathBuf, Kept>;

    fn into_iter(self) -> Self::IntoIter {
        self.map.iter()
    }
}

impl From<BTreeMap<PathBuf, Kept>> for Files {
    /// The files as written: nothing changed since.
    fn from(map: BTreeMap<PathBuf, Kept>) -> Self {
        let read = map.values().filter(|kept| kept.is_read()).count() as u64;
        Files {
            map,
            read,
            changed: Some(std::collections::BTreeSet::new()),
        }
    }
}

impl Files {
    /// The files read, and those not read (too large, a read that failed,
    /// stale).
    fn counts(&self) -> (u64, u64) {
        (self.read, self.map.len() as u64 - self.read)
    }

    fn insert(&mut self, rel: PathBuf, kept: Kept) -> Option<Kept> {
        self.read += u64::from(kept.is_read());
        self.note(&rel);
        let was = self.map.insert(rel, kept);
        self.read -= u64::from(was.is_some_and(|was| was.is_read()));
        was
    }

    /// `kept` at `rel` unless the record says something there already.
    fn insert_absent(&mut self, rel: PathBuf, kept: Kept) {
        if self.map.contains_key(&rel) {
            return;
        }
        self.read += u64::from(kept.is_read());
        self.note(&rel);
        self.map.insert(rel, kept);
    }

    fn remove(&mut self, rel: &Path) -> Option<Kept> {
        let was = self.map.remove(rel);
        if was.is_some() {
            self.note(rel);
        }
        self.read -= u64::from(was.is_some_and(|was| was.is_read()));
        was
    }

    fn clear(&mut self) {
        self.map.clear();
        self.read = 0;
        self.changed = None;
    }

    /// Mark [`State::Stale`] each file read that `stale` says of its path
    /// and what was kept of it: how many it marked.
    fn mark_stale(&mut self, mut stale: impl FnMut(&Path, &Kept) -> bool) -> usize {
        let mut marked = Vec::new();
        for (rel, kept) in &mut self.map {
            if kept.is_read() && stale(rel, kept) {
                kept.state = State::Stale;
                marked.push(rel.clone());
            }
        }
        self.read -= marked.len() as u64;
        for rel in &marked {
            self.note(rel);
        }
        marked.len()
    }

    /// Mark [`State::Stale`] each file read at or below one of `paths`
    /// (the empty path: every file): how many it marked.
    fn mark_stale_below<'a>(&mut self, paths: impl IntoIterator<Item = &'a Path>) -> usize {
        use std::ops::Bound;
        let mut marked = Vec::new();
        for path in paths {
            let under = self
                .map
                .range_mut::<Path, _>((Bound::Included(path), Bound::Unbounded))
                .take_while(|(rel, _)| rel.starts_with(path));
            for (rel, kept) in under {
                if kept.is_read() {
                    kept.state = State::Stale;
                    marked.push(rel.clone());
                }
            }
        }
        self.read -= marked.len() as u64;
        for rel in &marked {
            self.note(rel);
        }
        marked.len()
    }

    /// `rel` changed since the record was last written.
    fn note(&mut self, rel: &Path) {
        let Some(changed) = &mut self.changed else {
            return;
        };
        changed.insert(rel.to_owned());
        if changed.len() > self.map.len() / 2 {
            self.changed = None;
        }
    }
}

/// What a root's runs read, kept in the cache: each file's path under the
/// root, its version when read, and whether it was; when the last whole
/// run began; the folders left out.
#[derive(Default)]
struct Record {
    files: Files,
    checked: Option<SystemTime>,
    holes: Vec<Hole>,
    /// The indexes that hold every file it says read: one that came since
    /// (or lost what it held) is handed them, read for it alone, and
    /// joins them once a run is whole.
    indexers: Vec<String>,
    /// The indexes catching up, and the last file, in the order of their
    /// paths, they were handed and made durable: a run that ends before
    /// (a pause) leaves them where they were, and the next goes on from
    /// there. Empty in a record of a layout before.
    catching: Vec<(String, PathBuf)>,
    /// Where the root's journal stood when its last whole run began, which
    /// the next run asks from (`names::Mark`): kept only by a whole run.
    mark: Option<crate::names::Mark>,
    /// The scope that run read ([`scope_fingerprint`]): another, and the
    /// journal stands for no walk.
    scope: u64,
    /// Whether its last run stopped learning, every index full
    /// ([`Status::full`]).
    full: bool,
    /// When the last whole run that walked the root began: a journal
    /// stands for a walk only within a day of it ([`walked_within`]).
    walked: Option<SystemTime>,
    /// The providers of what the indexes ask, with their versions, as its
    /// files were read ([`providers_of`]), which says what a provider that
    /// moved since has read again ([`stale_in`]); `None` in a record of a
    /// layout before, whose files are all read anew.
    providers: Option<Vec<(String, u32)>>,
    /// What root it is of, as the last run's scope said ([`KeptFor`]): a
    /// record of a root no longer read is let go of as an index's folder
    /// is ([`InScope::lets_go`]). First in the record, so that is read
    /// alone ([`Record::root_of`]). `None` in a record of a layout before.
    root: Option<KeptFor>,
    /// What its file holds as it was last read or written: `None` where
    /// it was not, and the next save writes it whole.
    disk: Option<OnDisk>,
}

/// What a record's file holds as it was last read or written: its whole
/// part, and the changes appended after it ([`Record::save`]).
struct OnDisk {
    /// The bytes of its whole part.
    whole: u64,
    /// The bytes of the changes appended after it.
    appended: u64,
    /// What root its whole part says it is of: what [`Record::root_of`]
    /// reads, which a change appended never changes.
    root: Option<KeptFor>,
    /// Its head as it stands, changes included ([`Record::put_head`]).
    head: Vec<u8>,
}

/// The record's layout: read back only when it is this one, or one before
/// ([`MAGIC_APPENDED`]: no file says its reader declined it, and it is
/// written whole at the next save; [`MAGIC_CATCHING`]: nothing appended
/// either; [`MAGIC_ROOTED`]: no `catching`
/// either; [`MAGIC_PROVIDED`]: no `root` either; [`MAGIC_WALKED`]: no
/// `providers` either, so every file is read again; [`MAGIC_FULL`]: no
/// `walked` either, so the next run walks; [`MAGIC_MARKED`]: no `full`
/// either; [`MAGIC_BEFORE`]: no mark either).
///
/// Its file holds the record whole, then what changed since, appended at
/// each save ([`Record::save`]): each change a frame of its length (`u64`),
/// then whether the head follows (`u8`) and the head as the whole part
/// holds it (but its magic), the files changed (each its path, whether it
/// is still there, `u8`, and its version and state where it is), then the
/// first 8 bytes of the BLAKE3 hash of what the frame holds after its
/// length. Read back, a frame that ends short or whose hash differs ends
/// what is read (a save cut off): what came before stands.
const MAGIC: &[u8; 8] = b"SKWHRV10";
const MAGIC_APPENDED: &[u8; 8] = b"SKWHRV09";
const MAGIC_CATCHING: &[u8; 8] = b"SKWHRV08";
const MAGIC_ROOTED: &[u8; 8] = b"SKWHRV07";
const MAGIC_PROVIDED: &[u8; 8] = b"SKWHRV06";
const MAGIC_WALKED: &[u8; 8] = b"SKWHRV05";
const MAGIC_FULL: &[u8; 8] = b"SKWHRV04";
const MAGIC_MARKED: &[u8; 8] = b"SKWHRV03";
const MAGIC_BEFORE: &[u8; 8] = b"SKWHRV02";

/// A time as a record keeps it: nanoseconds since the epoch, 0 for none.
fn put_time(out: &mut Vec<u8>, at: Option<SystemTime>) {
    let at = at
        .and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
    out.extend_from_slice(&at.to_le_bytes());
}

/// A time as [`put_time`] keeps it.
fn time_of(at: u64) -> Option<SystemTime> {
    (at != 0)
        .then(|| SystemTime::UNIX_EPOCH.checked_add(Duration::from_nanos(at)))
        .flatten()
}

impl Record {
    fn counts(&self) -> (u64, u64) {
        self.files.counts()
    }

    /// What the record says, read back: as of when its last whole run
    /// began, nothing proved since.
    fn status_as_of(&self, root: &Path) -> Status {
        let (read, unread) = self.counts();
        Status {
            proof: match self.checked.map(|at| proved(root, &self.holes, at)) {
                Some(Proof::Checked { at }) => Proof::AsOf { at: Some(at) },
                Some(other) => other,
                None => Proof::NotCovered(Why::Unread),
            },
            holes: self.holes.clone(),
            read,
            unread,
            paused: None,
            running: false,
            full: self.full,
            unread_files: self.unread_files(root),
            indexers: self.indexers.clone(),
        }
    }

    /// The files below `root` it says were not read (too large, a read
    /// that failed), sorted.
    fn unread_files(&self, root: &Path) -> Vec<PathBuf> {
        self.files
            .iter()
            .filter(|(_, kept)| kept.state != State::Read)
            .map(|(rel, _)| root.join(rel))
            .collect()
    }

    /// Where the record of the root keyed `key` is kept ([`Harvest::
    /// key_of`]): a settings' root by its folder as its file is kept
    /// (`FileId::kept_as`), so a root moved keeps its record; a drive by
    /// its identity, wherever and as whatever device it is mounted.
    fn file(slot: &CacheSlot, key: &str) -> PathBuf {
        slot.folder("harvest").join(key)
    }

    fn load(slot: &CacheSlot, key: &str) -> Option<Record> {
        let bytes = std::fs::read(Self::file(slot, key)).ok()?;
        Self::decode(&bytes)
    }

    fn remove(slot: &CacheSlot, key: &str) {
        let _ = std::fs::remove_file(Self::file(slot, key));
    }

    /// Keep it in its file: what changed since it was last read or
    /// written, appended, or it whole, where it was not, where what is
    /// appended would outgrow it (so that what a run writes stays linear in
    /// what it reads, never every file again at each save), where the file
    /// is not as it was left, or where the root it says it is of changed.
    /// The bytes it wrote.
    fn save(&mut self, slot: &CacheSlot, key: &str) -> u64 {
        let file = Self::file(slot, key);
        match self.append(&file) {
            Ok(Some(wrote)) => return wrote,
            Ok(None) => {}
            Err(error) => tracing::debug!(%error, "a harvest's record's changes not appended"),
        }
        let bytes = self.encode();
        let write = || -> std::io::Result<()> {
            use std::io::Write as _;
            let folder = file.parent().unwrap_or(Path::new("."));
            std::fs::create_dir_all(folder)?;
            let mut staged = tempfile::NamedTempFile::new_in(folder)?;
            staged.write_all(&bytes)?;
            crate::fs::file::take_place(staged, &file)
        };
        match write() {
            Ok(()) => {
                let mut head = Vec::new();
                self.put_head(&mut head);
                self.disk = Some(OnDisk {
                    whole: bytes.len() as u64,
                    appended: 0,
                    root: self.root.clone(),
                    head,
                });
                self.files.changed = Some(std::collections::BTreeSet::new());
                bytes.len() as u64
            }
            Err(error) => {
                tracing::debug!(%error, "a harvest's record not kept");
                self.disk = None;
                0
            }
        }
    }

    /// What changed since its file was last read or written, appended to
    /// it as one frame; `Ok(None)` where it is to be written whole
    /// instead. The bytes it appended.
    fn append(&mut self, file: &Path) -> std::io::Result<Option<u64>> {
        use std::io::Write as _;
        let (Some(disk), Some(changed)) = (&self.disk, &self.files.changed) else {
            return Ok(None);
        };
        if disk.root != self.root {
            return Ok(None);
        }
        let mut head = Vec::new();
        self.put_head(&mut head);
        let new_head = head != disk.head;
        if changed.is_empty() && !new_head {
            return Ok(Some(0));
        }
        let mut payload = Vec::with_capacity(16 + changed.len() * 48);
        payload.push(u8::from(new_head));
        if new_head {
            payload.extend_from_slice(&head);
        }
        put_len(&mut payload, changed.len());
        for rel in changed {
            put_bytes(&mut payload, rel.as_os_str().as_encoded_bytes());
            match self.files.get(rel) {
                Some(kept) => {
                    payload.push(1);
                    put_kept(&mut payload, kept);
                }
                None => payload.push(0),
            }
        }
        let mut frame = Vec::with_capacity(payload.len() + 16);
        put_len(&mut frame, payload.len());
        frame.extend_from_slice(&payload);
        frame.extend_from_slice(&blake3::hash(&payload).as_bytes()[..8]);
        let frame_len = frame.len() as u64;
        if disk.appended + frame_len > disk.whole {
            return Ok(None);
        }
        let expected = disk.whole + disk.appended;
        let mut out = match std::fs::OpenOptions::new().append(true).open(file) {
            Ok(out) => out,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        // Another wrote it since, or a save was cut off: written whole.
        if out.metadata()?.len() != expected {
            return Ok(None);
        }
        if let Err(error) = out.write_all(&frame) {
            // What was written of it is a frame cut short: written whole
            // next.
            self.disk = None;
            return Err(error);
        }
        if let Some(disk) = &mut self.disk {
            disk.appended += frame_len;
            disk.head = head;
        }
        self.files.changed = Some(std::collections::BTreeSet::new());
        Ok(Some(frame_len))
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64 + self.files.len() * 48);
        out.extend_from_slice(MAGIC);
        self.put_head(&mut out);
        put_len(&mut out, self.files.len());
        for (rel, kept) in &self.files {
            put_bytes(&mut out, rel.as_os_str().as_encoded_bytes());
            put_kept(&mut out, kept);
        }
        out
    }

    /// What it says but its files, as its whole part holds it after the
    /// magic, and a frame where it changed.
    fn put_head(&self, out: &mut Vec<u8>) {
        match &self.root {
            Some(root) => {
                out.push(1);
                root.put(out);
            }
            None => out.push(0),
        }
        put_time(out, self.checked);
        put_len(out, self.holes.len());
        for hole in &self.holes {
            put_bytes(out, hole.path.as_os_str().as_encoded_bytes());
            let (kind, errno) = why_code(hole.why);
            out.push(kind);
            out.extend_from_slice(&errno.to_le_bytes());
        }
        put_len(out, self.indexers.len());
        for id in &self.indexers {
            put_bytes(out, id.as_bytes());
        }
        out.extend_from_slice(&self.scope.to_le_bytes());
        match &self.mark {
            Some(mark) => {
                out.push(1);
                put_bytes(out, mark.by.as_bytes());
                put_bytes(out, mark.token.as_bytes());
            }
            None => out.push(0),
        }
        out.push(u8::from(self.full));
        put_time(out, self.walked);
        match &self.providers {
            Some(providers) => {
                out.push(1);
                put_len(out, providers.len());
                for (id, version) in providers {
                    put_bytes(out, id.as_bytes());
                    out.extend_from_slice(&version.to_le_bytes());
                }
            }
            None => out.push(0),
        }
        put_len(out, self.catching.len());
        for (id, last) in &self.catching {
            put_bytes(out, id.as_bytes());
            put_bytes(out, last.as_os_str().as_encoded_bytes());
        }
    }

    fn decode(bytes: &[u8]) -> Option<Record> {
        let (rest, layout) = Self::layout(bytes)?;
        let mut at = Reader { bytes: rest };
        let mut record = Self::take_head(&mut at, layout)?;
        let mut files = BTreeMap::new();
        for _ in 0..at.len()? {
            let rel = os_path(at.bytes()?);
            files.insert(rel, take_kept(&mut at, layout)?);
        }
        if layout < 9 {
            // Nothing appended in a layout before: written whole at the
            // next save, in this one.
            record.files = Files::from(files);
            return at.bytes.is_empty().then_some(record);
        }
        let whole = (bytes.len() - at.bytes.len()) as u64;
        let root = record.root.clone();
        let mut appended = 0;
        while let Some(payload) = take_frame(&mut at) {
            let Some((head, changed)) = Self::take_changes(payload, layout) else {
                break;
            };
            if let Some(head) = head {
                record = Record {
                    files: record.files,
                    ..head
                };
            }
            for (rel, kept) in changed {
                match kept {
                    Some(kept) => files.insert(rel, kept),
                    None => files.remove(&rel),
                };
            }
            appended += payload.len() as u64 + 16;
        }
        record.files = Files::from(files);
        // One of the layout before is written whole at the next save, in
        // this one: nothing is appended to it.
        if layout < 10 {
            return Some(record);
        }
        let mut head = Vec::new();
        record.put_head(&mut head);
        record.disk = Some(OnDisk {
            whole,
            appended,
            root,
            head,
        });
        Some(record)
    }

    /// What a frame appended holds ([`MAGIC`]): the head, where it
    /// changed, and the files changed, each with what it is now (`None`:
    /// gone from the record); `None` where it cannot be read whole.
    fn take_changes(
        payload: &[u8],
        layout: u8,
    ) -> Option<(Option<Record>, Vec<(PathBuf, Option<Kept>)>)> {
        let mut at = Reader { bytes: payload };
        let head = match at.u8()? {
            0 => None,
            1 => Some(Self::take_head(&mut at, layout)?),
            _ => return None,
        };
        let mut changed = Vec::new();
        for _ in 0..at.len()? {
            let rel = os_path(at.bytes()?);
            let kept = match at.u8()? {
                0 => None,
                1 => Some(take_kept(&mut at, layout)?),
                _ => return None,
            };
            changed.push((rel, kept));
        }
        at.bytes.is_empty().then_some((head, changed))
    }

    /// What a record of `layout` says but its files, as
    /// [`Record::put_head`] keeps it.
    fn take_head(at: &mut Reader<'_>, layout: u8) -> Option<Record> {
        let root = if layout >= 7 {
            Self::take_root(at).ok()?
        } else {
            None
        };
        let checked = time_of(at.u64()?);
        let mut holes = Vec::new();
        for _ in 0..at.len()? {
            let path = os_path(at.bytes()?);
            let kind = at.u8()?;
            let errno = i32::from_le_bytes(at.take(4)?.try_into().ok()?);
            holes.push(Hole {
                path,
                why: why_of_code(kind, errno)?,
            });
        }
        let mut indexers = Vec::new();
        for _ in 0..at.len()? {
            indexers.push(String::from_utf8(at.bytes()?.to_vec()).ok()?);
        }
        let (scope, mark) = if layout >= 3 {
            let scope = at.u64()?;
            let mark = match at.u8()? {
                0 => None,
                1 => Some(crate::names::Mark {
                    by: String::from_utf8(at.bytes()?.to_vec()).ok()?,
                    token: String::from_utf8(at.bytes()?.to_vec()).ok()?,
                }),
                _ => return None,
            };
            (scope, mark)
        } else {
            (0, None)
        };
        let full = layout >= 4 && at.u8()? == 1;
        let walked = if layout >= 5 {
            time_of(at.u64()?)
        } else {
            None
        };
        // Their mark: none before layout 6.
        let said = if layout >= 6 { at.u8()? } else { 0 };
        let providers = match said {
            0 => None,
            1 => {
                let mut providers = Vec::new();
                for _ in 0..at.len()? {
                    let id = String::from_utf8(at.bytes()?.to_vec()).ok()?;
                    let version = u32::from_le_bytes(at.take(4)?.try_into().ok()?);
                    providers.push((id, version));
                }
                Some(providers)
            }
            _ => return None,
        };
        let mut catching = Vec::new();
        if layout >= 8 {
            for _ in 0..at.len()? {
                let id = String::from_utf8(at.bytes()?.to_vec()).ok()?;
                catching.push((id, os_path(at.bytes()?)));
            }
        }
        Some(Record {
            files: Files::default(),
            checked,
            holes,
            indexers,
            catching,
            mark,
            scope,
            full,
            walked,
            providers,
            root,
            disk: None,
        })
    }

    /// A record's layout's number, 2 to 10 (`MAGIC_BEFORE` to `MAGIC`), and
    /// what follows its magic.
    fn layout(bytes: &[u8]) -> Option<(&[u8], u8)> {
        [
            MAGIC_BEFORE,
            MAGIC_MARKED,
            MAGIC_FULL,
            MAGIC_WALKED,
            MAGIC_PROVIDED,
            MAGIC_ROOTED,
            MAGIC_CATCHING,
            MAGIC_APPENDED,
            MAGIC,
        ]
        .into_iter()
        .zip(2u8..)
        .find_map(|(magic, layout)| Some((bytes.strip_prefix(magic.as_slice())?, layout)))
    }

    /// What root a record says it is of, as [`Record::encode`] puts it;
    /// `Err` where damaged.
    fn take_root(at: &mut Reader<'_>) -> Result<Option<KeptFor>, ()> {
        match at.u8().ok_or(())? {
            0 => Ok(None),
            1 => KeptFor::take(at, true).map(Some).ok_or(()),
            _ => Err(()),
        }
    }

    /// What root the record in `file` says it is of, read from its head
    /// alone: `Ok(None)` where it says none (a layout before, or never
    /// said), `Err` where it cannot be read as a record.
    fn root_of(file: &Path) -> Result<Option<KeptFor>, ()> {
        use std::io::Read as _;
        let mut head = Vec::new();
        crate::fs::file::open_regular(file)
            .and_then(|f| f.take(KeptFor::MOST + 64).read_to_end(&mut head))
            .map_err(|_| ())?;
        let (rest, layout) = Self::layout(&head).ok_or(())?;
        if layout < 7 {
            return Ok(None);
        }
        Self::take_root(&mut Reader { bytes: rest })
    }
}

/// Let go of the records of roots no longer read, under the user's lock
/// (`scope.sweeps`): as an index's folder ([`InScope::lets_go`]), and one
/// that says no root (a layout
/// before, whose next run would read every file again anyway), unless its
/// key is a root's in scope; with the count of its forgets, and a count
/// left without its record likewise. One that cannot be read (another
/// layout, a newer Skwir's; a read that failed) is left as it is.
fn forget_records_out_of(slot: &CacheSlot, scope: &InScope) {
    let folder = slot.folder("harvest");
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        // What a build of this week touched to read the cache's clock.
        if name == "clock" {
            remove_record(&folder, name, false);
            continue;
        }
        let (key, counts) = match name.strip_suffix(".forgets") {
            Some(key) => (key, true),
            None => (name, false),
        };
        if !is_key(key) || scope.is_live(key) {
            continue;
        }
        let record = folder.join(key);
        let goes = if counts {
            !record.exists()
        } else {
            match Record::root_of(&record) {
                Ok(Some(kept)) => scope.lets_go(key, Some(&kept)),
                Ok(None) => true,
                Err(()) => false,
            }
        };
        if goes {
            remove_record(&folder, key, true);
        }
    }
}

/// Let go of the records of the drive `owner` names `volume`, under any
/// key ([`Harvest::forget_asked`]), but one of a root the settings name
/// (`named`); not the counts of their forgets, which a run of it under
/// way, in this Skwir or another, asks before it keeps what it read.
fn forget_records_of(slot: &CacheSlot, owner: &str, volume: &str, named: &[PathBuf]) {
    let folder = slot.folder("harvest");
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if let Some(key) = name.to_str().filter(|key| is_key(key))
            && Record::root_of(&entry.path()).is_ok_and(|kept| {
                kept.is_some_and(|kept| kept.is_of(owner, volume) && !named.contains(&kept.path))
            })
        {
            remove_record(&folder, key, false);
        }
    }
}

/// Whether `name` is a root's key ([`root_key`]): what names a record.
fn is_key(name: &str) -> bool {
    name.len() == 32 && name.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Remove the record named `key`, and the count of its forgets with it
/// where `counts`.
fn remove_record(folder: &Path, key: &str, counts: bool) {
    let mut files = vec![folder.join(key)];
    if counts {
        files.push(folder.join(format!("{key}.forgets")));
    }
    for file in files {
        if let Err(error) = std::fs::remove_file(&file)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::debug!(%error, "a harvest's record of a root no longer read not removed");
        }
    }
}

fn os_path(bytes: &[u8]) -> PathBuf {
    PathBuf::from(crate::os_path::from_bytes(bytes.to_vec()))
}

fn put_len(out: &mut Vec<u8>, len: usize) {
    out.extend_from_slice(&u64::try_from(len).unwrap_or(u64::MAX).to_le_bytes());
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    put_len(out, bytes.len());
    out.extend_from_slice(bytes);
}

/// Whether a file's reader declined it, beside its state's byte.
const FELL_BACK: u8 = 0x80;

/// A file's version and state, as a record keeps them: its state's byte
/// says too whether its reader declined it ([`FELL_BACK`]).
fn put_kept(out: &mut Vec<u8>, kept: &Kept) {
    out.extend_from_slice(&kept.version.0.to_le_bytes());
    out.extend_from_slice(&kept.version.1.to_le_bytes());
    let fell_back = if kept.fell_back { FELL_BACK } else { 0 };
    out.push(kept.state.byte() | fell_back);
}

/// A file's version and state, as [`put_kept`] keeps them in a record of
/// `layout`.
fn take_kept(at: &mut Reader<'_>, layout: u8) -> Option<Kept> {
    let size = at.u64()?;
    let modified = at.u64()?;
    let byte = at.u8()?;
    let (byte, fell_back) = if layout >= 10 {
        (byte & !FELL_BACK, byte & FELL_BACK != 0)
    } else {
        (byte, false)
    };
    Some(Kept {
        version: (size, modified),
        state: State::of(byte)?,
        fell_back,
    })
}

/// What the frame at `at` holds after its length, its hash checked, `at`
/// then past it; `None`, `at` where it was, where it ends short or its
/// hash differs: a save cut off, after which nothing is read.
fn take_frame<'a>(at: &mut Reader<'a>) -> Option<&'a [u8]> {
    let mut probe = Reader { bytes: at.bytes };
    let payload = probe.bytes()?;
    let check = probe.take(8)?;
    if blake3::hash(payload).as_bytes()[..8] != *check {
        return None;
    }
    at.bytes = probe.bytes;
    Some(payload)
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.bytes.split_at_checked(n)?;
        self.bytes = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn len(&mut self) -> Option<usize> {
        usize::try_from(self.u64()?).ok()
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.len()?;
        self.take(n)
    }
}

/// A reason as the record keeps it: a code, and an error number for the
/// reasons that carry one.
fn why_code(why: Why) -> (u8, i32) {
    match why {
        Why::Outside => (0, 0),
        Why::Excluded => (1, 0),
        Why::Private => (2, 0),
        Why::Denied => (3, 0),
        Why::Failed(n) => (4, n),
        Why::CutShort(n) => (5, n),
        Why::Gone => (6, 0),
        Why::Replaced => (7, 0),
        Why::Mount => (8, 0),
        Why::NetworkMount => (9, 0),
        Why::Snapshot => (10, 0),
        Why::Unread => (11, 0),
        Why::WatchLimit => (12, 0),
    }
}

fn why_of_code(code: u8, errno: i32) -> Option<Why> {
    Some(match code {
        0 => Why::Outside,
        1 => Why::Excluded,
        2 => Why::Private,
        3 => Why::Denied,
        4 => Why::Failed(errno),
        5 => Why::CutShort(errno),
        6 => Why::Gone,
        7 => Why::Replaced,
        8 => Why::Mount,
        9 => Why::NetworkMount,
        10 => Why::Snapshot,
        11 => Why::Unread,
        12 => Why::WatchLimit,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::keys;
    use crate::fields::FieldProvider;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Answers `keys::TEXT` for every file, from its bytes; a name with
    /// "broken" fails to be read.
    struct Bytes(Arc<AtomicUsize>);
    impl FieldProvider for Bytes {
        fn id(&self) -> &'static str {
            "bytes"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn accepts(&self, _: &str, _: &OsStr) -> bool {
            true
        }
        fn read(&self, _: &str, path: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            anyhow::ensure!(
                !path.to_string_lossy().contains("broken"),
                "a read that fails"
            );
            Ok(crate::fields::text_of([std::fs::read_to_string(path)?]))
        }
    }

    /// Keeps what it is handed: the paths and texts of every batch, what
    /// it let go of and what was renamed.
    #[derive(Default)]
    struct Index {
        texts: Mutex<BTreeMap<PathBuf, String>>,
        batches: AtomicUsize,
        /// Files handed, each time it was.
        handed: AtomicUsize,
        forgot: Mutex<Vec<PathBuf>>,
        renamed: Mutex<Vec<(PathBuf, PathBuf)>>,
        ended: Mutex<Vec<Status>>,
    }
    impl Indexer for Index {
        fn id(&self) -> &'static str {
            "kept"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn wants(&self, name: &OsStr, _: u64) -> bool {
            !name.to_string_lossy().ends_with(".jpg")
        }
        fn index(&self, _: &Path, batch: &[Harvested], _: &CancelToken) -> anyhow::Result<()> {
            self.batches.fetch_add(1, Ordering::SeqCst);
            self.handed.fetch_add(batch.len(), Ordering::SeqCst);
            let mut texts = self.texts.lock();
            for h in batch {
                let text = h.get(keys::TEXT).and_then(Value::as_str).unwrap_or("");
                texts.insert(h.path.clone(), text.to_owned());
            }
            Ok(())
        }
        fn forget(&self, _: &Path, paths: &[PathBuf]) {
            let mut texts = self.texts.lock();
            for path in paths {
                // A file, or a folder and what it holds.
                texts.retain(|held, _| !held.starts_with(path));
            }
            self.forgot.lock().extend_from_slice(paths);
        }
        fn rename(&self, _: &Path, from: &Path, to: &Path) {
            let mut texts = self.texts.lock();
            let moved: Vec<PathBuf> = texts
                .keys()
                .filter(|held| held.starts_with(from))
                .cloned()
                .collect();
            for old in moved {
                let text = texts.remove(&old).unwrap_or_default();
                texts.insert(to.join(old.strip_prefix(from).unwrap()), text);
            }
            self.renamed.lock().push((from.to_owned(), to.to_owned()));
        }
        fn follows_renames(&self) -> bool {
            true
        }
        fn ended(&self, _: &Path, status: &Status) {
            self.ended.lock().push(status.clone());
        }
    }

    struct Fixture {
        _tmp: tempfile::TempDir,
        root: PathBuf,
        slot: CacheSlot,
        fields: Fields,
        reads: Arc<AtomicUsize>,
        scope: Scope,
    }

    /// A name with quotes, which Windows refuses (`"`): there its
    /// typographic ones.
    const NOTES: &str = if cfg!(windows) {
        "l'été “notes”.txt"
    } else {
        "l'été \"notes\".txt"
    };

    fn fixture() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Documents");
        let write = |rel: &str, text: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(NOTES, "a summer note");
        write("sub/deeper/plan.md", "the plan");
        write("sub/photo.jpg", "not wanted");
        write(".hidden/secret.txt", "hidden away");
        write("left out/.noindex", "");
        write("left out/inside.txt", "never read");
        write(
            "cache/CACHEDIR.TAG",
            "Signature: 8a477f597d28d172789f06886806bc55",
        );
        write("cache/built.txt", "never read");
        write("private/diary.txt", "never read");
        write("broken.txt", "fails");
        write("large.txt", &"x".repeat(2048));
        let slot = crate::cache::Cache::new(tmp.path().join("cache-root")).namespace("index");
        let fields = Fields::default();
        let reads = Arc::new(AtomicUsize::new(0));
        fields.register("test", Arc::new(Bytes(Arc::clone(&reads))));
        let scope = Scope {
            roots: vec![root.clone()],
            hidden: false,
            max_bytes: 1024,
            left_out: Arc::new(LeftOut::none()),
            privacy: Privacy::folders([root.join("private")]),
        };
        Fixture {
            root,
            slot,
            fields,
            reads,
            scope,
            _tmp: tmp,
        }
    }

    fn harvest(kept: &Arc<Index>) -> Harvest {
        let harvest = Harvest::gated(Arc::default());
        harvest.register("test", Arc::clone(kept) as Arc<dyn Indexer>);
        harvest
    }

    fn run(f: &Fixture, harvest: &Harvest, pace: &dyn Pace) -> Summary {
        harvest.run(&Run {
            scope: &f.scope,
            fields: &f.fields,
            slot: &f.slot,
            pace,
            cancel: &CancelToken::new(),
            names: None,
            only: None,
        })
    }

    #[test]
    fn a_run_reads_what_its_scope_holds_once_and_says_what_it_left_out() {
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        assert_eq!(h.status(&f.root).proof, Proof::NotCovered(Why::Unread));
        let summary = run(&f, &h, &Always);
        assert!(summary.whole);
        let texts = kept.texts.lock().clone();
        let names: Vec<&Path> = texts
            .keys()
            .map(|p| p.strip_prefix(&f.root).unwrap())
            .collect();
        // As paths: Windows writes `sub\deeper`.
        assert_eq!(names, [Path::new(NOTES), Path::new("sub/deeper/plan.md")]);
        assert_eq!(texts[&f.root.join("sub/deeper/plan.md")], "the plan");
        let status = h.status(&f.root);
        assert!(matches!(status.proof, Proof::Checked { .. }), "{status:?}");
        // Read: the two texts; unread: one too large, one whose read failed.
        assert_eq!((status.read, status.unread), (2, 2));
        assert_eq!(status.unread_below(&f.root), 2);
        assert_eq!(status.unread_below(&f.root.join("sub")), 0);
        assert_eq!(status.unread_below(&f.root.join("broken.txt")), 1);
        let holes: BTreeMap<String, Why> = status
            .holes
            .iter()
            .map(|h| {
                (
                    h.path
                        .strip_prefix(&f.root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    h.why,
                )
            })
            .collect();
        assert_eq!(holes.get("left out"), Some(&Why::Excluded));
        assert_eq!(holes.get("cache"), Some(&Why::Excluded));
        assert_eq!(holes.get("private"), Some(&Why::Private));
        assert_eq!(kept.ended.lock().len(), 1);

        // Again: nothing new is read but what failed before.
        let reads = f.reads.load(Ordering::SeqCst);
        let batches = kept.batches.load(Ordering::SeqCst);
        run(&f, &h, &Always);
        assert_eq!(
            f.reads.load(Ordering::SeqCst),
            reads + 1,
            "the failed one, again"
        );
        assert_eq!(kept.batches.load(Ordering::SeqCst), batches);

        // A file changed is read again; one gone is let go of.
        std::fs::write(f.root.join("sub/deeper/plan.md"), "the plan, changed").unwrap();
        std::fs::remove_file(f.root.join(NOTES)).unwrap();
        run(&f, &h, &Always);
        let texts = kept.texts.lock().clone();
        assert_eq!(texts.len(), 1);
        assert_eq!(
            texts[&f.root.join("sub/deeper/plan.md")],
            "the plan, changed"
        );
        assert_eq!(*kept.forgot.lock(), [f.root.join(NOTES)]);
    }

    /// A pace with no sign of the user: a windowless run's, where the
    /// desktop gives none.
    struct Never;
    impl Pace for Never {
        fn may_read(&self) -> Result<(), Paused> {
            Err(Paused::NoIdleSignal)
        }
    }

    #[test]
    fn a_record_read_back_is_as_of_its_run_and_a_pace_that_ends_reads_nothing() {
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        run(&f, &h, &Always);
        let Proof::Checked { at } = h.status(&f.root).proof else {
            panic!("checked");
        };
        // Another run of the program: as of that time, nothing proved.
        let again = harvest(&Arc::new(Index::default()));
        again.read_back(std::slice::from_ref(&f.root), &f.slot);
        let status = again.status(&f.root);
        assert_eq!(status.proof, Proof::AsOf { at: Some(at) });
        assert_eq!((status.read, status.unread), (2, 2));

        // A pace that ends the run: nothing is read, nothing proved.
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        let summary = run(&f, &h, &Never);
        assert_eq!(summary.ended_by, Some(Paused::NoIdleSignal));
        assert!(!summary.whole);
        assert!(kept.texts.lock().is_empty());
        assert_eq!(f.reads.load(Ordering::SeqCst), 0);
        assert!(!h.status(&f.root).proof.proves());
    }

    #[test]
    fn a_plans_renames_and_trashing_reach_the_indexes() {
        use crate::op::Change;
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        run(&f, &h, &Always);
        let from = f.root.join("sub/deeper/plan.md");
        let to = f.root.join("sub/plan.md");
        let outside = f.root.parent().unwrap().join("elsewhere.md");
        h.observe(&[
            Change::Rename {
                from: from.clone(),
                to: to.clone(),
            },
            Change::Move {
                from: to.clone(),
                to: outside,
            },
            Change::Trash {
                path: f.root.join(NOTES),
            },
        ]);
        assert_eq!(*kept.renamed.lock(), [(from, to.clone())]);
        assert_eq!(*kept.forgot.lock(), [to, f.root.join(NOTES)]);
    }

    #[test]
    fn a_package_is_never_entered_nor_a_hole_and_what_goes_into_one_is_let_go() {
        use crate::op::Change;
        crate::package::stand_in();
        let f = fixture();
        let package = f.root.join("Notes ü.rtfd");
        std::fs::create_dir_all(&package).unwrap();
        std::fs::write(package.join("TXT.txt"), "inside a document").unwrap();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        run(&f, &h, &Always);
        let texts = kept.texts.lock().clone();
        assert!(!texts.keys().any(|p| p.starts_with(&package)), "{texts:?}");
        assert!(texts.contains_key(&f.root.join("sub/deeper/plan.md")));
        assert!(
            h.status(&f.root).holes.iter().all(|h| h.path != package),
            "a file as shown, no folder left out"
        );
        let plan = f.root.join("sub/deeper/plan.md");
        let deeper = f.root.join("sub/deeper");
        // As a plan leaves them: the moves made, then told.
        std::fs::rename(&plan, package.join("plan.md")).unwrap();
        std::fs::rename(&deeper, f.root.join("sub/Tool.app")).unwrap();
        // A file whose new name is a package's is no package: kept.
        let notes = f.root.join(NOTES);
        let renamed = f.root.join("notes.rtfd");
        std::fs::rename(&notes, &renamed).unwrap();
        h.observe(&[
            Change::Move {
                from: plan.clone(),
                to: package.join("plan.md"),
            },
            Change::Rename {
                from: deeper.clone(),
                to: f.root.join("sub/Tool.app"),
            },
            Change::Rename {
                from: notes.clone(),
                to: renamed.clone(),
            },
        ]);
        assert_eq!(*kept.renamed.lock(), [(notes, renamed)]);
        assert_eq!(*kept.forgot.lock(), [plan, deeper]);
    }

    /// An encrypted volume open is as private (ADR-172, 15): an index made
    /// of it before goes at the next run, one mounted below a root is a
    /// hole, and another drive opened has nothing walked again.
    #[test]
    fn an_encrypted_volume_is_read_by_no_index() {
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        run(&f, &h, &Always);
        assert_eq!(kept.texts.lock().len(), 2);
        let with = |at: PathBuf| {
            let keeper = Arc::new(crate::sealed::Keeper::new(f.root.join("no cache")));
            keeper.stand_in_at([(at, "a-drive".to_owned())]);
            Scope {
                roots: f.scope.roots.clone(),
                hidden: f.scope.hidden,
                max_bytes: f.scope.max_bytes,
                left_out: Arc::clone(&f.scope.left_out),
                privacy: f.scope.privacy.clone().with_volumes(keeper),
            }
        };
        let made_of = |scope: &Scope| scope_fingerprint(scope, &f.fields, &[]);
        assert_eq!(made_of(&with("/elsewhere".into())), made_of(&f.scope));
        let below = with(f.root.join("sub"));
        assert_ne!(made_of(&below), made_of(&f.scope));
        let run_in = |scope: &Scope| {
            h.run(&Run {
                scope,
                fields: &f.fields,
                slot: &f.slot,
                pace: &Always,
                cancel: &CancelToken::new(),
                names: None,
                only: None,
            });
        };
        run_in(&below);
        assert_eq!(kept.texts.lock().len(), 1, "what the volume held goes");
        assert!(h.status(&f.root).holes.contains(&Hole {
            path: f.root.join("sub"),
            why: Why::Private
        }));
        run_in(&with(f.root.clone()));
        assert!(kept.texts.lock().is_empty(), "all of it");
        assert_eq!(h.status(&f.root).proof, Proof::NotCovered(Why::Private));
    }

    #[test]
    fn a_root_private_or_left_out_is_one_hole_and_nothing_of_it_is_read() {
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        run(&f, &h, &Always);
        assert_eq!(kept.texts.lock().len(), 2);
        // The root made private: nothing in it read, what was let go of.
        let private = Scope {
            privacy: Privacy::folders([f.root.clone()]),
            roots: f.scope.roots.clone(),
            left_out: Arc::clone(&f.scope.left_out),
            ..f.scope
        };
        let reads = f.reads.load(Ordering::SeqCst);
        let summary = h.run(&Run {
            scope: &private,
            fields: &f.fields,
            slot: &f.slot,
            pace: &Always,
            cancel: &CancelToken::new(),
            names: None,
            only: None,
        });
        assert!(summary.whole);
        assert_eq!(f.reads.load(Ordering::SeqCst), reads, "nothing read");
        assert!(kept.texts.lock().is_empty(), "what it held let go of");
        // Not covered, and why: all of it left out.
        assert_eq!(h.status(&f.root).proof, Proof::NotCovered(Why::Private));
        let status = h.status(&f.root);
        assert_eq!(
            status.holes,
            [Hole {
                path: f.root.clone(),
                why: Why::Private
            }]
        );
        // A marker on the root: left out alike.
        std::fs::write(f.root.join(".nomedia"), "").unwrap();
        run(&f, &h, &Always);
        assert_eq!(f.reads.load(Ordering::SeqCst), reads, "nothing read");
        assert_eq!(
            h.status(&f.root).holes,
            [Hole {
                path: f.root.clone(),
                why: Why::Excluded
            }]
        );
    }

    /// Holds what it is handed until told it lost it.
    struct Losing {
        index: Arc<Index>,
        lost: std::sync::atomic::AtomicBool,
    }
    impl Indexer for Losing {
        fn id(&self) -> &'static str {
            "losing"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn wants(&self, name: &OsStr, size: u64) -> bool {
            self.index.wants(name, size)
        }
        fn index(
            &self,
            root: &Path,
            batch: &[Harvested],
            cancel: &CancelToken,
        ) -> anyhow::Result<()> {
            self.index.index(root, batch, cancel)
        }
        fn forget(&self, root: &Path, paths: &[PathBuf]) {
            self.index.forget(root, paths);
        }
        fn holds(&self, _: &Path) -> bool {
            !self.lost.load(Ordering::SeqCst)
        }
    }

    /// Counts the times it is asked whether it holds what it was handed.
    struct Asked {
        index: Arc<Index>,
        asked: AtomicUsize,
    }
    impl Indexer for Asked {
        fn id(&self) -> &'static str {
            "asked"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn wants(&self, name: &OsStr, size: u64) -> bool {
            self.index.wants(name, size)
        }
        fn index(
            &self,
            root: &Path,
            batch: &[Harvested],
            cancel: &CancelToken,
        ) -> anyhow::Result<()> {
            self.index.index(root, batch, cancel)
        }
        fn forget(&self, root: &Path, paths: &[PathBuf]) {
            self.index.forget(root, paths);
        }
        fn holds(&self, _: &Path) -> bool {
            self.asked.fetch_add(1, Ordering::SeqCst);
            true
        }
    }

    /// Every index is asked as a run starts whether it holds what it was
    /// handed, even where the run reads every file anyway (an index came
    /// since): one that does not empties itself as it answers.
    #[test]
    fn every_index_is_asked_whether_it_holds() {
        let f = fixture();
        let first = Arc::new(Index::default());
        let h = harvest(&first);
        let asked = Arc::new(Asked {
            index: Arc::new(Index::default()),
            asked: AtomicUsize::new(0),
        });
        h.register("asked", Arc::clone(&asked) as Arc<dyn Indexer>);
        run(&f, &h, &Always);
        assert_eq!(asked.asked.load(Ordering::SeqCst), 1);
        h.register("third", Arc::new(Index::default()) as Arc<dyn Indexer>);
        run(&f, &h, &Always);
        assert_eq!(asked.asked.load(Ordering::SeqCst), 2);
        run(&f, &h, &Always);
        assert_eq!(asked.asked.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn an_index_that_came_since_or_lost_what_it_held_is_handed_every_file() {
        let f = fixture();
        let first = Arc::new(Index::default());
        let h = harvest(&first);
        run(&f, &h, &Always);
        assert_eq!(first.texts.lock().len(), 2);
        // Another index comes: handed every file, read for it alone; the
        // first is handed nothing again, and keeps its proof meanwhile.
        let second = Arc::new(Losing {
            index: Arc::new(Index::default()),
            lost: std::sync::atomic::AtomicBool::new(false),
        });
        h.register("second", Arc::clone(&second) as Arc<dyn Indexer>);
        let first_batches = first.batches.load(Ordering::SeqCst);
        let reads = f.reads.load(Ordering::SeqCst);
        run(&f, &h, &Never);
        let status = h.status(&f.root);
        assert!(status.proof.answers());
        assert!(status.holds_all("kept"));
        assert!(!status.holds_all("losing"));
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(second.index.texts.lock().len(), 2);
        assert_eq!(first.batches.load(Ordering::SeqCst), first_batches);
        // Its texts from the fields' memory: only the read that fails is
        // tried again, as every run tries it.
        assert_eq!(f.reads.load(Ordering::SeqCst), reads + 1);
        assert!(h.status(&f.root).holds_all("losing"));
        // Nothing new: nothing read.
        let batches = second.index.batches.load(Ordering::SeqCst);
        run(&f, &h, &Always);
        assert_eq!(second.index.batches.load(Ordering::SeqCst), batches);
        // It lost what it held (damaged, deleted): handed every file again,
        // as one that came, the first nothing; the root proves nothing for
        // it until then, and still does for the first.
        second.index.texts.lock().clear();
        second.lost.store(true, Ordering::SeqCst);
        run(&f, &h, &Never);
        assert!(h.covering("kept", &f.root).unwrap().1.proof.answers());
        assert!(!h.covering("losing", &f.root).unwrap().1.proof.answers());
        let first_batches = first.batches.load(Ordering::SeqCst);
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(second.index.texts.lock().len(), 2);
        assert_eq!(first.batches.load(Ordering::SeqCst), first_batches);
        second.lost.store(false, Ordering::SeqCst);
        assert!(h.covering("losing", &f.root).unwrap().1.proof.answers());
    }

    /// Reads until `0` says to stop, then ends the run.
    struct Until(Box<dyn Fn() -> bool + Send + Sync>);
    impl Pace for Until {
        fn may_read(&self) -> Result<(), Paused> {
            if (self.0)() {
                Err(Paused::NoIdleSignal)
            } else {
                Ok(())
            }
        }
    }

    /// An index catching up whose run a pause ends goes on, at the next
    /// run, after the last file it made durable: what it was handed is
    /// not handed again, nor anything to the index that holds them all.
    #[test]
    fn an_index_catching_up_goes_on_where_its_run_ended() {
        let f = fixture();
        for n in 0..100 {
            std::fs::write(f.root.join(format!("many {n:03}.txt")), "many").unwrap();
        }
        let first = Arc::new(Index::default());
        let h = harvest(&first);
        assert!(run(&f, &h, &Always).whole);
        let held = first.handed.load(Ordering::SeqCst);
        let second = Arc::new(Losing {
            index: Arc::new(Index::default()),
            lost: std::sync::atomic::AtomicBool::new(false),
        });
        h.register("second", Arc::clone(&second) as Arc<dyn Indexer>);
        // One batch, then the run ends.
        let index = Arc::clone(&second.index);
        let once = Until(Box::new(move || index.handed.load(Ordering::SeqCst) > 0));
        assert!(!run(&f, &h, &once).whole);
        let handed = second.index.handed.load(Ordering::SeqCst);
        assert!(handed > 0 && handed < 102, "{handed}");
        assert!(!h.status(&f.root).holds_all("losing"));
        // Read back as the record keeps it.
        let h = {
            let again = harvest(&first);
            again.register("second", Arc::clone(&second) as Arc<dyn Indexer>);
            again
        };
        assert!(run(&f, &h, &Always).whole);
        // A hundred, the notes and the plan, each handed once.
        assert_eq!(second.index.texts.lock().len(), 102);
        assert_eq!(second.index.handed.load(Ordering::SeqCst), 102);
        assert_eq!(first.handed.load(Ordering::SeqCst), held);
        assert!(h.status(&f.root).holds_all("losing"));
    }

    /// An index of names: asks no key, wants every file, keeps the paths
    /// it is handed and what was read of each.
    #[derive(Default)]
    struct Names {
        handed: Mutex<BTreeMap<PathBuf, usize>>,
    }
    impl Indexer for Names {
        fn id(&self) -> &'static str {
            "names"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[]
        }
        fn wants(&self, _: &OsStr, _: u64) -> bool {
            true
        }
        fn index(&self, _: &Path, batch: &[Harvested], _: &CancelToken) -> anyhow::Result<()> {
            let mut handed = self.handed.lock();
            for h in batch {
                handed.insert(h.path.clone(), h.fields.len());
            }
            Ok(())
        }
        fn forget(&self, _: &Path, paths: &[PathBuf]) {
            let mut handed = self.handed.lock();
            for path in paths {
                handed.remove(path);
            }
        }
    }

    /// An index of names asks no key: every file it wants is handed to it
    /// unopened, those too large or unreadable for the others too; the
    /// others are handed only what was read for them, and alone it has no
    /// file read.
    #[test]
    fn an_index_of_names_is_handed_its_files_unread() {
        let f = fixture();
        let names = Arc::new(Names::default());
        let h = Harvest::gated(Arc::default());
        h.register("names", Arc::clone(&names) as Arc<dyn Indexer>);
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(f.reads.load(Ordering::SeqCst), 0);
        let all = |root: &Path| {
            [
                "broken.txt",
                NOTES,
                "large.txt",
                "sub/deeper/plan.md",
                "sub/photo.jpg",
            ]
            .map(|rel| root.join(rel))
        };
        let handed: Vec<PathBuf> = names.handed.lock().keys().cloned().collect();
        assert_eq!(handed, all(&f.root));
        assert!(names.handed.lock().values().all(|read| *read == 0));

        // Beside an index of contents, on a root of its own: that one is
        // handed what was read, the names index every file still.
        let f = fixture();
        let names = Arc::new(Names::default());
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        h.register("names", Arc::clone(&names) as Arc<dyn Indexer>);
        assert!(run(&f, &h, &Always).whole);
        let read: Vec<PathBuf> = kept.texts.lock().keys().cloned().collect();
        assert_eq!(
            read,
            [f.root.join(NOTES), f.root.join("sub/deeper/plan.md")]
        );
        let handed: Vec<PathBuf> = names.handed.lock().keys().cloned().collect();
        assert_eq!(handed, all(&f.root));
        // The notes, the plan and the one that fails: the picture and the
        // file too large never opened.
        assert_eq!(f.reads.load(Ordering::SeqCst), 3);
    }

    /// An index of names slow to say what it wants: a file costs it
    /// `SLOW` (as a file read by a helper costs a process).
    struct Slow;
    const SLOW: Duration = Duration::from_millis(30);
    impl Indexer for Slow {
        fn id(&self) -> &'static str {
            "slow"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[]
        }
        fn wants(&self, _: &OsStr, _: u64) -> bool {
            std::thread::sleep(SLOW);
            true
        }
        fn index(&self, _: &Path, _: &[Harvested], _: &CancelToken) -> anyhow::Result<()> {
            Ok(())
        }
        fn forget(&self, _: &Path, _: &[PathBuf]) {}
    }

    /// Counts how often it is asked.
    #[derive(Default)]
    struct Counting(AtomicUsize);
    impl Pace for Counting {
        fn may_read(&self) -> Result<(), Paused> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    /// A batch of slow files ends once it has read for `BATCH_TIME`, far
    /// fewer than its count: the pace is asked again within it, as an
    /// input in the meantime must be seen.
    #[test]
    fn a_batch_of_slow_files_ends_in_its_time() {
        let f = fixture();
        for n in 0..15 {
            std::fs::write(f.root.join(format!("more {n}.txt")), "more").unwrap();
        }
        let h = Harvest::gated(Arc::default());
        h.register("slow", Arc::new(Slow) as Arc<dyn Indexer>);
        let pace = Counting::default();
        assert!(run(&f, &h, &pace).whole);
        // Twenty files at 30 ms, 600 ms: three batches at least, where
        // their count alone (64) makes one.
        assert!(pace.0.load(Ordering::SeqCst) >= 3);
    }

    /// Takes what it is handed, but makes it durable only while `keeps`.
    struct Unsaved {
        index: Arc<Index>,
        keeps: std::sync::atomic::AtomicBool,
        asked: AtomicUsize,
    }
    impl Indexer for Unsaved {
        fn id(&self) -> &'static str {
            "unsaved"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn wants(&self, name: &OsStr, size: u64) -> bool {
            self.index.wants(name, size)
        }
        fn index(
            &self,
            root: &Path,
            batch: &[Harvested],
            cancel: &CancelToken,
        ) -> anyhow::Result<()> {
            self.index.index(root, batch, cancel)
        }
        fn forget(&self, root: &Path, paths: &[PathBuf]) {
            self.index.forget(root, paths);
        }
        fn checkpoint(&self, _: &Path) -> anyhow::Result<()> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            anyhow::ensure!(self.keeps.load(Ordering::SeqCst), "no room on the disk");
            Ok(())
        }
    }

    #[test]
    fn what_an_index_could_not_keep_is_read_again_and_the_run_not_whole() {
        let f = fixture();
        let unsaved = Arc::new(Unsaved {
            index: Arc::new(Index::default()),
            keeps: std::sync::atomic::AtomicBool::new(false),
            asked: AtomicUsize::new(0),
        });
        let h = Harvest::gated(Arc::default());
        h.register("test", Arc::clone(&unsaved) as Arc<dyn Indexer>);
        let summary = run(&f, &h, &Always);
        assert!(unsaved.asked.load(Ordering::SeqCst) >= 1);
        assert!(!summary.whole, "{summary:?}");
        let status = h.status(&f.root);
        assert!(!status.proof.proves(), "{status:?}");
        // Not said read: the next run hands them again, and proves the root
        // once they are kept.
        let batches = unsaved.index.batches.load(Ordering::SeqCst);
        unsaved.keeps.store(true, Ordering::SeqCst);
        let summary = run(&f, &h, &Always);
        assert!(summary.whole, "{summary:?}");
        assert!(unsaved.index.batches.load(Ordering::SeqCst) > batches);
        assert_eq!(unsaved.index.texts.lock().len(), 2);
        assert!(matches!(h.status(&f.root).proof, Proof::Checked { .. }));
        // Nothing handed: nothing to make durable, nothing asked.
        let asked = unsaved.asked.load(Ordering::SeqCst);
        run(&f, &h, &Always);
        assert_eq!(unsaved.asked.load(Ordering::SeqCst), asked);
    }

    /// Refuses the batches it is handed while `refuses`; has no room left
    /// while `full`.
    struct Picky {
        index: Arc<Index>,
        refuses: std::sync::atomic::AtomicBool,
        full: std::sync::atomic::AtomicBool,
    }
    impl Indexer for Picky {
        fn id(&self) -> &'static str {
            "picky"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn wants(&self, name: &OsStr, size: u64) -> bool {
            self.index.wants(name, size)
        }
        fn index(
            &self,
            root: &Path,
            batch: &[Harvested],
            cancel: &CancelToken,
        ) -> anyhow::Result<()> {
            anyhow::ensure!(!self.refuses.load(Ordering::SeqCst), "no room on the disk");
            self.index.index(root, batch, cancel)
        }
        fn forget(&self, root: &Path, paths: &[PathBuf]) {
            self.index.forget(root, paths);
        }
        fn room_left(&self) -> u64 {
            if self.full.load(Ordering::SeqCst) {
                0
            } else {
                u64::MAX
            }
        }
    }

    #[test]
    fn a_batch_refused_or_an_index_full_never_proves_the_root() {
        use std::sync::atomic::AtomicBool;
        let f = fixture();
        let picky = Arc::new(Picky {
            index: Arc::new(Index::default()),
            refuses: AtomicBool::new(true),
            full: AtomicBool::new(false),
        });
        let h = Harvest::gated(Arc::default());
        h.register("test", Arc::clone(&picky) as Arc<dyn Indexer>);
        // Refused: not proved, read again at the next run.
        let summary = run(&f, &h, &Always);
        assert!(!summary.whole);
        assert!(!h.status(&f.root).proof.proves());
        picky.refuses.store(false, Ordering::SeqCst);
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(picky.index.texts.lock().len(), 2);
        let status = h.status(&f.root);
        assert!(matches!(status.proof, Proof::Checked { .. }) && !status.full);
        // Full: a new file is not read, counted unread, and the root proved
        // only as of its last whole run.
        std::fs::write(f.root.join("new.txt"), "new words").unwrap();
        picky.full.store(true, Ordering::SeqCst);
        assert!(!run(&f, &h, &Always).whole);
        let status = h.status(&f.root);
        assert!(status.full);
        assert!(matches!(status.proof, Proof::AsOf { .. }), "{status:?}");
        // The two before (too large, a read that failed), and the new one.
        assert_eq!((status.read, status.unread), (2, 3));
        assert_eq!(picky.index.texts.lock().len(), 2);
        // Room again: read, proved.
        picky.full.store(false, Ordering::SeqCst);
        assert!(run(&f, &h, &Always).whole);
        let status = h.status(&f.root);
        assert!(!status.full && matches!(status.proof, Proof::Checked { .. }));
        assert_eq!(picky.index.texts.lock().len(), 3);
    }

    /// Reads at once, and forgets the root the `at`th time it is asked.
    struct Forgets<'a> {
        harvest: &'a Harvest,
        f: &'a Fixture,
        at: usize,
        asked: AtomicUsize,
    }
    impl Pace for Forgets<'_> {
        fn may_read(&self) -> Result<(), Paused> {
            if self.asked.fetch_add(1, Ordering::SeqCst) + 1 == self.at {
                self.harvest.forget_root(&self.f.root, &self.f.slot);
            }
            Ok(())
        }
    }

    #[test]
    fn a_root_forgotten_during_its_run_keeps_nothing_the_run_read() {
        let f = fixture();
        // More than a batch.
        for i in 0..(BATCH_FILES + 6) {
            std::fs::write(f.root.join(format!("n{i:03}.txt")), format!("note {i}")).unwrap();
        }
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        // Forgotten after its first batch.
        let pace = Forgets {
            harvest: &h,
            f: &f,
            at: 2,
            asked: AtomicUsize::new(0),
        };
        let summary = run(&f, &h, &pace);
        assert_eq!(pace.asked.load(Ordering::SeqCst), 2, "no batch after");
        assert!(!summary.whole);
        assert!(
            Record::load(&f.slot, &root_key(&f.root).unwrap()).is_none(),
            "no record"
        );
        assert!(kept.texts.lock().is_empty(), "what it was handed forgotten");
        assert!(kept.ended.lock().is_empty(), "the index not told to write");
        assert_eq!(h.status(&f.root).proof, Proof::NotCovered(Why::Unread));
        // Read again whole at the next run.
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(kept.texts.lock().len(), BATCH_FILES + 6 + 2);
        // Forgotten by another Skwir (its count on disk): this run keeps
        // nothing, and its root is no longer proved.
        let other = Harvest::gated(Arc::default());
        let pace = Forgets {
            harvest: &other,
            f: &f,
            at: 1,
            asked: AtomicUsize::new(0),
        };
        std::fs::write(f.root.join("late.txt"), "late").unwrap();
        assert!(!run(&f, &h, &pace).whole);
        assert!(Record::load(&f.slot, &root_key(&f.root).unwrap()).is_none());
        assert_eq!(h.status(&f.root).proof, Proof::NotCovered(Why::Unread));
        // A root it did not know is not made one of its own by a forget.
        assert!(other.covering("kept", &f.root).is_none());
    }

    #[test]
    fn a_file_trashed_then_put_back_the_same_is_read_again() {
        use crate::op::Change;
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        run(&f, &h, &Always);
        let notes = f.root.join(NOTES);
        let away = f.root.parent().unwrap().join("trash-stand-in");
        std::fs::create_dir(&away).unwrap();
        // Trashed (a rename keeps its time), then put back by Undo.
        std::fs::rename(&notes, away.join("notes")).unwrap();
        h.observe(&[Change::Trash {
            path: notes.clone(),
        }]);
        assert!(!kept.texts.lock().contains_key(&notes));
        std::fs::rename(away.join("notes"), &notes).unwrap();
        h.observe(&[Change::Restore {
            path: notes.clone(),
        }]);
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(kept.texts.lock()[&notes], "a summer note");
        // A folder moved out and back alike.
        let sub = f.root.join("sub");
        std::fs::rename(&sub, away.join("sub")).unwrap();
        h.observe(&[Change::Move {
            from: sub.clone(),
            to: away.join("sub"),
        }]);
        std::fs::rename(away.join("sub"), &sub).unwrap();
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(kept.texts.lock()[&sub.join("deeper/plan.md")], "the plan");
    }

    #[test]
    fn a_file_or_folder_renamed_by_a_plan_is_not_read_again() {
        use crate::op::Change;
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        run(&f, &h, &Always);
        let reads = f.reads.load(Ordering::SeqCst);
        let batches = kept.batches.load(Ordering::SeqCst);
        let (notes, renamed) = (f.root.join(NOTES), f.root.join("été.txt"));
        let (sub, moved) = (f.root.join("sub"), f.root.join("ailleurs"));
        std::fs::rename(&notes, &renamed).unwrap();
        std::fs::rename(&sub, &moved).unwrap();
        h.observe(&[
            Change::Rename {
                from: notes,
                to: renamed.clone(),
            },
            Change::Move {
                from: sub,
                to: moved.clone(),
            },
        ]);
        assert!(run(&f, &h, &Always).whole);
        // Only the read that fails each run.
        assert_eq!(f.reads.load(Ordering::SeqCst), reads + 1);
        assert_eq!(kept.batches.load(Ordering::SeqCst), batches);
        let texts = kept.texts.lock().clone();
        assert_eq!(texts[&renamed], "a summer note");
        assert_eq!(texts[&moved.join("deeper/plan.md")], "the plan");
        assert_eq!(texts.len(), 2);
    }

    /// What Skwir's plans changed is done to the record in the order they
    /// did: a file trashed, its folder renamed, then the file put back the
    /// same into the folder's new name (from outside the root: nothing
    /// told) is read again, its text gone from the indexes with the trash.
    #[test]
    fn what_plans_changed_is_done_to_the_record_in_order() {
        use crate::op::Change;
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        assert!(run(&f, &h, &Always).whole);
        let plan = f.root.join("sub/deeper/plan.md");
        let away = f.root.parent().unwrap().join("trash-stand-in");
        std::fs::create_dir(&away).unwrap();
        std::fs::rename(&plan, away.join("plan.md")).unwrap();
        h.observe(&[Change::Trash { path: plan }]);
        let (sub, dir) = (f.root.join("sub"), f.root.join("dir"));
        std::fs::rename(&sub, &dir).unwrap();
        h.observe(&[Change::Rename {
            from: sub,
            to: dir.clone(),
        }]);
        let back = dir.join("deeper/plan.md");
        std::fs::rename(away.join("plan.md"), &back).unwrap();
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(
            kept.texts.lock().get(&back).cloned(),
            Some("the plan".to_owned())
        );
    }

    /// Two files of one size and time that took each other's names (a
    /// swap) are both read again: neither keeps the other's text.
    #[test]
    fn files_swapped_by_a_plan_are_read_again() {
        use crate::op::Change;
        let f = fixture();
        let (a, b) = (f.root.join("a.txt"), f.root.join("b.txt"));
        std::fs::write(&a, "first").unwrap();
        std::fs::write(&b, "other").unwrap();
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        for path in [&a, &b] {
            let file = std::fs::File::options().write(true).open(path).unwrap();
            file.set_modified(at).unwrap();
        }
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(kept.texts.lock()[&a], "first");
        let between = f.root.join("between");
        std::fs::rename(&a, &between).unwrap();
        std::fs::rename(&b, &a).unwrap();
        std::fs::rename(&between, &b).unwrap();
        h.observe(&[Change::Swap {
            a: a.clone(),
            b: b.clone(),
        }]);
        assert!(run(&f, &h, &Always).whole);
        let texts = kept.texts.lock();
        assert_eq!(texts[&a], "other");
        assert_eq!(texts[&b], "first");
    }

    /// An index of its own whose room is a count of files, each file it is
    /// handed taking one.
    struct Roomy {
        index: Arc<Index>,
        room: std::sync::atomic::AtomicU64,
    }
    impl Indexer for Roomy {
        fn id(&self) -> &'static str {
            "roomy"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn wants(&self, name: &OsStr, size: u64) -> bool {
            self.index.wants(name, size)
        }
        fn index(
            &self,
            root: &Path,
            batch: &[Harvested],
            cancel: &CancelToken,
        ) -> anyhow::Result<()> {
            let taken = batch.len() as u64;
            let before = self.room.load(Ordering::SeqCst);
            self.room
                .store(before.saturating_sub(taken), Ordering::SeqCst);
            self.index.index(root, batch, cancel)
        }
        fn forget(&self, root: &Path, paths: &[PathBuf]) {
            self.index.forget(root, paths);
        }
        fn rename(&self, root: &Path, from: &Path, to: &Path) {
            self.index.rename(root, from, to);
        }
        fn follows_renames(&self) -> bool {
            true
        }
        fn room_left(&self) -> u64 {
            self.room.load(Ordering::SeqCst)
        }
    }

    /// An index past its room while another has room leaves the run there:
    /// it is handed nothing more and holds every file no more (nothing
    /// proved for it), while the other reads on and proves its root; once
    /// room is made, it is handed what it missed, and the other nothing.
    #[test]
    fn an_index_past_its_room_among_others_is_handed_nothing_until_room_is_made() {
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        let roomy = Arc::new(Roomy {
            index: Arc::new(Index::default()),
            room: std::sync::atomic::AtomicU64::new(u64::MAX),
        });
        h.register("roomy", Arc::clone(&roomy) as Arc<dyn Indexer>);
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(roomy.index.texts.lock().len(), 2);
        assert!(h.covering("roomy", &f.root).unwrap().1.proof.proves());
        // Room for two batches of what came since.
        let count = BATCH_FILES * 4;
        many(&f, count, "many");
        roomy.room.store(BATCH_FILES as u64 * 2, Ordering::SeqCst);
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(kept.texts.lock().len(), 2 + count);
        let held = roomy.index.texts.lock().len();
        assert!(held < 2 + count, "{held}");
        assert!(h.covering("kept", &f.root).unwrap().1.proof.proves());
        assert!(!h.covering("roomy", &f.root).unwrap().1.proof.proves());
        assert!(!h.status(&f.root).full);
        // Still none: handed nothing.
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(roomy.index.texts.lock().len(), held);
        // Room made: handed what it missed alone.
        let batches = kept.batches.load(Ordering::SeqCst);
        roomy.room.store(u64::MAX, Ordering::SeqCst);
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(roomy.index.texts.lock().len(), 2 + count);
        assert_eq!(kept.batches.load(Ordering::SeqCst), batches);
        assert!(h.covering("roomy", &f.root).unwrap().1.proof.proves());
    }

    /// A file read before that grows past what is read (or whose read now
    /// fails): what an index of its contents held of it goes, so no search
    /// finds in it what it may no longer hold, and the record says it not
    /// read.
    #[test]
    fn what_cannot_be_read_now_is_let_go_of_by_the_indexes_of_contents() {
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        assert!(run(&f, &h, &Always).whole);
        let notes = f.root.join(NOTES);
        assert!(kept.texts.lock().contains_key(&notes));
        std::fs::write(&notes, "a summer note ".repeat(100)).unwrap();
        assert!(run(&f, &h, &Always).whole);
        assert!(!kept.texts.lock().contains_key(&notes));
        assert_eq!(h.status(&f.root).unread_below(&notes), 1);
    }

    /// A rename past the changes kept between two runs: what was read of
    /// the file at its old name is not said read of a file of the same
    /// size and time put there since, nor lost at its new name.
    #[test]
    fn a_rename_past_what_is_kept_leaves_nothing_said_read_at_its_old_name() {
        use crate::op::Change;
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        assert!(run(&f, &h, &Always).whole);
        // Renames of files the record does not hold, as many as are kept.
        let many: Vec<Change> = (0..TOLD_KEPT)
            .map(|n| Change::Rename {
                from: f.root.join(format!("x{n}")),
                to: f.root.join(format!("y{n}")),
            })
            .collect();
        h.observe(&many);
        let notes = f.root.join(NOTES);
        let at = std::fs::metadata(&notes).unwrap().modified().unwrap();
        let renamed = f.root.join("renamed.txt");
        std::fs::rename(&notes, &renamed).unwrap();
        h.observe(&[Change::Rename {
            from: notes.clone(),
            to: renamed.clone(),
        }]);
        std::fs::write(&notes, "a winter note").unwrap();
        let file = std::fs::File::options().write(true).open(&notes).unwrap();
        file.set_modified(at).unwrap();
        drop(file);
        assert!(run(&f, &h, &Always).whole);
        let texts = kept.texts.lock();
        assert_eq!(texts.get(&notes).cloned(), Some("a winter note".to_owned()));
        assert_eq!(texts[&renamed], "a summer note");
    }

    /// What plans changed, taken by a run that ended before it wrote its
    /// record (its pace ended it before the walk), is done to the record by
    /// the next: a file trashed then put back the same is read again.
    #[test]
    fn what_plans_changed_outlives_a_run_that_wrote_no_record() {
        use crate::op::Change;
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        assert!(run(&f, &h, &Always).whole);
        let notes = f.root.join(NOTES);
        let away = f.root.parent().unwrap().join("trash-stand-in");
        std::fs::create_dir(&away).unwrap();
        std::fs::rename(&notes, away.join("notes")).unwrap();
        h.observe(&[Change::Trash {
            path: notes.clone(),
        }]);
        assert!(!run(&f, &h, &Never).whole);
        std::fs::rename(away.join("notes"), &notes).unwrap();
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(
            kept.texts.lock().get(&notes).cloned(),
            Some("a summer note".to_owned())
        );
    }

    /// An index off (unregistered) while a plan renamed a file, then on
    /// again before any run: never told the rename, it is handed the file
    /// at its new name and lets go of the old.
    #[test]
    fn a_rename_an_index_was_not_told_is_read_again() {
        use crate::op::Change;
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        assert!(run(&f, &h, &Always).whole);
        h.unregister_owner("test");
        let (notes, renamed) = (f.root.join(NOTES), f.root.join("renamed.txt"));
        std::fs::rename(&notes, &renamed).unwrap();
        h.observe(&[Change::Rename {
            from: notes.clone(),
            to: renamed.clone(),
        }]);
        h.register("test", Arc::clone(&kept) as Arc<dyn Indexer>);
        assert!(run(&f, &h, &Always).whole);
        let texts = kept.texts.lock();
        assert!(!texts.contains_key(&notes));
        assert_eq!(
            texts.get(&renamed).cloned(),
            Some("a summer note".to_owned())
        );
    }

    /// An index absent from a run (its plugin off) while a plan renamed a
    /// file and another went unseen: back, handed every file, it keeps
    /// nothing at either old name.
    #[test]
    fn an_index_absent_from_a_run_keeps_nothing_that_went_meanwhile() {
        use crate::op::Change;
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        let other = Arc::new(Index::default());
        let follows = || Arc::new(Follows(Arc::clone(&other))) as Arc<dyn Indexer>;
        h.register("other", follows());
        assert!(run(&f, &h, &Always).whole);
        h.unregister_owner("other");
        let (notes, renamed) = (f.root.join(NOTES), f.root.join("renamed.txt"));
        std::fs::rename(&notes, &renamed).unwrap();
        h.observe(&[Change::Rename {
            from: notes.clone(),
            to: renamed.clone(),
        }]);
        let plan = f.root.join("sub/deeper/plan.md");
        std::fs::remove_file(&plan).unwrap();
        assert!(run(&f, &h, &Always).whole);
        h.register("other", follows());
        assert!(run(&f, &h, &Always).whole);
        let texts = other.texts.lock();
        assert!(!texts.contains_key(&notes));
        assert!(!texts.contains_key(&plan));
        assert_eq!(
            texts.get(&renamed).cloned(),
            Some("a summer note".to_owned())
        );
    }

    /// Past what is kept in order, a change's paths are kept to read again,
    /// one below another in it; past as many paths, the deepest stand for
    /// their folders, up to the root's own. Changes kept again come before
    /// those told since.
    #[test]
    fn changes_past_what_is_kept_stand_for_their_folders() {
        let path = |path: &str| PathBuf::from(path);
        let none = || ToldTo::from(Vec::new());
        let mut plans = Plans::default();
        for n in 0..TOLD_KEPT {
            plans.forgot(path(&format!("gone {n}")), none());
        }
        plans.moved(path("a/b"), path("a/c"), none());
        assert_eq!(plans.in_order.len(), TOLD_KEPT);
        assert_eq!(plans.beyond, BTreeSet::from([path("a/b"), path("a/c")]));
        plans.forgot(path("a/b/d"), none());
        assert_eq!(plans.beyond.len(), 2);
        plans.forgot(path("a"), none());
        assert_eq!(plans.beyond, BTreeSet::from([path("a")]));
        for n in 0..=TOLD_KEPT {
            plans.forgot(path(&format!("big/{n}")), none());
        }
        assert_eq!(plans.beyond, BTreeSet::from([path("a"), path("big")]));
        for n in 0..=TOLD_KEPT {
            plans.forgot(path(&format!("f{n}/x")), none());
        }
        assert_eq!(plans.beyond, BTreeSet::from([path("")]));
        // Kept again, then what was told since: in their order.
        let mut first = Plans::default();
        first.forgot(path("x"), none());
        let mut since = Plans::default();
        since.moved(path("x"), path("y"), none());
        first.then(since);
        assert!(matches!(
            first.in_order.as_slice(),
            [Planned::Forgot { path: x, .. }, Planned::Moved { from, to, .. }]
                if x == &path("x") && from == &path("x") && to == &path("y")
        ));
    }

    /// Answers `then` once asked `after` times, `first` before.
    struct Says {
        first: Result<(), Paused>,
        then: Result<(), Paused>,
        after: usize,
        asked: AtomicUsize,
    }
    impl Pace for Says {
        fn may_read(&self) -> Result<(), Paused> {
            if self.asked.fetch_add(1, Ordering::SeqCst) < self.after {
                self.first
            } else {
                self.then
            }
        }
    }

    #[test]
    fn a_run_waits_for_its_pace_before_walking_and_ends_as_it_says_behind_another() {
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        // The user at work: nothing walked nor read until they leave it.
        let pace = Says {
            first: Err(Paused::Input),
            then: Ok(()),
            after: 2,
            asked: AtomicUsize::new(0),
        };
        assert!(run(&f, &h, &pace).whole);
        assert!(pace.asked.load(Ordering::SeqCst) > 2);
        assert_eq!(kept.texts.lock().len(), 2);
        // Another Skwir's run holds the user's lock: a run whose pace ends
        // (a window took over) ends at once, nothing walked.
        let folder = f.slot.folder("harvest");
        let theirs = std::fs::File::create(folder.join("run.lock")).unwrap();
        theirs.lock().unwrap();
        std::fs::write(f.root.join("new.txt"), "new words").unwrap();
        let reads = f.reads.load(Ordering::SeqCst);
        let ends = Says {
            first: Err(Paused::Off),
            then: Err(Paused::Off),
            after: 0,
            asked: AtomicUsize::new(0),
        };
        let summary = run(&f, &h, &ends);
        assert_eq!(summary.ended_by, Some(Paused::Off));
        assert!(!summary.whole);
        assert_eq!(f.reads.load(Ordering::SeqCst), reads);
        // Let go of: it runs.
        drop(theirs);
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(kept.texts.lock().len(), 3);
    }

    /// Answers `keys::TEXT` of a file from its bytes, whole; for a name
    /// holding "stream", hands `piece` instead, `times` over (blank where
    /// the name says so), as a reader of a text file to its end does.
    struct Streams {
        piece: String,
        times: usize,
        /// Pieces handed, but blank ones.
        handed: Arc<AtomicUsize>,
        /// Set once that many pieces were handed.
        tell: Option<(usize, Arc<std::sync::atomic::AtomicBool>)>,
    }
    impl FieldProvider for Streams {
        fn id(&self) -> &'static str {
            "streams"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn accepts(&self, _: &str, _: &OsStr) -> bool {
            true
        }
        fn read(&self, _: &str, path: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            Ok(crate::fields::text_of([std::fs::read_to_string(path)?]))
        }
        fn stream_held(
            &self,
            _: &[&str],
            _: &str,
            held: &Arc<Held>,
            text: &mut dyn FnMut(&str),
            cancel: &CancelToken,
        ) -> Option<Vec<anyhow::Result<Option<Value>>>> {
            let name = held.path().to_string_lossy().into_owned();
            if !name.contains("stream") {
                return None;
            }
            let blank = name.contains("blank");
            let piece = if blank { " \n" } else { self.piece.as_str() };
            let mut len = 0;
            for _ in 0..self.times {
                if cancel.is_cancelled() {
                    return Some(vec![Err(anyhow::anyhow!("cancelled"))]);
                }
                text(piece);
                len += piece.len() as u64;
                if blank {
                    continue;
                }
                let handed = self.handed.fetch_add(1, Ordering::SeqCst) + 1;
                if let Some((at, told)) = &self.tell
                    && handed == *at
                {
                    told.store(true, Ordering::SeqCst);
                }
            }
            Some(vec![Ok((!blank).then_some(Value::UInt(len)))])
        }
    }

    /// Joins what it is handed of a text, its first KiB, and counts it.
    struct Joined {
        text: String,
        len: u64,
    }
    impl TextSink for Joined {
        fn piece(&mut self, text: &str) {
            self.len += text.len() as u64;
            if self.text.len() < 1024 {
                self.text.push_str(text);
            }
        }
        fn finish(self: Box<Self>) -> Arc<dyn Any + Send + Sync> {
            Arc::new((self.text, self.len))
        }
    }

    /// What a file was handed as: its text whole, what its sink made of
    /// it, and whether its text was among its fields.
    type Handed = (Option<String>, Option<(String, u64)>, bool);

    /// Takes every text piece by piece where its reader hands it so.
    #[derive(Default)]
    struct Sinks {
        handed: Mutex<BTreeMap<PathBuf, Handed>>,
    }
    impl Indexer for Sinks {
        fn id(&self) -> &'static str {
            "sinks"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn wants(&self, name: &OsStr, _: u64) -> bool {
            !name.to_string_lossy().ends_with(".jpg")
        }
        fn text_sink(&self) -> Option<Box<dyn TextSink>> {
            Some(Box::new(Joined {
                text: String::new(),
                len: 0,
            }))
        }
        fn index(&self, _: &Path, batch: &[Harvested], _: &CancelToken) -> anyhow::Result<()> {
            let mut handed = self.handed.lock();
            for h in batch {
                let whole = h.get(keys::TEXT).and_then(Value::as_str).map(str::to_owned);
                let made = h
                    .streamed("sinks")
                    .and_then(|made| made.downcast_ref::<(String, u64)>())
                    .cloned();
                let among = h.fields.iter().any(|(key, _)| *key == keys::TEXT);
                handed.insert(h.path.clone(), (whole, made, among));
            }
            Ok(())
        }
        fn forget(&self, _: &Path, _: &[PathBuf]) {}
    }

    /// `fixture`'s, its text read by `streams`, with a file it hands as a
    /// stream and one it hands blank.
    fn streaming(streams: Streams) -> Fixture {
        let mut f = fixture();
        std::fs::write(f.root.join("streamed.txt"), "on disk").unwrap();
        std::fs::write(f.root.join("blank stream.txt"), "on disk").unwrap();
        f.fields = Fields::default();
        f.fields.register("test", Arc::new(streams));
        f
    }

    #[test]
    fn a_text_read_as_a_stream_is_handed_as_its_sinks_made_it() {
        let f = streaming(Streams {
            piece: "a streamed text; ".into(),
            times: 3,
            handed: Arc::default(),
            tell: None,
        });
        let sinks = Arc::new(Sinks::default());
        let h = Harvest::gated(Arc::default());
        h.register("test", Arc::clone(&sinks) as Arc<dyn Indexer>);
        assert!(run(&f, &h, &Always).whole);
        let handed = sinks.handed.lock().clone();
        let streamed = "a streamed text; ".repeat(3);
        let len = streamed.len() as u64;
        assert_eq!(
            handed[&f.root.join("streamed.txt")],
            (None, Some((streamed, len)), false)
        );
        // Blank: no text, as a whole read says; what was handed let go of.
        assert_eq!(handed[&f.root.join("blank stream.txt")], (None, None, true));
        // Answered whole by its reader: handed whole.
        assert_eq!(
            handed[&f.root.join(NOTES)],
            (Some("a summer note".into()), None, true)
        );

        // Beside an index that takes its text whole, it is read as a
        // stream still, once: that index is handed its text as the field
        // holds it. A root of their own, which neither was handed.
        let f = streaming(Streams {
            piece: "a streamed text; ".into(),
            times: 3,
            handed: Arc::default(),
            tell: None,
        });
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        h.register("other", Arc::clone(&sinks) as Arc<dyn Indexer>);
        sinks.handed.lock().clear();
        assert!(run(&f, &h, &Always).whole);
        let streamed = "a streamed text; ".repeat(3);
        assert_eq!(
            sinks.handed.lock()[&f.root.join("streamed.txt")],
            (Some(streamed.clone()), Some((streamed.clone(), len)), true)
        );
        assert_eq!(kept.texts.lock()[&f.root.join("streamed.txt")], streamed);
    }

    /// An index that takes its text whole, beside one that takes it piece
    /// by piece, is handed the first `TEXT_MAX` of the stream, cut at a
    /// character's boundary as the field cuts a text (TX-2).
    #[test]
    fn an_index_taking_text_whole_is_handed_what_the_field_holds_of_a_stream() {
        let piece = "€".repeat(1 << 19);
        let f = streaming(Streams {
            piece: piece.clone(),
            times: 3,
            handed: Arc::default(),
            tell: None,
        });
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        let sinks = Arc::new(Sinks::default());
        h.register("other", Arc::clone(&sinks) as Arc<dyn Indexer>);
        assert!(run(&f, &h, &Always).whole);
        let whole = crate::fields::text_of([piece.repeat(3)]).unwrap();
        let whole = whole.as_str().unwrap();
        assert!(whole.len() <= crate::fields::TEXT_MAX && whole.len() > (2 << 20) - 3);
        let path = f.root.join("streamed.txt");
        assert_eq!(kept.texts.lock()[&path], whole);
        let made = sinks.handed.lock()[&path].1.clone().unwrap();
        assert_eq!(made.1, 3 * piece.len() as u64);
    }

    /// Characters of mixed widths across pieces: the field's end falls
    /// within a "€" of the third piece, and the fourth, which begins with
    /// an "l" that would fit, adds nothing (R2T-4).
    #[test]
    fn what_an_index_taking_text_whole_is_handed_ends_where_the_field_ends() {
        let piece = format!("l{}", "€".repeat(1 << 18));
        let f = streaming(Streams {
            piece: piece.clone(),
            times: 4,
            handed: Arc::default(),
            tell: None,
        });
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        let sinks = Arc::new(Sinks::default());
        h.register("other", Arc::clone(&sinks) as Arc<dyn Indexer>);
        assert!(run(&f, &h, &Always).whole);
        let whole = crate::fields::text_of([piece.repeat(4)]).unwrap();
        let kept = kept.texts.lock()[&f.root.join("streamed.txt")].clone();
        assert_eq!(kept.len(), (2 << 20) - 2);
        assert_eq!(kept, whole.as_str().unwrap());
    }

    /// Ends the run once told to (a window took the harvest over).
    struct EndsWhenTold(Arc<std::sync::atomic::AtomicBool>);
    impl Pace for EndsWhenTold {
        fn may_read(&self) -> Result<(), Paused> {
            if self.0.load(Ordering::SeqCst) {
                Err(Paused::Off)
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn the_pace_is_asked_within_a_text_read_as_a_stream_and_may_end_the_run_there() {
        let told = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let handed = Arc::new(AtomicUsize::new(0));
        let mib = 1 << 20;
        let f = streaming(Streams {
            piece: "w".repeat(mib),
            times: 70,
            handed: Arc::clone(&handed),
            tell: Some((33, Arc::clone(&told))),
        });
        let sinks = Arc::new(Sinks::default());
        let h = Harvest::gated(Arc::default());
        h.register("test", Arc::clone(&sinks) as Arc<dyn Indexer>);
        let summary = run(&f, &h, &EndsWhenTold(Arc::clone(&told)));
        assert_eq!(summary.ended_by, Some(Paused::Off));
        assert!(!summary.whole);
        // Asked at 32 MiB (going on), then at 64 (ended): read no further.
        let at = handed.load(Ordering::SeqCst);
        assert!((64..70).contains(&at), "{at}");
        let streamed = f.root.join("streamed.txt");
        assert!(!sinks.handed.lock().contains_key(&streamed));
        // What was read before it was handed; it is read again next time,
        // to its end.
        assert!(sinks.handed.lock().contains_key(&f.root.join("broken.txt")));
        told.store(false, Ordering::SeqCst);
        assert!(run(&f, &h, &EndsWhenTold(told)).whole);
        let made = sinks.handed.lock()[&streamed].1.clone();
        assert_eq!(made.map(|(_, len)| len), Some(70 * mib as u64));
    }

    /// Takes `harvest`'s indexer `owner` away the `at`th time it is asked.
    struct Withdraws<'a> {
        harvest: &'a Harvest,
        owner: &'static str,
        at: usize,
        asked: AtomicUsize,
    }
    impl Pace for Withdraws<'_> {
        fn may_read(&self) -> Result<(), Paused> {
            if self.asked.fetch_add(1, Ordering::SeqCst) + 1 == self.at {
                self.harvest.unregister_owner(self.owner);
            }
            Ok(())
        }
    }

    #[test]
    fn an_index_withdrawn_during_a_run_is_handed_nothing_more_and_everything_when_back() {
        let f = fixture();
        for i in 0..(BATCH_FILES + 6) {
            std::fs::write(f.root.join(format!("n{i:03}.txt")), format!("note {i}")).unwrap();
        }
        let first = Arc::new(Index::default());
        let h = harvest(&first);
        let second = Arc::new(Losing {
            index: Arc::new(Index::default()),
            lost: std::sync::atomic::AtomicBool::new(false),
        });
        h.register("second", Arc::clone(&second) as Arc<dyn Indexer>);
        // Withdrawn after the first batch (asked before the walk, then
        // before each batch).
        let pace = Withdraws {
            harvest: &h,
            owner: "second",
            at: 3,
            asked: AtomicUsize::new(0),
        };
        assert!(!run(&f, &h, &pace).whole);
        let all = BATCH_FILES + 6 + 2;
        assert_eq!(first.texts.lock().len(), all);
        let handed = second.index.texts.lock().len();
        assert!(handed > 0 && handed < all, "{handed}");
        // Back: handed every file.
        h.register("second", Arc::clone(&second) as Arc<dyn Indexer>);
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(second.index.texts.lock().len(), all);
    }

    #[test]
    fn a_check_proves_its_root_for_a_while_then_is_as_of_then() {
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        assert!(h.roots().is_empty());
        run(&f, &h, &Always);
        assert_eq!(h.roots(), std::slice::from_ref(&f.root));
        assert!(matches!(h.status(&f.root).proof, Proof::Checked { .. }));
        let inside = f.root.join("sub");
        assert!(h.covering("kept", &inside).unwrap().1.proof.proves());
        // Past its time: as of its check, which a search walks.
        h.proves_for(Duration::ZERO);
        std::thread::sleep(Duration::from_millis(10));
        assert!(matches!(h.status(&f.root).proof, Proof::AsOf { .. }));
        assert!(!h.covering("kept", &inside).unwrap().1.proof.proves());
    }

    /// A names index following every root, its journal answering what it
    /// is given in turn, saying which mark it was asked from.
    struct Following {
        answers: Arc<Mutex<Vec<crate::names::Since>>>,
        asked: Arc<Mutex<Vec<Option<String>>>>,
        /// Whether its barrier holds (`Session::sync`).
        syncs: Arc<std::sync::atomic::AtomicBool>,
    }
    struct Session(
        Arc<Mutex<Vec<crate::names::Since>>>,
        Arc<Mutex<Vec<Option<String>>>>,
        Arc<std::sync::atomic::AtomicBool>,
    );
    impl crate::names::Session for Session {
        fn sync(&mut self) -> Option<crate::coverage::Coverage> {
            let live = Proof::Live {
                since: SystemTime::now(),
            };
            self.2
                .load(Ordering::SeqCst)
                .then(|| crate::coverage::Coverage {
                    names: live,
                    attrs: live,
                    holes: Vec::new(),
                })
        }
        fn query(
            &mut self,
            _: &crate::names::Query,
            _: &mut dyn FnMut(Vec<PathBuf>) -> bool,
        ) -> Option<crate::names::Answer> {
            None
        }
        fn changes(&mut self, since: Option<&crate::names::Mark>) -> Option<crate::names::Since> {
            self.1.lock().push(since.map(|m| m.token.clone()));
            let mut answers = self.0.lock();
            (!answers.is_empty()).then(|| answers.remove(0))
        }
    }
    impl crate::names::NameIndex for Following {
        fn id(&self) -> &'static str {
            "following"
        }
        fn by(&self) -> crate::words::Words {
            crate::words::Words::as_written("following")
        }
        fn syncs(&self) -> bool {
            true
        }
        fn open(&self, _: &Path, _: &CancelToken) -> Option<crate::names::Opened> {
            None
        }
        fn follow(&self, _: &Path, _: &CancelToken) -> Option<crate::names::Opened> {
            Some(crate::names::Opened {
                coverage: crate::coverage::Coverage::as_of(None),
                session: Box::new(Session(
                    Arc::clone(&self.answers),
                    Arc::clone(&self.asked),
                    Arc::clone(&self.syncs),
                )),
            })
        }
    }

    #[test]
    fn a_root_whose_journal_tells_every_change_is_read_from_it_not_walked() {
        use crate::names::{Change, Journal, Mark, Noted, Since};
        let f = fixture();
        let real = crate::os_path::canonical(&f.root).unwrap();
        let answers = Arc::new(Mutex::new(Vec::new()));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let syncs = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let names = crate::names::NameIndexes::gated(Arc::default());
        names.register(
            "test",
            Arc::new(Following {
                answers: Arc::clone(&answers),
                asked: Arc::clone(&asked),
                syncs: Arc::clone(&syncs),
            }),
        );
        let journal = |token: &str, complete: bool, changes: Vec<Change>| {
            Since::Journal(Journal {
                changes,
                mark: Mark {
                    by: "following".into(),
                    token: token.into(),
                },
                names: complete,
                attrs: complete,
                holes: Vec::new(),
            })
        };
        let noted = |rel: &str, kind: EntryKind| Noted {
            path: real.join(rel),
            kind,
            id: None,
        };
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        let go = |h: &Harvest| {
            h.run(&Run {
                scope: &f.scope,
                fields: &f.fields,
                slot: &f.slot,
                pace: &Always,
                cancel: &CancelToken::new(),
                names: Some(&names),
                only: None,
            })
        };
        // A folder the journal will say nothing of.
        std::fs::create_dir(f.root.join("quiet")).unwrap();
        std::fs::write(f.root.join("quiet/kept.txt"), "kept").unwrap();
        // The first run walks, from a mark taken before.
        answers.lock().push(journal("t0", true, Vec::new()));
        assert!(go(&h).whole);
        assert_eq!(kept.texts.lock().len(), 3);
        // Changes the journal tells, and one it does not (it would, were it
        // a journal: the run reading it shows it walked nothing else).
        std::fs::write(f.root.join(NOTES), "a winter note").unwrap();
        std::fs::write(f.root.join("sub/new.txt"), "new words").unwrap();
        std::fs::remove_file(f.root.join("sub/deeper/plan.md")).unwrap();
        std::fs::create_dir(f.root.join("fresh")).unwrap();
        std::fs::write(f.root.join("fresh/inside.txt"), "made since").unwrap();
        std::fs::write(f.root.join("quiet/untold.txt"), "never told").unwrap();
        answers.lock().push(journal(
            "t1",
            true,
            vec![
                Change::Changed(noted(NOTES, EntryKind::File)),
                Change::Added(noted("sub/new.txt", EntryKind::File)),
                Change::Removed(noted("sub/deeper/plan.md", EntryKind::File)),
                Change::Added(noted("fresh", EntryKind::Directory)),
            ],
        ));
        let reads = f.reads.load(Ordering::SeqCst);
        assert!(go(&h).whole);
        let texts = kept.texts.lock().clone();
        assert_eq!(texts[&f.root.join(NOTES)], "a winter note");
        assert_eq!(texts[&f.root.join("sub/new.txt")], "new words");
        assert_eq!(texts[&f.root.join("fresh/inside.txt")], "made since");
        assert!(!texts.contains_key(&f.root.join("sub/deeper/plan.md")));
        assert!(
            !texts.contains_key(&f.root.join("quiet/untold.txt")),
            "not walked"
        );
        // Three read, and the one that fails at each run.
        assert_eq!(f.reads.load(Ordering::SeqCst), reads + 4);
        assert!(matches!(h.status(&f.root).proof, Proof::Checked { .. }));
        assert_eq!(*asked.lock(), [None, Some("t0".to_owned())]);
        // A marker made in a folder: left out, what it held let go of.
        std::fs::write(f.root.join("sub/.nomedia"), "").unwrap();
        answers.lock().push(journal(
            "t2",
            true,
            vec![Change::Added(noted("sub/.nomedia", EntryKind::File))],
        ));
        assert!(go(&h).whole);
        assert!(!kept.texts.lock().contains_key(&f.root.join("sub/new.txt")));
        assert!(
            h.status(&f.root)
                .holes
                .iter()
                .any(|hole| hole.path == f.root.join("sub") && hole.why == Why::Excluded)
        );
        // Gone again: walked whole, as it was left out.
        std::fs::remove_file(f.root.join("sub/.nomedia")).unwrap();
        answers.lock().push(journal(
            "t3",
            true,
            vec![Change::Removed(noted("sub/.nomedia", EntryKind::File))],
        ));
        assert!(go(&h).whole);
        assert_eq!(kept.texts.lock()[&f.root.join("sub/new.txt")], "new words");
        // Its barrier failing: walked, what it did not tell read; no mark
        // asked from.
        syncs.store(false, Ordering::SeqCst);
        std::fs::write(f.root.join("quiet/unsynced.txt"), "unsynced").unwrap();
        answers.lock().push(journal("t3b", true, Vec::new()));
        assert!(go(&h).whole);
        assert!(
            kept.texts
                .lock()
                .contains_key(&f.root.join("quiet/unsynced.txt"))
        );
        assert_eq!(asked.lock().last(), Some(&None));
        syncs.store(true, Ordering::SeqCst);
        // A journal that is not every change: walked, what it did not tell
        // read at last; the next asks from the mark taken then.
        answers.lock().push(journal("t4", false, Vec::new()));
        assert!(go(&h).whole);
        assert!(
            kept.texts
                .lock()
                .contains_key(&f.root.join("quiet/untold.txt"))
        );
        // The scope changed since: walked, the mark not asked from.
        answers.lock().push(journal("t5", true, Vec::new()));
        let hidden = Scope {
            hidden: true,
            roots: f.scope.roots.clone(),
            left_out: Arc::clone(&f.scope.left_out),
            privacy: Privacy::folders([f.root.join("private")]),
            ..f.scope
        };
        assert!(
            h.run(&Run {
                scope: &hidden,
                fields: &f.fields,
                slot: &f.slot,
                pace: &Always,
                cancel: &CancelToken::new(),
                names: Some(&names),
                only: None,
            })
            .whole
        );
        assert!(
            kept.texts
                .lock()
                .contains_key(&f.root.join(".hidden/secret.txt"))
        );
        assert_eq!(asked.lock().last(), Some(&None));
    }

    #[test]
    fn roots_asked_by_others_are_kept_by_owner_and_withdrawn_with_it() {
        let h = Harvest::gated(Arc::default());
        let drive = |path: &str| (PathBuf::from(path), format!("uuid-{path}"));
        h.ask_roots(
            "skwird",
            vec![drive("/media/STICK"), drive("/media/CARD")],
            Vec::new(),
            Vec::new(),
        );
        h.ask_roots("other", vec![drive("/media/STICK")], Vec::new(), Vec::new());
        assert_eq!(
            h.asked_roots(),
            [PathBuf::from("/media/STICK"), PathBuf::from("/media/CARD")]
        );
        // Asked again: in place of what it asked before.
        h.ask_roots("skwird", vec![drive("/media/CARD")], Vec::new(), Vec::new());
        assert_eq!(
            h.asked_roots(),
            [PathBuf::from("/media/STICK"), PathBuf::from("/media/CARD")]
        );
        h.unregister_owner("other");
        assert_eq!(h.asked_roots(), [PathBuf::from("/media/CARD")]);
        h.ask_roots("skwird", Vec::new(), Vec::new(), Vec::new());
        assert!(h.asked_roots().is_empty());
    }

    #[test]
    fn a_record_is_read_back_as_it_was_written_and_refused_when_damaged() {
        let mut record = Record::default();
        record.files.insert(
            PathBuf::from("a/l'été.txt"),
            Kept {
                version: (12, 34),
                state: State::Read,
                fell_back: true,
            },
        );
        record.files.insert(
            PathBuf::from("big.bin"),
            Kept {
                version: (1 << 40, 5),
                state: State::TooLarge,
                fell_back: false,
            },
        );
        record.checked = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000));
        record.holes.push(Hole {
            path: PathBuf::from("/x/denied"),
            why: Why::Failed(13),
        });
        record.full = true;
        record.mark = Some(crate::names::Mark {
            by: "following".into(),
            token: "t7".into(),
        });
        let bytes = record.encode();
        let back = Record::decode(&bytes).unwrap();
        assert_eq!(back.checked, record.checked);
        assert_eq!(back.holes, record.holes);
        assert_eq!(back.files.len(), 2);
        assert_eq!(back.files[Path::new("big.bin")].state, State::TooLarge);
        assert!(back.files[Path::new("a/l'été.txt")].fell_back);
        assert!(!back.files[Path::new("big.bin")].fell_back);
        assert!(back.full);
        assert_eq!(back.mark, record.mark);
        // Read back: full, and what was not read counted where it is.
        let status = back.status_as_of(Path::new("/x"));
        assert!(status.full);
        assert_eq!(status.unread_below(Path::new("/x")), 1);
        assert_eq!(status.unread_below(Path::new("/x/big.bin")), 1);
        assert_eq!(status.unread_below(Path::new("/x/a")), 0);
        assert_eq!(status.unread_below(Path::new("/y")), 0);
        assert!(Record::decode(&bytes[..bytes.len() - 1]).is_none());
        let mut other = bytes.clone();
        other[7] = b'Z';
        assert!(Record::decode(&other).is_none());
        // The layout before says no file declined: read back so, written
        // whole at the next save; a byte saying one is damage there.
        let mut before = bytes.clone();
        before[..8].copy_from_slice(MAGIC_APPENDED);
        assert!(Record::decode(&before).is_none());
        record.files.insert(
            PathBuf::from("a/l'été.txt"),
            Kept {
                version: (12, 34),
                state: State::Read,
                fell_back: false,
            },
        );
        let mut before = record.encode();
        before[..8].copy_from_slice(MAGIC_APPENDED);
        let back = Record::decode(&before).unwrap();
        assert_eq!(back.files.len(), 2);
        assert!(back.files.values().all(|kept| !kept.fell_back));
        assert!(back.disk.is_none());
    }

    /// A cache slot of the test's own, and a record of `n` files read
    /// kept in it whole.
    fn kept_record(n: usize) -> (tempfile::TempDir, CacheSlot, Record) {
        let tmp = tempfile::tempdir().unwrap();
        let slot = crate::cache::Cache::new(tmp.path().join("cache")).namespace("harvest");
        let mut record = Record {
            root: Some(KeptFor {
                path: PathBuf::from("/x"),
                asked_by: None,
                volume: None,
            }),
            ..Record::default()
        };
        for i in 0..n {
            record.files.insert(
                PathBuf::from(format!("d{}/f{i:06}.txt", i % 13)),
                Kept {
                    version: (i as u64, 7),
                    state: State::Read,
                    fell_back: false,
                },
            );
        }
        let wrote = record.save(&slot, KEY);
        assert_eq!(
            wrote,
            std::fs::metadata(Record::file(&slot, KEY)).unwrap().len()
        );
        (tmp, slot, record)
    }

    const KEY: &str = "0123456789abcdef0123456789abcdef";

    /// Whether two records say the same.
    fn same(a: &Record, b: &Record) -> bool {
        let (mut x, mut y) = (Vec::new(), Vec::new());
        a.put_head(&mut x);
        b.put_head(&mut y);
        x == y
            && a.files.len() == b.files.len()
            && a.files.iter().zip(b.files.iter()).all(|((p, k), (q, l))| {
                p == q && k.version == l.version && k.state == l.state && k.fell_back == l.fell_back
            })
            && a.counts() == b.counts()
    }

    /// A save appends what changed since the record was read or written,
    /// the head where it changed, and it is read back as it stands.
    #[test]
    fn a_record_appends_what_changed_and_is_read_back_as_it_stands() {
        let (_tmp, slot, mut record) = kept_record(1_000);
        let whole = std::fs::metadata(Record::file(&slot, KEY)).unwrap().len();
        record.files.insert(
            PathBuf::from("new/l'été.txt"),
            Kept {
                version: (3, 4),
                state: State::Read,
                fell_back: true,
            },
        );
        record.files.remove(Path::new("d1/f000001.txt"));
        record.files.insert(
            PathBuf::from("d2/f000002.txt"),
            Kept {
                version: (2, 9),
                state: State::Failed,
                fell_back: false,
            },
        );
        let wrote = record.save(&slot, KEY);
        assert!(wrote > 0 && wrote < whole / 10, "{wrote} of {whole}");
        let back = Record::load(&slot, KEY).unwrap();
        assert!(same(&back, &record));
        // The head alone: appended with nothing else.
        record
            .catching
            .push(("names".into(), PathBuf::from("d5/f000500.txt")));
        assert!(record.save(&slot, KEY) < whole / 10);
        let back = Record::load(&slot, KEY).unwrap();
        assert_eq!(back.catching, record.catching);
        assert!(same(&back, &record));
        // Nothing changed: nothing written.
        assert_eq!(record.save(&slot, KEY), 0);
        // Read back, it appends after what it read.
        let mut again = Record::load(&slot, KEY).unwrap();
        again.files.remove(Path::new("d3/f000003.txt"));
        assert!(again.save(&slot, KEY) < whole / 10);
        let back = Record::load(&slot, KEY).unwrap();
        assert!(same(&back, &again));
        assert_eq!(back.files.len(), 999);
    }

    /// What a run writes of its record over a first run stays linear in
    /// its files: a save every 64 files writes about four times the record
    /// in all, where writing it whole each time wrote it some n / 128
    /// times.
    #[test]
    fn what_a_run_writes_of_its_record_stays_linear() {
        let (_tmp, slot, mut record) = kept_record(0);
        let mut wrote = 0;
        let mut whole_each_time = 0;
        for batch in 0..200 {
            for i in 0..BATCH_FILES {
                record.files.insert(
                    PathBuf::from(format!("b{batch:03}/f{i:03}.txt")),
                    Kept {
                        version: (i as u64, 7),
                        state: State::Read,
                        fell_back: false,
                    },
                );
            }
            wrote += record.save(&slot, KEY);
            whole_each_time += record.encode().len() as u64;
        }
        let last = std::fs::metadata(Record::file(&slot, KEY)).unwrap().len();
        assert!(wrote <= 4 * last, "{wrote} written for a record of {last}");
        assert!(
            wrote * 20 < whole_each_time,
            "{wrote} against {whole_each_time}"
        );
        let back = Record::load(&slot, KEY).unwrap();
        assert!(same(&back, &record));
        assert_eq!(back.files.len(), 200 * BATCH_FILES);
    }

    /// A save cut off while appending: what came before it stands, and the
    /// next save writes the record whole.
    #[test]
    fn a_record_cut_off_while_appending_is_read_up_to_its_last_whole_change() {
        let (_tmp, slot, mut record) = kept_record(500);
        let file = Record::file(&slot, KEY);
        record.files.remove(Path::new("d0/f000000.txt"));
        record.save(&slot, KEY);
        let before = std::fs::read(&file).unwrap();
        record.files.remove(Path::new("d1/f000001.txt"));
        record.save(&slot, KEY);
        let after = std::fs::read(&file).unwrap();
        // The second change cut short, then damaged.
        std::fs::write(&file, &after[..after.len() - 3]).unwrap();
        let back = Record::load(&slot, KEY).unwrap();
        assert_eq!(back.files.len(), 499);
        assert!(back.files.contains_key(Path::new("d1/f000001.txt")));
        let mut damaged = after.clone();
        let last = damaged.len() - 12;
        damaged[last] ^= 1;
        std::fs::write(&file, &damaged).unwrap();
        let mut back = Record::load(&slot, KEY).unwrap();
        assert_eq!(back.files.len(), 499);
        // Saved again: whole, as it stands.
        back.files.remove(Path::new("d2/f000002.txt"));
        let wrote = back.save(&slot, KEY);
        assert!(wrote as usize > before.len() / 2);
        let again = Record::load(&slot, KEY).unwrap();
        assert!(same(&again, &back));
        assert_eq!(again.files.len(), 498);
    }

    /// A record whose file another wrote since it was read is written
    /// whole, never appended to what it no longer is.
    #[test]
    fn a_record_another_wrote_since_is_written_whole() {
        let (_tmp, slot, _record) = kept_record(300);
        let mut a = Record::load(&slot, KEY).unwrap();
        let mut b = Record::load(&slot, KEY).unwrap();
        a.files.remove(Path::new("d0/f000000.txt"));
        a.save(&slot, KEY);
        b.files.remove(Path::new("d1/f000001.txt"));
        let wrote = b.save(&slot, KEY);
        assert!(wrote > 1_000, "{wrote}");
        let back = Record::load(&slot, KEY).unwrap();
        assert!(same(&back, &b));
        assert!(back.files.contains_key(Path::new("d0/f000000.txt")));
    }

    /// Changed in most of its files, cleared, or said of another root, a
    /// record is written whole: its root read from its head alone stays
    /// what it says.
    #[test]
    fn a_record_changed_whole_or_of_another_root_is_written_whole() {
        let (_tmp, slot, mut record) = kept_record(400);
        let whole = std::fs::metadata(Record::file(&slot, KEY)).unwrap().len();
        assert_eq!(record.files.mark_stale(|_, _| true), 400);
        assert!(record.files.changed.is_none());
        assert_eq!(record.save(&slot, KEY), whole);
        assert!(same(&Record::load(&slot, KEY).unwrap(), &record));
        record.files.clear();
        assert!(record.save(&slot, KEY) < whole);
        assert_eq!(Record::load(&slot, KEY).unwrap().files.len(), 0);
        let other = KeptFor {
            path: PathBuf::from("/media/clé"),
            asked_by: Some("skwird".into()),
            volume: Some("0A1B-2C3D".into()),
        };
        record.root = Some(other.clone());
        let wrote = record.save(&slot, KEY);
        assert_eq!(
            wrote,
            std::fs::metadata(Record::file(&slot, KEY)).unwrap().len()
        );
        assert_eq!(Record::root_of(&Record::file(&slot, KEY)), Ok(Some(other)));
    }

    /// A record says when its root was last walked and what its files were
    /// read with; one of a layout before says neither: the next run walks,
    /// and reads every file again.
    #[test]
    fn a_record_says_when_its_root_was_last_walked_and_what_read_its_files() {
        let mut record = Record {
            walked: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
            full: true,
            providers: Some(vec![("bytes".into(), 3), ("pages".into(), 1)]),
            root: Some(KeptFor {
                path: PathBuf::from("/media/clé"),
                asked_by: Some("skwird".into()),
                volume: Some("0A1B-2C3D".into()),
            }),
            ..Record::default()
        };
        record.indexers.push("kept".into());
        record
            .catching
            .push(("names".into(), PathBuf::from("Été/l'an.txt")));
        let bytes = record.encode();
        let back = Record::decode(&bytes).unwrap();
        assert_eq!(back.walked, record.walked);
        assert_eq!(back.providers, record.providers);
        assert_eq!(back.root, record.root);
        assert_eq!(back.catching, record.catching);
        // What root it is of, read from its head alone.
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("record");
        std::fs::write(&file, &bytes).unwrap();
        assert_eq!(Record::root_of(&file), Ok(record.root.clone()));
        // As the layouts before wrote it, of no file: no root (its mark
        // after the magic), then no providers (their mark before the count
        // of files), then no time either.
        record.root = None;
        record.providers = None;
        record.catching.clear();
        // Layout 7: no indexes catching up (their count before the files').
        let bytes = {
            let bytes = record.encode();
            let end = bytes.len() - 8;
            [&bytes[..end - 8], &bytes[end..]].concat()
        };
        let rooted = [MAGIC_ROOTED.as_slice(), &bytes[8..]].concat();
        let back = Record::decode(&rooted).unwrap();
        assert!(back.catching.is_empty());
        assert_eq!(back.walked, record.walked);
        let end = bytes.len() - 8;
        let provided = [MAGIC_PROVIDED.as_slice(), &bytes[9..]].concat();
        let back = Record::decode(&provided).unwrap();
        assert_eq!(back.root, None);
        assert_eq!(back.walked, record.walked);
        std::fs::write(&file, &provided).unwrap();
        assert_eq!(Record::root_of(&file), Ok(None));
        let walked = [MAGIC_WALKED.as_slice(), &bytes[9..end - 1], &bytes[end..]].concat();
        let back = Record::decode(&walked).unwrap();
        assert_eq!(back.walked, record.walked);
        assert_eq!(back.providers, None);
        let mut full = [MAGIC_FULL.as_slice(), &bytes[9..end - 9], &bytes[end..]].concat();
        let back = Record::decode(&full).unwrap();
        assert_eq!(back.walked, None);
        assert!(back.full);
        assert_eq!(back.indexers, ["kept"]);
        full[7] = b'Z';
        assert!(Record::decode(&full).is_none());
        std::fs::write(&file, &full).unwrap();
        assert_eq!(Record::root_of(&file), Err(()));
    }

    /// A provider that answers nothing, of `keys`, whose version can move.
    struct Silent(
        &'static [&'static str],
        &'static str,
        Arc<std::sync::atomic::AtomicU32>,
    );
    impl FieldProvider for Silent {
        fn id(&self) -> &'static str {
            self.1
        }
        fn version(&self) -> u32 {
            self.2.load(Ordering::SeqCst)
        }
        fn keys(&self) -> &'static [&'static str] {
            self.0
        }
        fn accepts(&self, _: &str, _: &OsStr) -> bool {
            false
        }
        fn read(&self, _: &str, _: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            Ok(None)
        }
    }

    /// A reader of text whose version can move: of the names ending in
    /// `suffix`, or of every name as the fallback.
    struct Reader {
        id: &'static str,
        suffix: Option<&'static str>,
        version: Arc<std::sync::atomic::AtomicU32>,
    }
    impl Reader {
        fn of(
            id: &'static str,
            suffix: Option<&'static str>,
        ) -> (Arc<Self>, Arc<std::sync::atomic::AtomicU32>) {
            let version = Arc::new(std::sync::atomic::AtomicU32::new(1));
            let reader = Reader {
                id,
                suffix,
                version: Arc::clone(&version),
            };
            (Arc::new(reader), version)
        }
    }
    impl FieldProvider for Reader {
        fn id(&self) -> &'static str {
            self.id
        }
        fn version(&self) -> u32 {
            self.version.load(Ordering::SeqCst)
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn accepts(&self, _: &str, name: &OsStr) -> bool {
            self.suffix
                .is_none_or(|suffix| name.to_string_lossy().ends_with(suffix))
        }
        fn fallback(&self, _: &str) -> bool {
            self.suffix.is_none()
        }
        fn read(&self, _: &str, path: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            anyhow::ensure!(
                !path.to_string_lossy().contains("broken"),
                "a read that fails"
            );
            Ok(crate::fields::text_of([std::fs::read_to_string(path)?]))
        }
    }

    /// A reader of `.pdb` names that declines what is no Palm book.
    struct Palm;
    impl FieldProvider for Palm {
        fn id(&self) -> &'static str {
            "palm"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn accepts(&self, _: &str, name: &OsStr) -> bool {
            name.to_string_lossy().ends_with(".pdb")
        }
        fn read(&self, _: &str, path: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            let bytes = std::fs::read(path)?;
            anyhow::ensure!(bytes.starts_with(b"PALM"), crate::fields::NotMine);
            Ok(crate::fields::text_of([String::from_utf8_lossy(
                &bytes[4..],
            )
            .into_owned()]))
        }
    }

    /// A file its reader declined, which the fallback answered, is read
    /// again once the fallback answers in another version; one its reader
    /// read is not.
    #[test]
    fn a_file_its_reader_declined_is_read_again_when_its_fallback_moves() {
        let f = fixture();
        f.fields.unregister_owner("test");
        f.fields.register("palm", Arc::new(Palm));
        let (all, all_version) = Reader::of("all", None);
        f.fields.register("all", all);
        let protein = f.root.join("protéine «1».pdb");
        std::fs::write(&protein, "ATOM 1 N").unwrap();
        let book = f.root.join("livre d'été.pdb");
        std::fs::write(&book, "PALMa summer book").unwrap();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        assert!(run(&f, &h, &Always).whole);
        assert_eq!(kept.texts.lock()[&protein], "ATOM 1 N");
        assert_eq!(kept.texts.lock()[&book], "a summer book");
        kept.texts.lock().clear();
        all_version.store(2, Ordering::SeqCst);
        assert!(run(&f, &h, &Always).whole);
        let texts = kept.texts.lock();
        assert_eq!(texts.get(&protein).map(String::as_str), Some("ATOM 1 N"));
        assert!(!texts.contains_key(&book));
    }

    /// A provider of what the indexes ask answering in another version,
    /// or come or gone since: the files it answers are handed to them
    /// again, counted as not read until then, never every file; one of
    /// what they do not ask, or nothing moved, hands nothing.
    #[test]
    fn a_provider_answering_in_another_version_has_its_files_read_again() {
        let f = fixture();
        let notes = f.root.join(NOTES);
        let plan = f.root.join("sub/deeper/plan.md");
        // A reader of `.md` names first, every file's fallback after.
        f.fields.unregister_owner("test");
        let (md, md_version) = Reader::of("md", Some(".md"));
        f.fields.register("md", md);
        let (all, all_version) = Reader::of("all", None);
        f.fields.register("all", all);
        let other = Arc::new(std::sync::atomic::AtomicU32::new(1));
        f.fields.register(
            "other",
            Arc::new(Silent(&["test.other"], "elsewhere", Arc::clone(&other))),
        );
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        assert!(run(&f, &h, &Always).whole);
        let read: Vec<PathBuf> = kept.texts.lock().keys().cloned().collect();
        assert_eq!(read, [notes.as_path(), plan.as_path()]);
        let batches = kept.batches.load(Ordering::SeqCst);
        run(&f, &h, &Always);
        other.store(2, Ordering::SeqCst);
        run(&f, &h, &Always);
        assert_eq!(kept.batches.load(Ordering::SeqCst), batches);
        let unread = h.status(&f.root).unread;

        // The reader of `.md` in another version: its file alone, said
        // not read while a run that reads nothing ends, the rest proved.
        kept.texts.lock().clear();
        md_version.store(2, Ordering::SeqCst);
        run(&f, &h, &Never);
        let status = h.status(&f.root);
        assert_eq!(status.unread, unread + 1);
        assert_eq!(status.unread_files_below(&plan), [plan.as_path()]);
        assert!(status.proof.answers());
        assert!(run(&f, &h, &Always).whole);
        let read: Vec<PathBuf> = kept.texts.lock().keys().cloned().collect();
        assert_eq!(read, [plan.as_path()]);
        assert!(matches!(h.status(&f.root).proof, Proof::Checked { .. }));
        assert_eq!(h.status(&f.root).unread, unread);

        // The fallback in another version: what it answers, not the plan.
        kept.texts.lock().clear();
        all_version.store(2, Ordering::SeqCst);
        assert!(run(&f, &h, &Always).whole);
        let read: Vec<PathBuf> = kept.texts.lock().keys().cloned().collect();
        assert_eq!(read, [notes.as_path()]);

        // A reader of `.txt` names come: the notes it takes from the
        // fallback.
        kept.texts.lock().clear();
        let (txt, _) = Reader::of("txt", Some(".txt"));
        f.fields.register("txt", txt);
        assert!(run(&f, &h, &Always).whole);
        let read: Vec<PathBuf> = kept.texts.lock().keys().cloned().collect();
        assert_eq!(read, [notes.as_path()]);

        // The reader of `.md` gone: the plan, the fallback's now; the
        // notes, still the reader of `.txt`'s, kept.
        kept.texts.lock().clear();
        f.fields.unregister_owner("md");
        assert!(run(&f, &h, &Always).whole);
        let read: Vec<PathBuf> = kept.texts.lock().keys().cloned().collect();
        assert_eq!(read, [plan]);

        // Then nothing more.
        let batches = kept.batches.load(Ordering::SeqCst);
        run(&f, &h, &Always);
        assert_eq!(kept.batches.load(Ordering::SeqCst), batches);
    }

    /// A walk stands for a day by the wall clock; never walked, a clock
    /// gone back or a time ahead stands for none.
    #[test]
    fn a_walk_stands_within_a_day_and_never_from_ahead() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_hours(500_000);
        let hour = Duration::from_hours(1);
        assert!(walked_within(Some(now - hour), now, WALK_EVERY));
        assert!(walked_within(Some(now), now, WALK_EVERY));
        assert!(!walked_within(Some(now - 25 * hour), now, WALK_EVERY));
        assert!(!walked_within(Some(now - WALK_EVERY), now, WALK_EVERY));
        assert!(!walked_within(Some(now + hour), now, WALK_EVERY));
        assert!(!walked_within(None, now, WALK_EVERY));
    }

    /// An index whose version can change, and that keeps the roots a run
    /// tells it.
    struct Versioned {
        index: Arc<Index>,
        version: std::sync::atomic::AtomicU32,
        told: Mutex<Vec<InScope>>,
    }
    impl Indexer for Versioned {
        fn id(&self) -> &'static str {
            "kept"
        }
        fn version(&self) -> u32 {
            self.version.load(Ordering::SeqCst)
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn wants(&self, name: &OsStr, size: u64) -> bool {
            self.index.wants(name, size)
        }
        fn index(
            &self,
            root: &Path,
            batch: &[Harvested],
            cancel: &CancelToken,
        ) -> anyhow::Result<()> {
            self.index.index(root, batch, cancel)
        }
        fn forget(&self, root: &Path, paths: &[PathBuf]) {
            self.index.forget(root, paths);
        }
        fn roots(&self, scope: &InScope) {
            self.told.lock().push(scope.clone());
        }
    }

    /// The journal stands for a walk only within a day of the root's last
    /// walk, and while the indexes fed are the versions that walk fed; the
    /// next run after either walks.
    #[test]
    fn a_journal_stands_for_a_walk_within_a_day_and_for_the_same_indexes() {
        use crate::names::{Journal, Mark, Since};
        let f = fixture();
        let answers = Arc::new(Mutex::new(Vec::new()));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let names = crate::names::NameIndexes::gated(Arc::default());
        names.register(
            "test",
            Arc::new(Following {
                answers: Arc::clone(&answers),
                asked: Arc::clone(&asked),
                syncs: Arc::new(std::sync::atomic::AtomicBool::new(true)),
            }),
        );
        let told = |token: &str| {
            answers.lock().push(Since::Journal(Journal {
                changes: Vec::new(),
                mark: Mark {
                    by: "following".into(),
                    token: token.into(),
                },
                names: true,
                attrs: true,
                holes: Vec::new(),
            }));
        };
        let versioned = Arc::new(Versioned {
            index: Arc::new(Index::default()),
            version: std::sync::atomic::AtomicU32::new(1),
            told: Mutex::default(),
        });
        let h = Harvest::gated(Arc::default());
        h.register("test", Arc::clone(&versioned) as Arc<dyn Indexer>);
        let go = || {
            assert!(
                h.run(&Run {
                    scope: &f.scope,
                    fields: &f.fields,
                    slot: &f.slot,
                    pace: &Always,
                    cancel: &CancelToken::new(),
                    names: Some(&names),
                    only: None,
                })
                .whole
            );
        };
        let has = |rel: &str| versioned.index.texts.lock().contains_key(&f.root.join(rel));
        std::fs::create_dir(f.root.join("quiet")).unwrap();
        // The first run walks.
        told("t0");
        go();
        // What the journal does not tell is not read while it stands.
        std::fs::write(f.root.join("quiet/untold.txt"), "never told").unwrap();
        told("t1");
        go();
        assert_eq!(asked.lock().last(), Some(&Some("t0".to_owned())));
        assert!(!has("quiet/untold.txt"));
        // A day since the walk: walked, the mark not asked from.
        h.walks_every(Duration::ZERO);
        told("t2");
        go();
        assert_eq!(asked.lock().last(), Some(&None));
        assert!(has("quiet/untold.txt"));
        // Walked just now: the journal again.
        h.walks_every(WALK_EVERY);
        std::fs::write(f.root.join("quiet/again.txt"), "never told").unwrap();
        told("t3");
        go();
        assert_eq!(asked.lock().last(), Some(&Some("t2".to_owned())));
        assert!(!has("quiet/again.txt"));
        // An index of another version since: walked.
        versioned.version.store(2, Ordering::SeqCst);
        told("t4");
        go();
        assert_eq!(asked.lock().last(), Some(&None));
        assert!(has("quiet/again.txt"));
        // Each run told the indexes the roots in scope first.
        assert_eq!(versioned.told.lock().len(), 5);
        assert!(versioned.told.lock()[0].names(&f.root));
        assert!(!versioned.told.lock()[0].names(&f.root.join("quiet")));
    }

    /// Index Now on one root reads it alone, and tells the indexes the
    /// whole scope: what they keep for the others stays.
    #[test]
    fn a_run_of_one_root_reads_it_alone_and_tells_the_whole_scope() {
        let f = fixture();
        let other = f.root.with_file_name("Pictures");
        std::fs::create_dir(&other).unwrap();
        std::fs::write(other.join("caption.txt"), "a caption").unwrap();
        let versioned = Arc::new(Versioned {
            index: Arc::new(Index::default()),
            version: std::sync::atomic::AtomicU32::new(1),
            told: Mutex::default(),
        });
        let h = Harvest::gated(Arc::default());
        h.register("test", Arc::clone(&versioned) as Arc<dyn Indexer>);
        h.ask_roots(
            "skwird",
            vec![(f.root.with_file_name("STICK"), "uuid-stick".into())],
            Vec::new(),
            Vec::new(),
        );
        let scope = Scope {
            roots: vec![f.root.clone(), other.clone()],
            left_out: Arc::clone(&f.scope.left_out),
            privacy: Privacy::folders([f.root.join("private")]),
            ..f.scope
        };
        assert!(
            h.run(&Run {
                scope: &scope,
                fields: &f.fields,
                slot: &f.slot,
                pace: &Always,
                cancel: &CancelToken::new(),
                names: None,
                only: Some(&other),
            })
            .whole
        );
        let texts = versioned.index.texts.lock().clone();
        assert_eq!(
            texts.keys().collect::<Vec<_>>(),
            [&other.join("caption.txt")]
        );
        let told = versioned.told.lock();
        assert!(told[0].names(&f.root) && told[0].names(&other));
        // A drive asked, unplugged: in scope, said to be its owner's.
        let stick = f.root.with_file_name("STICK");
        assert!(told[0].names(&stick));
        assert_eq!(told[0].kept_for(&stick).asked_by.as_deref(), Some("skwird"));
        assert_eq!(told[0].kept_for(&other).asked_by, None);
    }

    /// What an index keeps for a root is let go of only where the root is
    /// known gone: out of scope, or another folder in its place; never
    /// where it cannot be stat-ed in scope, nor a drive's that its owner
    /// does not name while it is away.
    #[test]
    fn an_index_kept_for_a_root_is_let_go_of_only_where_the_root_is_known_gone() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a");
        let b = tmp.path().join("b");
        let below = a.join("below");
        std::fs::create_dir_all(&below).unwrap();
        std::fs::create_dir(&b).unwrap();
        let stick = tmp.path().join("STICK");
        let key = |path: &Path| root_key(path).unwrap();
        let other = "00000000000000000000000000000000";
        let settings = |path: &Path| KeptFor {
            path: path.to_owned(),
            asked_by: None,
            volume: None,
        };
        let drive = |path: &Path| KeptFor {
            path: path.to_owned(),
            asked_by: Some("skwird".into()),
            volume: Some("uuid-1".into()),
        };
        let asked = |path: &Path| -> Vec<(Arc<str>, Vec<(PathBuf, String)>)> {
            vec![("skwird".into(), vec![(path.to_owned(), "uuid-1".into())])]
        };
        let scope = InScope::new(std::slice::from_ref(&a), Vec::new());
        // A root's, whatever it says; one that says nothing.
        assert!(!scope.lets_go(&key(&a), None));
        assert!(!scope.lets_go(&key(&a), Some(&settings(&b))));
        assert!(!scope.lets_go(other, None));
        // Out of scope, stat-ed or not: let go of.
        assert!(scope.lets_go(&key(&b), Some(&settings(&b))));
        assert!(scope.lets_go(other, Some(&settings(&stick))));
        // In scope: another folder in its place is let go of; one that
        // cannot be stat-ed, kept. A former root below a root is no root:
        // let go of.
        assert!(scope.lets_go(other, Some(&settings(&a))));
        assert!(scope.lets_go(&key(&below), Some(&settings(&below))));
        let unplugged = InScope::new(&[a.clone(), stick.join("Documents")], Vec::new());
        assert!(!unplugged.lets_go(other, Some(&settings(&stick.join("Documents")))));
        // A drive's is keyed by its identity: under its key, it stays,
        // asked or not, away or mounted, whatever is said of other drives;
        // it goes once its owner's word forgot it.
        let id_key = volume_key("uuid-1");
        assert!(!scope.lets_go(&id_key, Some(&drive(&stick))));
        assert!(!scope.lets_go(&id_key, Some(&drive(&b))));
        let still = InScope::new(std::slice::from_ref(&a), Vec::new())
            .forgot("skwird", vec!["uuid-2".into()]);
        assert!(!still.lets_go(&id_key, Some(&drive(&stick))));
        let unkept = InScope::new(std::slice::from_ref(&a), Vec::new())
            .forgot("skwird", vec!["uuid-1".into()]);
        assert!(unkept.lets_go(&id_key, Some(&drive(&stick))));
        // Asked, its key is live, whatever is mounted there: never stat-ed.
        let there = InScope::new(std::slice::from_ref(&a), asked(&b));
        assert!(there.is_live(&id_key) && !there.is_live(&key(&b)));
        assert_eq!(there.key_of(&b), Some(id_key.clone()));
        assert!(!there.lets_go(&id_key, Some(&drive(&b))));
        assert_eq!(there.kept_for(&b), drive(&b));
        assert_eq!(there.kept_for(&a), settings(&a));
        assert!(there.names(&b));
        // Keyed otherwise (by its device number, before; or with no
        // identity): an old copy, let go of.
        assert!(there.lets_go(&key(&b), Some(&drive(&b))));
        assert!(scope.lets_go(other, Some(&drive(&stick))));
        let anonymous = KeptFor {
            volume: None,
            ..drive(&b)
        };
        assert!(scope.lets_go(&id_key, Some(&anonymous)));
        // The settings name it too: keyed by its folder, the settings'.
        let both = InScope::new(std::slice::from_ref(&b), asked(&b)).named(vec![b.clone()]);
        assert_eq!(both.key_of(&b), root_key(&b));
        assert_eq!(both.kept_for(&b), settings(&b));
        // A drive asked below a root is no root: the run reads it as the
        // root's.
        let inside = InScope::new(std::slice::from_ref(&a), asked(&below));
        assert!(!inside.names(&below));
    }

    /// The records of roots no longer read go as a run begins, by the rule
    /// of the indexes' folders, with the counts of their forgets; a record
    /// that says no root goes unless its root is read; a drive's stays
    /// while it is away and asked no more, and goes, under any key, by its
    /// owner's word alone.
    #[test]
    fn records_of_roots_no_longer_read_go_and_a_drives_by_its_owners_word() {
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        let old = f.root.with_file_name("Old");
        let stick = f.root.with_file_name("STICK");
        for root in [&old, &stick] {
            std::fs::create_dir(root).unwrap();
            std::fs::write(root.join("note.txt"), "a note").unwrap();
        }
        h.ask_roots(
            "skwird",
            vec![(stick.clone(), "uuid-stick".into())],
            Vec::new(),
            Vec::new(),
        );
        let go = |roots: Vec<PathBuf>| {
            let scope = Scope {
                roots,
                left_out: Arc::clone(&f.scope.left_out),
                privacy: Privacy::folders([f.root.join("private")]),
                ..f.scope
            };
            h.run(&Run {
                scope: &scope,
                fields: &f.fields,
                slot: &f.slot,
                pace: &Always,
                cancel: &CancelToken::new(),
                names: None,
                only: None,
            });
        };
        go(vec![f.root.clone(), old.clone(), stick.clone()]);
        let record = |root: &Path| Record::file(&f.slot, &h.key_of(root).unwrap());
        let (of_root, of_old, of_stick) = (record(&f.root), record(&old), record(&stick));
        assert!(of_root.is_file() && of_old.is_file() && of_stick.is_file());
        assert_eq!(
            Record::root_of(&of_stick).unwrap().unwrap(),
            KeptFor {
                path: stick.clone(),
                asked_by: Some("skwird".into()),
                volume: Some("uuid-stick".into()),
            }
        );
        // A record that says no root (a layout before), a count of forgets
        // left alone, neither of a root read.
        let folder = f.slot.folder("harvest");
        let silent = folder.join("0123456789abcdef0123456789abcdef");
        std::fs::write(&silent, [MAGIC_PROVIDED.as_slice(), b"rest"].concat()).unwrap();
        let alone = folder.join("fedcba9876543210fedcba9876543210.forgets");
        std::fs::write(&alone, 1u64.to_le_bytes()).unwrap();
        // Old out of the settings; the drive unplugged, asked no more.
        let away = stick.with_file_name("away");
        std::fs::rename(&stick, &away).unwrap();
        h.ask_roots("skwird", Vec::new(), Vec::new(), Vec::new());
        go(vec![f.root.clone()]);
        assert!(!of_old.exists());
        assert!(!silent.exists() && !alone.exists());
        assert!(of_root.is_file());
        assert!(
            of_stick.is_file(),
            "a drive's record, by its owner's word alone"
        );
        // Plugged in again, its owner silent: still kept.
        std::fs::rename(&away, &stick).unwrap();
        go(vec![f.root.clone()]);
        assert!(of_stick.is_file());
        // Its owner's word: let go of.
        h.forget_asked("skwird", "uuid-stick");
        assert!(!of_stick.exists());
        assert!(of_root.is_file());
    }

    /// A drive keeps one record by its identity wherever and as whatever
    /// device it is mounted: at another point, its files, the same, are not
    /// read again; two drives taking turns at one point keep two; one its
    /// owner keeps no more goes at the next run.
    #[test]
    fn a_drive_keeps_one_record_by_its_identity_wherever_it_is_mounted() {
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        let first = f.root.with_file_name("first");
        let second = f.root.with_file_name("second");
        std::fs::create_dir(&first).unwrap();
        std::fs::create_dir(&second).unwrap();
        for name in ["a.txt", "b.txt"] {
            std::fs::write(first.join(name), name).unwrap();
        }
        let go = |root: &Path, id: &str, forgotten: &[&str]| {
            h.ask_roots(
                "skwird",
                vec![(root.to_owned(), id.into())],
                Vec::new(),
                forgotten.iter().map(|k| (*k).to_owned()).collect(),
            );
            let scope = Scope {
                roots: vec![root.to_owned()],
                left_out: Arc::clone(&f.scope.left_out),
                privacy: Privacy::folders([f.root.join("private")]),
                ..f.scope
            };
            assert!(
                h.run(&Run {
                    scope: &scope,
                    fields: &f.fields,
                    slot: &f.slot,
                    pace: &Always,
                    cancel: &CancelToken::new(),
                    names: None,
                    only: None,
                })
                .whole
            );
        };
        go(&first, "uuid-1", &[]);
        assert_eq!(kept.texts.lock().len(), 2);
        let batches = kept.batches.load(Ordering::SeqCst);
        // The same drive at another point, another folder to a stat.
        for name in ["a.txt", "b.txt"] {
            std::fs::rename(first.join(name), second.join(name)).unwrap();
        }
        assert_ne!(root_key(&first), root_key(&second));
        go(&second, "uuid-1", &[]);
        assert_eq!(
            kept.batches.load(Ordering::SeqCst),
            batches,
            "nothing read again"
        );
        // Another drive at that point: a record of its own.
        for name in ["a.txt", "b.txt"] {
            std::fs::rename(second.join(name), first.join(name)).unwrap();
        }
        std::fs::write(second.join("c.txt"), "c").unwrap();
        go(&second, "uuid-2", &[]);
        let of = |id: &str| Record::file(&f.slot, &volume_key(id));
        assert!(of("uuid-1").is_file() && of("uuid-2").is_file());
        // The first forgotten: its record goes.
        go(&second, "uuid-2", &["uuid-1"]);
        assert!(!of("uuid-1").exists());
        assert!(of("uuid-2").is_file());
    }

    /// A drive forgotten by its owner that the settings also name as a
    /// root keeps its record: the settings' root stays read; and a run
    /// beginning after the forget reads it no more as the drive's.
    #[test]
    fn a_drive_forgotten_that_the_settings_name_keeps_its_record() {
        let f = fixture();
        let kept = Arc::new(Index::default());
        let h = harvest(&kept);
        h.settings_roots(vec![f.root.clone()]);
        h.ask_roots(
            "skwird",
            vec![(f.root.clone(), "uuid-docs".into())],
            Vec::new(),
            Vec::new(),
        );
        run(&f, &h, &Always);
        // Keyed and said as the settings' root, never as the drive's.
        assert_eq!(h.key_of(&f.root), root_key(&f.root));
        let record = Record::file(&f.slot, &h.key_of(&f.root).unwrap());
        assert_eq!(Record::root_of(&record).unwrap().unwrap().asked_by, None);
        h.forget_asked("skwird", "uuid-docs");
        assert!(record.is_file());
        assert!(h.asked_roots().is_empty());
    }

    /// A drive asked as a run began whose owner forgets it before its turn
    /// is not read; one the settings also name is.
    #[test]
    fn a_drive_forgotten_before_its_turn_is_not_read() {
        let h = Harvest::gated(Arc::default());
        let stick = PathBuf::from("/media/STICK");
        let docs = PathBuf::from("/media/DOCS");
        h.ask_roots(
            "skwird",
            vec![
                (stick.clone(), "uuid-1".into()),
                (docs.clone(), "uuid-2".into()),
            ],
            Vec::new(),
            Vec::new(),
        );
        h.settings_roots(vec![docs.clone()]);
        let scope = InScope::with_named(
            &[stick.clone(), docs.clone()],
            h.asked.read().clone(),
            vec![docs.clone()],
        );
        assert!(!h.read_no_more(&scope, &stick));
        h.forget_asked("skwird", "uuid-1");
        h.forget_asked("skwird", "uuid-2");
        assert!(h.read_no_more(&scope, &stick));
        assert!(!h.read_no_more(&scope, &docs));
        // Another drive put at its mount point: read no more either.
        let scope = InScope::new(
            std::slice::from_ref(&stick),
            vec![("skwird".into(), vec![(stick.clone(), "uuid-3".into())])],
        );
        h.ask_roots(
            "skwird",
            vec![(stick.clone(), "uuid-4".into())],
            Vec::new(),
            Vec::new(),
        );
        assert!(h.read_no_more(&scope, &stick));
    }

    /// An owner turned off asks nothing more (an answer that comes after);
    /// a drive asked at a path another drive takes since loses what was
    /// known of that path (its proof).
    #[test]
    fn an_owner_turned_off_asks_nothing_and_a_path_retaken_is_unknown() {
        let gate = Arc::new(OwnerGate::default());
        let h = Harvest::gated(Arc::clone(&gate));
        let point = PathBuf::from("/media/STICK");
        h.ask_roots(
            "skwird",
            vec![(point.clone(), "uuid-1".into())],
            Vec::new(),
            vec!["uuid-9".into()],
        );
        assert_eq!(h.forgotten_by("skwird"), ["uuid-9"]);
        h.set_status(&point, |s| {
            s.proof = Proof::Checked {
                at: SystemTime::now(),
            };
        });
        h.ask_roots(
            "skwird",
            vec![(point.clone(), "uuid-2".into())],
            Vec::new(),
            Vec::new(),
        );
        assert_eq!(h.status(&point).proof, Proof::NotCovered(Why::Unread));
        assert!(h.forgotten_by("skwird").is_empty());
        assert_eq!(h.owners(), [Arc::<str>::from("skwird")]);
        gate.set_open("skwird", false);
        h.unregister_owner("skwird");
        h.ask_roots(
            "skwird",
            vec![(point, "uuid-1".into())],
            Vec::new(),
            Vec::new(),
        );
        assert!(h.asked_roots().is_empty() && h.owners().is_empty());
    }

    /// A drive asked at a mount that is no more there (another made at its
    /// point, or none, while no engine answers) is withdrawn: never read,
    /// nor keyed as the drive for a search, until its owner says again.
    #[test]
    fn a_drive_whose_mount_is_another_now_is_withdrawn() {
        let tmp = tempfile::tempdir().unwrap();
        let point = tmp.path().join("STICK");
        std::fs::create_dir(&point).unwrap();
        let h = Harvest::gated(Arc::default());
        let asked = vec![(point.clone(), "uuid-1".to_owned())];
        // No mount recorded: nothing to tell.
        h.ask_roots("skwird", asked.clone(), Vec::new(), Vec::new());
        assert_eq!(h.key_of(&point), Some(volume_key("uuid-1")));
        // Asked while a mount (its number 7) was there; none there now.
        h.ask_roots("skwird", asked, vec![(point.clone(), 7)], Vec::new());
        assert_eq!(h.key_of(&point), root_key(&point));
        let scope = InScope::new(std::slice::from_ref(&point), h.asked.read().clone());
        assert!(h.read_no_more(&scope, &point));
    }

    /// Hands what it is handed to its index; in the batch that makes the
    /// run's record due, the drive at the root is another now (skwird's
    /// answer changed while the batch was handed).
    struct Retakes {
        index: Arc<Index>,
        harvest: Mutex<std::sync::Weak<Harvest>>,
        root: PathBuf,
        handed: AtomicUsize,
        retook: Mutex<Vec<PathBuf>>,
    }
    impl Indexer for Retakes {
        fn id(&self) -> &'static str {
            "kept"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn wants(&self, name: &OsStr, size: u64) -> bool {
            self.index.wants(name, size)
        }
        fn index(
            &self,
            root: &Path,
            batch: &[Harvested],
            cancel: &CancelToken,
        ) -> anyhow::Result<()> {
            let before = self.handed.fetch_add(batch.len(), Ordering::SeqCst);
            if before < SAVE_FILES
                && before + batch.len() >= SAVE_FILES
                && let Some(harvest) = self.harvest.lock().upgrade()
            {
                harvest.ask_roots(
                    "skwird",
                    vec![(self.root.clone(), "uuid-2".into())],
                    Vec::new(),
                    Vec::new(),
                );
                self.retook
                    .lock()
                    .extend(batch.iter().map(|h| h.path.clone()));
            }
            self.index.index(root, batch, cancel)
        }
        fn forget(&self, root: &Path, paths: &[PathBuf]) {
            self.index.forget(root, paths);
        }
    }

    /// A drive another takes the place of while a batch is handed, in the
    /// batch that makes the run's record due: the record is not written
    /// then, so it never says read what the drive's index, let go of
    /// meanwhile, may never have written.
    #[test]
    fn a_drive_retaken_while_a_batch_is_handed_has_no_record_written_of_it() {
        let f = fixture();
        // Every file read and handed: the record is due by files handed.
        std::fs::remove_file(f.root.join("large.txt")).unwrap();
        std::fs::remove_file(f.root.join("broken.txt")).unwrap();
        many(&f, SAVE_FILES + 100, "many");
        let h = Arc::new(Harvest::gated(Arc::default()));
        h.ask_roots(
            "skwird",
            vec![(f.root.clone(), "uuid-1".into())],
            Vec::new(),
            Vec::new(),
        );
        let retakes = Arc::new(Retakes {
            index: Arc::new(Index::default()),
            harvest: Mutex::new(Arc::downgrade(&h)),
            root: f.root.clone(),
            handed: AtomicUsize::new(0),
            retook: Mutex::default(),
        });
        h.register("test", Arc::clone(&retakes) as Arc<dyn Indexer>);
        assert!(!run(&f, &h, &Always).whole);
        let retook = retakes.retook.lock().clone();
        assert!(!retook.is_empty(), "retaken in a batch");
        if let Some(record) = Record::load(&f.slot, &volume_key("uuid-1")) {
            for path in &retook {
                let rel = path.strip_prefix(&f.root).unwrap();
                assert!(!record.files.contains_key(rel), "{rel:?} said read");
            }
        }
    }

    /// What an index's folder says of its root is read back as written,
    /// and nothing where damaged or absent.
    #[test]
    fn what_a_folder_says_of_its_root_is_read_back_as_written() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(KeptFor::read(tmp.path()), None);
        for kept in [
            KeptFor {
                path: tmp.path().join(NOTES),
                asked_by: None,
                volume: None,
            },
            KeptFor {
                path: tmp.path().join("clé USB"),
                asked_by: Some("skwird".into()),
                volume: Some("0A1B-2C3D".into()),
            },
        ] {
            kept.write(tmp.path()).unwrap();
            assert_eq!(KeptFor::read(tmp.path()), Some(kept));
        }
        // The layout before (no identity) is read back.
        let file = tmp.path().join(KeptFor::FILE);
        let mut before = b"SKWROOT1".to_vec();
        before.push(1);
        put_bytes(&mut before, b"skwird");
        put_bytes(&mut before, b"/media/STICK");
        std::fs::write(&file, &before).unwrap();
        assert_eq!(
            KeptFor::read(tmp.path()),
            Some(KeptFor {
                path: PathBuf::from("/media/STICK"),
                asked_by: Some("skwird".into()),
                volume: None,
            })
        );
        let mut bytes = std::fs::read(&file).unwrap();
        bytes.pop();
        std::fs::write(&file, &bytes).unwrap();
        assert_eq!(KeptFor::read(tmp.path()), None);
        // Nothing staged left beside it.
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
    }

    /// An index that follows renames, as the index of contents does.
    struct Follows(Arc<Index>);
    impl Indexer for Follows {
        fn id(&self) -> &'static str {
            "follows"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn wants(&self, name: &OsStr, size: u64) -> bool {
            self.0.wants(name, size)
        }
        fn index(
            &self,
            root: &Path,
            batch: &[Harvested],
            cancel: &CancelToken,
        ) -> anyhow::Result<()> {
            self.0.index(root, batch, cancel)
        }
        fn forget(&self, root: &Path, paths: &[PathBuf]) {
            self.0.forget(root, paths);
        }
        fn rename(&self, root: &Path, from: &Path, to: &Path) {
            self.0.rename(root, from, to);
        }
        fn follows_renames(&self) -> bool {
            true
        }
    }

    /// `count` files more, named with an apostrophe and accents, in the
    /// order of their numbers.
    fn many(f: &Fixture, count: usize, text: &str) {
        for n in 0..count {
            std::fs::write(f.root.join(format!("d'été {n:03}.txt")), text).unwrap();
        }
    }

    /// How far the index `id` catching up went, as the root's record says.
    fn caught_up(h: &Harvest, f: &Fixture, id: &str) -> Option<PathBuf> {
        let record = Record::load(&f.slot, &h.key_of(&f.root).unwrap()).unwrap();
        record
            .catching
            .into_iter()
            .find(|(by, _)| by == id)
            .map(|(_, last)| last)
    }

    /// A file one of Skwir's plans moves from after where an index catching
    /// up went to before it is read again for every index: the index
    /// catching up holds it once it holds every file.
    #[test]
    fn a_file_moved_behind_an_index_catching_up_is_read_again() {
        let f = fixture();
        many(&f, 100, "many");
        let late = f.root.join("zz/l'hiver à venir.txt");
        std::fs::create_dir_all(late.parent().unwrap()).unwrap();
        std::fs::write(&late, "late text").unwrap();
        let first = Arc::new(Index::default());
        let h = harvest(&first);
        assert!(run(&f, &h, &Always).whole);
        let second = Arc::new(Index::default());
        h.register(
            "second",
            Arc::new(Follows(Arc::clone(&second))) as Arc<dyn Indexer>,
        );
        // One batch, then the run ends.
        let index = Arc::clone(&second);
        let once = Until(Box::new(move || index.handed.load(Ordering::SeqCst) > 0));
        assert!(!run(&f, &h, &once).whole);
        let went = caught_up(&h, &f, "follows").unwrap();
        let moved = f.root.join("aa/où l'on va.txt");
        assert!(late.strip_prefix(&f.root).unwrap() > went.as_path());
        assert!(moved.strip_prefix(&f.root).unwrap() < went.as_path());
        std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
        std::fs::rename(&late, &moved).unwrap();
        h.observe(&[crate::op::Change::Move {
            from: late.clone(),
            to: moved.clone(),
        }]);
        assert!(run(&f, &h, &Always).whole);
        assert!(h.status(&f.root).holds_all("follows"));
        assert_eq!(
            second.texts.lock().get(&moved).map(String::as_str),
            Some("late text")
        );
        assert_eq!(
            first.texts.lock().get(&moved).map(String::as_str),
            Some("late text")
        );
        assert!(!first.texts.lock().contains_key(&late));
        assert!(!second.texts.lock().contains_key(&late));
    }

    /// Two indexes catching up from different places: each is handed what
    /// was read for it, never again what it holds already, read for the
    /// other's keys (which would take its text away).
    #[test]
    fn indexes_catching_up_from_different_places_are_handed_their_own() {
        let f = fixture();
        many(&f, 100, "many");
        let first = Arc::new(Index::default());
        let h = harvest(&first);
        assert!(run(&f, &h, &Always).whole);
        let second = Arc::new(Losing {
            index: Arc::new(Index::default()),
            lost: std::sync::atomic::AtomicBool::new(false),
        });
        h.register("second", Arc::clone(&second) as Arc<dyn Indexer>);
        let index = Arc::clone(&second.index);
        let once = Until(Box::new(move || index.handed.load(Ordering::SeqCst) > 0));
        assert!(!run(&f, &h, &once).whole);
        let handed = second.index.handed.load(Ordering::SeqCst);
        assert!(handed > 0 && handed < 102, "{handed}");
        // What it holds already is before where it went.
        assert!(Path::new("d'été 000.txt") <= caught_up(&h, &f, "losing").unwrap().as_path());
        // An index of names comes, from the start.
        let names = Arc::new(Names::default());
        h.register("names", Arc::clone(&names) as Arc<dyn Indexer>);
        assert!(run(&f, &h, &Always).whole);
        let status = h.status(&f.root);
        assert!(status.holds_all("losing") && status.holds_all("names"));
        // A hundred, the notes and the plan, each handed once, as read.
        assert_eq!(second.index.handed.load(Ordering::SeqCst), 102);
        assert_eq!(
            second
                .index
                .texts
                .lock()
                .get(&f.root.join(NOTES))
                .map(String::as_str),
            Some("a summer note")
        );
        assert_eq!(
            second
                .index
                .texts
                .lock()
                .get(&f.root.join("d'été 000.txt"))
                .map(String::as_str),
            Some("many")
        );
        // The fixture's five and the hundred.
        assert_eq!(names.handed.lock().len(), 105);
    }

    /// Answers nothing: every read fails. Of the id and version of
    /// `Bytes`, so no file is stale for it.
    struct Failing;
    impl FieldProvider for Failing {
        fn id(&self) -> &'static str {
            "bytes"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn accepts(&self, _: &str, _: &OsStr) -> bool {
            true
        }
        fn read(&self, _: &str, _: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            anyhow::bail!("a read that fails")
        }
    }

    /// An index of names, of another id, counting the times each file is
    /// handed.
    #[derive(Default)]
    struct Counted {
        handed: Mutex<BTreeMap<PathBuf, usize>>,
    }
    impl Indexer for Counted {
        fn id(&self) -> &'static str {
            "counted"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[]
        }
        fn wants(&self, _: &OsStr, _: u64) -> bool {
            true
        }
        fn index(&self, _: &Path, batch: &[Harvested], _: &CancelToken) -> anyhow::Result<()> {
            let mut handed = self.handed.lock();
            for h in batch {
                *handed.entry(h.path.clone()).or_default() += 1;
            }
            Ok(())
        }
        fn forget(&self, _: &Path, paths: &[PathBuf]) {
            let mut handed = self.handed.lock();
            for path in paths {
                handed.remove(path);
            }
        }
    }

    /// Where a file the indexes catching up alone want cannot be read for
    /// them (too large now, a read that fails), the indexes of names among
    /// them are handed it unread, and no other: an index of names that
    /// holds every file is handed it no more.
    #[test]
    fn what_cannot_be_read_for_indexes_catching_up_goes_to_their_names_alone() {
        let f = fixture();
        many(&f, 100, "many");
        let first = Arc::new(Index::default());
        let h = harvest(&first);
        let held = Arc::new(Counted::default());
        h.register("held", Arc::clone(&held) as Arc<dyn Indexer>);
        assert!(run(&f, &h, &Always).whole);
        assert!(held.handed.lock().values().all(|&times| times == 1));
        // A content index and an index of names come; every read fails now,
        // and the notes are too large.
        let second = Arc::new(Losing {
            index: Arc::new(Index::default()),
            lost: std::sync::atomic::AtomicBool::new(false),
        });
        h.register("second", Arc::clone(&second) as Arc<dyn Indexer>);
        let names = Arc::new(Names::default());
        h.register("names", Arc::clone(&names) as Arc<dyn Indexer>);
        let failing = Fields::default();
        failing.register("test", Arc::new(Failing));
        let scope = Scope {
            roots: vec![f.root.clone()],
            hidden: false,
            max_bytes: 10,
            left_out: Arc::new(LeftOut::none()),
            privacy: Privacy::folders([f.root.join("private")]),
        };
        let summary = h.run(&Run {
            scope: &scope,
            fields: &failing,
            slot: &f.slot,
            pace: &Always,
            cancel: &CancelToken::new(),
            names: None,
            only: None,
        });
        assert!(summary.whole, "{summary:?}");
        // The names index that came has every file; the content index none.
        assert_eq!(names.handed.lock().len(), 105);
        assert_eq!(second.index.handed.load(Ordering::SeqCst), 0);
        // The one that held them is handed again only what is read again
        // for every index: what failed and what was too large before.
        let again: Vec<PathBuf> = held
            .handed
            .lock()
            .iter()
            .filter(|(_, times)| **times > 1)
            .map(|(path, _)| path.clone())
            .collect();
        assert_eq!(again, [f.root.join("broken.txt"), f.root.join("large.txt")]);
        // Not read, so a search reads them as a walk would.
        let status = h.status(&f.root);
        assert_eq!(status.unread_below(&f.root.join(NOTES)), 1);
        assert_eq!(status.unread_below(&f.root.join("d'été 000.txt")), 1);
    }

    /// How far an index catching up went never goes back: a run that ends
    /// among files read again for every index, before where it went, leaves
    /// it there, and nothing after them is handed twice.
    #[test]
    fn an_index_catching_up_never_goes_back() {
        let f = fixture();
        many(&f, 200, "many");
        let first = Arc::new(Index::default());
        let h = harvest(&first);
        assert!(run(&f, &h, &Always).whole);
        let second = Arc::new(Losing {
            index: Arc::new(Index::default()),
            lost: std::sync::atomic::AtomicBool::new(false),
        });
        h.register("second", Arc::clone(&second) as Arc<dyn Indexer>);
        // Two batches, then the run ends.
        let index = Arc::clone(&second.index);
        let twice = Until(Box::new(move || index.handed.load(Ordering::SeqCst) > 100));
        assert!(!run(&f, &h, &twice).whole);
        let went = caught_up(&h, &f, "losing").unwrap();
        assert!(went.as_path() > Path::new("d'été 099.txt"), "{went:?}");
        // A hundred files before it change; a run ends after its first
        // batch, among them.
        many(&f, 100, "changed!");
        let mark = second.index.handed.load(Ordering::SeqCst);
        let index = Arc::clone(&second.index);
        let once = Until(Box::new(move || index.handed.load(Ordering::SeqCst) > mark));
        assert!(!run(&f, &h, &once).whole);
        assert_eq!(caught_up(&h, &f, "losing"), Some(went));
        assert!(run(&f, &h, &Always).whole);
        // The two hundred, the notes and the plan once, and the hundred
        // changed once more.
        assert_eq!(second.index.handed.load(Ordering::SeqCst), 202 + 100);
        assert!(h.status(&f.root).holds_all("losing"));
    }

    /// A root's record is written after so many files handed or so long a
    /// read, never after so many batches: a batch of slow files may be one.
    #[test]
    fn a_record_is_written_by_files_handed_or_time_read() {
        let mut saves = Saves::default();
        // Batches of one slow file: once in thirty seconds of reading.
        let slow = Duration::from_millis(300);
        let writes: Vec<usize> = (1..=250).filter(|_| saves.due(1, slow)).collect();
        assert_eq!(writes, [100, 200]);
        // Full batches of quick files: every 2048 files.
        let mut saves = Saves::default();
        let quick = Duration::from_millis(20);
        let writes: Vec<usize> = (1..=100)
            .filter(|_| saves.due(BATCH_FILES, quick))
            .collect();
        assert_eq!(writes, [32, 64, 96]);
    }

    /// Answers as `Bytes` does, in a version after its.
    struct Newer;
    impl FieldProvider for Newer {
        fn id(&self) -> &'static str {
            "bytes"
        }
        fn version(&self) -> u32 {
            2
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn accepts(&self, _: &str, _: &OsStr) -> bool {
            true
        }
        fn read(&self, _: &str, path: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            Ok(crate::fields::text_of([std::fs::read_to_string(path)?]))
        }
    }

    /// The files a record says read, and those not, counted one by one.
    fn recount(record: &Record) -> (u64, u64) {
        let read = record.files.values().filter(|kept| kept.is_read()).count() as u64;
        (read, record.files.len() as u64 - read)
    }

    /// What the root's status says of its files, as the run kept it, is
    /// what a count of its record says.
    fn counted_again(h: &Harvest, f: &Fixture) {
        let record = Record::load(&f.slot, &h.key_of(&f.root).unwrap()).unwrap();
        let status = h.status(&f.root);
        assert_eq!((status.read, status.unread), recount(&record));
        assert_eq!(record.counts(), recount(&record));
    }

    /// The counts a record keeps as its files change are what a count of
    /// them says, after runs with an index catching up, moves (one across
    /// where it went), files a plan let go of or gone, reads that fail,
    /// files too large, an index that cannot keep what it is handed, and
    /// stale marks.
    #[test]
    fn the_counts_a_record_keeps_are_a_count_of_its_files() {
        let f = fixture();
        many(&f, 100, "many");
        let late = f.root.join("zz/l'hiver à venir.txt");
        std::fs::create_dir_all(late.parent().unwrap()).unwrap();
        std::fs::write(&late, "late text").unwrap();
        let first = Arc::new(Index::default());
        let h = harvest(&first);
        assert!(run(&f, &h, &Always).whole);
        counted_again(&h, &f);
        // An index comes; its run ends after a batch.
        let second = Arc::new(Index::default());
        h.register(
            "second",
            Arc::new(Follows(Arc::clone(&second))) as Arc<dyn Indexer>,
        );
        let index = Arc::clone(&second);
        let once = Until(Box::new(move || index.handed.load(Ordering::SeqCst) > 0));
        assert!(!run(&f, &h, &once).whole);
        counted_again(&h, &f);
        // Moves, one across where it went; a file trashed by a plan, one
        // gone unseen, one whose read fails, one too large.
        let moved = f.root.join("aa/où l'on va.txt");
        std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
        std::fs::rename(&late, &moved).unwrap();
        let renamed = (
            f.root.join("d'été 050.txt"),
            f.root.join("d'été 050 bis.txt"),
        );
        std::fs::rename(&renamed.0, &renamed.1).unwrap();
        let trashed = f.root.join("d'été 060.txt");
        std::fs::remove_file(&trashed).unwrap();
        std::fs::remove_file(f.root.join("d'été 070.txt")).unwrap();
        std::fs::write(f.root.join("broken d'été.txt"), "fails").unwrap();
        std::fs::write(f.root.join("large d'été.txt"), "x".repeat(2048)).unwrap();
        h.observe(&[
            crate::op::Change::Move {
                from: late,
                to: moved,
            },
            crate::op::Change::Rename {
                from: renamed.0,
                to: renamed.1,
            },
            crate::op::Change::Trash { path: trashed },
        ]);
        assert!(run(&f, &h, &Always).whole);
        counted_again(&h, &f);
        let status = h.status(&f.root);
        assert!(status.read > 0 && status.unread >= 4, "{status:?}");
        // Stale marks, a move, a forget and a change past those kept, on
        // the record as read back (a copy: the harvest's own is on disk
        // still).
        let mut record = Record::load(&f.slot, &h.key_of(&f.root).unwrap()).unwrap();
        let newer = Fields::default();
        newer.register("test", Arc::new(Newer));
        let indexers = h.indexers.all();
        let now = providers_of(&newer, &indexers);
        assert!(stale_in(&mut record, &newer, &indexers, &now) > 0);
        assert_eq!(record.counts(), recount(&record));
        let mut plans = Plans::default();
        let told: ToldTo = indexers.iter().map(Arc::downgrade).collect();
        plans.moved(
            PathBuf::from("sub"),
            PathBuf::from("sous l'arbre"),
            Arc::clone(&told),
        );
        plans.forgot(PathBuf::from("d'été 080.txt"), told);
        plans.beyond(PathBuf::from("d'été 090.txt"));
        plans.apply(&mut record, &indexers);
        assert_eq!(record.counts(), recount(&record));
        record.files.clear();
        assert_eq!(record.counts(), (0, 0));
        // An index that refuses a batch, then one that cannot make what it
        // was handed durable: what was handed is taken out of the record.
        let picky = Arc::new(Picky {
            index: Arc::new(Index::default()),
            refuses: std::sync::atomic::AtomicBool::new(true),
            full: std::sync::atomic::AtomicBool::new(false),
        });
        h.register("picky", Arc::clone(&picky) as Arc<dyn Indexer>);
        let before = h.status(&f.root).read;
        assert!(!run(&f, &h, &Always).whole);
        counted_again(&h, &f);
        assert!(h.status(&f.root).read < before);
        h.unregister_owner("picky");
        assert!(run(&f, &h, &Always).whole);
        counted_again(&h, &f);
        let unsaved = Arc::new(Unsaved {
            index: Arc::new(Index::default()),
            keeps: std::sync::atomic::AtomicBool::new(false),
            asked: AtomicUsize::new(0),
        });
        h.register("unsaved", Arc::clone(&unsaved) as Arc<dyn Indexer>);
        let before = h.status(&f.root).read;
        assert!(!run(&f, &h, &Always).whole);
        counted_again(&h, &f);
        assert!(h.status(&f.root).read < before);
    }
}
