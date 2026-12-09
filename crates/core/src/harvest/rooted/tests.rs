//! [`Rooted`] over a stand-in index: what it keeps of each root, as the
//! index of contents did before it was shared (its tests, moved here).

use std::collections::BTreeMap;

use super::*;

/// The stand-in's file in its folder: one line a document, `path\tn`.
const LIST: &str = "list";
/// What says a stand-in finds itself damaged after a run.
const DAMAGED_AFTER: &str = "damaged-after";
/// What says the system refuses what a stand-in does after a run.
const REFUSED_AFTER: &str = "refused-after";

/// A stand-in index: documents by path, written whole by `flush`.
#[derive(Debug)]
struct Listed {
    folder: PathBuf,
    /// What it holds, written or not.
    docs: BTreeMap<String, u64>,
    /// What a run handed it since the last flush.
    buffered: usize,
    /// What it was told outside a run since the last flush.
    told: Told,
    /// The bytes of its list as last read or written.
    read: Option<Vec<u8>>,
    damaged: bool,
    gone: bool,
    /// What it did after runs.
    after_runs: usize,
}

#[derive(Debug, Default)]
struct Told(Vec<(String, Option<String>)>);

impl Unwritten for Told {
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn extend(&mut self, later: Told) {
        self.0.extend(later.0);
    }
}

impl Listed {
    fn read_list(&mut self) {
        let bytes = std::fs::read(self.folder.join(LIST)).ok();
        self.docs.clear();
        self.damaged = false;
        if let Some(bytes) = &bytes {
            for line in String::from_utf8_lossy(bytes).lines() {
                let Some((path, n)) = line
                    .split_once('\t')
                    .and_then(|(p, n)| Some((p, n.parse().ok()?)))
                else {
                    self.damaged = true;
                    self.docs.clear();
                    break;
                };
                self.docs.insert(path.to_owned(), n);
            }
        }
        self.read = bytes;
    }

    fn apply(&mut self, from: &str, to: Option<&str>) {
        let moved: Vec<String> = self
            .docs
            .keys()
            .filter(|path| *path == from || path.starts_with(&format!("{from}/")))
            .cloned()
            .collect();
        for path in moved {
            let n = self.docs.remove(&path).unwrap();
            if let Some(to) = to {
                self.docs.insert(format!("{to}{}", &path[from.len()..]), n);
            }
        }
    }

    /// A run's document.
    fn add(&mut self, path: &str, n: u64) {
        self.docs.insert(path.to_owned(), n);
        self.buffered += 1;
    }

    /// A plan's rename, outside a run.
    fn rename(&mut self, from: &str, to: &str) {
        self.apply(from, Some(to));
        self.told.0.push((from.to_owned(), Some(to.to_owned())));
    }

    /// A plan's removal, outside a run.
    fn remove(&mut self, path: &str) {
        self.apply(path, None);
        self.told.0.push((path.to_owned(), None));
    }

    fn len(&self) -> usize {
        self.docs.len()
    }

    fn has(&self, path: &str) -> bool {
        self.docs.contains_key(path)
    }
}

impl RootIndex for Listed {
    type Unwritten = Told;
    type Context = ();

    fn open(folder: &Path, (): &()) -> Self {
        let mut index = Listed {
            folder: folder.to_owned(),
            docs: BTreeMap::new(),
            buffered: 0,
            told: Told::default(),
            read: None,
            damaged: false,
            gone: false,
            after_runs: 0,
        };
        index.read_list();
        index
    }

    fn reopen_if_changed(&mut self) {
        if std::fs::read(self.folder.join(LIST)).ok() == self.read {
            return;
        }
        self.read_list();
        let told = std::mem::take(&mut self.told);
        for (from, to) in &told.0 {
            self.apply(from, to.as_deref());
        }
        self.told = told;
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if self.gone {
            return Ok(());
        }
        std::fs::create_dir_all(&self.folder)?;
        let mut out = String::new();
        for (path, n) in &self.docs {
            use std::fmt::Write as _;
            let _ = writeln!(out, "{path}\t{n}");
        }
        std::fs::write(self.folder.join(LIST), &out)?;
        self.read = Some(out.into_bytes());
        self.buffered = 0;
        self.told = Told::default();
        self.damaged = false;
        Ok(())
    }

    fn clear(&mut self) {
        self.docs.clear();
        self.told = Told::default();
    }

    fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }

    fn is_damaged(&self) -> bool {
        self.damaged
    }

    fn has_buffered(&self) -> bool {
        self.buffered > 0
    }

    fn pending_bytes(&self) -> u64 {
        self.buffered as u64 * 64
    }

    fn take_unwritten(&mut self) -> Told {
        std::mem::take(&mut self.told)
    }

    fn replay(&mut self, unwritten: Told) {
        for (from, to) in &unwritten.0 {
            self.apply(from, to.as_deref());
        }
        self.told.extend(unwritten);
    }

    fn let_go(&mut self) {
        self.gone = true;
    }

    fn after_run(index: &RwLock<Self>, cancel: &CancelToken) -> std::io::Result<()> {
        if cancel.is_cancelled() {
            return Ok(());
        }
        let mut index = index.write();
        index.after_runs += 1;
        if index.folder.join(DAMAGED_AFTER).exists() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "a stand-in found damaged",
            ));
        }
        if index.folder.join(REFUSED_AFTER).exists() {
            return Err(std::io::Error::other("a stand-in refused"));
        }
        Ok(())
    }
}

type Indexes = Rooted<Listed>;

const IDLE: Duration = Duration::from_secs(180);

/// The indexes in a folder of the test's own, on, and a root to index.
fn indexes() -> (tempfile::TempDir, Arc<Indexes>, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    std::fs::create_dir(&root).unwrap();
    let indexes = second(tmp.path());
    (tmp, indexes, root)
}

/// Two Skwirs over one cache: what each opens of a root.
fn second(tmp: &Path) -> Arc<Indexes> {
    let indexes = Arc::new(Rooted::new("stand-in", IDLE));
    indexes.start(tmp.join("cache"), (), Weak::new(), CancelToken::new());
    indexes
}

/// `n` documents from `from`, written every ten, as a run hands them.
fn fill(index: &RwLock<Listed>, from: usize, n: usize) {
    let mut index = index.write();
    for i in from..from + n * 10 {
        index.add(&format!("d{}/f{i:03}.txt", i % 7), i as u64);
        if i % 10 == 9 {
            index.flush().unwrap();
        }
    }
}

/// The scope of the settings' `roots` alone, nothing asked.
fn settings(roots: &[&Path]) -> InScope {
    let roots: Vec<PathBuf> = roots.iter().map(|r| r.to_path_buf()).collect();
    InScope::new(&roots, Vec::new())
}

/// The drive `stick`, its owner skwird, by the identity "uuid-stick".
fn drive(stick: &Path) -> Vec<(Arc<str>, Vec<(PathBuf, String)>)> {
    vec![(
        "skwird".into(),
        vec![(stick.to_path_buf(), "uuid-stick".to_owned())],
    )]
}

/// A run's index of `root`: written, marked, let go of.
fn indexed(indexes: &Arc<Indexes>, root: &Path) -> PathBuf {
    fill(&indexes.of(root).unwrap(), 0, 1);
    indexes.ended(root);
    indexes.open.lock().remove(root);
    indexes.folder_of(root).unwrap()
}

/// A folder of the cache as though an index of `kept`'s root had been
/// kept there under `key`: what a root that cannot be stat-ed now left.
fn left_by(indexes: &Indexes, key: &str, kept: Option<&KeptFor>) -> PathBuf {
    let folder = indexes.folder.lock().clone().unwrap().join(key);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(LIST), "kept\t1\n").unwrap();
    if let Some(kept) = kept {
        kept.write(&folder).unwrap();
    }
    folder
}

/// Turned off, nothing is opened: what the harvest hands it is refused,
/// never written to an index let go of.
#[test]
fn turned_off_it_opens_nothing() {
    let (_tmp, indexes, root) = indexes();
    fill(&indexes.of(&root).unwrap(), 0, 1);
    indexes.stop();
    assert!(indexes.of(&root).is_none());
    assert!(indexes.existing(&root).is_none());
    assert!(indexes.open.lock().is_empty());
    indexes.ended(&root);
    assert!(!indexes.marked(&root));
    // While off, a run's start asks nothing of it.
    assert!(indexes.holds_as_run_begins(&root));
    assert!(indexes.checkpoint(&root).is_err());
}

