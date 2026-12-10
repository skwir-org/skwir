//! The plugin (ADR-090): an index of contents per root of the harvest,
//! fed by it (`harvest::Indexer`), asked by searches through the hints of
//! `content` (`hints::CONTENT`), with the harvest's proof where it holds
//! all that the harvest read.
//!
//! The index of each root is kept as the harvest keeps every plugin's
//! index of a root (`harvest::Rooted`: a folder per root in the plugin's
//! corner of the cache, opened as a run or a search first needs it, let
//! go of a few minutes after its last use with the lists its searches read
//! with it, [`IDLE`], and proved by a mark once a run over the root ended
//! and it was saved). Every use first opens it again where another Skwir
//! wrote it since (`Index::reopen_if_changed`); a run's end merges its
//! segments where due (`RootIndex::after_run`).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

use parking_lot::{Mutex, RwLock};
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::coverage::{Coverage, Proof};
use skwir_core::entry::{Value, keys};
use skwir_core::fields::Fields;
use skwir_core::harvest::{Harvest, Harvested, InScope, Indexer, RootIndex, Rooted, Status};
use skwir_core::hints::{CONTENT, HintProvider};
use skwir_core::plugin::{Group, Plugin};
use skwir_core::settings::{SettingSpec, page, section};
use skwir_core::words;

use crate::{Candidates, Doc, Index, Pattern, Version};

/// The plugin's id.
pub const ID: &str = "fulltext";
const ROOM_MB: &str = "fulltext.mb";
/// The share of an index's files past which its answer gives way to the
/// walk: each file it names is read again to be matched, and past about
/// a tenth of them that costs more than the search's own walk (measured
/// on a home of 2.4 M files, 2026-12-01: "error", 9.6 % of them named,
/// 6.9 s against the walk's 17.1 s; "the", 18 %, 39 s against 23 s).
const GIVES_WAY_PAST: usize = 10;
/// Files named that are read again quickly whatever share of the index
/// they are: an answer naming no more never gives way.
const NAMED_AT_LEAST: usize = 1_000;

/// How long an index stays open unused: let go of after, and the lists
/// its searches read with it (ADR-090), as the tags index lets go of its
/// pieces.
const IDLE: Duration = Duration::from_secs(180);

/// The plugin: the indexes of the roots, opened as needed.
pub struct FulltextPlugin {
    indexes: Arc<Indexes>,
    room: Arc<Room>,
}

/// The indexes of the roots the harvest reads.
type Indexes = Rooted<Index>;

impl Default for FulltextPlugin {
    fn default() -> Self {
        FulltextPlugin {
            indexes: Arc::new(Rooted::new(ID, IDLE)),
            room: Arc::default(),
        }
    }
}

/// Whether the index is past its room, said beside its setting
/// (`SettingSpec::warning`) as that changes: one index full among others
/// is handed nothing more and its searches look through the folders, which
/// the Index page says of no index while another has room. Known where it
/// is asked: by the harvest before each batch (`Indexer::room_left`), as
/// the plugin is turned on and once the room is changed (on a worker: what
/// the index takes is read from the disk).
#[derive(Default)]
struct Room {
    app: Mutex<Weak<App>>,
    /// What the setting says now: `None` until it is said.
    full: Mutex<Option<bool>>,
}

