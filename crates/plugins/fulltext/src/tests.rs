//! The index names every file a pattern can match, and keeps doing so on
//! disk, through removals, renames and merges; what it cannot read as
//! written opens empty. Texts are synthetic.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use skwir_core::CancelToken;

use crate::segment::HEADER;
use crate::{Candidates, Doc, Index, MAX_SEGMENTS, Pattern, Version, Why, merge_apart};

/// A small, seeded generator: the same texts on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// Pieces the texts are made of: words the patterns look for, in either
/// case and with their Unicode case variants, and what parts them.
const PIECES: &[&str] = &[
    "error",
    "ERROR",
    "Error",
    "the",
    "The",
    "copyright",
    "fn main",
    "fn  read_dir",
    "fn\tlist_dir",
    "impl Drop for",
    "IMPL  drop\nFOR",
    "2024-01-02",
    "1999-12-31",
    "été",
    "ÉTÉ",
    "Été",
    "straße",
    "STRASSE",
    "\u{212A}elvin",
    "kelvin",
    "ſecret",
    "SECRET",
    "colour",
    "color",
    "abc\u{c}def",
    "foo\u{c}bar",
    "foobar",
    "foobaz",
    "barbaz",
    "σίσυφος",
    "ΣΊΣΥΦΟΣ",
    "日本語",
    "😀ok",
    "xxx",
    "ababc",
    "running",
    "abc def",
    "a",
    "b",
    " ",
    "\n",
    "\u{c}",
    "\t",
];

/// Single characters strewn between the pieces.
const CHARS: &[&str] = &[
    "a", "b", "c", "x", "y", "z", "q", "E", "R", "O", "0", "4", "-", "_", " ", "\n", "é", "É", "ß",
    "Σ", "ς", "\u{c}", "f", "n", "i", "g",
];

/// A text of pieces and characters, now and then a byte that is no UTF-8.
fn text(rng: &mut Rng) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..rng.below(40) {
        match rng.below(10) {
            0..=4 => out.extend_from_slice(rng.pick(PIECES).as_bytes()),
            5..=8 => out.extend_from_slice(rng.pick(CHARS).as_bytes()),
            _ => out.push(0xFF),
        }
    }
    out
}

/// What the patterns are: a source, and whether it is a literal (escaped
/// as the query plugin escapes it).
const PATTERNS: &[(&str, bool)] = &[
    ("error", true),
    ("Error", true),
    ("fn main", true),
    ("copyright", true),
    ("SELECT", true),
    ("été", true),
    ("straße", true),
    ("kelvin", true),
    ("secret", true),
    ("ab", true),
    ("a", true),
    ("", true),
    ("xyzzyplugh", true),
    ("abc\u{c}def", true),
    ("c\u{c}d", true),
    ("abc def", true),
    ("σίσυφος", true),
    ("日本", true),
    ("😀ok", true),
    (r"fn\s+\w+_dir", false),
    (r"impl\s+Drop\s+for", false),
    (r"[0-9]{4}-[0-9]{2}-[0-9]{2}", false),
    (r"colou?r", false),
    (r"(foo|bar)baz", false),
    (r"err(or|ant)", false),
    (r"\berror\b", false),
    (r".*", false),
    (r"a.*b", false),
    (r"(?i)KELVIN", false),
    (r"x{3}", false),
    (r"(ab)+c", false),
    (r"[[:alpha:]]+ing", false),
    (r"\d{4}", false),
    (r"[a-c][x-z]q", false),
    (r"foo\fbar", false),
    (r"abc\sdef", false),
    (r"(?-u:\xFF)ab", false),
    (r"[éè]t[éè]", false),
    (r"^the", false),
    (r"the$", false),
    (r"(?s)abc.def", false),
    (r"[^a]bc", false),
    (r"(?i)straSSe", false),
    (r"ſ", false),
    (r"(?-i)ERROR", false),
    (r"e(r){2}or", false),
    (r"(?:e|E)(?:r|R)ror", false),
    (r"[\x{c}]", false),
    (r"Σ.Σ", false),
    (r"\Qfn main\E", false),
    (r"(", false),
];

fn source((text, literal): (&str, bool)) -> String {
    if literal {
        regex_syntax::escape(text)
    } else {
        text.to_owned()
    }
}

fn doc<'a>(path: &'a Path, identity: &'a [u8], text: &'a [u8]) -> Doc<'a> {
    Doc {
        path,
        identity,
        version: Version {
            size: text.len() as u64,
            modified: 7,
        },
        text,
    }
}

fn names(c: &Candidates) -> HashSet<PathBuf> {
    match c {
        Candidates::All => panic!("every file named"),
        Candidates::Some(v) => v.iter().cloned().collect(),
    }
}

fn file(i: usize) -> PathBuf {
    PathBuf::from(format!("d{}/f{i:03}.txt", i % 7))
}

