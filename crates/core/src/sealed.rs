//! What is kept of a confidential volume's files (ADR-172, 2 and 3):
//! sealed with a key the volume holds or the keyring does, in memory
//! alone, or as any file's, as the user chooses.
//!
//! The cache asks here ([`Keeper::of`]) how it keeps something of a file,
//! by the file's path; nothing else decides it. A key is made once there
//! is something to keep, never because a volume was opened, and is
//! forgotten as its volume goes ([`Keeper::mounts_changed`]): what it
//! sealed stays, read by nobody until the volume is opened again.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex, RwLock};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::rand::{SecureRandom as _, SystemRandom};

use crate::fs::confidential::{self, Volume};

/// The file at a volume's root that holds its key.
pub const KEY_FILE: &str = ".skwir-cache-key";

/// What the key's file says before the key, for whoever finds it.
const SAID: &str = "Skwir's key for the previews it keeps of this drive on this computer.\n\
Deleting it makes them unreadable; nothing on the drive is lost.\n";

/// What files the filesystem encrypts one by one (fscrypt, EFS) are kept
/// under, where the cache's folder is not encrypted (ADR-172, 1): in
/// memory, with no volume of their own to hold a key; the user's choice for
/// every drive is theirs.
pub const ALONE: &str = "encrypted-files";

/// What what is taken out of a decrypted file is kept under (ADR-172, 5):
/// in memory, gone with the session.
pub const DECRYPTED: &str = "decrypted-files";

/// What is kept in memory of the volumes whose files are kept nowhere
/// else, the oldest let go of first.
const IN_MEMORY: usize = 64 << 20;

/// How long whoever keeps something of a volume's file waits for its key
/// to be found: those asked as the volume is first shown are asked at
/// once, and one told to do without makes again what is kept. A drive is
/// read in far less; a keyring the user is asked to unlock is not waited
/// for longer.
const KEY_WAIT: Duration = Duration::from_secs(2);

/// What is kept of the files of confidential volumes, and where its key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keeping {
    /// Sealed, the key in a file on the volume.
    #[default]
    Drive,
    /// Sealed, the key in the user's keyring: nothing is written there.
    Keyring,
    /// In memory, while the volume is open.
    Memory,
    /// As any file's: readable while the volume is locked.
    Open,
}

impl Keeping {
    /// Every choice, in the order offered.
    pub const ALL: [Self; 4] = [Self::Drive, Self::Keyring, Self::Memory, Self::Open];

    /// The setting's value for it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Drive => "drive",
            Self::Keyring => "keyring",
            Self::Memory => "memory",
            Self::Open => "open",
        }
    }

    /// The choice the setting's value `id` names.
    pub fn of_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|keeping| keeping.id() == id)
    }
}

/// The user's keyring, as keys are kept in it; the binary's is the
/// desktop's, a test's stands in. A call may wait for the user to unlock
/// it.
pub trait Keyring: Send + Sync {
    /// The key kept for the volume `id`.
    ///
    /// # Errors
    /// When no keyring answered.
    fn key(&self, id: &str) -> anyhow::Result<Option<String>>;
    /// Keep `key` for the volume `id`.
    ///
    /// # Errors
    /// When no keyring answered, or it refused.
    fn keep(&self, id: &str, key: &str) -> anyhow::Result<()>;
    /// Forget the key of the volume `id`.
    ///
    /// # Errors
    /// When no keyring answered, or it refused.
    fn forget(&self, id: &str) -> anyhow::Result<()>;
    /// Whether the keyring holds the volume's passphrase already, so that
    /// keeping its key there protects it no less.
    fn opens(&self, id: &str) -> bool;
}

/// A volume's key: what names what is kept of it, and what seals it. Its
/// bytes are on a locked page (ADR-176), its text copies wiped.
pub struct Key {
    secret: crate::secrets::Locked<32>,
    /// What names what it sealed, derived from `secret` once, on a locked
    /// page too.
    naming: crate::secrets::Locked<32>,
    /// Ends the names of what it sealed, so that all of it is found to be
    /// removed; says nothing of the volume.
    tag: String,
}

impl Key {
    fn new(secret: crate::secrets::Locked<32>) -> Self {
        let tag = derived("skwir 2026-12-20 cache tag", &[secret.bytes()], |tag| {
            tag.to_hex()[..8].to_owned()
        });
        let naming = derived(
            "skwir 2026-12-20 cache names",
            &[secret.bytes()],
            |naming| crate::secrets::Locked::with(|bytes| bytes.copy_from_slice(naming.as_bytes())),
        );
        Self {
            secret,
            naming,
            tag,
        }
    }

    fn made() -> anyhow::Result<Self> {
        let mut drawn = true;
        // Drawn where it is kept.
        let secret = crate::secrets::Locked::with(|bytes| {
            drawn = SystemRandom::new().fill(bytes).is_ok();
        });
        if !drawn {
            anyhow::bail!("the system gave no random bytes");
        }
        Ok(Self::new(secret))
    }

    /// Its text, as a file or the keyring keeps it: hexadecimal, wiped
    /// when dropped, written where it is with no copy on the way.
    fn text(&self) -> zeroize::Zeroizing<String> {
        use std::fmt::Write as _;
        let mut text = zeroize::Zeroizing::new(String::with_capacity(64));
        for byte in self.secret.bytes() {
            let _ = write!(text, "{byte:02x}");
        }
        text
    }

    /// The key `text` ends with, read into where it is kept.
    fn read(text: &str) -> Option<Self> {
        let hex = text.trim().lines().last()?.trim().as_bytes();
        let digit = |c: u8| {
            char::from(c)
                .to_digit(16)
                .and_then(|d| u8::try_from(d).ok())
        };
        if hex.len() != 64 || !hex.iter().all(|c| digit(*c).is_some()) {
            return None;
        }
        let secret = crate::secrets::Locked::with(|bytes| {
            for (byte, pair) in bytes.iter_mut().zip(hex.chunks(2)) {
                *byte = digit(pair[0]).unwrap_or(0) << 4 | digit(pair[1]).unwrap_or(0);
            }
        });
        Some(Self::new(secret))
    }