/// An index unused is let go of, but not one someone holds, nor one
/// holding what is not written yet.
#[test]
fn an_index_unused_is_let_go_of() {
    let (tmp, indexes, root) = indexes();
    let other = tmp.path().join("other");
    std::fs::create_dir(&other).unwrap();
    fill(&indexes.of(&root).unwrap(), 0, 1);
    let held = indexes.of(&other).unwrap();
    assert!(indexes.let_go_unused(Duration::ZERO));
    assert_eq!(indexes.open.lock().len(), 1, "the one held stays");
    drop(held);
    // Buffered, not written: it stays until a run writes it.
    let index = indexes.of(&other).unwrap();
    index.write().add("new.txt", 9);
    drop(index);
    assert!(indexes.let_go_unused(Duration::ZERO));
    indexes.of(&other).unwrap().write().flush().unwrap();
    assert!(!indexes.let_go_unused(Duration::ZERO));
    assert!(indexes.open.lock().is_empty());
    // Opened again, it holds what was written.
    assert_eq!(indexes.of(&root).unwrap().read().len(), 10);
}

/// A root forgotten here while another Skwir reads it again: nothing of
/// the forget is done again on what the other wrote, which this one then
/// holds whole, and writes so.
#[test]
fn a_root_forgotten_never_empties_what_another_read_since() {
    let (tmp, a, root) = indexes();
    let b = second(tmp.path());
    fill(&b.of(&root).unwrap(), 0, 2);
    b.ended(&root);
    assert!(a.holds(&root));
    assert_eq!(a.of(&root).unwrap().read().len(), 20);
    // Here: Forget the Index.
    a.forget_root(&root);
    assert!(!a.marked(&root));
    assert!(a.open.lock().is_empty());
    assert!(!a.folder_of(&root).unwrap().exists());
    // There, its next run: holding nothing, read again, written.
    let index = b.of(&root).unwrap();
    index.write().reopen_if_changed();
    assert!(!b.holds(&root));
    index.write().clear();
    drop(index);
    fill(&b.of(&root).unwrap(), 0, 2);
    b.ended(&root);
    // Here again: a search, then a run's end.
    assert!(a.holds(&root));
    assert_eq!(a.of(&root).unwrap().read().len(), 20);
    a.ended(&root);
    assert!(a.holds(&root));
    assert_eq!(Listed::open(&a.folder_of(&root).unwrap(), &()).len(), 20);
}

/// An index told of a plan's rename outside a run is let go of all the
/// same, and told again as it is opened again.
#[test]
fn an_index_told_outside_a_run_is_let_go_of_and_told_again() {
    let (_tmp, indexes, root) = indexes();
    fill(&indexes.of(&root).unwrap(), 0, 1);
    indexes
        .of(&root)
        .unwrap()
        .write()
        .rename("d0/f000.txt", "moved.txt");
    assert!(!indexes.let_go_unused(Duration::ZERO));
    assert!(indexes.open.lock().is_empty());
    let index = indexes.of(&root).unwrap();
    let index = index.read();
    assert!(index.has("moved.txt"));
    assert!(!index.has("d0/f000.txt"));
    assert_eq!(index.len(), 10);
}

/// An index told of a plan's rename outside a run, then turned off before
/// it wrote it: told again as it is opened once on again, as the harvest's
/// record follows the rename.
#[test]
fn an_index_turned_off_is_told_again_what_it_did_not_write() {
    let (tmp, indexes, root) = indexes();
    fill(&indexes.of(&root).unwrap(), 0, 1);
    indexes
        .of(&root)
        .unwrap()
        .write()
        .rename("d0/f000.txt", "moved.txt");
    indexes.stop();
    assert!(indexes.open.lock().is_empty());
    indexes.start(
        tmp.path().join("cache"),
        (),
        Weak::new(),
        CancelToken::new(),
    );
    let index = indexes.of(&root).unwrap();
    let index = index.read();
    assert!(index.has("moved.txt"));
    assert!(!index.has("d0/f000.txt"));
    assert_eq!(index.len(), 10);
}

/// One unused but held (a run, a search) is asked again an idle period
/// later, never every second.
#[test]
fn one_held_is_asked_again_an_idle_period_later() {
    let (_tmp, indexes, root) = indexes();
    let held = indexes.of(&root).unwrap();
    indexes.open.lock().get_mut(&root).unwrap().used =
        Instant::now().checked_sub(2 * IDLE).unwrap();
    assert!(indexes.let_go_unused(IDLE));
    assert_eq!(indexes.next_unused(), IDLE);
    drop(held);
    assert!(!indexes.let_go_unused(IDLE));
}

