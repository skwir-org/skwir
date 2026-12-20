//! The throwaway cache: content-addressed, namespaced per plugin, deletable
//! at any time with no loss beyond recomputation.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::sealed::{How, Keeper};

/// How the cache is laid out, which names the folder it is kept in under
/// skwir's cache folder. Raised by a release that would misread what an
/// older one cached (a value's encoding changed, not its key): the app
/// then starts with an empty cache, which is always safe, and the release
/// notes say so (`Cache::open`).
pub const LAYOUT: u32 = 1;

/// Root of the cache directory.
#[derive(Clone, Debug)]
pub struct Cache {
    root: PathBuf,
    keeper: Arc<Keeper>,
}

impl Cache {
    /// The system's cache folder of skwir's (`$XDG_CACHE_HOME/skwir` on
    /// Linux): `crate::folders::cache`.
    pub fn default_root() -> PathBuf {
        crate::folders::cache().unwrap_or_else(|| std::env::temp_dir().join("skwir"))
    }

    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Cache {
            keeper: Arc::new(Keeper::new(root.clone())),
            root,
        }
    }

    /// What decides how the cache keeps what it keeps of a confidential
    /// volume's files.
    pub fn keeper(&self) -> &Arc<Keeper> {
        &self.keeper
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// A namespaced slot. `namespace` is the plugin id.
    pub fn namespace(&self, namespace: &str) -> CacheSlot {
        CacheSlot {
            dir: self.root.join(namespace),
            root: self.root.clone(),
            keeper: Arc::clone(&self.keeper),
        }
    }

    /// The cache the app uses in `base`, skwir's cache folder: the folder
    /// [`LAYOUT`] names in it, made when something is first cached. An
    /// older layout's folder there is deleted on a thread of its own, so
    /// starting never waits for it. Nothing else is: what else `base`
    /// holds is another's (the media worker's plugin registry), and a
    /// newer layout's is a newer skwir's, run again later.
    pub fn open(base: impl Into<PathBuf>) -> Self {
        let base = base.into();
        let older = |entry: &std::fs::DirEntry| {
            entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u32>().ok())
                .is_some_and(|layout| layout < LAYOUT)
        };
        let stale: Vec<PathBuf> = std::fs::read_dir(&base)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(older)
                    .map(|entry| entry.path())
                    .collect()
            })
            .unwrap_or_default();
        if !stale.is_empty() {
            tracing::info!("deleting what older layouts of the cache left");
            let _ = std::thread::Builder::new()
                .name("cache-layouts".into())
                .spawn(move || {
                    for path in stale {
                        let gone = if path.is_dir() {
                            std::fs::remove_dir_all(&path)
                        } else {
                            std::fs::remove_file(&path)
                        };
                        if let Err(error) = gone {
                            tracing::warn!("cannot delete an older cache: {error}");
                        }
                    }
                });
        }
        Cache::new(base.join(LAYOUT.to_string()))
    }

    /// Delete what a forgotten key sealed, whoever kept it: every value
    /// whose name ends with the key's `tag`. Lists the whole cache: on a
    /// worker. What cannot be deleted stays, read by nobody.
    pub(crate) fn remove_sealed(&self, tag: &str) {
        let mut folders = vec![self.root.clone()];
        while let Some(folder) = folders.pop() {
            let Ok(entries) = std::fs::read_dir(folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    folders.push(path);
                } else if path.extension().is_some_and(|ending| ending == tag) {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
    }

    /// Delete everything. Always safe.
    pub fn clear(&self) -> std::io::Result<()> {
        match std::fs::remove_dir_all(&self.root) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }
}

/// One plugin's corner of the cache. Keys are hashed; values are files,
/// read and written through what they are of: a file ([`Self::of`]) or
/// nothing a file holds ([`Self::ours`]).
#[derive(Clone, Debug)]
pub struct CacheSlot {
    dir: PathBuf,
    root: PathBuf,
    keeper: Arc<Keeper>,
}

/// What a slot keeps of one file, or of none: the one way its values are
/// read and written, so that what is kept of a confidential volume's file
/// is sealed whoever keeps it (ADR-172, 2).
#[derive(Clone, Debug)]
pub struct Kept {
    slot: CacheSlot,
    /// The file it is of; `None` for what says nothing of any.
    of: Option<PathBuf>,
}

/// Where a value is.
enum At {
    File(PathBuf),
    Sealed(PathBuf, blake3::Hash, Arc<crate::sealed::Key>),
    Memory(Arc<str>, blake3::Hash),
}

impl CacheSlot {
    /// After `written` bytes were put: bound this namespace to `budget`
    /// (`trim_to_bytes`) once an eighth of it was written since it was
    /// last bound, the first write of the process included (what an
    /// earlier run left counts). A trim lists and stats every file of the
    /// namespace: after every write, a search through a document of a
    /// thousand pages not kept yet listed the folder a thousand times.
    /// A write counts the blocks it takes (`stat::BLOCK`): a record of a
    /// few bytes costs one. Worker-only, as `trim_to_bytes`.
    pub fn trim_soon(&self, written: u64, budget: u64) {
        static WRITTEN: std::sync::LazyLock<
            parking_lot::Mutex<std::collections::HashMap<PathBuf, u64>>,
        > = std::sync::LazyLock::new(Default::default);
        let block = crate::fs::stat::BLOCK;
        let written = written.div_ceil(block).max(1).saturating_mul(block);
        let due = {
            let mut all = WRITTEN.lock();
            let since = all.entry(self.dir.clone()).or_insert(u64::MAX / 2);
            *since = since.saturating_add(written);
            let due = *since >= budget / 8;
            if due {
                *since = 0;
            }
            due
        };
        if due && let Err(error) = self.trim_to_bytes(budget) {
            tracing::debug!(%error, "trimming the cache");
        }
    }

    /// Bound this namespace's disk usage by removing its oldest files,
    /// each counted as what it takes on the volume (`stat::allocated`): a
    /// namespace of small records takes a block each, many times what
    /// their bytes add up to. Worker-only maintenance; never call from
    /// render or command dispatch.
    /// Another process may be writing and trimming the same cache: a file
    /// or bucket that vanishes mid-walk is skipped, not an error.
    pub fn trim_to_bytes(&self, budget: u64) -> std::io::Result<()> {
        let mut files = Vec::new();
        let mut total = 0u64;
        let buckets = match std::fs::read_dir(&self.dir) {
            Ok(buckets) => buckets,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        for bucket in buckets.flatten() {
            if !bucket.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(bucket.path()) else {
                continue;
            };
            for file in entries.flatten() {
                let Ok(metadata) = file.metadata() else {
                    continue;
                };
                if !metadata.is_file() {
                    continue;
                }
                let Ok(modified) = metadata.modified() else {
                    continue;
                };
                let taken = crate::fs::stat::allocated(&metadata);
                total = total.saturating_add(taken);
                files.push((modified, taken, file.path()));
            }
        }
        files.sort_by_key(|(time, _, _)| *time);
        for (_, bytes, path) in files {
            if total <= budget {
                break;
            }
            if std::fs::remove_file(path).is_ok() {
                total = total.saturating_sub(bytes);
            }
        }
        Ok(())
    }

    fn path_for(&self, key: &[u8]) -> PathBuf {
        let h = blake3::hash(key).to_hex();
        self.dir.join(&h[..2]).join(&h[2..])
    }

    /// A slot of its own inside this one, `name` apart from the values'
    /// buckets: trimmed apart, cleared with the cache.
    pub fn within(&self, name: &str) -> CacheSlot {
        CacheSlot {
            dir: self.dir.join(name),
            root: self.root.clone(),
            keeper: Arc::clone(&self.keeper),
        }
    }

    /// What is kept of the file at `path`, a link followed: whatever is
    /// worked out of its bytes, its name or its notes. Sealed, or in
    /// memory alone, where its volume is confidential. Its methods stat
    /// the path: on a worker, in its lane.
    pub fn of(&self, path: &Path) -> Kept {
        Kept {
            slot: self.clone(),
            of: Some(path.to_path_buf()),
        }
    }

    /// What is kept of no file: a tool's answers, a map's tiles, the look
    /// of the desktop. Never what names a file or was read in one.
    pub fn ours(&self) -> Kept {
        Kept {
            slot: self.clone(),
            of: None,
        }
    }

    /// What decides how what is kept of a file is kept.
    pub fn keeper(&self) -> &Arc<Keeper> {
        &self.keeper
    }

    /// A folder of the slot's own, beside its values, for files a program
    /// keeps under names of its choosing (a plugin's compiled module):
    /// deleted with the cache, like the rest.
    pub fn folder(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
}

impl Kept {
    /// Whether it is of a file whose volume is confidential, so that
    /// nothing of it may be kept but here (the desktop's shared cache).
    /// Not one the user chose to leave as any file's. On a worker, in the
    /// file's lane.
    pub fn is_confidential(&self) -> bool {
        self.of
            .as_ref()
            .is_some_and(|path| !matches!(self.slot.keeper.of(path, false), How::Plain))
    }

    /// Where the value of `key` is, or goes (`to_keep`); `None` where
    /// nothing can be there yet.
    fn at(&self, key: &[u8], to_keep: bool) -> Option<At> {
        let how = match &self.of {
            Some(path) => self.slot.keeper.of(path, to_keep),
            None => How::Plain,
        };
        // A sealed value is named by its slot too, as its folder is.
        let slot = || {
            let dir = self.slot.dir.strip_prefix(&self.slot.root);
            dir.unwrap_or(&self.slot.dir).to_string_lossy().into_owned()
        };
        Some(match how {
            How::Plain => At::File(self.slot.path_for(key)),
            How::Sealed(sealing) => {
                let name = sealing.name(&slot(), key);
                let hex = name.to_hex();
                let file = format!("{}.{}", &hex[2..], sealing.tag());
                At::Sealed(self.slot.dir.join(&hex[..2]).join(file), name, sealing)
            }
            How::Memory(volume) => {
                let mut hasher = blake3::Hasher::new();
                hasher.update(slot().as_bytes());
                hasher.update(&[0]);
                hasher.update(key);
                At::Memory(volume, hasher.finalize())
            }
            How::Nothing => return None,
        })
    }

    pub fn get(&self, key: &[u8]) -> Option<Vec<u8>> {
        match self.at(key, false)? {
            At::File(path) => std::fs::read(path).ok(),
            At::Sealed(path, name, sealing) => sealing.open(&name, std::fs::read(path).ok()?),
            At::Memory(volume, name) => {
                let value = self.slot.keeper.remembered(&volume, name)?;
                Some(value.to_vec())
            }
        }
    }

    /// The value of `key` as a file opened, to be read in parts or copied
    /// whole without holding it in memory. One that is sealed, or in
    /// memory, is a file without a name in the session's runtime folder.
    pub fn open(&self, key: &[u8]) -> Option<std::fs::File> {
        use std::io::{Seek as _, Write as _};
        if let At::File(path) = self.at(key, false)? {
            return crate::fs::file::open_regular(&path).ok();
        }
        let value = self.get(key)?;
        let folder = crate::folders::runtime()?;
        crate::folders::private(&folder).ok()?;
        let mut file = tempfile::tempfile_in(folder).ok()?;
        file.write_all(&value).ok()?;
        file.rewind().ok()?;
        Some(file)
    }

    /// Write atomically (a uniquely named temp file, then a rename) so
    /// readers never see a partial value and concurrent writers never share
    /// a temp file.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn put(&self, key: &[u8], value: &[u8]) -> std::io::Result<()> {
        match self.at(key, true) {
            None => Ok(()),
            Some(At::File(path)) => write(&path, value),
            Some(At::Sealed(path, name, sealing)) => write(&path, &sealing.seal(&name, value)?),
            Some(At::Memory(volume, name)) => {
                self.slot.keeper.remember(&volume, name, Some(value));
                Ok(())
            }
        }
    }

    /// Forget the value of `key`.
    ///
    /// # Errors
    /// When it is there and cannot be removed.
    pub fn remove(&self, key: &[u8]) -> std::io::Result<()> {
        let path = match self.at(key, false) {
            None => return Ok(()),
            Some(At::File(path) | At::Sealed(path, ..)) => path,
            Some(At::Memory(volume, name)) => {
                self.slot.keeper.remember(&volume, name, None);
                return Ok(());
            }
        };
        match std::fs::remove_file(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }

    /// [`CacheSlot::trim_soon`] of its slot.
    pub fn trim_soon(&self, written: u64, budget: u64) {
        self.slot.trim_soon(written, budget);
    }
}

fn write(path: &Path, value: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let parent = path.parent().expect("cache path has parent");
    std::fs::create_dir_all(parent)?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".tmp-")
        .tempfile_in(parent)?;
    tmp.write_all(value)?;
    crate::fs::file::take_place(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pruning_bounds_one_namespace_without_touching_another() {
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::new(root.path());
        let previews = cache.namespace("previews");
        let other = cache.namespace("other");
        other.ours().put(b"keep", b"keep").unwrap();
        previews.ours().put(b"first", &[1; 100]).unwrap();
        previews.ours().put(b"second", &[2; 100]).unwrap();
        previews.trim_to_bytes(100).unwrap();
        let retained = [b"first".as_slice(), b"second".as_slice()]
            .iter()
            .filter_map(|key| previews.ours().get(key))
            .map(|v| v.len())
            .sum::<usize>();
        assert!(retained <= 100);
        assert_eq!(other.ours().get(b"keep").unwrap(), b"keep");
        previews.trim_to_bytes(0).unwrap();
        assert!(
            previews.ours().get(b"first").is_none() && previews.ours().get(b"second").is_none()
        );
    }

    #[test]
    fn what_older_layouts_left_goes_and_this_one_stays() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("skwir");
        let older = base.join((LAYOUT - 1).to_string());
        std::fs::create_dir_all(older.join("tags/ab")).unwrap();
        std::fs::write(older.join("tags/ab/cd"), b"of an older layout").unwrap();
        // Another's, and a newer skwir's: kept.
        std::fs::create_dir_all(base.join("gstreamer")).unwrap();
        std::fs::write(base.join("gstreamer/registry-x86_64.bin"), b"").unwrap();
        let newer = base.join((LAYOUT + 1).to_string());
        std::fs::create_dir_all(&newer).unwrap();
        let cache = Cache::open(&base);
        assert_eq!(cache.root(), base.join(LAYOUT.to_string()));
        assert!(!cache.root().exists(), "made when something is cached");
        cache.namespace("tags").ours().put(b"key", b"kept").unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while older.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!older.exists());
        assert!(base.join("gstreamer/registry-x86_64.bin").is_file() && newer.is_dir());
        assert_eq!(
            Cache::open(&base)
                .namespace("tags")
                .ours()
                .get(b"key")
                .as_deref(),
            Some(&b"kept"[..]),
            "this layout's cache is kept"
        );
    }

    /// A folder of the test's that stands for an encrypted drive, and one
    /// it has "unlocked" beside it.
    fn drive(path: &Path) -> Option<crate::fs::confidential::Volume> {
        let point = path.ancestors().find(|a| a.ends_with("drive"))?;
        point.is_dir().then(|| crate::fs::confidential::Volume {
            points: vec![point.to_path_buf()],
            device: 0,
            id: "a-drive".into(),
        })
    }

    /// Every file below `root`, whole.
    fn files(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut found = Vec::new();
        let mut folders = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                if entry.path().is_dir() {
                    folders.push(entry.path());
                } else {
                    found.push((entry.path(), std::fs::read(entry.path()).unwrap()));
                }
            }
        }
        found
    }

    fn sealing_cache(tmp: &Path) -> (Cache, PathBuf) {
        let cache = Cache::new(tmp.join("cache"));
        cache.keeper().stand_in(drive);
        let file = tmp.join("drive/Holiday.jpg");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"a picture").unwrap();
        (cache, file)
    }

    #[test]
    fn what_is_kept_of_a_locked_drive_is_read_by_nobody_and_is_there_again() {
        let tmp = tempfile::tempdir().unwrap();
        let (cache, file) = sealing_cache(tmp.path());
        let slot = cache.namespace("previews");
        assert_eq!(slot.of(&file).get(b"Holiday.jpg"), None);
        let key = tmp.path().join("drive").join(crate::sealed::KEY_FILE);
        assert!(!key.exists(), "made once there is something to keep");
        slot.of(&file).put(b"Holiday.jpg", b"the picture").unwrap();
        assert_eq!(
            slot.of(&file).get(b"Holiday.jpg").as_deref(),
            Some(&b"the picture"[..])
        );
        let kept = files(cache.root());
        assert_eq!(kept.len(), 1);
        let reads =
            |haystack: &[u8], needle: &[u8]| haystack.windows(needle.len()).any(|w| w == needle);
        assert!(!reads(&kept[0].1, b"the picture"));
        let plain = slot.path_for(b"Holiday.jpg");
        assert!(!plain.exists(), "its name is the key's to tell");
        // Locked: its folder is gone, and so is the key.
        let away = tmp.path().join("away");
        std::fs::rename(tmp.path().join("drive"), &away).unwrap();
        cache.keeper().mounts_changed();
        assert_eq!(slot.of(&file).get(b"Holiday.jpg"), None);
        // Another skwir, the drive open again: there at once.
        std::fs::rename(&away, tmp.path().join("drive")).unwrap();
        let again = Cache::new(cache.root());
        again.keeper().stand_in(drive);
        let of = again.namespace("previews").of(&file);
        assert_eq!(of.get(b"Holiday.jpg").as_deref(), Some(&b"the picture"[..]));
        // Not another slot's, nor one changed since.
        assert_eq!(
            again.namespace("fields").of(&file).get(b"Holiday.jpg"),
            None
        );
        let (at, mut bytes) = files(cache.root()).remove(0);
        bytes[20] ^= 1;
        std::fs::write(at, bytes).unwrap();
        assert_eq!(of.get(b"Holiday.jpg"), None);
    }

    #[test]
    fn the_user_chooses_what_is_kept_of_a_drive() {
        use crate::sealed::Keeping;
        let tmp = tempfile::tempdir().unwrap();
        let (cache, file) = sealing_cache(tmp.path());
        let slot = cache.namespace("previews");
        let key = tmp.path().join("drive").join(crate::sealed::KEY_FILE);
        // In memory: nothing anywhere.
        cache.keeper().choose_by(|_| Keeping::Memory);
        slot.of(&file).put(b"k", b"value").unwrap();
        assert_eq!(slot.of(&file).get(b"k").as_deref(), Some(&b"value"[..]));
        assert!(files(cache.root()).is_empty() && !key.exists());
        // The keyring's, for this drive alone, with none to ask: in memory.
        cache.keeper().choose_by(|id| match id {
            "a-drive" => Keeping::Keyring,
            _ => Keeping::Drive,
        });
        slot.of(&file).put(b"k", b"value").unwrap();
        assert!(files(cache.root()).is_empty() && !key.exists());
        // As any file's.
        cache.keeper().choose_by(|_| Keeping::Open);
        slot.of(&file).put(b"k", b"value").unwrap();
        assert_eq!(files(cache.root())[0].1, b"value");
        assert!(!key.exists());
    }
}