/// Every text the expression matches (as the `regex` crate matches it,
/// across lines and parts) is among the candidates.
fn check_never_short(index: &Index, texts: &[Vec<u8>], at: &str) -> usize {
    let cancel = CancelToken::new();
    let mut narrowed = 0;
    for &(text, literal) in PATTERNS {
        for case_sensitive in [true, false] {
            let src = source((text, literal));
            let Ok(re) = regex::bytes::RegexBuilder::new(&format!("(?:{src})"))
                .unicode(true)
                .octal(false)
                .nest_limit(250)
                .case_insensitive(!case_sensitive)
                .build()
            else {
                assert!(!Pattern::new(&src, case_sensitive).narrows(), "{src}");
                continue;
            };
            let pattern = Pattern::new(&src, case_sensitive);
            let named = match index.candidates(&pattern, &cancel) {
                Candidates::All => {
                    assert!(!pattern.narrows());
                    continue;
                }
                Candidates::Some(c) => c.into_iter().collect::<HashSet<PathBuf>>(),
            };
            narrowed += 1;
            for (i, t) in texts.iter().enumerate() {
                if re.is_match(t) {
                    assert!(
                        named.contains(&file(i)),
                        "{at}: `{src}` (case {case_sensitive}) matches text {i} {:?} but the index does not name it",
                        String::from_utf8_lossy(t)
                    );
                }
            }
        }
    }
    narrowed
}

/// Blocks of a few bytes of lists and a few trigrams of the directory:
/// lists across many blocks, and many blocks a search reads.
const SMALL_BLOCKS: [(u32, u32); 3] = [(1, 1), (5, 2), (64, 7)];

#[test]
fn planning_is_never_short() {
    let dir = tempfile::tempdir().unwrap();
    let blocks = [None, Some(SMALL_BLOCKS[0]), Some(SMALL_BLOCKS[1]), None];
    for (seed, blocks) in [1u64, 0x5eed, 0xdead_beef, 42_4242].into_iter().zip(blocks) {
        let mut rng = Rng(seed);
        let texts: Vec<Vec<u8>> = (0..300).map(|_| text(&mut rng)).collect();
        let at = dir.path().join(format!("{seed}"));
        let mut index = Index::open(&at);
        if let Some((list, trigrams)) = blocks {
            index.blocks_of(list, trigrams);
        }
        for (i, t) in texts.iter().enumerate() {
            let path = file(i);
            index.add(doc(&path, format!("1:{i}").as_bytes(), t));
            // Two segments written, the last third buffered.
            if i == 99 || i == 199 {
                index.flush().unwrap();
            }
        }
        assert_eq!(index.segments(), 2);
        let narrowed = check_never_short(&index, &texts, "buffered");
        assert!(narrowed > 40, "most patterns narrow: {narrowed}");
        index.flush().unwrap();
        drop(index);
        let index = Index::open(&at);
        assert_eq!(index.rebuild_because(), None);
        assert_eq!(index.len(), texts.len());
        check_never_short(&index, &texts, "read again");
    }
}

#[test]
fn a_plan_narrows_only_with_a_trigram() {
    for (src, narrows) in [
        ("abc", true),
        ("ab", false),
        (".*", false),
        ("(", false),
        (r"\w+", false),
        ("abc|de", false),
        ("abc|def", true),
        ("a\u{c}bc", false),
        ("ab\u{c}cde", true),
    ] {
        assert_eq!(Pattern::new(src, false).narrows(), narrows, "{src:?}");
    }
    assert_eq!(Pattern::new("abcd", true).trigrams(), 2);
    assert_eq!(Pattern::new("abc|def", true).alternatives(), 2);
}

/// Parts of a text are parted by a form feed: no trigram joins two, and a
/// pattern across them is still named.
#[test]
fn parts_do_not_join() {
    let dir = tempfile::tempdir().unwrap();
    let mut index = Index::open(dir.path());
    let path = Path::new("doc.pdf");
    index.add(doc(path, b"1:1", "one\u{c}two\u{c}three".as_bytes()));
    let cancel = CancelToken::new();
    let named =
        |index: &Index, src: &str| names(&index.candidates(&Pattern::new(src, true), &cancel));
    for pass in ["buffered", "written"] {
        assert!(named(&index, "onetwo").is_empty(), "{pass}");
        assert!(named(&index, "net").is_empty(), "{pass}");
        assert!(named(&index, "otw").is_empty(), "{pass}");
        assert!(named(&index, "one").contains(path), "{pass}");
        assert!(named(&index, "three").contains(path), "{pass}");
        assert!(named(&index, r"one\ftwo").contains(path), "{pass}");
        assert!(named(&index, r"one\stwo").contains(path), "{pass}");
        index.flush().unwrap();
        index = Index::open(dir.path());
    }
}