    /// What ends the names of what it sealed.
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// The name what is kept under `key` in `slot` has, which says nothing
    /// of either without the volume's key.
    pub fn name(&self, slot: &str, key: &[u8]) -> blake3::Hash {
        let mut hasher = blake3::Hasher::new_keyed(self.naming.bytes());
        hasher.update(&(slot.len() as u64).to_le_bytes());
        hasher.update(slot.as_bytes());
        hasher.update(key);
        let name = hasher.finalize();
        // It holds the naming key.
        zeroize::Zeroize::zeroize(&mut hasher);
        name
    }

    /// The cipher of what is kept as `name`: a key for each, so that the
    /// nonces drawn for one are all that must differ.
    fn cipher(&self, name: &blake3::Hash) -> LessSafeKey {
        let key = derived(
            "skwir 2026-12-20 cache values",
            &[self.secret.bytes(), name.as_bytes()],
            |key| UnboundKey::new(&AES_256_GCM, key.as_bytes()),
        );
        // ring's own copy of it, expanded, is not wiped (ADR-176).
        LessSafeKey::new(key.expect("a key of 32 bytes"))
    }

    /// `value` sealed as what is kept as `name`.
    ///
    /// # Errors
    /// When the system gives no random bytes.
    pub fn seal(&self, name: &blake3::Hash, value: &[u8]) -> std::io::Result<Vec<u8>> {
        let refused = |_| std::io::Error::other("not sealed");
        let mut nonce = [0; NONCE_LEN];
        SystemRandom::new().fill(&mut nonce).map_err(refused)?;
        let mut sealed = Vec::with_capacity(NONCE_LEN + value.len() + AES_256_GCM.tag_len());
        sealed.extend_from_slice(&nonce);
        sealed.extend_from_slice(value);
        let tag = self
            .cipher(name)
            .seal_in_place_separate_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(name.as_bytes()),
                &mut sealed[NONCE_LEN..],
            )
            .map_err(refused)?;
        sealed.extend_from_slice(tag.as_ref());
        Ok(sealed)
    }

    /// What [`Self::seal`] sealed as `name`, `None` where it was not, or
    /// was changed since.
    pub fn open(&self, name: &blake3::Hash, mut sealed: Vec<u8>) -> Option<Vec<u8>> {
        let nonce: [u8; NONCE_LEN] = sealed.get(..NONCE_LEN)?.try_into().ok()?;
        let value = self
            .cipher(name)
            .open_within(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(name.as_bytes()),
                &mut sealed,
                NONCE_LEN..,
            )
            .ok()?
            .len();
        sealed.truncate(value);
        Some(sealed)
    }
}

/// What `made` makes of the key BLAKE3 derives for `context` from `parts`,
/// as `blake3::derive_key` does of them laid end to end: its hasher, which
/// holds them, and the key are wiped once `made` is done (ADR-176), where
/// `derive_key`'s own are left as they are.
fn derived<T>(context: &str, parts: &[&[u8]], made: impl FnOnce(&blake3::Hash) -> T) -> T {
    use zeroize::Zeroize as _;
    let mut hasher = blake3::Hasher::new_derive_key(context);
    for part in parts {
        hasher.update(part);
    }
    let mut key = hasher.finalize();
    hasher.zeroize();
    let it = made(&key);
    key.zeroize();
    it
}

/// What holds a file, as far as keeping something of it goes.
enum Holder {
    /// A confidential volume.
    Volume(Arc<Volume>),
    /// The filesystem, which encrypts it alone ([`ALONE`]).
    Alone,
    /// Nothing that a key opens the cache is not behind.
    Neither,
}

/// How something of a file is kept.
#[derive(Clone)]
pub enum How {
    /// As it is: the file's volume is no more protected than the cache.
    Plain,
    /// Sealed with its volume's key.
    Sealed(Arc<Key>),
    /// In memory, for the volume of this id.
    Memory(Arc<str>),
    /// Nothing is kept of it yet, nor may be read: its key is not made.
    Nothing,
}

/// What a volume's key was found to be.
#[derive(Clone)]
enum Found {
    Key(Arc<Key>),
    /// None can be kept: what is kept of its files stays in memory.
    None,
    /// It is being looked for, since then.
    Asking(Instant),
}

#[derive(Default)]
struct Held {
    /// What was found of each device's files, as long as the mounts stay
    /// as they were.
    volumes: HashMap<u64, Option<Arc<Volume>>>,
    /// What was found of each volume's key, by its id, under the choice
    /// it was looked for with: another is looked for anew.
    keys: HashMap<String, (Keeping, Found)>,
    /// The volumes something was written in the clear of, by the name of
    /// its folder ([`IN_CLEAR`]).
    in_clear: HashMap<String, Arc<Volume>>,
}

/// The folder of the session's runtime folder where what is taken out of a
/// confidential volume's files is written in the clear, for what reads it
/// by a path: `<process>/<volume>/<what>` in it.
const IN_CLEAR: &str = "in-clear";

/// Where files taken out of others are written for a while (an archive's
/// member shown, a track's cover), each beside what it was taken from as
/// far as who may read it goes (ADR-172, 5).
#[derive(Clone)]
pub struct Scratch {
    of: Arc<dyn Fn(&Path) -> std::io::Result<PathBuf> + Send + Sync>,
    private: Arc<dyn Fn(&Path) -> std::io::Result<PathBuf> + Send + Sync>,
}

impl Scratch {
    /// The folder for what is taken out of the file at `path`, made. Stats
    /// the path: on a worker, in its lane.
    ///
    /// # Errors
    /// When it cannot be made.
    pub fn of(&self, path: &Path) -> std::io::Result<PathBuf> {
        (self.of)(path)
    }

