use super::*;

/// The index's folders as the cache keeps them, for `any_input`.
pub(crate) fn encoded_folders(folders: &BTreeMap<PathBuf, usize>) -> Vec<u8> {
    encode_folders(folders)
}

pub(crate) fn decoded_folders(bytes: &[u8]) -> BTreeMap<PathBuf, usize> {
    decode_folders(bytes)
}

/// How many folders a piece read held.
pub(crate) fn decoded_piece(bytes: &[u8], parents: &[Option<u32>]) -> Option<usize> {
    decode_piece(bytes, parents).map(|folders| folders.len())
}

/// The names searches leave out wherever they are, as the tests take them
/// (skwir's own list is longer, and may change).
const NAMES: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "__pycache__",
    ".venv",
    "venv",
    ".cache",
];

fn home_tempdir() -> tempfile::TempDir {
    let base = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
    std::fs::create_dir_all(&base).unwrap();
    tempfile::Builder::new()
        .prefix("tags-index-")
        .tempdir_in(base)
        .unwrap()
}

/// An index of `megabytes`, stored in `slot`, of no app: nothing written
/// unless asked; walks leave out the list's names from the start.
fn index(slot: Option<CacheSlot>, megabytes: u64) -> Arc<TagIndex> {
    let rule = Arc::new(LeftOut::listed(NAMES.iter().copied()));
    ruled(slot, megabytes, Arc::new(Mutex::new(rule)))
}

/// [`index`], walks leaving out what `rule` holds when asked.
fn ruled(slot: Option<CacheSlot>, megabytes: u64, rule: Arc<Mutex<Arc<LeftOut>>>) -> Arc<TagIndex> {
    ruled_reading(slot, megabytes, rule, Arc::new(AtomicU64::new(0)))
}

/// [`ruled`], notes read from what `reads` says (`index::reads_of`).
fn ruled_reading(
    slot: Option<CacheSlot>,
    megabytes: u64,
    rule: Arc<Mutex<Arc<LeftOut>>>,
    reads: Arc<AtomicU64>,
) -> Arc<TagIndex> {
    Arc::new_cyclic(|me| TagIndex {
        state: Mutex::default(),
        slot,
        lifetime: CancelToken::new(),
        pending: AtomicBool::new(false),
        written: Mutex::new(None),
        on_change: Mutex::default(),
        limit: AtomicU64::new(megabytes << 20),
        working: AtomicBool::new(false),
        nudge: crossbeam_channel::bounded(1),
        me: me.clone(),
        apart: None,
        rule: Box::new(move || Arc::clone(&rule.lock())),
        reads: Box::new(move || reads.load(Ordering::Relaxed)),
    })
}

