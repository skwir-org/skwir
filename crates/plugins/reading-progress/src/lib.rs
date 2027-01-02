//! Toggleable plugin that remembers reading progress in Skwir's own reader.
//!
//! Entries are keyed by [`FileId`] (device + inode) so progress survives
//! renames, stored in `reading-progress.toml` beside `state.toml` (outside the
//! deletable cache), and bounded to [`MAX_ENTRIES`]. No settings or commands
//! are exposed to agents, and `App` skips encrypted volumes before calling in.

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use skwir_core::CancelToken;
use skwir_core::app::App;
use skwir_core::entry::FileId;
use skwir_core::plugin::{Group, Plugin};
use skwir_core::reading_progress::{ReadProgress, ReadingProgressStore};
use skwir_core::scheduler::Priority;
use skwir_core::words;
use skwir_core::words::Words;

const ID: &str = "reading-progress";
const FILE_NAME: &str = "reading-progress.toml";
/// Maximum number of documents remembered between runs.
pub const MAX_ENTRIES: usize = 2_000;

#[derive(Default, Serialize, Deserialize)]
struct Persisted {
    #[serde(default)]
    entries: BTreeMap<String, ReadProgress>,
}

fn encode_key(file: FileId) -> String {
    format!("{}:{}", file.dev, file.ino)
}

fn decode_key(key: &str) -> Option<FileId> {
    let (dev, ino) = key.split_once(':')?;
    Some(FileId::new(dev.parse().ok()?, ino.parse().ok()?))
}

fn unix_now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs().cast_signed())
}

/// Bounded in-memory reading-progress store persisted beside `state.toml`.
pub struct Store {
    entries: RwLock<HashMap<FileId, ReadProgress>>,
    path: Option<PathBuf>,
    max_entries: usize,
    revision: AtomicU64,
    dirty: AtomicBool,
    saving: AtomicBool,
    app: Option<Weak<App>>,
}

impl Store {
    /// Load persisted entries from `path` (if present and readable).
    #[must_use]
    pub fn open(path: Option<PathBuf>, max_entries: usize, app: Option<Weak<App>>) -> Self {
        let mut entries = HashMap::new();
        if let Some(ref file) = path
            && let Ok(text) = std::fs::read_to_string(file)
        {
            match toml::from_str::<Persisted>(&text) {
                Ok(parsed) => {
                    for (k, v) in parsed.entries {
                        if let Some(id) = decode_key(&k) {
                            entries.insert(id, v);
                        }
                    }
                    enforce_cap(&mut entries, max_entries);
                }
                Err(error) => {
                    tracing::warn!(%error, "reading-progress file unreadable; starting empty");
                }
            }
        }
        Self {
            entries: RwLock::new(entries),
            path,
            max_entries,
            revision: AtomicU64::new(0),
            dirty: AtomicBool::new(false),
            saving: AtomicBool::new(false),
            app,
        }
    }

    /// Monotonically increasing revision bumped whenever stored progress changes.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    /// Snapshot and atomically persist entries to disk if dirty.
    pub fn flush(&self) -> std::io::Result<()> {
        let Some(ref path) = self.path else {
            self.dirty.store(false, Ordering::Release);
            return Ok(());
        };
        if !self.dirty.swap(false, Ordering::AcqRel) {
            return Ok(());
        }
        let persisted = {
            let guard = self.entries.read();
            let entries = guard
                .iter()
                .map(|(&id, &prog)| (encode_key(id), prog))
                .collect();
            Persisted { entries }
        };
        let encoded = match toml::to_string(&persisted) {
            Ok(s) => s,
            Err(error) => {
                tracing::warn!(%error, "failed to encode reading progress");
                return Ok(());
            }
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
            let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
            tmp.write_all(encoded.as_bytes())?;
            tmp.as_file().sync_all()?;
            tmp.persist(path).map_err(|e| e.error)?;
        }
        Ok(())
    }

    fn schedule_flush(self: &Arc<Self>) {
        if self.path.is_none() {
            return;
        }
        self.dirty.store(true, Ordering::Release);
        let Some(app) = self.app.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        if self
            .saving
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let this = Arc::clone(self);
        app.scheduler.spawn(
            Priority::Background,
            "reading-progress",
            CancelToken::new(),
            move || {
                loop {
                    if let Err(error) = this.flush() {
                        tracing::warn!(%error, "failed to save reading progress");
                        break;
                    }
                    if !this.dirty.load(Ordering::Acquire) {
                        break;
                    }
                }
                this.saving.store(false, Ordering::Release);
                if this.dirty.load(Ordering::Acquire)
                    && this
                        .saving
                        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
                {
                    let _ = this.flush();
                    this.saving.store(false, Ordering::Release);
                }
            },
        );
    }
}