#[test]
fn what_is_written_reads_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut index = Index::open(dir.path());
    assert!(index.is_empty());
    assert_eq!(index.rebuild_because(), None);
    let paths: Vec<PathBuf> = (0..50).map(file).collect();
    for (i, path) in paths.iter().enumerate() {
        let text = format!("common words, file number {i:03} and word{i:03}\u{c}page two");
        index.add(Doc {
            path,
            identity: format!("1:{i}").as_bytes(),
            version: Version {
                size: i as u64,
                modified: 1_000 + i as u64,
            },
            text: text.as_bytes(),
        });
        if i % 20 == 19 {
            index.flush().unwrap();
        }
    }
    index.flush().unwrap();
    let cancel = CancelToken::new();
    let before: Vec<HashSet<PathBuf>> = ["common", "word007", "number 01", "page two"]
        .iter()
        .map(|s| names(&index.candidates(&Pattern::new(s, false), &cancel)))
        .collect();
    let bytes = index.bytes();
    drop(index);
    let index = Index::open(dir.path());
    assert_eq!(index.rebuild_because(), None);
    assert_eq!(index.len(), 50);
    assert_eq!(index.segments(), 3);
    assert_eq!(index.bytes(), bytes);
    assert_eq!(
        index.version_of(&paths[7]),
        Some(Version {
            size: 7,
            modified: 1_007
        })
    );
    assert_eq!(index.version_of(Path::new("nowhere")), None);
    let files: HashSet<PathBuf> = index.files().map(|(p, _)| p.into_owned()).collect();
    assert_eq!(files, paths.iter().cloned().collect());
    let after: Vec<HashSet<PathBuf>> = ["common", "word007", "number 01", "page two"]
        .iter()
        .map(|s| names(&index.candidates(&Pattern::new(s, false), &cancel)))
        .collect();
    assert_eq!(before, after);
    assert_eq!(after[0].len(), 50);
    assert_eq!(after[1], HashSet::from([paths[7].clone()]));
    assert_eq!(after[2].len(), 10);
}

/// A written index of three documents in one segment, its folder.
fn written() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let mut index = Index::open(dir.path());
    for (i, t) in ["alpha beta", "gamma delta", "epsilon"].iter().enumerate() {
        index.add(doc(&file(i), format!("1:{i}").as_bytes(), t.as_bytes()));
    }
    index.flush().unwrap();
    let seg = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "seg"))
        .unwrap();
    (dir, seg)
}