fn tags(t: &[&str]) -> Vec<String> {
    t.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn the_most_used_tags_come_first_spelled_as_most_files_spell_them() {
    let index = index(None, 64);
    let file = |i: usize| PathBuf::from(format!("/r/{i}"));
    index.learn(vec![
        (file(0), tags(&["Work", "home"])),
        (file(1), tags(&["work", "Été"])),
        (file(2), tags(&["Work"])),
        (file(3), tags(&["été", "zeta"])),
        (file(4), tags(&["alpha"])),
    ]);
    index.learn(vec![(PathBuf::from("/elsewhere/5"), tags(&["zeta"]))]);
    assert_eq!(
        index.top(4, Path::new("/r")),
        [
            ("Work".to_owned(), 3),
            // Two files, one spelling each: the one sorting first.
            ("Été".to_owned(), 2),
            ("alpha".to_owned(), 1),
            ("home".to_owned(), 1),
        ]
    );
    assert!(index.top(0, Path::new("/r")).is_empty());
    assert_eq!(
        index.top(9, Path::new("/elsewhere")),
        [("zeta".to_owned(), 1)]
    );
}

#[test]
fn the_index_learns_tags_and_their_removal_and_forgets_the_gone() {
    let tmp = home_tempdir();
    let (a, b) = (tmp.path().join("it's a"), tmp.path().join("b"));
    std::fs::write(&a, b"x").unwrap();
    std::fs::write(&b, b"x").unwrap();
    let index = index(None, 64);
    index.learn(vec![
        (a.clone(), tags(&["Work", "home"])),
        (b.clone(), tags(&["work"])),
    ]);
    let mut found = index.files_with("WORK", tmp.path());
    found.sort();
    assert_eq!(found, [b.clone(), a.clone()]);
    assert_eq!(
        index.files_with("home", tmp.path()),
        std::slice::from_ref(&a)
    );
    assert!(
        index
            .files_with("home", &tmp.path().join("elsewhere"))
            .is_empty()
    );
    // Read again without tags: forgotten.
    index.learn(vec![(a.clone(), Vec::new())]);
    assert_eq!(
        index.files_with("work", tmp.path()),
        std::slice::from_ref(&b)
    );
    // Gone from the disk: forgotten when asked.
    std::fs::remove_file(&b).unwrap();
    assert!(index.files_with("work", tmp.path()).is_empty());
    assert!(index.state().folders.is_empty());
    assert_eq!(index.state().total(), 0, "the room is given back");
}

#[test]
fn past_its_room_it_learns_no_new_file_but_keeps_those_known_current() {
    let index = index(None, 1);
    let read: Vec<(PathBuf, Vec<String>)> = (0..100_000)
        .map(|i| (PathBuf::from(format!("/r/{}/{i}", i % 50)), tags(&["t"])))
        .collect();
    index.learn(read);
    let held = index.tally(Path::new("/r")).1;
    assert!(held > 5_000 && held < 100_000, "{held}");
    assert!(index.is_full());
    assert!(index.state().total() <= 1 << 20);
    // Those known stay current.
    index.learn(vec![(PathBuf::from("/r/0/0"), tags(&["u"]))]);
    assert_eq!(
        index.files_with("u", Path::new("/r")).len(),
        0,
        "gone from the disk"
    );
    index.learn(vec![(PathBuf::from("/r/0/0"), tags(&["u"]))]);
    assert_eq!(index.top(1, Path::new("/r/0/0")).len(), 0);
    // More room: it learns again.
    index.set_limit(64);
    assert!(!index.is_full());
    index.learn(vec![(PathBuf::from("/r/new/x"), tags(&["v"]))]);
    assert_eq!(index.tally(Path::new("/r/new")).1, 1);
}

/// A folder covered after the folder above it: its own count, the
/// nearer and the newer, is the one a check of it relies on.
#[test]
fn a_check_relies_on_the_deepest_count_covering_it() {
    let index = index(None, 64);
    let above = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let below = above + Duration::from_secs(60);
    index.cover(Path::new("/r"), above, &[1, 2, 3], None, index.under());
    index.cover(Path::new("/r/l'été"), below, &[3], None, index.under());
    let covered = index.covering(Path::new("/r/l'été/sous")).unwrap();
    assert_eq!(
        (covered.root.as_path(), covered.since()),
        (Path::new("/r/l'été"), below)
    );
    let covered = index.covering(Path::new("/r/autre")).unwrap();
    assert_eq!(covered.root.as_path(), Path::new("/r"));
    // Covered again, the folder above drops the count below it.
    index.cover(
        Path::new("/r"),
        below + Duration::from_secs(60),
        &[1, 2, 3],
        None,
        index.under(),
    );
    let covered = index.covering(Path::new("/r/l'été")).unwrap();
    assert_eq!(covered.root.as_path(), Path::new("/r"));
}

#[test]
fn it_is_kept_in_pieces_read_when_needed_and_moves_carry_tags_along() {
    let tmp = home_tempdir();
    let slot = || Some(skwir_core::cache::Cache::new(tmp.path()).namespace("tags"));
    let first = index(slot(), 64);
    first.learn(vec![
        (PathBuf::from("/r/a"), tags(&["x"])),
        (PathBuf::from("/r/.hidden/b"), tags(&["x"])),
        (PathBuf::from("/r/d/c"), tags(&["X", "y"])),
        (PathBuf::from("/r/d/.c"), tags(&["z"])),
        (PathBuf::from("/r/node_modules/n"), tags(&["x"])),
    ]);
    // Hidden folders and files are counted (the pane shows them or not);
    // a folder walks leave out is not, below the folder asked, though a
    // pane taught the index its files.
    assert_eq!(
        first.tally(Path::new("/r")),
        (vec![("x".into(), 3), ("y".into(), 1), ("z".into(), 1)], 4)
    );
    assert_eq!(
        first.files_under(Path::new("/r/node_modules"), None).len(),
        1
    );
    let since = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    first.cover(Path::new("/r"), since, &[7, 9], None, first.under());
    first.write();
    let room = first.state().total();

    // Read again, as the next run reads it: nothing but what is known
    // between pieces until a question needs one.
    let again = index(slot(), 64);
    let covered = again.covering(Path::new("/r/d")).unwrap();
    assert_eq!(
        (covered.root.as_path(), covered.since()),
        (Path::new("/r"), since)
    );
    assert_eq!(again.dirs(Path::new("/r")), [7, 9].into());
    assert!(again.covering(Path::new("/s")).is_none());
    assert_eq!(again.state().total(), room);
    assert!(again.state().pieces.iter().all(|p| !p.loaded));
    assert_eq!(again.tally(Path::new("/r/d")).1, 2);
    assert_eq!(
        again.state().pieces.iter().filter(|p| p.loaded).count(),
        1,
        "only /r/d's piece"
    );
    // Let go of when unused, read again when asked.
    {
        let mut state = again.state();
        for piece in &mut state.pieces {
            piece.used = Instant::now().checked_sub(IDLE);
        }
    }
    assert!(!again.unload_idle());
    assert_eq!(again.tally(Path::new("/r")).1, 4);

    // A folder moved carries its files' tags; one gone, its files.
    again.moved(&[
        (PathBuf::from("/r/d"), Some(PathBuf::from("/r/e"))),
        (PathBuf::from("/r/a"), None),
    ]);
    assert_eq!(
        again
            .by_folder(Path::new("/r"))
            .get(Path::new("/r/e"))
            .map(Vec::len),
        Some(2)
    );
    assert_eq!(
        again.tally(Path::new("/r")),
        (vec![("X".into(), 2), ("y".into(), 1), ("z".into(), 1)], 3),
        "a tie between spellings goes to the first in order"
    );
    // A covered folder moved away is no longer covered.
    again.moved(&[(PathBuf::from("/r"), Some(PathBuf::from("/q")))]);
    assert!(again.covering(Path::new("/r")).is_none());
    assert_eq!(again.tally(Path::new("/q")).1, 3);
}

/// What the index takes, against `FILE_BYTES` and `FOLDER_BYTES`:
/// `cargo nextest run --release -p skwir-plugin-tags scale_probe
/// --run-ignored only --no-capture`.
#[test]
#[ignore = "measures memory"]
fn scale_probe() {
    fn rss_kb() -> u64 {
        std::fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .find(|l| l.starts_with("VmRSS:"))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap()
    }
    let words = [
        "vacation", "alps", "work", "family", "2024", "todo", "receipts", "kids",
    ];
    let n = 500_000usize;
    let index = index(None, 4096);
    let before = rss_kb();
    // In batches, so what is read weighs nothing beside the index.
    for batch in (0..n).collect::<Vec<_>>().chunks(5_000) {
        let read: Vec<(PathBuf, Vec<String>)> = batch
            .iter()
            .map(|&i| {
                let path = PathBuf::from(format!(
                    "/home/someone/Pictures/{}/{}/IMG_{i:06}.jpg",
                    2000 + i % 25,
                    i % 400
                ));
                (
                    path,
                    (0..=(i % 3))
                        .map(|k| words[(i + k * 3) % 8].to_owned())
                        .collect(),
                )
            })
            .collect();
        index.learn(read);
    }
    let after = rss_kb();
    let t = Instant::now();
    let (_, files) = index.tally(Path::new("/home/someone"));
    let tally = t.elapsed();
    let t = Instant::now();
    let pieces: usize = index
        .state()
        .pieces
        .iter()
        .map(|p| encode_piece(p).len())
        .sum();
    let encode = t.elapsed();
    eprintln!(
        "n={n} files={files}: memory +{} MB, counted as {} MB, {} MB stored, tally {tally:?}, encode all {encode:?}",
        after.saturating_sub(before) / 1024,
        index.state().total() >> 20,
        pieces >> 20,
    );
}

#[test]
fn a_category_counts_each_file_within_it_once() {
    let tmp = home_tempdir();
    let file = |name: &str| {
        let path = tmp.path().join(name);
        std::fs::write(&path, b"x").unwrap();
        path
    };
    let (a, b, c) = (file("a"), file("b"), file("c"));
    let index = index(None, 64);
    index.learn(vec![
        (a.clone(), tags(&["Places/France/Paris", "Places/Japan"])),
        (b.clone(), tags(&["Places/France", "work"])),
        (c.clone(), tags(&["work"])),
    ]);
    let (counts, files) = index.tally(tmp.path());
    assert_eq!(files, 3);
    assert_eq!(
        counts,
        [
            ("Places".to_owned(), 2),
            ("Places/France".to_owned(), 2),
            ("Places/France/Paris".to_owned(), 1),
            ("Places/Japan".to_owned(), 1),
            ("work".to_owned(), 2),
        ],
        "a with two tags in Places counts once there"
    );
    let mut found = index.files_with("places", tmp.path());
    found.sort();
    assert_eq!(found, [a.clone(), b.clone()]);
    assert_eq!(
        index.files_with("Places/Japan", tmp.path()),
        std::slice::from_ref(&a)
    );
    // Taken out of the category, the file leaves its count.
    index.learn(vec![(a.clone(), tags(&["Places/Japan"]))]);
    let (counts, _) = index.tally(tmp.path());
    assert!(
        counts.contains(&("Places/France".to_owned(), 1)),
        "{counts:?}"
    );
    assert!(!counts.iter().any(|(t, _)| t == "Places/France/Paris"));
    assert!(counts.contains(&("Places".to_owned(), 2)));
}

/// The sidebar's tags, the home folder's top tags, are those its tag
/// places list (`tally`): hidden files' too, none from a folder walks
/// leave out (the list's, a cache found), nor from a network mount below
/// it, though a pane shown there taught the index their tags.
#[test]
fn the_home_folders_top_tags_are_those_its_tag_places_list() {
    let index = index(None, 64);
    let home = PathBuf::from("/h/it's me");
    index.state().home = Some(home.clone());
    index.learn(vec![
        (home.join("Été/a.txt"), tags(&["Work", "Places/Paris"])),
        (home.join(".local/share/b"), tags(&["only hidden", "work"])),
        (home.join("c/.d"), tags(&["dotted"])),
        (home.join("e.txt"), tags(&["work"])),
        (home.join("nas ü/f"), tags(&["far", "work"])),
        (home.join("nas ü/.g/h"), tags(&["far hidden"])),
        (home.join("app/node_modules/j"), tags(&["listed"])),
        (home.join(".cache/k"), tags(&["listed"])),
        (home.join("built/l"), tags(&["cached"])),
        (PathBuf::from("/elsewhere/i"), tags(&["elsewhere"])),
    ]);
    index.mark_caches(vec![home.join("built")], &[]);
    let by_use = |mut tags: Vec<(String, usize)>| {
        tags.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        tags
    };
    let owned = |v: &[(&str, usize)]| {
        v.iter()
            .map(|(t, n)| ((*t).to_owned(), *n))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        index.top(9, &home),
        owned(&[
            ("work", 4),
            ("Places", 1),
            ("Places/Paris", 1),
            ("dotted", 1),
            ("far", 1),
            ("far hidden", 1),
            ("only hidden", 1),
        ])
    );
    assert_eq!(by_use(index.tally(&home).0), index.top(9, &home));
    // The share mounted there: what it holds is left out.
    let mounts = [home.join("nas ü")];
    let counts = {
        let mut state = index.state();
        let counts = index.counts_at_home(&mut state, &mounts);
        TagIndex::spelled(&state, counts)
    };
    assert_eq!(
        by_use(counts),
        owned(&[
            ("work", 3),
            ("Places", 1),
            ("Places/Paris", 1),
            ("dotted", 1),
            ("only hidden", 1),
        ])
    );
    // The cache no longer one: counted again.
    index.mark_caches(Vec::new(), &[home.join("built")]);
    assert!(index.top(9, &home).contains(&("cached".to_owned(), 1)));
    index.learn(vec![(home.join("built/l"), Vec::new())]);
    // Forgotten, a file leaves the counts; one left out leaves nothing.
    index.learn(vec![
        (home.join("e.txt"), Vec::new()),
        (home.join(".local/share/b"), Vec::new()),
        (home.join("nas ü/.g/h"), Vec::new()),
        (home.join(".cache/k"), Vec::new()),
    ]);
    assert_eq!(by_use(index.tally(&home).0), index.top(9, &home));
    assert_eq!(index.top(1, &home), owned(&[("Work", 2)]));
}

/// An index an earlier skwir kept, whose home folder's counts were of
/// another rule (once its hidden files too, then none of them), counts
/// them again from its pieces, and every folder it covered again; so does
/// one whose list of folders left out changed while it ran.
#[test]
fn home_counts_kept_under_another_rule_are_counted_again() {
    let tmp = home_tempdir();
    let slot = || Some(skwir_core::cache::Cache::new(tmp.path()).namespace("tags"));
    let home = std::env::home_dir().unwrap();
    // Names only: nothing is read there.
    let (shown, hidden) = (
        home.join("skwir-test it's shown ü/a"),
        home.join(".skwir-test hidden/b"),
    );
    let first = index(slot(), 64);
    first.learn(vec![
        (shown.clone(), tags(&["work"])),
        (hidden.clone(), tags(&["work", "only hidden"])),
    ]);
    first.write();
    let slot = slot().unwrap();
    let mut meta: serde_json::Value =
        serde_json::from_slice(&slot.ours().get(META).unwrap()).unwrap();
    let ids: Vec<String> = serde_json::from_value(meta["tags"].clone()).unwrap();
    let id = |t: &str| ids.iter().position(|i| i == t).unwrap();
    let meta = meta.as_object_mut().unwrap();
    meta.remove("home_visible").unwrap();
    meta.insert(
        "home_counts".into(),
        serde_json::json!([[id("work"), 2], [id("only hidden"), 1]]),
    );
    slot.ours()
        .put(META, &serde_json::to_vec(&meta).unwrap())
        .unwrap();
    let rule = Arc::new(Mutex::new(Arc::new(LeftOut::listed(NAMES.iter().copied()))));
    let again = ruled(Some(slot), 64, Arc::clone(&rule));
    assert_eq!(
        again.top(9, &home),
        owned(&[("work", 2), ("only hidden", 1)]),
        "{}",
        again.state().home_counts.len()
    );

    // The list changed: counted again, nothing covered any more.
    again.cover(
        &home,
        UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        &[1],
        None,
        again.under(),
    );
    assert!(again.covering(&home).is_some());
    *rule.lock() = Arc::new(LeftOut::listed([".skwir-test hidden"]));
    assert_eq!(again.top(9, &home), owned(&[("work", 1)]));
    assert!(again.covering(&home).is_none());
}

fn owned(v: &[(&str, usize)]) -> Vec<(String, usize)> {
    v.iter().map(|(t, n)| ((*t).to_owned(), *n)).collect()
}

/// A folder of many thousand tagged files, gone or moved away whole: its
/// files leave the counts at once, those under the home folder and the
/// room alike, and those moved are counted where they went.
#[test]
fn a_folder_gone_or_moved_takes_its_files_along_at_once() {
    const N: usize = 100_000;
    let index = index(None, 64);
    let home = PathBuf::from("/h/it's me");
    index.state().home = Some(home.clone());
    let words = ["vacation", "alps", "work", "family"];
    let learn = |dir: &Path| {
        for batch in (0..N).collect::<Vec<_>>().chunks(2_000) {
            index.learn(
                batch
                    .iter()
                    .map(|&i| {
                        let file = dir.join(format!("IMG_{i:06}.jpg"));
                        (file, vec![words[i % 4].to_owned()])
                    })
                    .collect(),
            );
        }
    };
    let each = owned(&[
        ("alps", N / 4),
        ("family", N / 4),
        ("vacation", N / 4),
        ("work", N / 4),
    ]);
    let from = home.join("Pictures/l'été");
    learn(&from);
    assert_eq!(index.tally(&from), (each.clone(), N));
    assert_eq!(index.top(9, &home), each);
    let room = index.state().total();

    index.moved(&[(from.clone(), None)]);
    assert_eq!(index.tally(&home), (Vec::new(), 0));
    assert!(index.top(9, &home).is_empty(), "nor under the home folder");
    assert_eq!(index.state().total(), 0, "nor any room");
    assert!(index.state().folders.is_empty());

    learn(&from);
    let to = home.join("Pictures/archive/l'été 2024");
    index.moved(&[(from.clone(), Some(to.clone()))]);
    assert_eq!(index.tally(&from), (Vec::new(), 0));
    assert_eq!(index.tally(&to), (each.clone(), N));
    assert_eq!(index.top(9, &home), each);
    assert_eq!(
        index.state().total(),
        room - folder_bytes(&from) + folder_bytes(&to)
    );
}

/// Tags given to every other file of a folder whose others have some, one
/// changed where it is, then all taken off: each batch learned into the
/// folder at once, the counts and the room exact, the files kept in the
/// order they are found by.
#[test]
fn the_other_half_of_a_folder_tagged_then_all_untagged_counts_exactly() {
    const N: usize = 50_000;
    let index = index(None, 64);
    let dir = PathBuf::from("/r/half");
    let file = |i: usize| dir.join(format!("{i:06}.raw"));
    let learn = |from: usize, given: &[&str]| {
        let files: Vec<usize> = (from..N).step_by(2).collect();
        for batch in files.chunks(2_000) {
            index.learn(batch.iter().map(|&i| (file(i), tags(given))).collect());
        }
    };
    learn(0, &["even"]);
    learn(1, &["odd", "Places/Alps"]);
    let half = N / 2;
    assert_eq!(
        index.tally(&dir),
        (
            owned(&[
                ("even", half),
                ("odd", half),
                ("Places", half),
                ("Places/Alps", half)
            ]),
            N
        )
    );
    {
        let state = index.state();
        let folder = &state.pieces[piece_of(&dir)].folders[&dir];
        assert!(
            folder
                .files
                .windows(2)
                .all(|w| w[0].name_bytes() < w[1].name_bytes()),
            "the files in the order they are found by"
        );
        assert!(
            folder.counts.windows(2).all(|w| w[0].0 < w[1].0),
            "the counts by tag number"
        );
    }
    // An odd file given another tag, found where it is.
    index.learn(vec![(file(half + 1), tags(&["even"]))]);
    assert_eq!(
        index.tally(&dir).0,
        owned(&[
            ("even", half + 1),
            ("odd", half - 1),
            ("Places", half - 1),
            ("Places/Alps", half - 1)
        ])
    );
    for batch in (0..N).collect::<Vec<_>>().chunks(2_000) {
        index.learn(batch.iter().map(|&i| (file(i), Vec::new())).collect());
    }
    assert_eq!(index.tally(&dir), (Vec::new(), 0));
    assert_eq!(index.state().total(), 0);
    assert!(index.state().folders.is_empty());
}

/// A search's hint is the index as it knows it, nothing read: a file gone
/// since is named still, and the search, which stats each, leaves it out.
#[test]
fn a_hint_names_what_the_index_knows_and_reads_nothing() {
    let index = index(None, 64);
    let gone = PathBuf::from("/synthetic/never made/it's tagged.txt");
    index.learn(vec![(gone.clone(), tags(&["Places/Paris"]))]);
    let root = Path::new("/synthetic");
    assert_eq!(
        index.candidates_with("places", root),
        std::slice::from_ref(&gone)
    );
    assert_eq!(index.candidates_with("Places/Paris", root), [gone]);
    assert!(index.candidates_with("work", root).is_empty());
    // `files_with` stats them, and forgets those gone.
    assert!(index.files_with("places", root).is_empty());
    assert!(index.candidates_with("places", root).is_empty());
}

/// A count is of what walks left out and what notes were read as it
/// began: ending under another rule or other stores, it covers nothing;
/// a store turned on since a count drops what it covered, as kept
/// between runs too, and an index kept before the stores were recorded
/// is counted again once.
#[test]
fn a_count_of_other_stores_or_rules_covers_nothing() {
    let tmp = home_tempdir();
    let slot = || Some(skwir_core::cache::Cache::new(tmp.path()).namespace("tags"));
    let root = Path::new("/r/l'été");
    let since = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let rule = Arc::new(Mutex::new(Arc::new(LeftOut::listed(NAMES.iter().copied()))));
    let reads = Arc::new(AtomicU64::new(1));
    let index = ruled_reading(slot(), 64, Arc::clone(&rule), Arc::clone(&reads));

    // Another store read while it counted.
    let under = index.under();
    reads.store(2, Ordering::Relaxed);
    assert!(!index.cover(root, since, &[1], None, under));
    assert!(index.covering(root).is_none());
    // Another rule while it counted.
    let under = index.under();
    *rule.lock() = Arc::new(LeftOut::listed([".skwir-test other"]));
    assert!(!index.cover(root, since, &[1], None, under));
    assert!(index.covering(root).is_none());
    // Of what is read now: covered, until a store is turned on.
    assert!(index.cover(root, since, &[1], None, index.under()));
    assert!(index.covering(root).is_some());
    reads.store(3, Ordering::Relaxed);
    assert!(index.covering(root).is_none());

    // Kept between runs: read under other stores, nothing covered.
    assert!(index.cover(root, since, &[1], None, index.under()));
    index.write();
    let other = ruled_reading(slot(), 64, Arc::clone(&rule), Arc::new(AtomicU64::new(4)));
    assert!(other.covering(root).is_none());
    let same = ruled_reading(slot(), 64, Arc::clone(&rule), Arc::new(AtomicU64::new(3)));
    assert!(same.covering(root).is_some());

    // An index kept before its stores were: counted again once.
    let slot = slot().unwrap();
    let mut meta: serde_json::Value =
        serde_json::from_slice(&slot.ours().get(META).unwrap()).unwrap();
    meta.as_object_mut().unwrap().remove("reads").unwrap();
    slot.ours()
        .put(META, &serde_json::to_vec(&meta).unwrap())
        .unwrap();
    let older = ruled_reading(Some(slot), 64, rule, Arc::new(AtomicU64::new(3)));
    assert!(older.covering(root).is_none());
}

/// An index whose encrypted volumes are mounted where `points` says.
fn beside_volumes(slot: Option<CacheSlot>, points: &Arc<Mutex<Vec<PathBuf>>>) -> Arc<TagIndex> {
    let rule = Arc::new(LeftOut::listed(NAMES.iter().copied()));
    let apart = index(None, 64);
    let points = Arc::clone(points);
    Arc::new_cyclic(|me| TagIndex {
        state: Mutex::default(),
        slot,
        lifetime: CancelToken::new(),
        pending: AtomicBool::new(false),
        written: Mutex::new(None),
        on_change: Mutex::default(),
        limit: AtomicU64::new(64 << 20),
        working: AtomicBool::new(false),
        nudge: crossbeam_channel::bounded(1),
        me: me.clone(),
        apart: Some(Apart::of(apart, me, move || points.lock().clone())),
        rule: Box::new(move || Arc::clone(&rule)),
        reads: Box::new(|| 0),
    })
}

/// What is read on an encrypted volume is answered while it is open and
/// never written (ADR-172, 15): not a file's name, nor a tag's, nor a
/// folder counted; and what was written of one before goes as it is told
/// apart.
#[test]
fn an_encrypted_volume_is_known_in_memory_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let cache = skwir_core::cache::Cache::new(tmp.path().to_path_buf());
    let volume = PathBuf::from("/r/a drive");
    let points = Arc::new(Mutex::new(Vec::new()));
    let index = beside_volumes(Some(cache.namespace("tags")), &points);
    let (inside, outside) = (volume.join("sub/a diary"), PathBuf::from("/r/a list"));
    // Written when nothing told the volume apart.
    index.learn(vec![
        (inside.clone(), tags(&["before", "shopping", "diary/mine"])),
        (outside.clone(), tags(&["shopping"])),
    ]);
    index.write_now();
    let left = Arc::new(Mutex::new(Vec::new()));
    let leave = Arc::clone(&left);
    index.on_left(move |tags| leave.lock().extend_from_slice(tags));
    points.lock().push(volume.clone());
    index.points();
    let mut left = std::mem::take(&mut *left.lock());
    left.sort();
    assert_eq!(left, ["before", "diary", "diary/mine"], "on no other file");
    index.learn(vec![
        (inside.clone(), tags(&["private"])),
        (outside.clone(), tags(&["shopping"])),
    ]);
    let under = index.under();
    assert!(index.cover(&volume, SystemTime::now(), &[1], None, under));
    assert!(index.covering(&volume).is_some());
    assert!(index.covering(Path::new("/r")).is_none());
    assert_eq!(
        index.files_under(&volume, None),
        [(inside, tags(&["private"]))]
    );
    assert_eq!(index.tally(&volume), (vec![("private".to_owned(), 1)], 1));
    assert_eq!(index.tally(Path::new("/r")).0, [("shopping".to_owned(), 1)]);
    index.write_now();

    // Another run, the volume locked: what the disk says.
    let again = beside_volumes(Some(cache.namespace("tags")), &Arc::default());
    assert!(again.files_under(&volume, None).is_empty());
    assert!(again.covering(&volume).is_none());
    for tag in ["private", "before", "diary", "diary/mine"] {
        assert!(!again.state().tags.contains(&tag.to_owned()), "{tag}");
    }
    assert_eq!(again.tally(Path::new("/r")).0, [("shopping".to_owned(), 1)]);
    again.learn(vec![("/r/new".into(), tags(&["before"]))]);
    assert_eq!(again.files_under(Path::new("/r"), Some("before")).len(), 1);
    again.learn(vec![("/r/new".into(), Vec::new())]);
    assert_eq!(again.files_under(Path::new("/r"), None).len(), 1);
    drop(again);

    // Let go of: forgotten at once, and what hangs from it told.
    let told = Arc::new(AtomicBool::new(false));
    let tell = Arc::clone(&told);
    index.on_gone(move || tell.store(true, Ordering::Relaxed));
    points.lock().clear();
    (index.apart.as_ref().unwrap().told)();
    assert!(told.load(Ordering::Relaxed));
    assert!(index.files_under(&volume, None).is_empty());
    assert!(index.covering(&volume).is_none());
}

/// A file moved onto an encrypted volume, or a folder off one, takes its
/// tags along; the index it left knows nothing of it.
#[test]
fn moves_cross_from_one_index_to_the_other() {
    let volume = PathBuf::from("/r/a drive");
    let index = beside_volumes(None, &Arc::new(Mutex::new(vec![volume.clone()])));
    let apart = Arc::clone(&index.apart.as_ref().unwrap().index);
    index.learn(vec![
        ("/r/one".into(), tags(&["a"])),
        (volume.join("f/two"), tags(&["b"])),
        (volume.join("f/g/three"), tags(&["c"])),
    ]);
    index.moved(&[
        ("/r/one".into(), Some(volume.join("one"))),
        (volume.join("f"), Some("/r/f".into())),
        ("/r/f/two".into(), Some("/r/f/2".into())),
    ]);
    assert_eq!(
        apart.files_under(&volume, None),
        [(volume.join("one"), tags(&["a"]))]
    );
    let mut here = index.files_under(Path::new("/r"), None);
    here.sort();
    assert_eq!(
        here,
        [
            (PathBuf::from("/r/f/2"), tags(&["b"])),
            (PathBuf::from("/r/f/g/three"), tags(&["c"])),
        ]
    );
}
