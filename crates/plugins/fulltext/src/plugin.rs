//! The plugin (ADR-090): an index of contents per root of the harvest,
//! fed by it (`harvest::Indexer`), asked by searches through the hints of
//! `content` (`hints::CONTENT`), with the harvest's proof where it holds
//! all that the harvest read.
//!
//! An index is opened when the harvest or a search first needs it, from
//! the plugin's corner of the cache (a folder per root,
//! `harvest::root_key`), and kept while the plugin is on. What it holds of
//! a root is proved by a mark beside it, written once a run over the root
//! ended and its index was saved: without it (deleted with the cache,
//! found damaged), the harvest hands it every file again
//! (`Indexer::holds`) and no search rests on it.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::{Mutex, RwLock};
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::coverage::{Coverage, Proof};
use skwir_core::entry::{Value, keys};
use skwir_core::fields::Fields;
use skwir_core::harvest::{Harvest, Harvested, Indexer, Status};
use skwir_core::hints::{CONTENT, HintProvider};
use skwir_core::plugin::{Group, Plugin};
use skwir_core::settings::{SettingSpec, page, section};
use skwir_core::words;

use crate::{Candidates, Doc, Index, Pattern, Version};

/// The plugin's id.
pub const ID: &str = "fulltext";
const ROOM_MB: &str = "fulltext.mb";
/// What says an index holds what the harvest read of its root.
const HOLDS: &str = "holds";
/// The share of an index's files past which its answer gives way to the
/// walk: each file it names is read again to be matched, and past about
/// a tenth of them that costs more than the search's own walk (measured
/// on a home of 2.4 M files, 2026-12-01: "error", 9.6 % of them named,
/// 6.9 s against the walk's 17.1 s; "the", 18 %, 39 s against 23 s).
const GIVES_WAY_PAST: usize = 10;
/// Files named that are read again quickly whatever share of the index
/// they are: an answer naming no more never gives way.
const NAMED_AT_LEAST: usize = 1_000;

/// The plugin: the indexes of the roots, opened as needed.
#[derive(Default)]
pub struct FulltextPlugin {
    indexes: Arc<Indexes>,
}

/// The indexes of the roots the harvest reads, each behind its own lock.
#[derive(Default)]
struct Indexes {
    open: Mutex<HashMap<PathBuf, Arc<RwLock<Index>>>>,
    /// Where they are: the plugin's corner of the cache.
    folder: Mutex<Option<PathBuf>>,
    /// What they may take on disk, all together.
    room: std::sync::atomic::AtomicU64,
    /// The plugin's while it is on: a merge stops when it is turned off.
    lifetime: Mutex<CancelToken>,
}

impl Indexes {
    /// The folder of `root`'s index.
    fn folder_of(&self, root: &Path) -> Option<PathBuf> {
        let folder = self.folder.lock().clone()?;
        Some(folder.join(skwir_core::harvest::root_key(root)?))
    }

    /// `root`'s index, opened where it is not yet.
    fn of(&self, root: &Path) -> Option<Arc<RwLock<Index>>> {
        if let Some(index) = self.open.lock().get(root) {
            return Some(Arc::clone(index));
        }
        let folder = self.folder_of(root)?;
        let index = Arc::new(RwLock::new(Index::open(&folder)));
        Some(Arc::clone(
            self.open.lock().entry(root.to_owned()).or_insert(index),
        ))
    }

    /// The index of `root` where one is open or on disk, unopened else.
    fn existing(&self, root: &Path) -> Option<Arc<RwLock<Index>>> {
        if let Some(index) = self.open.lock().get(root) {
            return Some(Arc::clone(index));
        }
        self.folder_of(root)?
            .is_dir()
            .then(|| self.of(root))
            .flatten()
    }

    /// Whether `root`'s index holds what the harvest read: its mark, and
    /// nothing found damaged since.
    fn holds(&self, root: &Path) -> bool {
        self.marked(root)
            && self
                .existing(root)
                .is_some_and(|index| index.read().rebuild_because().is_none())
    }

    /// Whether `root`'s index is marked as holding what the harvest read.
    /// The mark is written and taken away under the index's lock: asked
    /// under it, it says what the index holds as it stands.
    fn marked(&self, root: &Path) -> bool {
        self.folder_of(root)
            .is_some_and(|folder| folder.join(HOLDS).is_file())
    }