fn edit(path: &Path, f: impl FnOnce(&mut Vec<u8>)) {
    let mut bytes = std::fs::read(path).unwrap();
    f(&mut bytes);
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn a_segment_cut_short_opens_empty() {
    let (dir, seg) = written();
    edit(&seg, |b| b.truncate(b.len() - 3));
    let index = Index::open(dir.path());
    assert!(index.is_empty());
    assert_eq!(index.rebuild_because(), Some(Why::Damaged));
}

#[test]
fn a_damaged_table_opens_empty() {
    let (dir, seg) = written();
    // Past the header, in the table.
    edit(&seg, |b| b[HEADER + 2] ^= 0x40);
    let index = Index::open(dir.path());
    assert!(index.is_empty());
    assert_eq!(index.rebuild_because(), Some(Why::Damaged));
}

/// A segment of layout 1 (its posting lists hashed as one), or of a later
/// layout, is read as none: the index is built again.
#[test]
fn a_segment_of_another_layout_opens_empty() {
    let (dir, seg) = written();
    edit(&seg, |b| b[8..12].copy_from_slice(&1u32.to_le_bytes()));
    let index = Index::open(dir.path());
    assert!(index.is_empty());
    assert_eq!(index.rebuild_because(), Some(Why::Other));
    edit(&seg, |b| b[8..12].copy_from_slice(&3u32.to_le_bytes()));
    let index = Index::open(dir.path());
    assert!(index.is_empty());
    assert_eq!(index.rebuild_because(), Some(Why::Other));
}

#[test]
fn a_list_of_another_layout_or_damaged_opens_empty() {
    let (dir, _) = written();
    let list = dir.path().join("index");
    let good = std::fs::read(&list).unwrap();
    // Layout 1's, whole: its hash is right.
    edit(&list, |b| {
        b.truncate(b.len() - 32);
        b[8..12].copy_from_slice(&1u32.to_le_bytes());
        let sum = *blake3::hash(b).as_bytes();
        b.extend_from_slice(&sum);
    });
    let index = Index::open(dir.path());
    assert!(index.is_empty());
    assert_eq!(index.rebuild_because(), Some(Why::Other));
    // Damaged, cut short, or nothing like a list: never a panic.
    for bad in [
        {
            let mut b = good.clone();
            b[20] ^= 1;
            b
        },
        good[..good.len() / 2].to_vec(),
        b"nonsense".to_vec(),
        Vec::new(),
    ] {
        std::fs::write(&list, &bad).unwrap();
        let index = Index::open(dir.path());
        assert!(index.is_empty());
        assert_eq!(index.rebuild_because(), Some(Why::Damaged));
    }
}

/// Damage in the posting lists, read only when a search needs them, is
/// found then: the segment names all of its files, never fewer.
#[test]
fn damaged_lists_name_every_file_of_their_segment() {
    let (dir, seg) = written();
    edit(&seg, |b| {
        let last = b.len() - 1;
        b[last] ^= 0x01;
    });
    let index = Index::open(dir.path());
    assert_eq!(index.len(), 3);
    assert_eq!(index.rebuild_because(), None);
    let named = names(&index.candidates(&Pattern::new("epsilon", true), &CancelToken::new()));
    assert_eq!(named.len(), 3);
    assert_eq!(index.rebuild_because(), Some(Why::Damaged));
}

/// An index that opened empty is written anew: its old segments go.
#[test]
fn an_index_built_again_leaves_nothing_of_the_old() {
    let (dir, seg) = written();
    edit(&seg, |b| b.truncate(10));
    let mut index = Index::open(dir.path());
    index.add(doc(Path::new("new.txt"), b"1:9", b"fresh text"));
    index.flush().unwrap();
    assert!(!seg.exists());
    let index = Index::open(dir.path());
    assert_eq!(index.rebuild_because(), None);
    assert_eq!(index.len(), 1);
    let named = names(&index.candidates(&Pattern::new("fresh", true), &CancelToken::new()));
    assert_eq!(named, HashSet::from([PathBuf::from("new.txt")]));
}

#[test]
fn removed_files_are_not_named() {
    let dir = tempfile::tempdir().unwrap();
    let mut index = Index::open(dir.path());
    let cancel = CancelToken::new();
    for i in 0..6 {
        index.add(doc(
            &file(i),
            format!("1:{i}").as_bytes(),
            b"needle in a haystack",
        ));
    }
    index.flush().unwrap();
    // One written, one buffered, one replaced with other text.
    index.add(doc(&file(9), b"1:9", b"needle buffered"));
    assert_eq!(index.remove(&file(1)), 1);
    assert_eq!(index.remove(&file(9)), 1);
    index.add(doc(&file(2), b"1:2", b"no longer"));
    let expect: HashSet<PathBuf> = [0, 3, 4, 5].into_iter().map(file).collect();
    let needle = Pattern::new("needle", true);
    assert_eq!(names(&index.candidates(&needle, &cancel)), expect);
    assert_eq!(index.len(), 5);
    index.flush().unwrap();
    let mut index = Index::open(dir.path());
    assert_eq!(names(&index.candidates(&needle, &cancel)), expect);
    assert_eq!(index.version_of(&file(1)), None);
    // A folder removed, every file below it.
    let below_d3 = index.files().filter(|(p, _)| p.starts_with("d3")).count();
    assert_eq!(index.remove(Path::new("d3")), below_d3);
    assert!(index.files().all(|(p, _)| !p.starts_with("d3")));
    // Two names of one file, forgotten by its identity.
    index.add(doc(Path::new("x/one"), b"8:8", b"linked twice"));
    index.add(doc(Path::new("y/two"), b"8:8", b"linked twice"));
    index.flush().unwrap();
    assert_eq!(index.forget(&[b"8:8".as_slice(), b"0:0".as_slice()]), 2);
    assert!(names(&index.candidates(&Pattern::new("linked", true), &cancel)).is_empty());
}

#[test]
fn a_file_renamed_keeps_its_text() {
    let dir = tempfile::tempdir().unwrap();
    let mut index = Index::open(dir.path());
    let cancel = CancelToken::new();
    index.add(doc(Path::new("a/one.txt"), b"1:1", b"first needle"));
    index.add(doc(Path::new("a/sub/two.txt"), b"1:2", b"second needle"));
    index.add(doc(Path::new("ab/three.txt"), b"1:3", b"third needle"));
    index.add(doc(Path::new("b/one.txt"), b"1:4", b"replaced"));
    index.flush().unwrap();
    index.add(doc(
        Path::new("a/four.txt"),
        b"1:5",
        b"fourth needle, buffered",
    ));
    // A folder moved, onto a file that was there.
    assert_eq!(index.rename(Path::new("a"), Path::new("b")), 3);
    let expect: HashSet<PathBuf> = ["b/one.txt", "b/sub/two.txt", "ab/three.txt", "b/four.txt"]
        .iter()
        .map(PathBuf::from)
        .collect();
    let needle = Pattern::new("needle", true);
    assert_eq!(names(&index.candidates(&needle, &cancel)), expect);
    assert!(names(&index.candidates(&Pattern::new("replaced", true), &cancel)).is_empty());
    assert_eq!(index.version_of(Path::new("a/one.txt")), None);
    assert!(index.version_of(Path::new("b/sub/two.txt")).is_some());
    assert_eq!(index.len(), 4);
    // A file moved back where it was.
    assert_eq!(
        index.rename(Path::new("b/one.txt"), Path::new("a/one.txt")),
        1
    );
    index.flush().unwrap();
    let index = Index::open(dir.path());
    let expect: HashSet<PathBuf> = ["a/one.txt", "b/sub/two.txt", "ab/three.txt", "b/four.txt"]
        .iter()
        .map(PathBuf::from)
        .collect();
    assert_eq!(names(&index.candidates(&needle, &cancel)), expect);
    assert_eq!(
        names(&index.candidates(&Pattern::new("first", true), &cancel)),
        HashSet::from([PathBuf::from("a/one.txt")])
    );
}

/// The answers to many patterns, by name.
fn answers(index: &Index) -> Vec<HashSet<PathBuf>> {
    let cancel = CancelToken::new();
    [
        "error",
        "copyright",
        "été",
        r"fn\s+\w+_dir",
        "kelvin",
        "(foo|bar)baz",
    ]
    .iter()
    .map(|s| names(&index.candidates(&Pattern::new(s, false), &cancel)))
    .collect()
}

#[test]
fn merges_keep_the_answers() {
    for blocks in [None, Some(SMALL_BLOCKS[1]), Some(SMALL_BLOCKS[2])] {
        merges_keep_the_answers_in(blocks);
    }
}

fn merges_keep_the_answers_in(blocks: Option<(u32, u32)>) {
    let dir = tempfile::tempdir().unwrap();
    let mut index = Index::open(dir.path());
    if let Some((list, trigrams)) = blocks {
        index.blocks_of(list, trigrams);
    }
    let mut rng = Rng(77);
    let cancel = CancelToken::new();
    // More segments than are kept, and one with many of its files gone.
    for i in 0..(MAX_SEGMENTS + 4) * 10 {
        index.add(doc(&file(i), format!("1:{i}").as_bytes(), &text(&mut rng)));
        if i % 10 == 9 {
            index.flush().unwrap();
        }
    }
    for i in 0..5 {
        index.remove(&file(i));
    }
    // A whole segment's files: a merge does not read it.
    for i in 30..40 {
        index.remove(&file(i));
    }
    index.rename(&file(20), Path::new("moved/f020.txt"));
    index.flush().unwrap();
    assert!(index.merge_due());
    let before = answers(&index);
    let (len, files): (usize, HashSet<(PathBuf, Version)>) = (
        index.len(),
        index.files().map(|(p, v)| (p.into_owned(), v)).collect(),
    );
    assert!(index.merge(&cancel).unwrap());
    assert!(!index.merge_due());
    assert!(index.segments() <= MAX_SEGMENTS);
    assert_eq!(answers(&index), before);
    assert_eq!(index.len(), len);
    let after: HashSet<(PathBuf, Version)> =
        index.files().map(|(p, v)| (p.into_owned(), v)).collect();
    assert_eq!(after, files);
    let segments = index.segments();
    drop(index);
    let index = Index::open(dir.path());
    assert_eq!(index.rebuild_because(), None);
    assert_eq!(index.segments(), segments);
    assert_eq!(answers(&index), before);
    // Only the segments the list names are left.
    let seg_files = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "seg"))
        .count();
    assert_eq!(seg_files, segments);
}