    /// The folder for what is taken out of the file at `path` in clear,
    /// whatever holds it (a decrypted file, ADR-172, 5): in
    /// `folders::in_clear`, what is kept of it in memory; never the
    /// cache, which would keep it readable.
    ///
    /// # Errors
    /// When it cannot be made.
    pub fn private_of(&self, path: &Path) -> std::io::Result<PathBuf> {
        (self.private)(path)
    }
}

/// One folder whatever the file: a test's.
impl From<PathBuf> for Scratch {
    fn from(folder: PathBuf) -> Self {
        let of: Arc<dyn Fn(&Path) -> std::io::Result<PathBuf> + Send + Sync> =
            Arc::new(move |_| {
                std::fs::create_dir_all(&folder)?;
                Ok(folder.clone())
            });
        Self {
            private: Arc::clone(&of),
            of,
        }
    }
}

/// What is kept in memory, by its volume and name.
#[derive(Default)]
struct Memory {
    values: HashMap<(Arc<str>, blake3::Hash), Arc<[u8]>>,
    order: VecDeque<(Arc<str>, blake3::Hash)>,
    bytes: usize,
}

type Told = Box<dyn Fn(&Volume) + Send + Sync>;
type Chosen = Box<dyn Fn(&str) -> Keeping + Send + Sync>;

/// This process's folder of what it wrote in the clear ([`IN_CLEAR`]).
fn in_clear() -> PathBuf {
    crate::folders::in_clear()
        .join(IN_CLEAR)
        .join(std::process::id().to_string())
}

/// Where encrypted files are edited ([`Keeper::edits`]): the folder of the
/// session's their decrypted copies are in, kept when a process ends, as
/// one may hold what was not encrypted yet. Not made by this.
pub fn edits() -> PathBuf {
    crate::folders::in_clear().join("encrypted-edits")
}

/// The name of the volume's folder `path` is in, where it was written in
/// the clear by this process ([`Keeper::scratch`]): by its text alone.
fn in_clear_of(path: &Path) -> Option<String> {
    let inside = path.strip_prefix(in_clear()).ok()?;
    let name = inside.components().next()?.as_os_str().to_str()?;
    Some(name.to_owned())
}

/// The folders holding one folder for each process that wrote what it took
/// out of files called `name` ([`Keeper::scratch`]), in the cache at
/// `cache` and in the session's: what one that ended left there goes.
pub fn left_behind(cache: &Path, name: &str) -> Vec<PathBuf> {
    vec![cache.join(name), crate::folders::in_clear().join(IN_CLEAR)]
}

/// Decides how what is kept of a file is kept, and holds the keys of the
/// volumes open now.
pub struct Keeper {
    /// The cache's folder, which a volume is compared with.
    cache: PathBuf,
    /// The user's choice for a volume, by its id.
    chosen: RwLock<Option<Chosen>>,
    keyring: RwLock<Option<Arc<dyn Keyring>>>,
    /// Told when a key was first written on a volume.
    written: RwLock<Option<Told>>,
    held: Mutex<Held>,
    /// Whether an encrypted file was edited, or is from before
    /// ([`Keeper::edits`]).
    edited: AtomicBool,
    /// Told as a key looked for is found, or is not.
    found: Condvar,
    memory: Mutex<Memory>,
    /// Who keeps something of these volumes elsewhere in memory, told when
    /// a mount comes or goes.
    told: Mutex<Vec<std::sync::Weak<dyn Fn() + Send + Sync>>>,
    /// Where confidential volumes are mounted.
    points: confidential::Points,
    /// Whether the cache's own folder is encrypted by its filesystem, so
    /// that a file encrypted alone is no more protected than it.
    cache_encrypted: std::sync::OnceLock<bool>,
    /// What says a file is encrypted alone: a test's own.
    #[cfg(any(test, feature = "testing"))]
    alone_by: RwLock<Option<fn(&Path) -> bool>>,
    /// A test's own, in place of `points`.
    #[cfg(any(test, feature = "testing"))]
    placed: RwLock<Option<confidential::Mounts>>,
    /// What finds the volume of a path: a test's own.
    #[cfg(any(test, feature = "testing"))]
    finds: RwLock<Option<fn(&Path) -> Option<Volume>>>,
}

impl std::fmt::Debug for Keeper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Keeper")
            .field("cache", &self.cache)
            .finish_non_exhaustive()
    }
}

impl Keeper {
    pub(crate) fn new(cache: PathBuf) -> Self {
        Self {
            cache,
            chosen: RwLock::default(),
            keyring: RwLock::default(),
            written: RwLock::default(),
            held: Mutex::default(),
            edited: AtomicBool::new(false),
            found: Condvar::new(),
            memory: Mutex::default(),
            told: Mutex::default(),
            points: confidential::Points::default(),
            cache_encrypted: std::sync::OnceLock::new(),
            #[cfg(any(test, feature = "testing"))]
            alone_by: RwLock::default(),
            #[cfg(any(test, feature = "testing"))]
            placed: RwLock::default(),
            #[cfg(any(test, feature = "testing"))]
            finds: RwLock::default(),
        }
    }

    /// A test's: `finds` says which volume holds a path, in place of the
    /// system's mounts.
    #[cfg(any(test, feature = "testing"))]
    pub fn stand_in(&self, finds: fn(&Path) -> Option<Volume>) {
        *self.finds.write() = Some(finds);
    }

    /// A test's: `alone` says which files their filesystem encrypts one by
    /// one, in place of their flags.
    #[cfg(any(test, feature = "testing"))]
    pub fn stand_in_alone(&self, alone: fn(&Path) -> bool) {
        *self.alone_by.write() = Some(alone);
    }

    /// A test's: confidential volumes are mounted at `points`, each with its
    /// id, in place of the system's.
    #[cfg(any(test, feature = "testing"))]
    pub fn stand_in_at(&self, points: impl IntoIterator<Item = (PathBuf, String)>) {
        *self.placed.write() = Some(points.into_iter().collect());
    }