/// A run that finds the index not holding what it read empties it,
/// written at once; cancelled before its first checkpoint, then run again
/// after another Skwir built the index whole, it keeps what the other
/// built.
#[test]
fn a_run_cancelled_after_emptying_keeps_what_another_built() {
    let (tmp, a, root) = indexes();
    let b = second(tmp.path());
    // Here: a run finds it unmarked, empties it, is cancelled.
    fill(&a.of(&root).unwrap(), 0, 1);
    assert!(!a.holds_as_run_begins(&root));
    assert_eq!(a.of(&root).unwrap().read().len(), 0);
    // There: built whole, marked.
    assert!(!b.holds_as_run_begins(&root));
    fill(&b.of(&root).unwrap(), 0, 2);
    b.ended(&root);
    // Here again: its next run holds what the other built.
    assert!(a.holds_as_run_begins(&root));
    assert_eq!(a.of(&root).unwrap().read().len(), 20);
    a.ended(&root);
    assert!(a.holds(&root));
    assert_eq!(Listed::open(&a.folder_of(&root).unwrap(), &()).len(), 20);
}

/// The room left counts every root's index on disk, open or not.
#[test]
fn the_room_counts_indexes_not_open() {
    let (_tmp, indexes, root) = indexes();
    indexes.set_room(1 << 20);
    assert_eq!(indexes.bytes(), 0);
    assert_eq!(indexes.room_left(), 1 << 20);
    fill(&indexes.of(&root).unwrap(), 0, 2);
    let open = indexes.bytes();
    assert!(open > 0);
    indexes.drop_open();
    assert_eq!(indexes.bytes(), open);
    assert_eq!(indexes.room_left(), (1 << 20) - open);
}

/// A root taken out of the indexed folders: its index's folder is removed
/// as the next run begins, never while it is open, and the room counts
/// only what stays.
#[test]
fn a_root_no_longer_indexed_loses_its_folder_at_the_next_run() {
    let (tmp, indexes, root) = indexes();
    let other = tmp.path().join("other");
    std::fs::create_dir(&other).unwrap();
    indexes.roots(&settings(&[&root, &other]));
    let kept = indexed(&indexes, &root);
    let gone = indexed(&indexes, &other);
    assert_eq!(
        KeptFor::read(&gone),
        Some(KeptFor {
            path: other.clone(),
            asked_by: None,
            volume: None,
        })
    );
    let both = indexes.bytes();
    // Taken out while a search holds its index: kept until let go of.
    let held = indexes.of(&other).unwrap();
    indexes.roots(&settings(&[&root]));
    assert!(gone.is_dir());
    // Unheld, it is let go of first.
    drop(held);
    indexes.roots(&settings(&[&root]));
    assert!(!gone.exists());
    assert!(indexes.opened(&other).is_none());
    assert!(kept.is_dir());
    assert!(indexes.bytes() < both);
    assert_eq!(indexes.of(&root).unwrap().read().len(), 10);
    // Turned off, nothing is removed.
    indexes.stop();
    indexes.roots(&settings(&[]));
    assert!(kept.is_dir());
}

/// A root that cannot be stat-ed now (a folder on a drive unplugged) keeps
/// its index while it is in scope; out of scope, it goes all the same. A
/// drive's, keyed by its identity, stays while it is away, its owner
/// saying nothing or keeping it, and goes once its owner keeps it no more;
/// a copy of it under another key (a device number, before) goes at once.
#[test]
fn a_root_that_cannot_be_stat_ed_keeps_its_folder_while_in_scope() {
    let (tmp, indexes, root) = indexes();
    let stick = tmp.path().join("STICK");
    let on_stick = stick.join("Documents");
    let drive_kept = KeptFor {
        path: stick.clone(),
        asked_by: Some("skwird".into()),
        volume: Some("uuid-stick".into()),
    };
    let folder = KeptFor {
        path: on_stick.clone(),
        asked_by: None,
        volume: None,
    };
    let drives = left_by(
        &indexes,
        &super::super::volume_key("uuid-stick"),
        Some(&drive_kept),
    );
    let copy = left_by(
        &indexes,
        "0123456789abcdef0123456789abcdef",
        Some(&drive_kept),
    );
    let folders = left_by(&indexes, "fedcba9876543210fedcba9876543210", Some(&folder));
    let settings_and = |asked| InScope::new(&[root.clone(), on_stick.clone()], asked);
    // Asked while mounted, unplugged since: kept, as a folder on it the
    // settings name; its copy under a device number goes.
    indexes.roots(&settings_and(drive(&stick)));
    assert!(drives.is_dir() && folders.is_dir());
    assert!(!copy.exists());
    // Away: asked by none, its owner saying nothing or keeping it.
    indexes.roots(&settings_and(Vec::new()));
    indexes.roots(&settings_and(Vec::new()).forgot("skwird", vec!["uuid-other".into()]));
    assert!(drives.is_dir() && folders.is_dir());
    // The folder on it out of the settings: removed, stat-ed or not.
    indexes.roots(&settings(&[&root]));
    assert!(drives.is_dir());
    assert!(!folders.exists());
    // Forgotten by Skwir's word: gone.
    indexes.roots(&settings(&[&root]).forgot("skwird", vec!["uuid-stick".into()]));
    assert!(!drives.exists());
}