/// A merge runs without the index: what is removed and renamed meanwhile
/// is told of the merged segment.
#[test]
fn a_merge_in_the_background_keeps_what_changed_meanwhile() {
    let dir = tempfile::tempdir().unwrap();
    let mut index = Index::open(dir.path());
    let cancel = CancelToken::new();
    for i in 0..8 {
        index.add(doc(&file(i), format!("1:{i}").as_bytes(), b"needle"));
    }
    index.flush().unwrap();
    for i in 0..3 {
        index.remove(&file(i));
    }
    assert!(index.merge_due());
    let job = index.merge_job().unwrap();
    // Meanwhile: one removed, one renamed, one replaced.
    index.remove(&file(3));
    index.rename(&file(4), Path::new("elsewhere.txt"));
    index.add(doc(&file(5), b"1:5", b"other"));
    let done = job.run(&cancel).unwrap().unwrap();
    index.merged(done).unwrap();
    let expect: HashSet<PathBuf> = [PathBuf::from("elsewhere.txt"), file(6), file(7)].into();
    let needle = Pattern::new("needle", true);
    assert_eq!(names(&index.candidates(&needle, &cancel)), expect);
    assert_eq!(index.len(), 4);
    index.flush().unwrap();
    let mut index = Index::open(dir.path());
    assert_eq!(names(&index.candidates(&needle, &cancel)), expect);
    assert_eq!(index.forget(&[b"1:4".as_slice()]), 1);
    assert_eq!(index.len(), 3);
    // A merge cancelled changes nothing.
    for i in 6..8 {
        index.remove(&file(i));
    }
    let cancelled = CancelToken::new();
    cancelled.cancel();
    assert!(!index.merge(&cancelled).unwrap());
    assert!(index.merge_due());
}

/// An index of `segments` segments of ten files each, every file's text
/// the same length: each segment holds as much text as the others. Its
/// folder, and the text of a segment.
fn even_segments(segments: usize) -> (tempfile::TempDir, Index, u64) {
    let dir = tempfile::tempdir().unwrap();
    let mut index = Index::open(dir.path());
    let mut rng = Rng(5);
    for i in 0..segments * 10 {
        let mut text = text(&mut rng);
        text.resize(200, b' ');
        index.add(doc(&file(i), format!("1:{i}").as_bytes(), &text));
        if i % 10 == 9 {
            index.flush().unwrap();
        }
    }
    (dir, index, 10 * 200)
}

/// Past [`MAX_SEGMENTS`], a merge takes the smallest segments only while
/// they hold no more than its bytes together: a root of more text keeps
/// more segments, and nothing is lost.
#[test]
fn merges_hold_no_more_than_their_bytes() {
    let (dir, mut index, segment) = even_segments(MAX_SEGMENTS + 24);
    // Two segments a merge, never three.
    index.merge_at_most(segment * 5 / 2);
    let before = answers(&index);
    let len = index.len();
    let mut merges = 0;
    let cancel = CancelToken::new();
    while index.merge(&cancel).unwrap() {
        merges += 1;
        assert!(merges < 100, "merges end");
    }
    // Forty segments of one size, merged by twos into twenty, which no
    // merge takes together.
    assert_eq!(index.segments(), 20);
    assert!(!index.merge_due());
    assert_eq!(answers(&index), before);
    assert_eq!(index.len(), len);
    drop(index);
    let index = Index::open(dir.path());
    assert_eq!(index.segments(), 20);
    assert_eq!(answers(&index), before);
}