impl Room {
    /// The room's setting declared again where whether the index is full
    /// changed; nothing once the plugin is off (its settings are not
    /// declared then).
    fn note(&self, full: bool) {
        let mut said = self.full.lock();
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
}

/// The room's setting, saying whether the index is past it.
fn room_spec(full: bool) -> SettingSpec {
    let spec = SettingSpec::integer(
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
    .section(section::CONTENTS_INDEX);
    if full {
        spec.warning(words!(
            fulltext_room_full = "Full: files not indexed yet are left out, and searches by content look through their folders; raise the room to index them.",
            note = "Under the setting of the room for the index of contents, on the Index page, while the index has taken all of it: the files it has not read yet are not added to it."
        ))
    } else {
        spec
    }
}

impl skwir_core::harvest::Unwritten for crate::index::Unwritten {
    fn is_empty(&self) -> bool {
        crate::index::Unwritten::is_empty(self)
    }

    fn extend(&mut self, later: Self) {
        crate::index::Unwritten::extend(self, later);
    }
}

impl RootIndex for Index {
    type Unwritten = crate::index::Unwritten;
    type Context = ();

    fn open(folder: &Path, (): &()) -> Self {
        Index::open(folder)
    }

    fn reopen_if_changed(&mut self) {
        Index::reopen_if_changed(self);
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Index::flush(self)
    }

    fn clear(&mut self) {
        Index::clear(self);
    }

    fn is_empty(&self) -> bool {
        Index::is_empty(self)
    }

    fn is_damaged(&self) -> bool {
        self.rebuild_because().is_some()
    }

    fn has_buffered(&self) -> bool {
        Index::has_buffered(self)
    }

    fn pending_bytes(&self) -> u64 {
        Index::pending_bytes(self)
    }

    fn take_unwritten(&mut self) -> Self::Unwritten {
        Index::take_unwritten(self)
    }

    fn replay(&mut self, unwritten: Self::Unwritten) {
        Index::replay(self, unwritten);
    }

    fn let_go(&mut self) {
        Index::let_go(self);
    }

    /// Its segments merged where due, searches reading it meanwhile: a
    /// segment found damaged builds it again (`InvalidData`); a merge the
    /// system refuses (no room, too many files open, a permission) leaves
    /// what it holds, merged at the next run.
    fn after_run(index: &RwLock<Self>, cancel: &CancelToken) -> std::io::Result<()> {
        crate::merge_apart(|| index.write(), cancel).map(|_| ())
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
        self.indexes.start(
            app.cache.namespace(ID).folder("roots"),
            (),
            Arc::downgrade(&app.harvest),
            app.lifetime().child(),
        );
        *self.room.app.lock() = app.weak();
        self.room.full.lock().take();
        app.settings.declare(room_spec(false));
        self.follow_room(app);
        app.harvest.register(
            ID,
            Arc::new(Contents {
                indexes: Arc::clone(&self.indexes),
                fields: Arc::clone(&app.fields),
                room: Arc::clone(&self.room),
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
        // Nothing more opened, what the harvest hands it refused, a merge
        // under way let go of, and the indexes let go of unwritten.
        self.indexes.stop();
        // Nothing said beside a setting withdrawn.
        *self.room.app.lock() = Weak::new();
    }
}

impl FulltextPlugin {
    /// The room as the setting says, and whether the index is past it said
    /// once known, on a worker.
    fn follow_room(&self, app: &App) {
        let mb = app.settings.get::<i64>(ROOM_MB).unwrap_or(256).max(16);
        self.indexes
            .set_room(u64::try_from(mb).unwrap_or(256) << 20);
        let (indexes, room) = (Arc::clone(&self.indexes), Arc::clone(&self.room));
        app.scheduler.spawn(
            skwir_core::scheduler::Priority::Background,
            "fulltext-room",
            app.lifetime().child(),
            move || room.note(indexes.room_left() == 0),
        );
    }
}

/// A text file's text taken as the harvest reads it, to its end
/// ([`Indexer::text_sink`]): what the index keeps of it, made piece by
/// piece.
struct Sink(crate::index::Streaming);

impl skwir_core::harvest::TextSink for Sink {
    fn piece(&mut self, text: &str) {
        self.0.piece(text.as_bytes());
    }

    fn finish(self: Box<Self>) -> Arc<dyn std::any::Any + Send + Sync> {
        Arc::new(self.0.finish())
    }
}

/// The harvest's side: what it reads is added to the root's index.
struct Contents {
    indexes: Arc<Indexes>,
    fields: Arc<Fields>,
    room: Arc<Room>,
}

impl Indexer for Contents {
    fn id(&self) -> &'static str {
        ID
    }

    /// Its segments' layout: another, and the next run walks (the index,
    /// of another layout, is built again from every file anyway).
    fn version(&self) -> u32 {
        crate::segment::LAYOUT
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

    /// A text file is read to its end, its trigrams found as it is read:
    /// what the index keeps of a text needs never all of it at once.
    fn text_sink(&self) -> Option<Box<dyn skwir_core::harvest::TextSink>> {
        Some(Box::new(Sink(crate::index::Streaming::new())))
    }

    /// Refused while the plugin is off: the harvest reads them again.
    fn index(&self, root: &Path, batch: &[Harvested], _cancel: &CancelToken) -> anyhow::Result<()> {
        let index = self.indexes.of_in_run(root).ok_or_else(|| {
            if self.indexes.is_on() {
                anyhow::anyhow!("no folder for the index of {}", root.display())
            } else {
                anyhow::anyhow!("the index of contents is turned off")
            }
        })?;
        let mut index = index.write();
        index.reopen_if_changed();
        for file in batch {
            let Ok(rel) = file.path.strip_prefix(root) else {
                continue;
            };
            // Its text read as a stream: what the sink made of it.
            if let Some(text) = file
                .streamed(ID)
                .and_then(|made| made.downcast_ref::<crate::index::Streamed>())
            {
                let identity = file.identity.0.kept_as(&file.path);
                let version = Version {
                    size: file.identity.1,
                    modified: file.identity.2,
                };
                index.add_streamed(rel, &identity, version, text);
                if index.flush_due() {
                    index.flush()?;
                }
                continue;
            }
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

    /// What it was handed, written: the harvest's record says next that
    /// those files were read.
    fn checkpoint(&self, root: &Path) -> anyhow::Result<()> {
        Ok(self.indexes.checkpoint(root)?)
    }

    /// The whole root forgotten (`Harvest::forget_root`): its index let go
    /// of unwritten, unmarked and removed, never a removal kept to be done
    /// again on what another Skwir reads there since.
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
        for path in paths {
            if let Ok(rel) = path.strip_prefix(root) {
                index.remove(rel);
            }
        }
    }

    /// A file moved keeps its document at its new path (`Index::rename`),
    /// so the harvest's record may follow it too: it is not read again.
    fn follows_renames(&self) -> bool {
        true
    }

    fn rename(&self, root: &Path, from: &Path, to: &Path) {
        let Some(index) = self.indexes.existing(root) else {
            return;
        };
        if let (Ok(from), Ok(to)) = (from.strip_prefix(root), to.strip_prefix(root)) {
            let mut index = index.write();
            index.reopen_if_changed();
            index.rename(from, to);
        }
    }

    /// Every root's index counts, open or not; past it, said beside the
    /// room's setting.
    fn room_left(&self) -> u64 {
        let left = self.indexes.room_left();
        self.room.note(left == 0);
        left
    }

    /// Saved, marked as holding what was read, and merged where due.
    fn ended(&self, root: &Path, _status: &Status) {
        self.indexes.ended(root);
    }

    /// The roots this run's indexes say they are of; the folders of roots
    /// no longer indexed removed, under the user's lock the run holds;
    /// nothing while the plugin is off.
    fn roots(&self, scope: &InScope) {
        self.indexes.roots(scope);
    }

    /// The drive's folders removed, under every key: its owner's word.
    fn forget_asked(&self, owner: &str, volume: &str, named: &[PathBuf]) {
        self.indexes.forget_asked(owner, volume, named);
    }

    /// The drive at `root` went or is another: its index let go of.
    fn let_go(&self, root: &Path) {
        self.indexes.let_go(root);
    }

    /// Asked as a run starts, under the user's lock: what another Skwir
    /// wrote since is read first (`Rooted::holds_as_run_begins`).
    fn holds(&self, root: &Path) -> bool {
        self.indexes.holds_as_run_begins(root)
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
    /// `value` (a regular expression), and every file there the harvest
    /// could not read (too large, a read that failed), which the search
    /// greps as a walk would; `None` where no index is there, or where the
    /// pattern narrows nothing.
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
            let Some(shared) = self.indexes.existing(&index_root) else {
                continue;
            };
            // Written by another Skwir since: read again, so that no file
            // it named is looked for in a segment it let go of.
            if shared.read().changed_on_disk() {
                shared.write().reopen_if_changed();
            }
            let index = shared.read();
            // Again under the lock, under which the mark is taken away.
            if !self.indexes.marked(&index_root) || index.rebuild_because().is_some() {
                continue;
            }
            let answer = index.candidates(&pattern, cancel);
            let (len, damaged) = (index.len(), index.rebuild_because().is_some());
            drop(index);
            if damaged {
                // A segment found damaged (its files named, never fewer):
                // unmarked under its lock, so that the next run builds it
                // again, even once it is let go of.
                let _held = shared.write();
                self.indexes.unmark(&index_root);
            }
            match answer {
                Candidates::All => return None,
                Candidates::Some(paths) => {
                    // What it holds nothing of may match: the search reads
                    // it too, which counts as what it names does.
                    let unread = self.harvest.unread_files_below(&index_root, root);
                    // So many that the walk answers sooner: nothing said.
                    if paths.len() + unread.len() > (len / GIVES_WAY_PAST).max(NAMED_AT_LEAST) {
                        return None;
                    }
                    said = true;
                    found.extend(
                        paths
                            .into_iter()
                            .map(|rel| index_root.join(rel))
                            .filter(|path| path.starts_with(root)),
                    );
                    found.extend(unread);
                }
            }
        }
        said.then_some(found)
    }

    /// None: the files under `root` the harvest could not read are named
    /// among the candidates, and the search greps them (`candidates`).
    fn unread(&self, _key: &str, _root: &Path) -> u64 {
        0
    }

    /// The harvest's proof of the root holding `root`, where its index
    /// holds what the harvest read; its holes below `root`.
    fn coverage(&self, key: &str, root: &Path) -> Option<Coverage> {
        if key != CONTENT {
            return None;
        }
        let (index_root, status) = self.harvest.covering(ID, root)?;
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
mod tests {
    use super::*;

    /// The indexes in a folder of the test's own, the plugin on, and a
    /// root to index.
    fn indexes() -> (tempfile::TempDir, Arc<Indexes>, PathBuf) {
        indexes_until(CancelToken::new())
    }

    /// As [`indexes`], what they do after a run cancelled with
    /// `lifetime`.
    fn indexes_until(lifetime: CancelToken) -> (tempfile::TempDir, Arc<Indexes>, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir(&root).unwrap();
        let indexes = Arc::new(Rooted::new(ID, IDLE));
        indexes.start(
            tmp.path().join("cache"),
            (),
            std::sync::Weak::new(),
            lifetime,
        );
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
        indexes.drop_open();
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

    /// A merge the system refuses (here a segment it may not read) keeps
    /// the index as it is, marked: merged at the next run, never read again
    /// whole. Not where permissions are not asked (root).
    #[cfg(unix)]
    #[test]
    fn a_merge_refused_keeps_the_index() {
        use std::os::unix::fs::PermissionsExt;
        let (_tmp, indexes, root) = indexes();
        let index = indexes.of(&root).unwrap();
        fill(&index, 0, MAX_SEGMENTS_PAST);
        let folder = indexes.folder_of(&root).unwrap();
        let seg = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "seg"))
            .unwrap();
        let mode = |mode| std::fs::set_permissions(&seg, std::fs::Permissions::from_mode(mode));
        // Once the index is open: one opened from a segment it may not
        // read opens empty, to be built again.
        mode(0o000).unwrap();
        if std::fs::read(&seg).is_ok() {
            mode(0o644).unwrap();
            return;
        }
        indexes.ended(&root);
        mode(0o644).unwrap();
        assert!(indexes.holds(&root));
        assert_eq!(index.read().len(), MAX_SEGMENTS_PAST * 10);
        assert_eq!(index.read().segments(), MAX_SEGMENTS_PAST);
        assert!(index.read().merge_due());
        // The next run's end merges it.
        indexes.ended(&root);
        assert!(indexes.holds(&root));
        assert_eq!(index.read().segments(), 1);
        assert_eq!(index.read().len(), MAX_SEGMENTS_PAST * 10);
    }

    /// Damage a search finds unmarks the index: the next run builds it
    /// again, even once the index was let go of in between.
    #[test]
    fn damage_a_search_finds_unmarks_the_index() {
        let (tmp, indexes, root) = indexes();
        fill(&indexes.of(&root).unwrap(), 0, 1);
        indexes.ended(&root);
        assert!(indexes.holds(&root));
        let folder = indexes.folder_of(&root).unwrap();
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|x| x == "seg") {
                // The last byte is in its posting lists.
                let mut bytes = std::fs::read(&path).unwrap();
                let last = bytes.len() - 1;
                bytes[last] ^= 0x01;
                std::fs::write(&path, bytes).unwrap();
            }
        }
        let harvest = Arc::new(Harvest::gated(Arc::new(
            skwir_core::registry::OwnerGate::default(),
        )));
        let cache = skwir_core::cache::Cache::new(tmp.path().join("harvest"));
        harvest.read_back(std::slice::from_ref(&root), &cache.namespace("harvest"));
        let hints = Hints {
            indexes: Arc::clone(&indexes),
            harvest,
        };
        let named = hints
            .candidates(CONTENT, "needle", &root, &CancelToken::new())
            .unwrap();
        assert_eq!(named.len(), 10, "every file of the segment");
        assert!(!indexes.marked(&root));
        indexes.drop_open();
        assert!(!indexes.holds(&root));
    }

    /// Turned off, the plugin lets go of a merge under way: the index
    /// stays as it was, marked.
    #[test]
    fn a_merge_stops_when_the_plugin_is_turned_off() {
        let lifetime = CancelToken::new();
        let (_tmp, indexes, root) = indexes_until(lifetime.clone());
        let index = indexes.of(&root).unwrap();
        fill(&index, 0, MAX_SEGMENTS_PAST);
        lifetime.cancel();
        indexes.ended(&root);
        assert!(indexes.holds(&root));
        assert_eq!(index.read().segments(), MAX_SEGMENTS_PAST);
    }

    /// Segments enough for a merge.
    const MAX_SEGMENTS_PAST: usize = crate::MAX_SEGMENTS + 4;

    /// A plan's rename keeps the document at its new path, so the
    /// harvest's record may follow it: the file is not read again.
    #[test]
    fn a_rename_keeps_its_document_and_is_followed() {
        let (tmp, indexes, root) = indexes();
        let cache = skwir_core::cache::Cache::new(tmp.path().join("fields"));
        let contents = Contents {
            indexes: Arc::clone(&indexes),
            fields: Arc::new(Fields::new(cache.namespace("fields"))),
            room: Arc::default(),
        };
        assert!(contents.follows_renames());
        fill(&indexes.of(&root).unwrap(), 0, 1);
        let version = indexes
            .of(&root)
            .unwrap()
            .read()
            .version_of(Path::new("d0/f000.txt"));
        assert!(version.is_some());
        contents.rename(&root, &root.join("d0"), &root.join("e0"));
        let index = indexes.of(&root).unwrap();
        let index = index.read();
        assert_eq!(index.version_of(Path::new("e0/f000.txt")), version);
        assert!(index.version_of(Path::new("d0/f000.txt")).is_none());
        assert_eq!(index.len(), 10);
    }

    /// A search from above an indexed root asks its index whether it is
    /// open now or not: the roots are the harvest's, not the indexes open.
    #[test]
    fn a_search_above_asks_every_root_below() {
        let (tmp, indexes, root) = indexes();
        let harvest = Arc::new(Harvest::gated(Arc::new(
            skwir_core::registry::OwnerGate::default(),
        )));
        let cache = skwir_core::cache::Cache::new(tmp.path().join("harvest"));
        harvest.read_back(std::slice::from_ref(&root), &cache.namespace("harvest"));
        let hints = Hints {
            indexes: Arc::clone(&indexes),
            harvest,
        };
        assert_eq!(hints.roots_meeting(tmp.path()), vec![root.clone()]);
        assert!(
            hints
                .roots_meeting(&tmp.path().join("elsewhere"))
                .is_empty()
        );
    }

    /// The harvest's side of `indexes`, as a run tells it the roots.
    fn contents(indexes: &Arc<Indexes>, tmp: &Path) -> Contents {
        Contents {
            indexes: Arc::clone(indexes),
            fields: Arc::new(Fields::new(
                skwir_core::cache::Cache::new(tmp.join("fields")).namespace("fields"),
            )),
            room: Arc::default(),
        }
    }

    /// Its version is its segments' layout.
    #[test]
    fn its_version_is_its_layout() {
        let (tmp, indexes, _root) = indexes();
        assert_eq!(
            contents(&indexes, tmp.path()).version(),
            crate::segment::LAYOUT
        );
    }

    /// The index past its room says so beside the room's setting once a
    /// run finds it full, and no longer once room is made (the room set
    /// larger), whatever the Index page says of every index.
    #[test]
    fn a_full_index_says_so_beside_its_room() {
        use skwir_core::harvest::{Always, Run, Scope};
        let base = std::env::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let root = tmp.path().join("Notes");
        for i in 0..5 {
            let path = root.join(format!("d{i}/note {i}.txt"));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, format!("needle {i} in a synthetic text")).unwrap();
        }
        let app = skwir_core::app::App::new(skwir_core::app::AppConfig::ephemeral(
            tmp.path().join("state"),
        ))
        .unwrap();
        let plugin = Arc::new(FulltextPlugin::default());
        app.plugins.add(
            Arc::clone(&plugin) as Arc<dyn skwir_core::plugin::Plugin>,
            &app,
        );
        assert!(app.plugins.is_enabled(ID));
        let warning = || {
            app.settings
                .spec(ROOM_MB)
                .map(|spec| spec.warning.english())
                .unwrap_or_default()
        };
        let until = |what: &str, done: &dyn Fn() -> bool| {
            let deadline = std::time::Instant::now() + Duration::from_secs(20);
            while !done() {
                assert!(std::time::Instant::now() < deadline, "never: {what}");
                std::thread::park_timeout(Duration::from_millis(10));
            }
        };
        until("the room said", &|| {
            app.scheduler.wait_idle_here(Duration::from_secs(1))
        });
        assert_eq!(warning(), "", "full before any run");

        // What it holds already takes more than its room.
        fill(&plugin.indexes.of(&root).unwrap(), 0, 1);
        plugin.indexes.set_room(1);
        let scope = Scope {
            roots: vec![root.clone()],
            hidden: false,
            max_bytes: 1 << 20,
            left_out: Arc::new(skwir_core::walks::LeftOut::none()),
            privacy: skwir_core::permissions::Privacy::folders([]),
        };
        let slot = app.cache.namespace("index");
        app.harvest.run(&Run {
            scope: &scope,
            fields: &app.fields,
            slot: &slot,
            pace: &Always,
            cancel: &CancelToken::new(),
            names: None,
            only: None,
        });
        assert!(app.harvest.status(&root).full);
        assert!(warning().starts_with("Full:"), "{}", warning());

        // Room made: the setting's room, larger than what it holds.
        plugin.on_settings_changed(&app, &[ROOM_MB.to_owned()]);
        until("the warning taken back", &|| warning().is_empty());
    }

    /// Room made otherwise than by the room's setting (the index of a
    /// folder no longer indexed removed as a run begins) takes the warning
    /// back, though that run reads nothing.
    #[test]
    fn room_made_as_a_run_begins_takes_the_warning_back() {
        use skwir_core::harvest::{Always, Run, Scope};
        let base = std::env::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let root = tmp.path().join("Notes");
        for i in 0..5 {
            let path = root.join(format!("d{i}/note {i}.txt"));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, format!("needle {i} in a synthetic text")).unwrap();
        }
        let app = skwir_core::app::App::new(skwir_core::app::AppConfig::ephemeral(
            tmp.path().join("state"),
        ))
        .unwrap();
        let plugin = Arc::new(FulltextPlugin::default());
        app.plugins.add(
            Arc::clone(&plugin) as Arc<dyn skwir_core::plugin::Plugin>,
            &app,
        );
        let warning = || {
            app.settings
                .spec(ROOM_MB)
                .map(|spec| spec.warning.english())
                .unwrap_or_default()
        };
        assert!(app.scheduler.wait_idle_here(Duration::from_secs(20)));
        fill(&plugin.indexes.of(&root).unwrap(), 0, 1);
        plugin.indexes.set_room(1);
        let run = |roots: Vec<PathBuf>| {
            let scope = Scope {
                roots,
                hidden: false,
                max_bytes: 1 << 20,
                left_out: Arc::new(skwir_core::walks::LeftOut::none()),
                privacy: skwir_core::permissions::Privacy::folders([]),
            };
            let slot = app.cache.namespace("index");
            app.harvest.run(&Run {
                scope: &scope,
                fields: &app.fields,
                slot: &slot,
                pace: &Always,
                cancel: &CancelToken::new(),
                names: None,
                only: None,
            })
        };
        run(vec![root.clone()]);
        assert!(warning().starts_with("Full:"), "{}", warning());

        // The folder no longer indexed: the next run, of none, removes its
        // index first.
        run(Vec::new());
        assert_eq!(plugin.indexes.bytes(), 0);
        assert_eq!(warning(), "", "the room made is said");
    }
}