    /// Where every confidential volume is mounted now, each with its id,
    /// whatever the user chose for it. No volume is asked.
    pub fn confidential_mounts(&self) -> confidential::Mounts {
        #[cfg(any(test, feature = "testing"))]
        if let Some(placed) = &*self.placed.read() {
            return Arc::clone(placed);
        }
        self.points.now(&self.cache)
    }

    /// Those whose files are private (ADR-172, 15): not those the user
    /// chose to leave as any file's.
    pub fn private_mounts(&self) -> Vec<(PathBuf, String)> {
        let mounts = self.confidential_mounts();
        let private = |id: &str| self.chosen(id) != Keeping::Open;
        mounts
            .iter()
            .filter(|(_, id)| private(id))
            .cloned()
            .collect()
    }

    /// Where files are private: read by no index, named to no agent nor
    /// plugin from outside. Those volumes, and where there is one, what
    /// was taken out of their files; and what a key opened, decrypted
    /// files shown or edited, whatever volume is mounted.
    pub fn private_points(&self) -> Vec<PathBuf> {
        let mounts = self.private_mounts();
        let mut points: Vec<PathBuf> = mounts.into_iter().map(|(point, _)| point).collect();
        if !points.is_empty() || !self.held.lock().in_clear.is_empty() {
            points.push(in_clear());
        }
        if self.edited.load(Ordering::Relaxed) {
            points.push(edits());
        }
        points
    }

    /// The folder decrypted copies of encrypted files are edited in
    /// (ADR-173), made: the session's, the user's alone, and as private as
    /// what a volume's key opens, from the first time it is asked.
    ///
    /// # Errors
    /// When it cannot be made.
    pub fn edits(&self) -> std::io::Result<PathBuf> {
        let folder = edits();
        self.edited.store(true, Ordering::Relaxed);
        crate::folders::private(&crate::folders::in_clear())?;
        crate::folders::private(&folder)?;
        Ok(folder)
    }

    /// Whether `path` is of what a key opened (a decrypted file shown or
    /// edited): private whatever the user chose for drives. By its text.
    fn opened(&self, path: &Path) -> bool {
        path.starts_with(edits())
            || in_clear_of(path).is_some_and(|name| {
                let held = self.held.lock();
                held.in_clear.get(&name).is_some_and(|v| v.id == DECRYPTED)
            })
    }

    /// The key of the volume `id`, where it was read already.
    pub fn key_held(&self, id: &str) -> Option<Arc<Key>> {
        match self.held.lock().keys.get(id) {
            Some((with, Found::Key(key))) if *with == self.chosen(id) => Some(Arc::clone(key)),
            _ => None,
        }
    }

    /// Keep keys in `keyring` where they are to be.
    pub fn use_keyring(&self, keyring: Arc<dyn Keyring>) {
        *self.keyring.write() = Some(keyring);
    }

    /// Call `told` when a key was written on a volume that had none.
    pub fn on_written(&self, told: impl Fn(&Volume) + Send + Sync + 'static) {
        *self.written.write() = Some(Box::new(told));
    }

    /// Call `f` after a mount came or went, or what is chosen for one
    /// changed, for as long as its owner keeps
    /// it: what a plugin holds in memory of a volume goes with the volume.
    pub fn tell_of_mounts(&self, f: &Arc<dyn Fn() + Send + Sync>) {
        let mut told = self.told.lock();
        told.retain(|f| f.strong_count() > 0);
        told.push(Arc::downgrade(f));
    }

    /// Ask `chosen` what the user chose for a volume, by its id, each time
    /// something is kept of its files: from memory.
    pub fn choose_by(&self, chosen: impl Fn(&str) -> Keeping + Send + Sync + 'static) {
        *self.chosen.write() = Some(Box::new(chosen));
    }

    /// What was chosen for the volume `id`.
    pub fn chosen(&self, id: &str) -> Keeping {
        let chosen = self.chosen.read();
        chosen.as_ref().map_or_else(Keeping::default, |ask| ask(id))
    }

    /// A mount was made or let go of: the volumes are told anew, and the
    /// keys of those gone are forgotten, with what memory kept of them.
    /// Asks the table of mounts alone: a volume may answer nothing.
    pub fn mounts_changed(&self) {
        let mut held = self.held.lock();
        let before: Vec<Arc<Volume>> = held.volumes.drain().filter_map(|(_, v)| v).collect();
        let open: Vec<String> = before
            .iter()
            .filter(|volume| self.still_open(volume))
            .map(|volume| volume.id.clone())
            .collect();
        held.keys.retain(|id, _| open.contains(id));
        let (stay, gone): (HashMap<_, _>, HashMap<_, _>) = std::mem::take(&mut held.in_clear)
            .into_iter()
            .partition(|(_, volume)| self.still_open(volume));
        held.in_clear = stay;
        drop(held);
        for name in gone.into_keys() {
            let _ = std::fs::remove_dir_all(in_clear().join(name));
        }
        let mut memory = self.memory.lock();
        // What is kept of files encrypted alone goes with no volume.
        let gone = |id: &Arc<str>| {
            **id != *ALONE && **id != *DECRYPTED && !open.iter().any(|open| **open == **id)
        };
        memory.forget(gone);
        drop(memory);
        // Read here, on a worker: the window asks it from memory.
        self.confidential_mounts();
        self.tell();
    }

    /// Tell whoever asked ([`Self::tell_of_mounts`]): the volumes open, or
    /// what was chosen for one, changed.
    pub(crate) fn tell(&self) {
        // Out of every lock: they ask where the volumes are.
        let told: Vec<_> = self
            .told
            .lock()
            .iter()
            .filter_map(std::sync::Weak::upgrade)
            .collect();
        for f in told {
            f();
        }
    }

    fn still_open(&self, volume: &Volume) -> bool {
        // Files encrypted alone ([`ALONE`]): no volume to go.
        if volume.points.is_empty() {
            return true;
        }
        #[cfg(any(test, feature = "testing"))]
        if let Some(finds) = *self.finds.read() {
            return volume.points.iter().any(|point| finds(point).is_some());
        }
        #[cfg(any(test, feature = "testing"))]
        if let Some(placed) = &*self.placed.read() {
            return placed.iter().any(|(_, id)| *id == volume.id);
        }
        self.points.still_mounted(volume, &self.cache)
    }