/// A drive's index is named by its identity: the same drive at another
/// mount point (another device number) finds the one index it has; two
/// drives taking turns at one mount point keep two.
#[test]
fn a_drive_keeps_one_index_by_its_identity_wherever_it_is_mounted() {
    let (tmp, indexes, _root) = indexes();
    let first = tmp.path().join("first");
    let second = tmp.path().join("second");
    std::fs::create_dir(&first).unwrap();
    std::fs::create_dir(&second).unwrap();
    let at = |path: &Path, id: &str| {
        InScope::new(
            &[],
            vec![("skwird".into(), vec![(path.to_path_buf(), id.to_owned())])],
        )
    };
    indexes.roots(&at(&first, "uuid-1"));
    let one = indexed(&indexes, &first);
    indexes.roots(&at(&second, "uuid-1"));
    assert_eq!(indexes.folder_of(&second), Some(one.clone()));
    assert_eq!(indexes.of(&second).unwrap().read().len(), 10);
    indexes.drop_open();
    indexes.roots(&at(&second, "uuid-2"));
    let two = indexed(&indexes, &second);
    assert_ne!(one, two);
    indexes.roots(&at(&second, "uuid-2"));
    assert!(one.is_dir() && two.is_dir());
}

/// A folder that says its root is one still indexed, now another folder (a
/// key that can be computed and differs), is removed; so is a former
/// root's now below a root (Documents/Work, then Documents).
#[test]
fn a_folder_of_a_root_in_scope_under_another_key_is_removed() {
    let (_tmp, indexes, root) = indexes();
    let before = left_by(
        &indexes,
        "00000000000000000000000000000000",
        Some(&KeptFor {
            path: root.clone(),
            asked_by: None,
            volume: None,
        }),
    );
    let below = root.join("sub");
    std::fs::create_dir(&below).unwrap();
    let below_key = super::super::root_key(&below).unwrap();
    let below_kept = left_by(
        &indexes,
        &below_key,
        Some(&KeptFor {
            path: below.clone(),
            asked_by: None,
            volume: None,
        }),
    );
    indexes.roots(&settings(&[&root, &below]));
    assert!(!before.exists());
    assert!(below_kept.is_dir());
    // Below a root, no longer one itself: its index is never opened again,
    // let go of.
    indexes.roots(&settings(&[&root]));
    assert!(!below_kept.exists());
}

/// A folder written by 0.9.0 says nothing of its root: one of a root in
/// scope says it once a run opens it; one of a root out of scope goes
/// where its index is of a layout before or empty (built again from every
/// file anyway), and stays where it is of this layout.
#[test]
fn a_folder_that_says_no_root_says_one_once_opened_or_goes() {
    let (_tmp, indexes, root) = indexes();
    // Written before any run told the roots: nothing said.
    let folder = indexed(&indexes, &root);
    assert_eq!(KeptFor::read(&folder), None);
    let empty = left_by(&indexes, "11111111111111111111111111111111", None);
    std::fs::write(empty.join(LIST), "").unwrap();
    let before = left_by(&indexes, "22222222222222222222222222222222", None);
    std::fs::write(before.join(LIST), "a list of a layout before").unwrap();
    indexes.roots(&settings(&[]));
    assert!(folder.is_dir());
    assert!(!empty.exists() && !before.exists());
    indexes.roots(&settings(&[&root]));
    assert_eq!(KeptFor::read(&folder), None);
    assert!(indexes.holds_as_run_begins(&root));
    assert_eq!(
        KeptFor::read(&folder),
        Some(KeptFor {
            path: root.clone(),
            asked_by: None,
            volume: None,
        })
    );
}