/// A merge is written with the index's lock let go of: taken again only
/// to hand it back, it finds the lock free. Cancelled meanwhile, what it
/// wrote is let go of.
#[test]
fn a_merge_is_written_without_the_lock() {
    let (dir, index, _) = even_segments(MAX_SEGMENTS + 4);
    let before = answers(&index);
    let lock = std::sync::RwLock::new(index);
    let cancel = CancelToken::new();
    let taken = std::sync::atomic::AtomicUsize::new(0);
    let merged = merge_apart(
        || {
            taken.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            lock.try_write().expect("the lock let go of")
        },
        &cancel,
    )
    .unwrap();
    assert_eq!(merged, 1);
    // Taken to make the merge, to hand it back, then to find none due.
    assert_eq!(taken.into_inner(), 3);
    let mut index = lock.into_inner().unwrap();
    assert!(index.segments() <= MAX_SEGMENTS);
    assert_eq!(answers(&index), before);

    // Cancelled while written: nothing taken, nothing left on disk.
    for i in 0..60 {
        index.remove(&file(i));
    }
    index.flush().unwrap();
    assert!(index.merge_due());
    let files = || std::fs::read_dir(dir.path()).unwrap().count();
    let on_disk = files();
    let segments = index.segments();
    let lock = std::sync::RwLock::new(index);
    let cancel = CancelToken::new();
    let taken = std::sync::atomic::AtomicUsize::new(0);
    let merged = merge_apart(
        || {
            // The second time, the merge is written: the plugin turned
            // off meanwhile.
            if taken.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 1 {
                cancel.cancel();
            }
            lock.write().unwrap()
        },
        &cancel,
    )
    .unwrap();
    assert_eq!(merged, 0);
    let index = lock.into_inner().unwrap();
    assert_eq!(index.segments(), segments);
    assert!(index.merge_due());
    assert_eq!(files(), on_disk);
}

/// A file indexed again after the index was written but not the
/// harvest's record (a run cut short between the two) replaces its
/// document: never two of one path.
#[test]
fn a_file_indexed_again_replaces_its_document() {
    let dir = tempfile::tempdir().unwrap();
    let cancel = CancelToken::new();
    let mut index = Index::open(dir.path());
    index.add(doc(&file(1), b"1:1", b"older words"));
    index.flush().unwrap();
    drop(index);
    let mut index = Index::open(dir.path());
    index.add(doc(&file(1), b"1:1", b"newer words"));
    index.flush().unwrap();
    for index in [index, Index::open(dir.path())] {
        assert_eq!(index.len(), 1);
        assert!(names(&index.candidates(&Pattern::new("older", true), &cancel)).is_empty());
        assert_eq!(
            names(&index.candidates(&Pattern::new("newer", true), &cancel)),
            HashSet::from([file(1)])
        );
    }
}

/// Two Skwirs write one index in turn (each under the user's lock): each
/// opens it again before it writes where the other wrote since, so that
/// neither writes over the other's segment or list, and what one buffered,
/// removed or renamed meanwhile is kept.
#[test]
fn two_writers_in_turn_keep_what_each_wrote() {
    let dir = tempfile::tempdir().unwrap();
    let cancel = CancelToken::new();
    let mut a = Index::open(dir.path());
    a.add(doc(&file(3), b"1:3", b"gamma"));
    a.add(doc(&file(4), b"1:4", b"delta"));
    a.flush().unwrap();
    let mut b = Index::open(dir.path());
    assert!(!b.changed_on_disk());
    // a writes; b, behind, renames, removes and buffers meanwhile.
    a.add(doc(&file(1), b"1:1", b"alpha"));
    a.flush().unwrap();
    assert!(b.changed_on_disk());
    b.rename(&file(3), Path::new("moved.txt"));
    b.remove(&file(4));
    b.add(doc(&file(2), b"1:2", b"beta"));
    assert!(b.reopen_if_changed());
    assert!(!b.reopen_if_changed());
    b.flush().unwrap();
    assert!(a.reopen_if_changed());
    let expect = [
        ("alpha", Some(file(1))),
        ("beta", Some(file(2))),
        ("gamma", Some(PathBuf::from("moved.txt"))),
        ("delta", None),
    ];
    for index in [&a, &b, &Index::open(dir.path())] {
        assert_eq!(index.len(), 3);
        assert_eq!(index.rebuild_because(), None);
        for (word, path) in &expect {
            let named = names(&index.candidates(&Pattern::new(word, true), &cancel));
            assert_eq!(named, path.iter().cloned().collect(), "{word}");
        }
    }
}