    fn look(&self, path: &Path) -> Option<Volume> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(finds) = *self.finds.read() {
            return finds(path);
        }
        #[cfg(any(test, feature = "testing"))]
        if let Some(placed) = &*self.placed.read() {
            let held = placed.iter().find(|(point, _)| path.starts_with(point));
            return held.map(|(point, id)| Volume {
                points: vec![point.clone()],
                device: 0,
                id: id.clone(),
            });
        }
        self.points.holding(path, &self.cache)
    }

    /// Whether the file at `path`, of `flags`, is encrypted by its
    /// filesystem alone where the cache's folder is not.
    fn alone(&self, path: &Path, flags: Option<crate::fs::stat::Flags>) -> bool {
        #[cfg(any(test, feature = "testing"))]
        if let Some(alone) = *self.alone_by.read() {
            return alone(path);
        }
        let _ = path;
        flags.is_some_and(|flags| flags.encrypted) && !self.cache_encrypted()
    }

    fn cache_encrypted(&self) -> bool {
        *self.cache_encrypted.get_or_init(|| {
            let made = self.cache.ancestors().find(|folder| folder.exists());
            made.is_some_and(|folder| crate::fs::stat::flags(folder).encrypted)
        })
    }

    /// Whether the file at `path` is on a confidential volume the user did
    /// not leave as any file's: nothing that cannot be sealed names it (the
    /// desktop's recent files). Stats the path: on a worker, in its lane.
    pub fn is_private(&self, path: &Path) -> bool {
        if self.opened(path) {
            return true;
        }
        match self.holder(path) {
            Holder::Volume(volume) => self.chosen(&volume.id) != Keeping::Open,
            Holder::Alone => self.chosen(ALONE) != Keeping::Open,
            Holder::Neither => false,
        }
    }

    /// The confidential volume holding the file at `path`, whatever the
    /// user chose for it. Stats the path: on a worker, in its lane.
    pub fn volume(&self, path: &Path) -> Option<Arc<Volume>> {
        match self.holder(path) {
            Holder::Volume(volume) => Some(volume),
            Holder::Alone | Holder::Neither => None,
        }
    }

    /// What holds the file at `path`: a confidential volume, its
    /// filesystem encrypting it alone, or neither. One stat of the path.
    fn holder(&self, path: &Path) -> Holder {
        if let Some(name) = in_clear_of(path) {
            return match self.held.lock().in_clear.get(&name).cloned() {
                Some(volume) if volume.id == ALONE || volume.id == DECRYPTED => Holder::Alone,
                Some(volume) => Holder::Volume(volume),
                None => Holder::Neither,
            };
        }
        let asked = crate::fs::stat::device_and_flags(path);
        let found = self.held_by(path, asked.map(|(device, _)| device));
        // A file not there yet (a write proposed) is encrypted as the
        // folder it goes in: what that holds is.
        let flags = || {
            asked.map(|(_, flags)| flags).or_else(|| {
                let made = path
                    .ancestors()
                    .skip(1)
                    .find_map(crate::fs::stat::device_and_flags);
                made.map(|(_, flags)| flags)
            })
        };
        match found {
            Some(volume) => Holder::Volume(volume),
            None if self.alone(path, flags()) => Holder::Alone,
            None => Holder::Neither,
        }
    }

    /// The confidential volume holding `path`, on `device`: known of the
    /// device, else looked for.
    fn held_by(&self, path: &Path, device: Option<u64>) -> Option<Arc<Volume>> {
        // A test's volumes are folders of one device.
        #[cfg(any(test, feature = "testing"))]
        let told_by_device = self.placed.read().is_none();
        #[cfg(not(any(test, feature = "testing")))]
        let told_by_device = true;
        if told_by_device
            && let Some(known) = device.and_then(|d| self.held.lock().volumes.get(&d).cloned())
        {
            return known;
        }
        let found = self.look(path).map(Arc::new);
        if let Some(device) = device {
            self.held.lock().volumes.insert(device, found.clone());
        }
        found
    }

    /// How something of the file at `path` is kept: `to_keep` where it is
    /// being written, which makes the volume's key where it has none.
    pub fn of(&self, path: &Path, to_keep: bool) -> How {
        // What was taken out of a confidential file is as private, and is
        // never there again under the same path: in memory, and forgotten
        // with its volume.
        if let Some(name) = in_clear_of(path) {
            let volume = self.held.lock().in_clear.get(&name).cloned();
            return How::Memory(volume.as_ref().map_or(IN_CLEAR, |v| &v.id).into());
        }
        if self.opened(path) {
            return How::Memory(DECRYPTED.into());
        }
        let volume = match self.holder(path) {
            Holder::Volume(volume) => volume,
            Holder::Alone if self.chosen(ALONE) == Keeping::Open => return How::Plain,
            Holder::Alone => return How::Memory(ALONE.into()),
            Holder::Neither => return How::Plain,
        };
        let in_memory = || How::Memory(volume.id.as_str().into());
        let keeping = self.chosen(&volume.id);
        match keeping {
            Keeping::Open => return How::Plain,
            Keeping::Memory => return in_memory(),
            Keeping::Drive | Keeping::Keyring => {}
        }
        {
            let mut held = self.held.lock();
            loop {
                let since = match held.keys.get(&volume.id) {
                    Some((with, found)) if *with == keeping => match found {
                        Found::Key(key) => return How::Sealed(Arc::clone(key)),
                        Found::None => return in_memory(),
                        Found::Asking(since) => *since,
                    },
                    _ => break,
                };
                if self
                    .found
                    .wait_until(&mut held, since + KEY_WAIT)
                    .timed_out()
                {
                    return in_memory();
                }
            }
            held.keys
                .insert(volume.id.clone(), (keeping, Found::Asking(Instant::now())));
        }
        // Asked out of the lock: a drive may be slow, a keyring wait for
        // the user.
        let found = self.key_of(&volume, keeping, to_keep);
        let mut held = self.held.lock();
        self.found.notify_all();
        match found {
            Ok(Some(key)) => {
                let key = Arc::new(key);
                held.keys
                    .insert(volume.id.clone(), (keeping, Found::Key(Arc::clone(&key))));
                How::Sealed(key)
            }
            // None made yet, and nothing to keep: asked again.
            Ok(None) => {
                held.keys.remove(&volume.id);
                How::Nothing
            }
            Err(error) => {
                tracing::debug!("no key for an encrypted volume's previews: {error:#}");
                held.keys.insert(volume.id.clone(), (keeping, Found::None));
                in_memory()
            }
        }
    }

    /// Where what is taken out of files is written for a while, each kind
    /// in a folder called `name`: for a confidential volume's file (or one
    /// taken out of such a file), in the session's runtime folder, removed
    /// as the volume is let go of; for any other, or one the user chose to
    /// leave as any file's, in the cache. Under the process's number, so
    /// that what one killed left is told from what one running shows
    /// ([`left_behind`]).
    pub fn scratch(self: &Arc<Self>, name: &'static str) -> Scratch {
        let (keeper, private) = (Arc::clone(self), Arc::clone(self));
        Scratch {
            of: Arc::new(move |path| keeper.scratch_of(path, name, false)),
            private: Arc::new(move |path| private.scratch_of(path, name, true)),
        }
    }

    fn scratch_of(&self, path: &Path, name: &str, decrypted: bool) -> std::io::Result<PathBuf> {
        let volume = match in_clear_of(path) {
            Some(volume) => Some(volume),
            // What a key opened: as private as a volume's, whatever the
            // user chose for drives (ADR-172, 5).
            None if decrypted => {
                let volume = Arc::new(Volume {
                    points: Vec::new(),
                    device: 0,
                    id: DECRYPTED.to_owned(),
                });
                let name = blake3::hash(volume.id.as_bytes()).to_hex()[..16].to_owned();
                self.held.lock().in_clear.insert(name.clone(), volume);
                Some(name)
            }
            None => match self.holder(path) {
                Holder::Volume(volume) => Some(volume),
                Holder::Alone => Some(Arc::new(Volume {
                    points: Vec::new(),
                    device: 0,
                    id: ALONE.to_owned(),
                })),
                Holder::Neither => None,
            }
            .filter(|volume| self.chosen(&volume.id) != Keeping::Open)
            .map(|volume| {
                let name = blake3::hash(volume.id.as_bytes()).to_hex()[..16].to_owned();
                self.held.lock().in_clear.insert(name.clone(), volume);
                name
            }),
        };
        let Some(volume) = volume else {
            let folder = self.cache.join(name).join(std::process::id().to_string());
            std::fs::create_dir_all(&folder)?;
            return Ok(folder);
        };
        // Nowhere but there: the cache would keep it readable.
        crate::folders::private(&crate::folders::in_clear())?;
        let folder = in_clear().join(volume).join(name);
        crate::folders::private(&folder)?;
        Ok(folder)
    }

    /// The volume's key, made where it has none and `to_keep`.
    fn key_of(
        &self,
        volume: &Volume,
        keeping: Keeping,
        to_keep: bool,
    ) -> anyhow::Result<Option<Key>> {
        if keeping == Keeping::Keyring {
            return self.in_keyring(volume, to_keep);
        }
        if let Some(key) = volume.points.iter().find_map(|point| written_at(point)) {
            return Ok(Some(key));
        }
        if !to_keep {
            return Ok(None);
        }
        let key = Key::made()?;
        for point in &volume.points {
            match write_at(point, &key) {
                Ok(()) => {
                    if let Some(told) = &*self.written.read() {
                        told(volume);
                    }
                    return Ok(Some(key));
                }
                // Another skwir made it first.
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    return written_at(point)
                        .map(Some)
                        .ok_or_else(|| anyhow::anyhow!("its key cannot be read"));
                }
                Err(error) => tracing::debug!(%error, "no key written on an encrypted volume"),
            }
        }
        // None can be written there: the keyring's, where it opens the
        // volume already.
        let keyring = self.keyring.read().clone();
        anyhow::ensure!(
            keyring.is_some_and(|keyring| keyring.opens(&volume.id)),
            "nothing can be written on it"
        );
        self.in_keyring(volume, to_keep)
    }

    fn in_keyring(&self, volume: &Volume, to_keep: bool) -> anyhow::Result<Option<Key>> {
        let keyring = self.keyring.read().clone();
        let keyring = keyring.ok_or_else(|| anyhow::anyhow!("no keyring"))?;
        if let Some(text) = keyring.key(&volume.id)? {
            let text = zeroize::Zeroizing::new(text);
            let key = Key::read(&text).ok_or_else(|| anyhow::anyhow!("its key is not one"))?;
            return Ok(Some(key));
        }
        if !to_keep {
            return Ok(None);
        }
        let key = Key::made()?;
        keyring.keep(&volume.id, &key.text())?;
        Ok(Some(key))
    }

    /// Forget the key of `volume` wherever it is, so that nobody reads
    /// what it sealed again: the tag ending the names of that, where there
    /// was a key.
    ///
    /// # Errors
    /// When the key could not be removed.
    pub fn forget(&self, volume: &Volume) -> anyhow::Result<Option<String>> {
        let mut tag = None;
        for point in &volume.points {
            if let Some(key) = written_at(point) {
                tag = Some(key.tag);
                std::fs::remove_file(point.join(KEY_FILE))?;
            }
        }
        let keyring = self.keyring.read().clone();
        if let Some(keyring) = keyring
            && let Ok(Some(text)) = keyring.key(&volume.id)
        {
            let text = zeroize::Zeroizing::new(text);
            tag = tag.or(Key::read(&text).map(|key| key.tag));
            keyring.forget(&volume.id)?;
        }
        self.held.lock().keys.remove(&volume.id);
        self.memory.lock().forget(|id| **id == *volume.id);
        Ok(tag)
    }

    pub(crate) fn remembered(&self, id: &Arc<str>, name: blake3::Hash) -> Option<Arc<[u8]>> {
        self.memory
            .lock()
            .values
            .get(&(Arc::clone(id), name))
            .cloned()
    }

    pub(crate) fn remember(&self, id: &Arc<str>, name: blake3::Hash, value: Option<&[u8]>) {
        self.memory.lock().keep((Arc::clone(id), name), value);
    }
}