/// A drive kept keeps its index while it is away and its owner names it
/// no more, and when plugged in again before its owner answers (skwird
/// ended meanwhile): only its owner's word lets go of it.
#[test]
fn a_drive_kept_keeps_its_index_until_its_owner_forgets_it() {
    let (tmp, indexes, _root) = indexes();
    let stick = tmp.path().join("STICK");
    let away = tmp.path().join("away");
    std::fs::create_dir(&stick).unwrap();
    indexes.roots(&InScope::new(&[], drive(&stick)));
    let folder = indexed(&indexes, &stick);
    assert_eq!(
        KeptFor::read(&folder).map(|kept| (kept.asked_by, kept.volume)),
        Some((Some("skwird".to_owned()), Some("uuid-stick".to_owned())))
    );
    // Unplugged: its owner names it no more.
    std::fs::rename(&stick, &away).unwrap();
    indexes.roots(&InScope::new(&[], Vec::new()));
    assert!(folder.is_dir());
    // Plugged in again, its owner silent: still kept.
    std::fs::rename(&away, &stick).unwrap();
    indexes.roots(&InScope::new(&[], Vec::new()));
    assert!(folder.is_dir());
    // Its owner's word.
    indexes.forget_asked("skwird", "uuid-stick", &[]);
    assert!(!folder.exists());
}

/// Opened outside a run (a plan's change on it) from a scope since
/// changed, an index says nothing new of its root: a drive's stays a
/// drive's, and is kept while it is away.
#[test]
fn an_index_opened_outside_a_run_says_nothing_new_of_its_root() {
    let (tmp, indexes, _root) = indexes();
    let stick = tmp.path().join("STICK");
    std::fs::create_dir(&stick).unwrap();
    indexes.roots(&InScope::new(&[], drive(&stick)));
    let folder = indexed(&indexes, &stick);
    // The last run saw it away; plugged in again, a plan deletes a file on
    // it before the next run.
    indexes.roots(&InScope::new(&[], Vec::new()));
    if let Some(index) = indexes.existing(&stick) {
        index.write().remove("d0/f000.txt");
    }
    assert_eq!(
        KeptFor::read(&folder).and_then(|kept| kept.asked_by),
        Some("skwird".to_owned())
    );
    // Unplugged again: the next run keeps it.
    std::fs::rename(&stick, tmp.path().join("away")).unwrap();
    indexes.roots(&InScope::new(&[], Vec::new()));
    assert!(folder.is_dir());
}

/// What a removal or a making left (`.gone-…`, `.new-…`) is never counted
/// in the room, and goes at the next run.
#[test]
fn what_a_removal_left_goes_at_the_next_run() {
    let (_tmp, indexes, root) = indexes();
    let corner = indexes.folder.lock().clone().unwrap();
    let left: Vec<PathBuf> = [".gone-0123-1-0", ".new-4567-1-0"]
        .iter()
        .map(|name| corner.join(name))
        .collect();
    for folder in &left {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join(LIST), [b'x'; 1000]).unwrap();
    }
    assert_eq!(indexes.bytes(), 0);
    indexes.roots(&settings(&[&root]));
    assert!(left.iter().all(|folder| !folder.exists()));
}

/// A folder removed for a root still indexed under another key keeps what
/// plans told that root's index; one of a root out of scope lets it go.
#[test]
fn what_plans_told_a_root_still_indexed_stays() {
    let (tmp, indexes, root) = indexes();
    let gone = tmp.path().join("gone");
    let said = |path: &Path| KeptFor {
        path: path.to_path_buf(),
        asked_by: None,
        volume: None,
    };
    let before = left_by(
        &indexes,
        "00000000000000000000000000000000",
        Some(&said(&root)),
    );
    let out = left_by(
        &indexes,
        "ffffffffffffffffffffffffffffffff",
        Some(&said(&gone)),
    );
    // Kept by folder: the root's own, and the two that go.
    let own = indexes.folder_of(&root).unwrap();
    for folder in [&own, &before, &out] {
        indexes.kept.lock().insert(folder.clone(), Told::default());
    }
    indexes.roots(&settings(&[&root]));
    assert!(!before.exists() && !out.exists());
    assert!(indexes.kept.lock().contains_key(&own));
    assert!(!indexes.kept.lock().contains_key(&before));
    assert!(!indexes.kept.lock().contains_key(&out));
}