    fn mark(&self, root: &Path, holds: bool) {
        let Some(folder) = self.folder_of(root) else {
            return;
        };
        let mark = folder.join(HOLDS);
        let done = if holds {
            std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&mark, b""))
        } else {
            match std::fs::remove_file(&mark) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            }
        };
        if let Err(error) = done {
            tracing::debug!(%error, "an index's mark not written");
        }
    }

    /// A run over `root` ended: its index saved and marked as holding
    /// what was read, then merged where due, searches reading it
    /// meanwhile. A merge that fails (a segment found damaged) leaves it
    /// to be built again: unmarked, then emptied, so that no search rests
    /// on what it no longer holds and the next run reads every file again.
    fn ended(&self, root: &Path) {
        let Some(index) = self.of(root) else {
            return;
        };
        {
            let mut index = index.write();
            let saved = index.flush().is_ok() && index.rebuild_because().is_none();
            self.mark(root, saved);
            if !saved {
                return;
            }
        }
        let cancel = self.lifetime.lock().clone();
        if let Err(error) = crate::merge_apart(|| index.write(), &cancel) {
            tracing::debug!(%error, "an index of contents not merged: to be built again");
            let mut index = index.write();
            self.mark(root, false);
            index.clear();
            if let Err(error) = index.flush() {
                tracing::debug!(%error, "an index of contents not emptied");
            }
        }
    }

    /// Every index open, by root.
    fn all(&self) -> Vec<(PathBuf, Arc<RwLock<Index>>)> {
        self.open
            .lock()
            .iter()
            .map(|(root, index)| (root.clone(), Arc::clone(index)))
            .collect()
    }
}

impl Plugin for FulltextPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> words::Words {
        words!(fulltext_plugin_title = "Index of Contents")
    }

    fn description(&self) -> words::Words {
        words!(
            fulltext_plugin_description = "Searches by content answer at once in the folders indexed: an index of the words their files hold"
        )
    }

    fn group(&self) -> Option<Group> {
        Some(Group::Finding)
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Read])
    }

    fn register(&self, app: &App) {
        *self.indexes.folder.lock() = Some(app.cache.namespace(ID).folder("roots"));
        *self.indexes.lifetime.lock() = app.lifetime().child();
        app.settings.declare(
            SettingSpec::integer(
                ROOM_MB,
                words!(
                    fulltext_room_mb = "Room for the index of contents",
                    note = "A setting's title on the Index page: how many megabytes the index of the words files hold may take in the cache."
                ),
                (
                    words!(fulltext_room_mb_description_first = "In megabytes, in the cache."),
                    words!(
                        fulltext_room_mb_description_more = "Past it, nothing more is read for it until room is made.",
                        note = "What a setting's description says after its first sentence, in its tooltip."
                    ),
                ),
                256,
                (16, 65_536),
            )
            .page(page::INDEX)
            .section(section::CONTENTS_INDEX),
        );
        self.follow_room(app);
        app.harvest.register(
            ID,
            Arc::new(Contents {
                indexes: Arc::clone(&self.indexes),
                fields: Arc::clone(&app.fields),
            }),
        );
        app.hints.register(
            ID,
            Arc::new(Hints {
                indexes: Arc::clone(&self.indexes),
                harvest: Arc::clone(&app.harvest),
            }),
        );
    }

    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys.iter().any(|key| key == ROOM_MB) {
            self.follow_room(app);
        }
    }

    fn on_disable(&self, _app: &App) {
        // A merge under way let go of, before the indexes are taken: one
        // handed back after would be the old index's.
        self.indexes.lifetime.lock().cancel();
        // Saved as they are, then let go of.
        for (_, index) in self.indexes.all() {
            if let Err(error) = index.write().flush() {
                tracing::debug!(%error, "an index of contents not saved");
            }
        }
        self.indexes.open.lock().clear();
    }
}

impl FulltextPlugin {
    fn follow_room(&self, app: &App) {
        let mb = app.settings.get::<i64>(ROOM_MB).unwrap_or(256).max(16);
        self.indexes.room.store(
            u64::try_from(mb).unwrap_or(256) << 20,
            std::sync::atomic::Ordering::Relaxed,
        );
    }
}

/// The harvest's side: what it reads is added to the root's index.
struct Contents {
    indexes: Arc<Indexes>,
    fields: Arc<Fields>,
}