impl Memory {
    fn keep(&mut self, at: (Arc<str>, blake3::Hash), value: Option<&[u8]>) {
        if let Some(before) = self.values.remove(&at) {
            self.bytes -= before.len();
            self.order.retain(|kept| *kept != at);
        }
        let Some(value) = value.filter(|value| value.len() <= IN_MEMORY) else {
            return;
        };
        self.bytes += value.len();
        self.values.insert(at.clone(), value.into());
        self.order.push_back(at);
        while self.bytes > IN_MEMORY {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(gone) = self.values.remove(&oldest) {
                self.bytes -= gone.len();
            }
        }
    }

    fn forget(&mut self, gone: impl Fn(&Arc<str>) -> bool) {
        self.values.retain(|(id, _), _| !gone(id));
        self.order.retain(|(id, _)| !gone(id));
        self.bytes = self.values.values().map(|value| value.len()).sum();
    }
}

/// The key written at a volume's root `point`.
fn written_at(point: &Path) -> Option<Key> {
    use std::io::Read as _;
    let file = crate::fs::file::open_regular_unfollowed(&point.join(KEY_FILE)).ok()?;
    // Room for all it reads, so that nothing is moved and left unwiped.
    let mut text = zeroize::Zeroizing::new(String::with_capacity(4096 + 64));
    file.take(4096).read_to_string(&mut text).ok()?;
    Key::read(&text)
}