/// A file removed here, then made anew at its path and indexed by
/// another Skwir: the removal, done again as this one opens the index
/// again, takes only the document it removed, never the newer one.
#[test]
fn a_removal_done_again_spares_what_another_wrote_since() {
    let dir = tempfile::tempdir().unwrap();
    let cancel = CancelToken::new();
    let mut a = Index::open(dir.path());
    a.add(doc(Path::new("a.txt"), b"1:1", b"first draft"));
    a.add(doc(Path::new("b.txt"), b"1:2", b"other words"));
    a.flush().unwrap();
    let mut b = Index::open(dir.path());
    // Here: a.txt trashed, b.txt renamed (a plan's, outside a run).
    a.remove(Path::new("a.txt"));
    a.rename(Path::new("b.txt"), Path::new("c.txt"));
    // There: a new a.txt (another file), indexed and written.
    b.add(Doc {
        version: Version {
            size: 12,
            modified: 9,
        },
        ..doc(Path::new("a.txt"), b"1:3", b"second draft")
    });
    b.flush().unwrap();
    assert!(a.reopen_if_changed());
    a.flush().unwrap();
    for index in [&a, &Index::open(dir.path())] {
        let named = |word: &str| names(&index.candidates(&Pattern::new(word, true), &cancel));
        assert_eq!(named("second"), HashSet::from([PathBuf::from("a.txt")]));
        assert!(named("first").is_empty());
        assert_eq!(named("other"), HashSet::from([PathBuf::from("c.txt")]));
        assert_eq!(index.len(), 2);
    }
}

/// What an index was told and did not write, taken out as it is let go
/// of, is given back to it opened again; on what another Skwir wrote
/// since, only to the same documents.
#[test]
fn what_was_told_is_given_back_when_opened_again() {
    let dir = tempfile::tempdir().unwrap();
    let cancel = CancelToken::new();
    let mut index = Index::open(dir.path());
    for i in 0..4 {
        index.add(doc(
            &file(i),
            format!("1:{i}").as_bytes(),
            format!("word{i}").as_bytes(),
        ));
    }
    index.flush().unwrap();
    index.rename(&file(0), Path::new("moved.txt"));
    index.remove(&file(1));
    assert!(!index.has_buffered());
    let unwritten = index.take_unwritten();
    assert!(!unwritten.is_empty());
    drop(index);
    // Another wrote file 2 anew meanwhile; this one had not touched it.
    let mut other = Index::open(dir.path());
    other.add(doc(&file(2), b"1:9", b"word2 again"));
    other.flush().unwrap();
    let mut index = Index::open(dir.path());
    index.replay(unwritten);
    let named =
        |index: &Index, word: &str| names(&index.candidates(&Pattern::new(word, true), &cancel));
    assert_eq!(
        named(&index, "word0"),
        HashSet::from([PathBuf::from("moved.txt")])
    );
    assert!(named(&index, "word1").is_empty());
    assert_eq!(named(&index, "again"), HashSet::from([file(2)]));
    assert_eq!(index.len(), 3);
    // Written by the next run, and so on disk.
    index.flush().unwrap();
    let index = Index::open(dir.path());
    assert_eq!(
        named(&index, "word0"),
        HashSet::from([PathBuf::from("moved.txt")])
    );
    assert_eq!(index.len(), 3);
}

/// A clear not written is never done again on what another Skwir wrote
/// since: opened again, the index holds what the other wrote.
#[test]
fn a_clear_is_never_done_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Index::open(dir.path());
    a.add(doc(&file(1), b"1:1", b"alpha"));
    a.flush().unwrap();
    let mut b = Index::open(dir.path());
    a.clear();
    b.add(doc(&file(2), b"1:2", b"beta"));
    b.flush().unwrap();
    assert!(a.reopen_if_changed());
    assert_eq!(a.len(), 2);
    a.clear();
    assert!(a.take_unwritten().is_empty());
}

#[test]
fn a_cancelled_search_names_every_file() {
    let (dir, _) = written();
    let index = Index::open(dir.path());
    let cancel = CancelToken::new();
    cancel.cancel();
    assert_eq!(
        index.candidates(&Pattern::new("alpha", true), &cancel),
        Candidates::All
    );
}

#[test]
fn a_cleared_index_is_written_empty() {
    let (dir, seg) = written();
    let mut index = Index::open(dir.path());
    index.clear();
    index.flush().unwrap();
    assert!(!seg.exists());
    let index = Index::open(dir.path());
    assert!(index.is_empty());
    assert_eq!(index.rebuild_because(), None);
}

/// Where a segment's sections begin in its file, from its shape: its
/// summary, its directory and its lists.
fn sections(index: &Index) -> (usize, usize, usize) {
    let shape = index.shapes()[0];
    let summary = HEADER + shape.table as usize;
    let directory = summary + shape.summary as usize;
    (summary, directory, directory + shape.directory as usize)
}