impl Indexer for Contents {
    fn id(&self) -> &'static str {
        ID
    }

    fn keys(&self) -> &'static [&'static str] {
        &[keys::TEXT]
    }

    /// What reads as text: a document a reader gives the text of, a text
    /// file by its type, a file whose name says nothing (its bytes tell).
    fn wants(&self, name: &OsStr, size: u64) -> bool {
        if size == 0 {
            return false;
        }
        if self.fields.read_by_reader(keys::TEXT, name) {
            return true;
        }
        match skwir_platform::mime::by_name(name) {
            None => true,
            Some(mime) => skwir_platform::mime::is_kind(&mime, skwir_platform::mime::Kind::Text),
        }
    }

    fn index(&self, root: &Path, batch: &[Harvested], _cancel: &CancelToken) -> anyhow::Result<()> {
        let index = self
            .indexes
            .of(root)
            .ok_or_else(|| anyhow::anyhow!("no folder for the index of {}", root.display()))?;
        let mut index = index.write();
        for file in batch {
            let Ok(rel) = file.path.strip_prefix(root) else {
                continue;
            };
            match file.get(keys::TEXT).and_then(Value::as_str) {
                Some(text) => {
                    let identity = file.identity.0.kept_as(&file.path);
                    index.add(Doc {
                        path: rel,
                        identity: &identity,
                        version: Version {
                            size: file.identity.1,
                            modified: file.identity.2,
                        },
                        text: text.as_bytes(),
                    });
                }
                // No text (a binary file, an empty document): nothing of
                // it is kept.
                None => {
                    index.remove(rel);
                }
            }
            if index.flush_due() {
                index.flush()?;
            }
        }
        Ok(())
    }

    fn forget(&self, root: &Path, paths: &[PathBuf]) {
        let Some(index) = self.indexes.existing(root) else {
            return;
        };
        let mut index = index.write();
        for path in paths {
            if let Ok(rel) = path.strip_prefix(root) {
                index.remove(rel);
            }
        }
    }

    fn rename(&self, root: &Path, from: &Path, to: &Path) {
        let Some(index) = self.indexes.existing(root) else {
            return;
        };
        if let (Ok(from), Ok(to)) = (from.strip_prefix(root), to.strip_prefix(root)) {
            index.write().rename(from, to);
        }
    }

    fn room_left(&self) -> u64 {
        let used: u64 = self
            .indexes
            .all()
            .iter()
            .map(|(_, index)| index.read().bytes())
            .sum();
        self.indexes
            .room
            .load(std::sync::atomic::Ordering::Relaxed)
            .saturating_sub(used)
    }

    /// Saved, marked as holding what was read, and merged where due.
    fn ended(&self, root: &Path, _status: &Status) {
        self.indexes.ended(root);
    }

    fn holds(&self, root: &Path) -> bool {
        let holds = self.indexes.holds(root);
        if !holds && let Some(index) = self.indexes.existing(root) {
            // Read again from nothing: what it has is let go of.
            index.write().clear();
        }
        holds
    }
}

/// The searches' side: what may match a `content:` term, and how far that
/// can be trusted.
struct Hints {
    indexes: Arc<Indexes>,
    harvest: Arc<Harvest>,
}