/// Write `key` at a volume's root `point`, never over one there: whole
/// where the volume can put a file in place only if none is there, else
/// in one write.
fn write_at(point: &Path, key: &Key) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut text = zeroize::Zeroizing::new(String::with_capacity(SAID.len() + 65));
    text.push_str(SAID);
    text.push_str(&key.text());
    text.push('\n');
    let at = point.join(KEY_FILE);
    // Another computer's skwir made it: read, never replaced.
    if at.symlink_metadata().is_ok() {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    let mut staged = tempfile::Builder::new()
        .prefix(".skwir-")
        .tempfile_in(point)?;
    staged.write_all(text.as_bytes())?;
    staged.as_file().sync_all()?;
    match staged.persist_noclobber(&at) {
        Ok(_) => {}
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(error.error);
        }
        Err(_) => {
            let mut file = std::fs::File::create_new(&at)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
        }
    }
    crate::fs::hidden::made(&at);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names and the ciphers are derived as before their keys were
    /// wiped (ADR-176): what was sealed then opens.
    #[test]
    fn what_was_sealed_before_keys_were_wiped_opens() {
        let key = Key::made().unwrap();
        let secret = key.secret.bytes();
        let tag = blake3::derive_key("skwir 2026-12-20 cache tag", secret);
        assert_eq!(key.tag(), &blake3::Hash::from(tag).to_hex()[..8]);
        let naming = blake3::derive_key("skwir 2026-12-20 cache names", secret);
        let mut hasher = blake3::Hasher::new_keyed(&naming);
        hasher.update(&5u64.to_le_bytes());
        hasher.update(b"thumb");
        hasher.update("it's \u{e9}t\u{e9}".as_bytes());
        let name = hasher.finalize();
        assert_eq!(key.name("thumb", "it's \u{e9}t\u{e9}".as_bytes()), name);
        // Sealed by the cipher as it was made before.
        let mut hasher = blake3::Hasher::new_derive_key("skwir 2026-12-20 cache values");
        hasher.update(secret);
        hasher.update(name.as_bytes());
        let before = UnboundKey::new(&AES_256_GCM, hasher.finalize().as_bytes()).unwrap();
        let mut sealed = vec![7; NONCE_LEN];
        sealed.extend_from_slice(b"a picture");
        let tag = LessSafeKey::new(before)
            .seal_in_place_separate_tag(
                Nonce::assume_unique_for_key([7; NONCE_LEN]),
                Aad::from(name.as_bytes()),
                &mut sealed[NONCE_LEN..],
            )
            .unwrap();
        sealed.extend_from_slice(tag.as_ref());
        assert_eq!(key.open(&name, sealed).as_deref(), Some(&b"a picture"[..]));
    }

    /// A keyring slow to answer, as one read over the bus.
    #[derive(Default)]
    struct Slow(Mutex<HashMap<String, String>>);

    impl Keyring for Slow {
        fn key(&self, id: &str) -> anyhow::Result<Option<String>> {
            std::thread::sleep(Duration::from_millis(100));
            Ok(self.0.lock().get(id).cloned())
        }
        fn keep(&self, id: &str, key: &str) -> anyhow::Result<()> {
            self.0.lock().insert(id.to_owned(), key.to_owned());
            Ok(())
        }
        fn forget(&self, id: &str) -> anyhow::Result<()> {
            self.0.lock().remove(id);
            Ok(())
        }
        fn opens(&self, _: &str) -> bool {
            true
        }
    }

    fn drive(path: &Path) -> Option<Volume> {
        Some(Volume {
            points: vec![
                path.ancestors()
                    .find(|a| a.ends_with("drive"))?
                    .to_path_buf(),
            ],
            device: 0,
            id: "a-drive".into(),
        })
    }

    /// A file its filesystem encrypts alone (fscrypt, EFS), where the
    /// cache's folder is not, has what is kept of it in memory, is private,
    /// and what is taken out of it goes beside it in the session's folder;
    /// left as any file's by the user's choice, it is kept as any.
    #[test]
    fn a_file_encrypted_alone_is_kept_in_memory() {
        let tmp = tempfile::tempdir().unwrap();
        let keeper = Arc::new(Keeper::new(tmp.path().join("cache")));
        keeper.stand_in_alone(|path| path.components().any(|c| c.as_os_str() == "diary"));
        let (inside, outside) = (tmp.path().join("diary/l'été.jpg"), tmp.path().join("a.jpg"));
        for file in [&inside, &outside] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"a picture").unwrap();
        }
        assert!(matches!(keeper.of(&inside, true), How::Memory(id) if &*id == ALONE));
        assert!(matches!(keeper.of(&outside, true), How::Plain));
        assert!(keeper.is_private(&inside) && !keeper.is_private(&outside));
        assert!(
            keeper.volume(&inside).is_none(),
            "no drive to offer a choice for"
        );
        let privacy = crate::permissions::Privacy::ruled(crate::exclusions::Rule::default())
            .with_volumes(Arc::clone(&keeper));
        let mut checker = privacy.checker();
        assert!(checker.holds(&inside) && !checker.holds(&outside));
        assert!(checker.holds(&tmp.path().join("diary/not written yet.txt")));
        drop(checker);
        let scratch = keeper.scratch("members").of(&inside).unwrap();
        assert!(
            !scratch.starts_with(tmp.path().join("cache")),
            "{scratch:?}"
        );
        let member = scratch.join("a page.png");
        assert!(matches!(keeper.of(&member, true), How::Memory(id) if &*id == ALONE));
        keeper.mounts_changed();
        assert!(scratch.is_dir(), "kept while shown: no volume goes");
        keeper.choose_by(|_| Keeping::Open);
        assert!(matches!(keeper.of(&inside, true), How::Plain));
        assert!(!keeper.is_private(&inside));
    }

    /// A decrypted file, shown or edited, is private with no encrypted
    /// volume mounted, and whatever the user chose for drives: told to no
    /// agent, and what is kept of it stays in memory.
    #[test]
    fn what_a_key_opened_is_private_whatever_is_mounted() {
        let tmp = tempfile::tempdir().unwrap();
        let sealed = tmp.path().join("diary.txt.age");
        std::fs::write(&sealed, b"").unwrap();
        let keeper = Arc::new(Keeper::new(tmp.path().join("cache")));
        keeper.stand_in(|_| None);
        keeper.stand_in_at([]);
        keeper.choose_by(|_| Keeping::Open);
        assert!(keeper.private_points().is_empty(), "nothing opened yet");
        let shown = keeper
            .scratch("members")
            .private_of(&sealed)
            .unwrap()
            .join("diary.txt");
        let edited = keeper.edits().unwrap().join("one/diary.txt");
        let privacy = crate::permissions::Privacy::ruled(crate::exclusions::Rule::default())
            .with_volumes(Arc::clone(&keeper));
        let mut checker = privacy.checker();
        for clear in [&shown, &edited] {
            assert!(checker.holds(clear), "{clear:?}");
            assert!(keeper.is_private(clear), "{clear:?}");
            assert!(matches!(keeper.of(clear, true), How::Memory(id) if &*id == DECRYPTED));
        }
        assert!(!checker.holds(&sealed), "the encrypted file is any file");
    }

    /// A folder of thumbnails is asked for at once as a drive is opened:
    /// whoever asks while the key is looked for has it too, or what is
    /// kept would be made again.
    #[test]
    fn everyone_asking_as_a_drive_opens_has_its_key() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("drive/a.png");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"").unwrap();
        let keyring = Arc::new(Slow::default());
        let opened = || {
            let keeper = Keeper::new(tmp.path().join("cache"));
            keeper.stand_in(drive);
            keeper.choose_by(|_| Keeping::Keyring);
            keeper.use_keyring(Arc::clone(&keyring) as Arc<dyn Keyring>);
            keeper
        };
        let How::Sealed(made) = opened().of(&file, true) else {
            panic!("a key is made");
        };
        let again = opened();
        std::thread::scope(|threads| {
            let asked: Vec<_> = (0..8)
                .map(|_| threads.spawn(|| again.of(&file, false)))
                .collect();
            for asked in asked {
                let How::Sealed(key) = asked.join().unwrap() else {
                    panic!("told to do without the key");
                };
                assert_eq!(key.tag(), made.tag());
            }
        });
        // What is taken out of its files is written in the session's
        // folder, what is taken out of those beside it, and all goes as
        // the drive does.
        let again = Arc::new(again);
        let scratch = again.scratch("members");
        let member = scratch.of(&file).unwrap().join("inner.zip");
        assert!(member.starts_with(crate::folders::in_clear()));
        std::fs::write(&member, b"a member").unwrap();
        assert_eq!(scratch.of(&member).unwrap(), member.parent().unwrap());
        assert!(matches!(again.of(&member, true), How::Memory(id) if &*id == "a-drive"));
        // Any other file's in the cache. Asked of another keeper: one knows
        // a volume by its device, which the two share here.
        let plain = tmp.path().join("plain.zip");
        std::fs::write(&plain, b"").unwrap();
        let cache = tmp.path().join("cache");
        let others = Arc::new(Keeper::new(cache.clone()));
        others.stand_in(drive);
        assert!(
            others
                .scratch("members")
                .of(&plain)
                .unwrap()
                .starts_with(cache)
        );
        again.mounts_changed();
        assert!(member.exists(), "the drive is still there");
        // Forgotten: what it sealed is found by its tag, and read no more.
        let volume = again.volume(&file).unwrap();
        assert_eq!(again.forget(&volume).unwrap().as_deref(), Some(made.tag()));
        assert!(matches!(again.of(&file, false), How::Nothing));
        again.stand_in(|_| None);
        again.mounts_changed();
        assert!(!member.exists(), "it goes with its drive");
        assert!(matches!(again.of(&member, true), How::Memory(_)));
    }
}