/// A block of lists or of the directory not as written is found when a
/// search reads it, and makes its segment name every file of it, the
/// index to be built again; a search that reads other blocks only answers
/// as written. Damage in the summary is found by any search.
#[test]
fn a_damaged_block_is_found_where_it_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let mut index = Index::open(dir.path());
    // A byte a block of lists, two trigrams a block of the directory.
    index.blocks_of(1, 2);
    index.add(doc(&file(0), b"1:0", b"aaaa first"));
    index.add(doc(&file(1), b"1:1", b"zzzz last"));
    index.add(doc(&file(2), b"1:2", b"mmmm middle"));
    index.flush().unwrap();
    let (summary, directory, lists) = sections(&index);
    let len = index.shapes()[0].lists as usize;
    drop(index);
    let seg = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "seg"))
        .unwrap();
    assert_eq!(std::fs::metadata(&seg).unwrap().len() as usize, lists + len);
    let good = std::fs::read(&seg).unwrap();
    let cancel = CancelToken::new();
    let named =
        |index: &Index, src: &str| names(&index.candidates(&Pattern::new(src, true), &cancel));
    let every: HashSet<PathBuf> = (0..3).map(file).collect();

    // The last byte: the list of the highest trigram, `zzz`.
    edit(&seg, |b| {
        let last = b.len() - 1;
        b[last] ^= 0x01;
    });
    let index = Index::open(dir.path());
    assert_eq!(named(&index, "aaaa"), HashSet::from([file(0)]));
    assert_eq!(named(&index, "mmmm"), HashSet::from([file(2)]));
    assert_eq!(index.rebuild_because(), None);
    assert_eq!(named(&index, "zzzz"), every);
    assert_eq!(index.rebuild_because(), Some(Why::Damaged));

    // The first directory block: the lowest trigrams, ` fi` among them.
    std::fs::write(&seg, &good).unwrap();
    edit(&seg, |b| b[directory] ^= 0x01);
    let index = Index::open(dir.path());
    assert_eq!(named(&index, "zzzz"), HashSet::from([file(1)]));
    assert_eq!(index.rebuild_because(), None);
    assert_eq!(named(&index, " first"), every);
    assert_eq!(index.rebuild_because(), Some(Why::Damaged));

    // The summary: any search.
    std::fs::write(&seg, &good).unwrap();
    edit(&seg, |b| b[summary + 1] ^= 0x01);
    let index = Index::open(dir.path());
    assert_eq!(index.len(), 3);
    assert_eq!(index.rebuild_because(), None);
    assert_eq!(named(&index, "zzzz"), every);
    assert_eq!(index.rebuild_because(), Some(Why::Damaged));

    // As written, every search answers as it should.
    std::fs::write(&seg, &good).unwrap();
    let index = Index::open(dir.path());
    for (word, i) in [("aaaa", 0), ("zzzz", 1), ("mmmm", 2), (" first", 0)] {
        assert_eq!(named(&index, word), HashSet::from([file(i)]), "{word}");
    }
    assert!(named(&index, "qqqq").is_empty());
    assert_eq!(index.rebuild_because(), None);
}

/// A merge reads its segments' lists block by block: one not as written
/// makes it fail, the index as it was.
#[test]
fn a_merge_fails_on_a_damaged_block() {
    let (dir, mut index, _) = even_segments(MAX_SEGMENTS + 4);
    index.flush().unwrap();
    let segments = index.segments();
    drop(index);
    let seg = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "seg"))
        .unwrap();
    edit(&seg, |b| {
        let last = b.len() - 1;
        b[last] ^= 0x01;
    });
    let mut index = Index::open(dir.path());
    let error = index.merge(&CancelToken::new()).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(index.segments(), segments);
}

/// The lists a search read are kept while the index is open, a bounded
/// share: asked again, they are not read again (here, their file gone). A
/// merge lets go of what was kept of the segments it merged.
#[test]
fn lists_read_are_kept_while_the_index_is_open() {
    let (dir, seg) = written();
    let index = Index::open(dir.path());
    assert_eq!(index.recent_bytes(), 0);
    let cancel = CancelToken::new();
    let alpha = Pattern::new("alpha", true);
    assert_eq!(
        names(&index.candidates(&alpha, &cancel)),
        HashSet::from([file(0)])
    );
    assert!(index.recent_bytes() > 0);
    std::fs::remove_file(&seg).unwrap();
    assert_eq!(
        names(&index.candidates(&alpha, &cancel)),
        HashSet::from([file(0)])
    );
    assert_eq!(index.rebuild_because(), None);

    let (_dir, mut index, _) = even_segments(MAX_SEGMENTS + 4);
    let before = answers(&index);
    let kept = index.recent_bytes();
    assert!(kept > 0 && kept <= crate::segment::RECENT_BYTES);
    assert_eq!(answers(&index), before);
    assert_eq!(index.recent_bytes(), kept);
    assert!(index.merge(&cancel).unwrap());
    assert_eq!(index.recent_bytes(), 0);
    assert_eq!(answers(&index), before);
}

/// A merge whose segments are gone (their root forgotten, their folder
/// taken while it read without the index's lock) is refused, not found
/// damaged: its error says the files are not found, so the index is not
/// emptied, and nothing is made again where the folder was.
#[test]
fn a_merge_whose_folder_is_gone_is_refused() {
    let (dir, mut index, _) = even_segments(MAX_SEGMENTS + 4);
    // Its lists read once: the merge opens no segment for its summary.
    let before = answers(&index);
    assert!(!before.is_empty());
    let job = index.merge_job().unwrap();
    let folder = dir.path().to_owned();
    std::fs::remove_dir_all(&folder).unwrap();
    let error = job.run(&CancelToken::new()).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(!folder.exists());
    // Damage is still damage.
    let (dir, mut index, _) = even_segments(MAX_SEGMENTS + 4);
    let seg = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "seg"))
        .unwrap();
    edit(&seg, |b| b.truncate(b.len() - 1));
    let error = index.merge(&CancelToken::new()).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
}