/// A drive its owner's word forgot goes at the next run, unplugged as it
/// is; nothing forgotten of it, it stays.
#[test]
fn a_drive_its_owner_forgot_goes_at_the_next_run() {
    let (tmp, indexes, _root) = indexes();
    let stick = tmp.path().join("STICK");
    std::fs::create_dir(&stick).unwrap();
    indexes.roots(&InScope::new(&[], drive(&stick)));
    let folder = indexed(&indexes, &stick);
    std::fs::rename(&stick, tmp.path().join("away")).unwrap();
    let forgot = |ids: &[&str]| {
        InScope::new(&[], Vec::new())
            .forgot("skwird", ids.iter().map(|id| (*id).to_owned()).collect())
    };
    // Nothing forgotten, or another drive: kept, away as it is.
    indexes.roots(&forgot(&[]));
    indexes.roots(&forgot(&["uuid-other"]));
    assert!(folder.is_dir());
    indexes.roots(&forgot(&["uuid-stick"]));
    assert!(!folder.exists());
}

/// Another drive put at a drive's mount point: the index open of the
/// first is let go of (never the second's), and no folder is said to be a
/// drive's but the one its identity names.
#[test]
fn another_drive_at_the_same_point_never_takes_the_first_ones_index() {
    let (tmp, indexes, _root) = indexes();
    let point = tmp.path().join("STICK");
    std::fs::create_dir(&point).unwrap();
    let at = |id: &str| {
        InScope::new(
            &[],
            vec![("skwird".into(), vec![(point.clone(), id.to_owned())])],
        )
    };
    indexes.roots(&at("uuid-1"));
    let one = indexed(&indexes, &point);
    assert!(indexes.of(&point).is_some());
    // The harvest says the drive at that path is another: let go of.
    indexes.let_go(&point);
    assert!(indexes.opened(&point).is_none());
    indexes.roots(&at("uuid-2"));
    let two = indexed(&indexes, &point);
    assert_ne!(one, two);
    assert_eq!(
        KeptFor::read(&one).and_then(|kept| kept.volume),
        Some("uuid-1".to_owned())
    );
    assert_eq!(
        KeptFor::read(&two).and_then(|kept| kept.volume),
        Some("uuid-2".to_owned())
    );
    // Open under the first's folder while the scope says the second's:
    // never taken for the run, nor said to be the second's.
    indexes.drop_open();
    indexes.roots(&at("uuid-1"));
    assert!(indexes.of(&point).is_some());
    indexes.roots(&at("uuid-2"));
    assert!(indexes.of_in_run(&point).is_none());
    assert_eq!(
        KeptFor::read(&one).and_then(|kept| kept.volume),
        Some("uuid-1".to_owned())
    );
}

/// The drive at a root went: what plans told its index is kept for its
/// own folder, and given back when that drive's index opens again.
#[test]
fn a_drive_that_went_keeps_what_plans_told_it() {
    let (tmp, indexes, _root) = indexes();
    let point = tmp.path().join("STICK");
    std::fs::create_dir(&point).unwrap();
    indexes.roots(&InScope::new(&[], drive(&point)));
    let folder = indexed(&indexes, &point);
    indexes
        .of(&point)
        .unwrap()
        .write()
        .rename("d0/f000.txt", "moved.txt");
    indexes.let_go(&point);
    assert!(indexes.kept.lock().contains_key(&folder));
    // Not found again before the next run begins.
    assert!(indexes.existing(&point).is_none());
    indexes.roots(&InScope::new(&[], drive(&point)));
    let index = indexes.existing(&point).unwrap();
    assert!(index.read().has("moved.txt"));
    assert!(!index.read().has("d0/f000.txt"));
}