impl HintProvider for Hints {
    fn id(&self) -> &'static str {
        ID
    }

    /// Every file of an index under `root`, or holding it, that may hold
    /// `value` (a regular expression); `None` where no index is there, or
    /// where the pattern narrows nothing.
    fn candidates(
        &self,
        key: &str,
        value: &str,
        root: &Path,
        cancel: &CancelToken,
    ) -> Option<Vec<PathBuf>> {
        if key != CONTENT {
            return None;
        }
        let pattern = Pattern::new(value, true);
        if !pattern.narrows() {
            return None;
        }
        let mut found = Vec::new();
        let mut said = false;
        for index_root in self.roots_meeting(root) {
            // Not opened where it holds nothing yet.
            if !self.indexes.marked(&index_root) {
                continue;
            }
            let Some(index) = self.indexes.existing(&index_root) else {
                continue;
            };
            let index = index.read();
            // Again under the lock, under which the mark is taken away.
            if !self.indexes.marked(&index_root) || index.rebuild_because().is_some() {
                continue;
            }
            match index.candidates(&pattern, cancel) {
                Candidates::All => return None,
                // So many that the walk answers sooner: nothing said.
                Candidates::Some(paths)
                    if paths.len() > (index.len() / GIVES_WAY_PAST).max(NAMED_AT_LEAST) =>
                {
                    return None;
                }
                Candidates::Some(paths) => {
                    said = true;
                    found.extend(
                        paths
                            .into_iter()
                            .map(|rel| index_root.join(rel))
                            .filter(|path| path.starts_with(root)),
                    );
                }
            }
        }
        said.then_some(found)
    }

    /// The harvest's proof of the root holding `root`, where its index
    /// holds what the harvest read; its holes below `root`.
    fn coverage(&self, key: &str, root: &Path) -> Option<Coverage> {
        if key != CONTENT {
            return None;
        }
        let (index_root, status) = self.harvest.covering(root)?;
        if !self.indexes.holds(&index_root) {
            return None;
        }
        let proof = match status.proof {
            Proof::NotCovered(_) => return None,
            proof => proof,
        };
        // A search inside a folder the harvest left out: nothing there is
        // covered.
        if status.holes.iter().any(|hole| root.starts_with(&hole.path)) {
            return None;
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
}

impl Hints {
    /// The roots the harvest knows that hold `root` or lie under it.
    fn roots_meeting(&self, root: &Path) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if let Some((holding, _)) = self.harvest.covering(root) {
            roots.push(holding);
        }
        for (index_root, _) in self.indexes.all() {
            if index_root.starts_with(root) && !roots.contains(&index_root) {
                roots.push(index_root);
            }
        }
        roots
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The indexes in a folder of the test's own, and a root to index.
    fn indexes() -> (tempfile::TempDir, Indexes, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir(&root).unwrap();
        let indexes = Indexes::default();
        *indexes.folder.lock() = Some(tmp.path().join("cache"));
        (tmp, indexes, root)
    }

    /// `segments` segments of ten files each, written.
    fn fill(index: &RwLock<Index>, from: usize, segments: usize) {
        let mut index = index.write();
        for i in from..from + segments * 10 {
            let path = PathBuf::from(format!("d{}/f{i:03}.txt", i % 7));
            let text = format!("needle {i} in a synthetic text");
            index.add(Doc {
                path: &path,
                identity: format!("1:{i}").as_bytes(),
                version: Version {
                    size: text.len() as u64,
                    modified: 7,
                },
                text: text.as_bytes(),
            });
            if i % 10 == 9 {
                index.flush().unwrap();
            }
        }
    }

    /// A run's end merges what is due; a merge that finds a segment
    /// damaged leaves the index unmarked and empty, to be read again,
    /// never marked as holding what it no longer holds.
    #[test]
    fn a_merge_that_fails_leaves_the_index_to_be_built_again() {
        let (_tmp, indexes, root) = indexes();
        let index = indexes.of(&root).unwrap();
        fill(&index, 0, MAX_SEGMENTS_PAST);
        indexes.ended(&root);
        assert!(indexes.holds(&root));
        assert_eq!(index.read().segments(), 1);

        fill(&index, 1_000, MAX_SEGMENTS_PAST);
        let folder = indexes.folder_of(&root).unwrap();
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|x| x == "seg") {
                // The last byte is in its posting lists, read by a merge.
                let mut bytes = std::fs::read(&path).unwrap();
                let last = bytes.len() - 1;
                bytes[last] ^= 0x01;
                std::fs::write(&path, bytes).unwrap();
            }
        }
        // Opened again: a segment written keeps its lists in memory, one
        // opened reads them when first needed.
        indexes.open.lock().clear();
        let index = indexes.of(&root).unwrap();
        indexes.ended(&root);
        assert!(!indexes.marked(&root));
        assert!(!indexes.holds(&root));
        assert!(index.read().is_empty());
        let segs = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "seg"))
            .count();
        assert_eq!(segs, 0);
        assert!(Index::open(&folder).is_empty());
    }

    /// Turned off, the plugin lets go of a merge under way: the index
    /// stays as it was, marked.
    #[test]
    fn a_merge_stops_when_the_plugin_is_turned_off() {
        let (_tmp, indexes, root) = indexes();
        let index = indexes.of(&root).unwrap();
        fill(&index, 0, MAX_SEGMENTS_PAST);
        indexes.lifetime.lock().cancel();
        indexes.ended(&root);
        assert!(indexes.holds(&root));
        assert_eq!(index.read().segments(), MAX_SEGMENTS_PAST);
    }

    /// Segments enough for a merge.
    const MAX_SEGMENTS_PAST: usize = crate::MAX_SEGMENTS + 4;
}