fn enforce_cap(entries: &mut HashMap<FileId, ReadProgress>, cap: usize) {
    if entries.len() <= cap {
        return;
    }
    let mut by_age: Vec<(i64, FileId)> =
        entries.iter().map(|(&id, p)| (p.updated_at, id)).collect();
    by_age.sort_unstable_by_key(|&(ts, id)| (ts, id.dev, id.ino));
    let drop_count = entries.len().saturating_sub(cap);
    for (_, id) in by_age.into_iter().take(drop_count) {
        entries.remove(&id);
    }
}

impl ReadingProgressStore for Store {
    fn get(&self, file: FileId) -> Option<ReadProgress> {
        self.entries.read().get(&file).copied()
    }

    fn record(&self, file: FileId, page_index: u32, page_count: Option<u32>) -> bool {
        let now = unix_now_secs();
        let mut guard = self.entries.write();
        let next = match guard.get(&file).copied() {
            // Bare open must not wipe previously saved progress.
            Some(existing) if page_index == 0 && page_count.is_none() => ReadProgress {
                page_index: existing.page_index,
                page_count: existing.page_count,
                updated_at: now,
            },
            Some(existing) => ReadProgress {
                page_index,
                page_count: page_count.or(existing.page_count),
                updated_at: now,
            },
            None => ReadProgress {
                page_index,
                page_count,
                updated_at: now,
            },
        };
        let changed = guard.get(&file).is_none_or(|prev| {
            prev.page_index != next.page_index || prev.page_count != next.page_count
        });
        guard.insert(file, next);
        enforce_cap(&mut guard, self.max_entries);
        drop(guard);
        if changed {
            self.revision.fetch_add(1, Ordering::AcqRel);
            self.dirty.store(true, Ordering::Release);
        }
        changed
    }
}

struct RegisteredStore(Arc<Store>);

impl Drop for RegisteredStore {
    fn drop(&mut self) {
        if let Err(error) = self.0.flush() {
            tracing::warn!(%error, "failed to flush reading progress on disable");
        }
    }
}

impl ReadingProgressStore for RegisteredStore {
    fn get(&self, file: FileId) -> Option<ReadProgress> {
        self.0.get(file)
    }

    fn record(&self, file: FileId, page_index: u32, page_count: Option<u32>) -> bool {
        let changed = self.0.record(file, page_index, page_count);
        if changed {
            self.0.schedule_flush();
        }
        changed
    }
}

/// Plugin remembering where Skwir's own reader left off in each file.
#[derive(Default)]
pub struct ReadingProgressPlugin;

fn state_file(app: &App) -> Option<PathBuf> {
    app.settings
        .state_path()
        .and_then(Path::parent)
        .map(|dir| dir.join(FILE_NAME))
}

impl Plugin for ReadingProgressPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> Words {
        words!(reading_progress_title = "Reading progress")
    }

    fn description(&self) -> Words {
        words!(
            reading_progress_description = "Remember the page Skwir's reader was on for each file, kept by file identity outside the cache and never recorded for encrypted drives"
        )
    }

    fn group(&self) -> Option<Group> {
        Some(Group::Documents)
    }

    fn for_viewer(&self) -> bool {
        true
    }

    fn register(&self, app: &App) {
        let store = Arc::new(Store::open(state_file(app), MAX_ENTRIES, Some(app.weak())));
        app.registry
            .reading_progress
            .add(ID, Arc::new(RegisteredStore(store)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;

    #[test]
    fn persists_by_file_id_and_survives_reload_and_rename() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(FILE_NAME);
        let file = FileId::new(42, 99);
        {
            let store = Store::open(Some(path.clone()), 10, None);
            assert!(store.record(file, 7, Some(20)));
            // Bare open does not wipe saved page.
            assert!(!store.record(file, 0, None));
            assert_eq!(store.get(file).unwrap().page_index, 7);
            store.dirty.store(true, Ordering::Release);
            store.flush().unwrap();
        }
        let reloaded = Store::open(Some(path), 10, None);
        let got = reloaded.get(file).expect("persisted progress");
        assert_eq!(got.page_index, 7);
        assert_eq!(got.page_count, Some(20));
        assert!((got.fraction().unwrap() - 0.4).abs() < 1e-5);
    }

    #[test]
    fn enforces_bounded_capacity() {
        let store = Store::open(None, 3, None);
        for i in 0..5 {
            store.record(FileId::new(1, i), i as u32, Some(10));
        }
        assert_eq!(store.entries.read().len(), 3);
    }

    #[test]
    fn app_skips_when_plugin_disabled() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("app"))).unwrap();
        let file = tmp.path().join("book.pdf");
        std::fs::write(&file, b"").unwrap();
        let id = FileId::new(7, 11);
        app.plugins.add(Arc::new(ReadingProgressPlugin), &app);
        app.record_reading_progress(&file, id, 4, Some(12));
        assert_eq!(app.reading_progress(&file, id).unwrap().page_index, 4);
        app.registry.remove_owner(ID);
        assert_eq!(app.reading_progress(&file, id), None);
    }
}