/// A root whose index is forgotten while a run reads it (Forget the Index,
/// a drive its owner forgot) is not made again, nor marked, before the
/// next run begins.
#[test]
fn a_root_forgotten_during_a_run_is_not_made_again_until_the_next() {
    let (_tmp, indexes, root) = indexes();
    indexes.roots(&settings(&[&root]));
    let folder = indexed(&indexes, &root);
    assert!(indexes.of_in_run(&root).is_some());
    indexes.forget_root(&root);
    assert!(!folder.exists());
    assert!(indexes.of_in_run(&root).is_none());
    indexes.mark(&root, true);
    assert!(!folder.exists());
    // The next run reads it again.
    indexes.roots(&settings(&[&root]));
    assert!(indexes.of_in_run(&root).is_some());
    assert!(folder.is_dir());
}

/// What an index does after a run, once saved and marked: found damaged
/// there, it is left unmarked and empty, to be built again; refused by the
/// system, it stays as it is, marked; turned off, it is not done.
#[test]
fn what_an_index_finds_after_a_run_decides_whether_it_holds() {
    let (_tmp, indexes, root) = indexes();
    let index = indexes.of(&root).unwrap();
    fill(&index, 0, 2);
    indexes.ended(&root);
    assert!(indexes.holds(&root));
    assert_eq!(index.read().after_runs, 1);

    let folder = indexes.folder_of(&root).unwrap();
    std::fs::write(folder.join(REFUSED_AFTER), "").unwrap();
    indexes.ended(&root);
    assert!(indexes.holds(&root));
    assert_eq!(index.read().len(), 20);

    std::fs::write(folder.join(DAMAGED_AFTER), "").unwrap();
    indexes.ended(&root);
    assert!(!indexes.marked(&root));
    assert!(!indexes.holds(&root));
    assert!(index.read().is_empty());
    assert!(Listed::open(&folder, &()).is_empty());
}

/// Turned off, what an index does after a run is let go of: the token it
/// is given is cancelled, and it stays as it was, marked.
#[test]
fn what_an_index_does_after_a_run_stops_when_turned_off() {
    let (tmp, _indexes, root) = indexes();
    let lifetime = CancelToken::new();
    let indexes = Arc::new(Rooted::<Listed>::new("stand-in", IDLE));
    indexes.start(tmp.path().join("cache"), (), Weak::new(), lifetime.clone());
    let index = indexes.of(&root).unwrap();
    fill(&index, 0, 1);
    lifetime.cancel();
    indexes.ended(&root);
    assert!(indexes.holds(&root));
    assert_eq!(index.read().after_runs, 0);
}

/// A root let go of while a run hands its index what it read (the drive
/// went or is another there, the index forgotten): no checkpoint says what
/// the run handed is written, so the harvest's record never says it read
/// it; the next run's checkpoints write again.
#[test]
fn no_checkpoint_vouches_for_a_root_let_go_of_during_the_run() {
    let (tmp, indexes, root) = indexes();
    let point = tmp.path().join("STICK");
    std::fs::create_dir(&point).unwrap();
    let scope = InScope::new(std::slice::from_ref(&root), drive(&point));
    indexes.roots(&scope);
    let folder = indexed(&indexes, &point);
    // The drive goes while a batch is handed, under the lock the run holds.
    let index = indexes.of_in_run(&point).unwrap();
    {
        let mut held = index.write();
        held.add("late.txt", 1);
        indexes.let_go(&point);
    }
    assert!(indexes.checkpoint(&point).is_err());
    assert!(!Listed::open(&folder, &()).has("late.txt"));

    // Its index forgotten while a batch is handed.
    let index = indexes.of_in_run(&root).unwrap();
    index.write().add("late.txt", 1);
    indexes.forget_root(&root);
    assert!(indexes.checkpoint(&root).is_err());

    // The next run's checkpoints write again.
    indexes.roots(&scope);
    let index = indexes.of_in_run(&root).unwrap();
    index.write().add("again.txt", 1);
    indexes.checkpoint(&root).unwrap();
    assert!(Listed::open(&indexes.folder_of(&root).unwrap(), &()).has("again.txt"));
}

/// A run's checkpoint writes what the index was handed; nothing for a root
/// with no index.
#[test]
fn a_checkpoint_writes_what_was_handed() {
    let (tmp, indexes, root) = indexes();
    assert!(indexes.checkpoint(&tmp.path().join("none")).is_ok());
    let index = indexes.of(&root).unwrap();
    index.write().add("a.txt", 1);
    assert!(index.read().has_buffered());
    indexes.checkpoint(&root).unwrap();
    assert!(!index.read().has_buffered());
    assert!(Listed::open(&indexes.folder_of(&root).unwrap(), &()).has("a.txt"));
}
