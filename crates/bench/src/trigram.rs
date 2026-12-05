//! The trigram index of `content:` (ADR-090, `skwir_plugin_fulltext`),
//! built and timed against the scan it stands in for.
//!
//! It holds what the scan searches (`skwir_plugin_query::lang::
//! content_matches`): every file a search under the root walks to (hidden
//! entries left out, links to folders not followed, a link to a file read
//! as that file), at most `CONTENT_LIMIT` long, read as the searcher reads
//! it: up to its first NUL, a file starting with a UTF-16 byte order mark
//! decoded first. The index plans each pattern from the HIR grep-regex
//! builds of it, so it names every file that can match; each is then
//! matched by `content_matches` itself. `skwir-bench trigram` checks query
//! by query that the answer is the scan's.
//!
//! Folders the user keeps private (`permissions::Privacy`) are left out
//! of the index, and of the scan's answer when the two are compared. What
//! is printed is counts and times, never a path.
//!
//! The budgets `trigram_segment_us` and `trigram_query_us` time the index
//! over made-up text ([`synthetic`]), as the plugin builds and asks it.

use std::collections::HashSet;
use std::io::Read;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result, bail};
use rayon::prelude::*;
use serde_json::json;
use skwir_core::CancelToken;
use skwir_core::location::ListingEvent;
use skwir_plugin_fulltext::{
    Candidates, Doc, Index, MERGE_BYTES, Pattern, SEGMENT_BYTES, Shape, Version, merge_apart,
};
use skwir_plugin_query::lang::{self, CONTENT_LIMIT, ContentPat, Expr, Term};

use crate::measure::Stat;

/// The queries measured when none is given: common and rare words, case
/// either way, a word with accents, one found nowhere, one too short for
/// a trigram, regexes that leave the index words to look up and one that
/// leaves it none.
pub const QUERIES: &[&str] = &[
    "content:the",
    "content:error",
    "content:\"fn main\"",
    "content:copyright",
    "case:sensitive content:SELECT",
    "content:\"licensed under the apache license\"",
    "content:été",
    "content:xyzzyplugh",
    "content:ab",
    r"content:/fn\s+\w+_dir/",
    r"content:/impl\s+Drop\s+for/",
    r"content:/[0-9]{4}-[0-9]{2}-[0-9]{2}/",
];

/// The query timed cold, its files evicted from the page cache first.
pub const COLD_QUERY: &str = "content:copyright";

/// How long a scan may take before the bench gives up on it.
const SCAN_DEADLINE: Duration = Duration::from_secs(3600);
/// What one read asks for, as the searcher's buffer does.
const CHUNK: usize = 64 << 10;
/// Files read at once: at most this many, of at most this many bytes by
/// their sizes (a binary file is read only to its first NUL, so a run of
/// them makes little text).
const READ_FILES: usize = 16_384;
const READ_BYTES: u64 = 32 << 20;

// ------------------------------------------------------------- the walk

/// Folders the user keeps private: the listed ones, and any holding the
/// marker. The walk asks it of each folder before entering it, so the
/// folders above have been asked already.
struct Private {
    listed: Vec<PathBuf>,
}

impl Private {
    fn holds(&self, dir: &Path) -> bool {
        self.listed.iter().any(|f| dir.starts_with(f))
            || std::fs::symlink_metadata(dir.join(skwir_core::permissions::MARKER)).is_ok()
    }
}

/// A file a search under the root walks to.
struct Walked {
    path: PathBuf,
    /// What reading it reads: a link's target's size.
    size: u64,
    /// Its modification time, in nanoseconds since the epoch.
    modified: u64,
    /// Its change time (a link's target's): what a check compares.
    changed: Option<SystemTime>,
}

/// The files a `content:` search under `root` walks to, as the query
/// plugin walks (`provider.rs`), each stat-ed through a link to what it
/// opens: what a check of the index costs, as it reads no file.
fn walk(root: &Path, private: &Arc<Private>) -> Vec<Walked> {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut builder = ignore::WalkBuilder::new(root);
    builder
        .hidden(true)
        .git_ignore(false)
        .git_global(false)
        .git_exclude(false)
        .ignore(false)
        .parents(false)
        .follow_links(false);
    let p = private.clone();
    builder.filter_entry(move |dent| {
        !(dent.depth() > 0 && dent.file_type().is_some_and(|t| t.is_dir()) && p.holds(dent.path()))
    });
    builder.build_parallel().run(|| {
        let tx = tx.clone();
        Box::new(move |result| {
            let Ok(dent) = result else {
                return ignore::WalkState::Continue;
            };
            let Some(kind) = dent.file_type() else {
                return ignore::WalkState::Continue;
            };
            if !(kind.is_file() || kind.is_symlink()) {
                return ignore::WalkState::Continue;
            }
            let path = dent.into_path();
            if let Ok(meta) = std::fs::metadata(&path)
                && meta.is_file()
            {
                let changed = skwir_core::fs::stat::changed(&path, &meta);
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
                let _ = tx.send(Walked {
                    path,
                    size: meta.len(),
                    modified,
                    changed,
                });
            }
            ignore::WalkState::Continue
        })
    });
    drop(tx);
    rx.into_iter().collect()
}

/// The threads the scan reads with: the walker's default (`ignore` caps it
/// at twelve), so the index reads no faster for having more.
fn readers() -> rayon::ThreadPool {
    let n = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    rayon::ThreadPoolBuilder::new()
        .num_threads(n.min(12))
        .build()
        .expect("reader threads")
}

// ------------------------------------------------------------ the files

/// Read what the scan searches of `path` into `buf`: `None` when it reads
/// nothing (no longer a regular file, larger than the limit), else
/// whether the file was UTF-16, decoded as the searcher decodes it.
fn read_searched(path: &Path, buf: &mut Vec<u8>) -> Option<bool> {
    buf.clear();
    let mut file = skwir_platform::file::open_regular(path).ok()?;
    if file.metadata().ok()?.len() > CONTENT_LIMIT {
        return None;
    }
    let mut utf16 = None;
    loop {
        let at = buf.len();
        buf.resize(at + CHUNK, 0);
        let n = loop {
            match file.read(&mut buf[at..]) {
                Ok(n) => break n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break 0,
            }
        };
        buf.truncate(at + n);
        if at == 0 {
            // grep-searcher sniffs UTF-16's marks and decodes the file;
            // UTF-8's goes through as it is (`utf8_passthru`).
            utf16 = match buf.as_slice() {
                [0xFF, 0xFE, ..] => Some(true),
                [0xFE, 0xFF, ..] => Some(false),
                _ => None,
            };
        }
        if n == 0 {
            break;
        }
        // The searcher stops at the first NUL as if the file ended there
        // (`BinaryDetection::quit`), of the decoded text for UTF-16.
        if utf16.is_none()
            && let Some(i) = memchr::memchr(0, &buf[at..])
        {
            buf.truncate(at + i);
            return Some(false);
        }
    }
    let Some(le) = utf16 else {
        return Some(false);
    };
    let body = &buf[2..];
    let units = body.as_chunks::<2>().0.iter().map(|&pair| {
        if le {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        }
    });
    let mut text: String = char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();
    if body.len() % 2 == 1 {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    let mut bytes = text.into_bytes();
    if let Some(i) = memchr::memchr(0, &bytes) {
        bytes.truncate(i);
    }
    *buf = bytes;
    Some(true)
}

// ------------------------------------------------------------ the index

#[derive(Default)]
struct BuildStats {
    walked: usize,
    docs: usize,
    with_text: usize,
    cut_at_nul: usize,
    utf16: usize,
    text_bytes: u64,
    walk: Duration,
    read: Duration,
    /// Adding to the index and writing its segments, on one thread as
    /// the plugin does.
    index: Duration,
}

/// One file read: its text, whether it was UTF-16, whether a NUL cut it,
/// its file's kept identity.
type ReadFile = (Vec<u8>, bool, bool, Vec<u8>);

/// Index what a search under `root` reads, into the folder `at`.
fn build(
    root: &Path,
    at: &Path,
    private: &Arc<Private>,
    pool: &rayon::ThreadPool,
) -> Result<(Index, BuildStats)> {
    let mut stats = BuildStats::default();
    let t = Instant::now();
    let files = walk(root, private);
    stats.walk = t.elapsed();
    stats.walked = files.len();
    let mut index = Index::open(at);
    index.clear();
    let mut start = 0;
    while start < files.len() {
        let (mut end, mut bytes) = (start, 0u64);
        while end < files.len() && end - start < READ_FILES && bytes < READ_BYTES {
            bytes += files[end].size.min(CONTENT_LIMIT);
            end += 1;
        }
        let t = Instant::now();
        let read: Vec<Option<ReadFile>> = pool.install(|| {
            files[start..end]
                .par_iter()
                .map(|w| {
                    let mut buf = Vec::new();
                    let utf16 = read_searched(&w.path, &mut buf)?;
                    let cut = !utf16 && (buf.len() as u64) < w.size;
                    let identity = skwir_core::fs::stat::id_of(&w.path)
                        .map(|id| id.kept_as(&w.path))
                        .unwrap_or_default();
                    Some((buf, utf16, cut, identity))
                })
                .collect()
        });
        stats.read += t.elapsed();
        let t = Instant::now();
        for (w, r) in files[start..end].iter().zip(read) {
            let Some((text, utf16, cut, identity)) = r else {
                continue;
            };
            stats.docs += 1;
            stats.with_text += usize::from(!text.is_empty());
            stats.utf16 += usize::from(utf16);
            stats.cut_at_nul += usize::from(cut);
            stats.text_bytes += text.len() as u64;
            index.add(Doc {
                path: w.path.strip_prefix(root).unwrap_or(&w.path),
                identity: &identity,
                version: Version {
                    size: w.size,
                    modified: w.modified,
                },
                text: &text,
            });
            if index.flush_due() {
                index.flush().context("writing a segment")?;
            }
        }
        stats.index += t.elapsed();
        start = end;
    }
    let t = Instant::now();
    index.flush().context("writing a segment")?;
    stats.index += t.elapsed();
    Ok((index, stats))
}

/// The regular expression `content:` matches for `pat`, as the query
/// plugin hands it to the index: a literal escaped.
fn source(pat: &ContentPat) -> String {
    if pat.regex {
        pat.text.clone()
    } else {
        regex_syntax::escape(&pat.text)
    }
}

fn describe(pattern: &Pattern) -> String {
    let n = pattern.trigrams();
    match (pattern.narrows(), pattern.alternatives()) {
        (false, _) => "every file".to_owned(),
        (true, 1) if n == 1 => "1 trigram".to_owned(),
        (true, 1) => format!("all of {n} trigrams"),
        (true, k) => format!("one of {k} alternatives ({n} trigrams)"),
    }
}

// ------------------------------------------------------------ answering

struct Answer {
    plan: String,
    planned: Duration,
    candidates: usize,
    looked_up: Duration,
    verified: Duration,
    matched: HashSet<PathBuf>,
}

fn answer(index: &Index, root: &Path, pat: &ContentPat, pool: &rayon::ThreadPool) -> Answer {
    let t = Instant::now();
    let pattern = Pattern::new(&source(pat), pat.case_sensitive);
    let planned = t.elapsed();
    let t = Instant::now();
    let candidates: Vec<PathBuf> = match index.candidates(&pattern, &CancelToken::new()) {
        Candidates::Some(paths) => paths,
        // The plan narrows nothing: every file indexed is read.
        Candidates::All => index.files().map(|(p, _)| p.into_owned()).collect(),
    };
    let looked_up = t.elapsed();
    let t = Instant::now();
    let matched = pool.install(|| {
        candidates
            .par_iter()
            .map(|p| root.join(p))
            .filter(|p| lang::content_matches(p, pat))
            .collect()
    });
    Answer {
        plan: describe(&pattern),
        planned,
        candidates: candidates.len(),
        looked_up,
        verified: t.elapsed(),
        matched,
    }
}

/// What the query plugin's search of `expr` under `root` answers, and
/// how long it took to complete.
fn scan(app: &skwir_core::App, expr: &str, root: &Path) -> Result<(Duration, HashSet<PathBuf>)> {
    let t = Instant::now();
    let location = skwir_plugin_query::location_for(expr, Some(root));
    let open = app.open_location(&location)?;
    let mut found = HashSet::new();
    loop {
        match open
            .events()
            .recv_timeout(SCAN_DEADLINE.saturating_sub(t.elapsed()))
        {
            Ok(ListingEvent::Added(batch)) => {
                found.extend(batch.iter().filter_map(|e| open.path_of(e.id)));
            }
            Ok(ListingEvent::Complete) => break,
            Ok(ListingEvent::Error(e)) => bail!("search error: {e}"),
            Ok(_) => {}
            Err(e) => bail!("search did not complete: {e}"),
        }
    }
    let took = t.elapsed();
    open.close();
    Ok((took, found))
}

/// The one `content:` term of `expr`.
fn content_term(expr: &str) -> Result<ContentPat> {
    let q = lang::parse(expr).map_err(|e| anyhow::anyhow!("`{expr}`: {}", e.words))?;
    match q.expr {
        Some(Expr::Term(Term::Content(p))) => Ok(p),
        _ => bail!("`{expr}` is not one content: term"),
    }
}

// ------------------------------------------------------------- budgets

/// A small, seeded generator: the same text on every run.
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

    /// One in `n` times.
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    /// An index below `n`, the first ones far likelier, as a language's
    /// words are drawn.
    fn skewed(&mut self, n: usize) -> usize {
        let u = (self.next() >> 11) as f64 / (1u64 << 53) as f64;
        ((u * u * u) * n as f64) as usize
    }
}

const SYLLABLES: [&str; 24] = [
    "ka", "lo", "mi", "ne", "ru", "sa", "to", "vi", "be", "do", "fa", "gu", "hi", "je", "po",
    "qui", "re", "si", "tu", "va", "we", "xo", "yu", "zen",
];

/// Words made up of syllables, a few of a language's short common words
/// first; one in twenty holds an accent.
fn vocabulary(rng: &mut Rng) -> Vec<String> {
    let mut words: Vec<String> = [
        "the", "of", "and", "to", "in", "is", "for", "on", "with", "as",
    ]
    .iter()
    .map(|w| (*w).to_owned())
    .collect();
    while words.len() < 6_000 {
        let mut w: String = (0..=rng.below(4))
            .map(|_| SYLLABLES[rng.below(SYLLABLES.len())])
            .collect();
        if rng.one_in(20) {
            w = w.replacen('e', "é", 1);
        }
        words.push(w);
    }
    words
}

/// A word of `words`, the first ones far likelier.
fn word<'a>(rng: &mut Rng, words: &'a [String]) -> &'a str {
    &words[rng.skewed(words.len())]
}

/// A file's worth of made-up text: prose (now and then pages parted by a
/// form feed, as a document's text), code or a log, of about `len`
/// bytes, holding the words the default queries look for now and then.
fn synthetic_file(rng: &mut Rng, words: &[String], len: usize) -> Vec<u8> {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(len + 256);
    let kind = rng.below(10);
    let pages = kind < 2;
    let w = |rng: &mut Rng| word(rng, words);
    let mut page = 0;
    while out.len() < len {
        match kind {
            // Code.
            6..=8 => {
                let _ = match rng.below(8) {
                    0 => writeln!(
                        out,
                        "fn {}_{}(path: &Path) -> Result<()> {{",
                        w(rng),
                        w(rng)
                    ),
                    1 => writeln!(out, "    let {} = {}_dir(&{})?;", w(rng), w(rng), w(rng)),
                    2 if rng.one_in(10) => writeln!(out, "impl Drop for {} {{", w(rng)),
                    3 if rng.one_in(30) => {
                        writeln!(out, "// Copyright 2024 the {} authors", w(rng))
                    }
                    4 if rng.one_in(10) => writeln!(out, "fn main() {{"),
                    5 if rng.one_in(10) => {
                        writeln!(
                            out,
                            "    SELECT {} FROM {} WHERE {} = 1;",
                            w(rng),
                            w(rng),
                            w(rng)
                        )
                    }
                    _ => writeln!(
                        out,
                        "    {}.{}({}); // {} {}",
                        w(rng),
                        w(rng),
                        w(rng),
                        w(rng),
                        w(rng)
                    ),
                };
            }
            // A log.
            9 => {
                let level = if rng.one_in(8) { "ERROR" } else { "INFO" };
                let _ = writeln!(
                    out,
                    "2024-{:02}-{:02} 12:{:02}:{:02} {level} {} {}: {} {}",
                    1 + rng.below(12),
                    1 + rng.below(28),
                    rng.below(60),
                    rng.below(60),
                    w(rng),
                    w(rng),
                    w(rng),
                    w(rng)
                );
            }
            // Prose.
            _ => {
                for i in 0..5 + rng.below(15) {
                    let word = match rng.below(400) {
                        0 => "error",
                        1 => "été",
                        2 if rng.one_in(20) => "copyright",
                        3 if rng.one_in(200) => "licensed under the Apache License",
                        _ => w(rng),
                    };
                    if i > 0 {
                        out.push(' ');
                    }
                    out.push_str(word);
                }
                out.push_str(if rng.one_in(6) { ".\n\n" } else { ". " });
                if pages && out.len() / 2048 > page {
                    page = out.len() / 2048;
                    out.push('\u{c}');
                }
            }
        }
    }
    out.into_bytes()
}

/// `bytes` of made-up text, in files of 256 bytes to 32 KB, the same on
/// every run: what a home's text files and documents read as, without
/// any.
pub fn synthetic(bytes: u64) -> Vec<Vec<u8>> {
    let mut files = Vec::new();
    synthetic_each(bytes, |text| {
        files.push(text);
        Ok(())
    })
    .expect("kept");
    files
}

/// [`synthetic`]'s files one after the other, none kept: for more text
/// than memory holds.
fn synthetic_each(bytes: u64, mut each: impl FnMut(Vec<u8>) -> Result<()>) -> Result<()> {
    let mut rng = Rng(0x7269_6772_616d);
    let words = vocabulary(&mut rng);
    let mut total = 0u64;
    while total < bytes {
        let len = 256usize << rng.below(8);
        let len = len + rng.below(len);
        let text = synthetic_file(&mut rng, &words, len);
        total += text.len() as u64;
        each(text)?;
    }
    Ok(())
}

/// The budgets' measurements: a segment of [`synthetic`] text built,
/// added file by file and written, as the plugin builds one; the index
/// opened again and a rare word's candidates looked up ([`COLD_QUERY`]),
/// as the first search after it is opened (or let go of) looks them up,
/// reading only what that word needs; then, every default query asked
/// once, all of them again, planned and looked up, as the next searches
/// do.
pub fn budgets(runs: usize) -> (Stat, Stat, Stat) {
    let files = synthetic(SEGMENT_BYTES - (1 << 20));
    let paths: Vec<PathBuf> = (0..files.len())
        .map(|i| PathBuf::from(format!("d{:02}/file-{i:06}.txt", i % 50)))
        .collect();
    let patterns: Vec<Pattern> = QUERIES
        .iter()
        .map(|q| {
            let pat = content_term(q).expect("a default query");
            Pattern::new(&source(&pat), pat.case_sensitive)
        })
        .collect();
    let cold = {
        let pat = content_term(COLD_QUERY).expect("the cold query");
        Pattern::new(&source(&pat), pat.case_sensitive)
    };
    let cancel = CancelToken::new();
    let (mut built, mut first, mut asked) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..runs {
        let dir = tempfile::Builder::new()
            .prefix("skwir-bench-trigram-")
            .tempdir()
            .expect("a scratch folder");
        let t = Instant::now();
        let mut index = Index::open(dir.path());
        for (i, (path, text)) in paths.iter().zip(&files).enumerate() {
            index.add(Doc {
                path,
                identity: format!("1:{i}").as_bytes(),
                version: Version {
                    size: text.len() as u64,
                    modified: 1,
                },
                text,
            });
        }
        assert!(!index.flush_due(), "one segment's worth");
        index.flush().expect("a segment written");
        built.push(t.elapsed());
        assert_eq!(index.segments(), 1);
        drop(index);
        let ask = |index: &Index| {
            patterns
                .iter()
                .map(|p| match index.candidates(p, &cancel) {
                    Candidates::Some(c) => c.len(),
                    Candidates::All => 0,
                })
                .sum::<usize>()
        };
        let t = Instant::now();
        let index = Index::open(dir.path());
        std::hint::black_box(index.candidates(&cold, &cancel));
        first.push(t.elapsed());
        std::hint::black_box(ask(&index));
        let t = Instant::now();
        std::hint::black_box(ask(&index));
        asked.push(t.elapsed());
    }
    (Stat::of(built), Stat::of(first), Stat::of(asked))
}

// ------------------------------------------------------- the machine's state

/// Drop `files` from the page cache, so the next read of them is the
/// disk's (their folders' entries and inodes stay cached: that needs
/// root). The number of files dropped, `None` where there is no
/// `fadvise` (the other systems' version), hence the `Option` here.
#[cfg(target_os = "linux")]
#[allow(clippy::unnecessary_wraps)]
fn evict(files: &[Walked]) -> Option<usize> {
    Some(
        files
            .par_iter()
            .filter(|w| {
                skwir_platform::file::open_regular(&w.path).is_ok_and(|f| {
                    rustix::fs::fadvise(&f, 0, None, rustix::fs::Advice::DontNeed).is_ok()
                })
            })
            .count(),
    )
}

#[cfg(not(target_os = "linux"))]
fn evict(_: &[Walked]) -> Option<usize> {
    None
}

/// Drop the files of the index in `at` from the page cache, as after a
/// while unused or a restart: the number dropped, `None` where there is
/// no `fadvise`.
#[cfg(target_os = "linux")]
#[allow(clippy::unnecessary_wraps)]
fn evict_index(at: &Path) -> Option<usize> {
    let files = std::fs::read_dir(at).ok()?;
    Some(
        files
            .flatten()
            .filter(|f| {
                skwir_platform::file::open_regular(&f.path()).is_ok_and(|f| {
                    rustix::fs::fadvise(&f, 0, None, rustix::fs::Advice::DontNeed).is_ok()
                })
            })
            .count(),
    )
}

#[cfg(not(target_os = "linux"))]
fn evict_index(_: &Path) -> Option<usize> {
    None
}

/// A field of `/proc/self/status`, in kB.
fn status_kb(field: &str) -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = s.lines().find(|l| l.starts_with(field))?;
    line[field.len()..]
        .trim()
        .trim_end_matches("kB")
        .trim()
        .parse()
        .ok()
}

/// Start measuring the peak resident memory afresh.
fn reset_peak() {
    let _ = std::fs::write("/proc/self/clear_refs", "5");
}

/// The process's CPU time, user and system, from `/proc/self/stat` (in
/// the kernel's user clock ticks, a hundred a second).
fn cpu() -> Option<Duration> {
    let s = std::fs::read_to_string("/proc/self/stat").ok()?;
    let rest = &s[s.rfind(')')? + 2..];
    let f: Vec<&str> = rest.split(' ').collect();
    let ticks: u64 = f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?;
    Some(Duration::from_millis(ticks * 10))
}

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1e5).round() / 100.0
}

fn cpu_since(before: Option<Duration>) -> Option<f64> {
    Some(ms(cpu()?.checked_sub(before?)?))
}

/// The index's lock as a merge holds it, timed: the longest it was
/// held, in microseconds, kept in `longest`.
struct Held<'a> {
    guard: std::sync::RwLockWriteGuard<'a, Index>,
    since: Instant,
    longest: &'a AtomicU64,
}

impl Deref for Held<'_> {
    type Target = Index;
    fn deref(&self) -> &Index {
        &self.guard
    }
}

impl DerefMut for Held<'_> {
    fn deref_mut(&mut self) -> &mut Index {
        &mut self.guard
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let us = u64::try_from(self.since.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.longest.fetch_max(us, Ordering::Relaxed);
    }
}

/// Merge the index in `at` as the plugin does once a run ended
/// (`merge_apart`, at most `bytes` of text a merge, until none is due),
/// a search taking the index's lock every 10 ms meanwhile: how long it
/// took, the longest the lock was held and a search waited, what it held
/// at its peak, and the segments before and after.
fn merge_phase(phase: &str, at: &Path, bytes: u64) -> Result<()> {
    let mut index = Index::open(at);
    index.merge_at_most(bytes);
    let before = index.segments();
    let lock = std::sync::RwLock::new(index);
    let longest = AtomicU64::new(0);
    let done = AtomicBool::new(false);
    reset_peak();
    let rss_before = status_kb("VmRSS:");
    let c = cpu();
    let t = Instant::now();
    let (merges, waited, asked) = std::thread::scope(|s| -> Result<(usize, Duration, u64)> {
        let searcher = s.spawn(|| {
            let (mut waited, mut asked) = (Duration::ZERO, 0u64);
            while !done.load(Ordering::Relaxed) {
                let t = Instant::now();
                drop(lock.read());
                waited = waited.max(t.elapsed());
                asked += 1;
                std::thread::sleep(Duration::from_millis(10));
            }
            (waited, asked)
        });
        let cancel = CancelToken::new();
        let mut merges = 0;
        let ended = loop {
            let held = || Held {
                guard: lock
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
                since: Instant::now(),
                longest: &longest,
            };
            match merge_apart(held, &cancel) {
                Ok(0) => break Ok(()),
                Ok(n) => merges += n,
                Err(error) => break Err(error),
            }
        };
        done.store(true, Ordering::Relaxed);
        let (waited, asked) = searcher.join().expect("the searcher");
        ended.context("merging")?;
        Ok((merges, waited, asked))
    })?;
    let took = t.elapsed();
    let index = lock
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    emit(&json!({
        "phase": phase, "merge_bytes": bytes, "ms": ms(took), "cpu_ms": cpu_since(c),
        "merges": merges, "segments_before": before, "segments_after": index.segments(),
        "longest_held_ms": longest.load(Ordering::Relaxed) as f64 / 1000.0,
        "longest_search_wait_ms": ms(waited), "searches": asked,
        "index_bytes": index.bytes(),
        "rss_before_kb": rss_before, "peak_kb": status_kb("VmHWM:"), "rss_after_kb": status_kb("VmRSS:"),
    }));
    Ok(())
}

fn emit(v: &serde_json::Value) {
    println!("{v}");
}

/// What the index's segments hold, summed: how much of what a search
/// reads is the directory (the trigrams and their lists' offsets) and how
/// much the posting lists, the least, median and largest share of a
/// segment's.
fn shape_phase(index: &Index) {
    let shapes = index.shapes();
    let sum = |f: fn(&Shape) -> u64| shapes.iter().map(f).sum::<u64>();
    let share = |s: &Shape| s.directory as f64 / (s.directory + s.lists).max(1) as f64;
    let mut each: Vec<f64> = shapes.iter().map(share).collect();
    each.sort_by(f64::total_cmp);
    let mut per: Vec<u64> = shapes.iter().map(|s| s.trigrams).collect();
    per.sort_unstable();
    let (directory, lists) = (sum(|s| s.directory), sum(|s| s.lists));
    let round = |x: f64| (x * 1e4).round() / 1e4;
    emit(&json!({
        "phase": "shape", "segments": shapes.len(), "docs": sum(|s| s.docs),
        "text_bytes": sum(|s| s.text), "table_bytes": sum(|s| s.table),
        "trigrams": sum(|s| s.trigrams), "directory_bytes": directory, "list_bytes": lists,
        "summary_bytes": sum(|s| s.summary),
        "directory_share": round(directory as f64 / (directory + lists).max(1) as f64),
        "share_min": each.first().copied().map(round),
        "share_median": each.get(each.len() / 2).copied().map(round),
        "share_max": each.last().copied().map(round),
        "trigrams_min": per.first(), "trigrams_median": per.get(per.len() / 2), "trigrams_max": per.last(),
    }));
}

/// A search as the first after the index is opened (as after it was let
/// go of, unused): opened, the first pattern's candidates looked up, then
/// the others' once each; how long each took and what the process held
/// at its peak. Three times: its files first dropped from the page cache
/// (as after a restart, or long unused: the disk's reads), then as the
/// first left the page cache, then again as after it was let go of.
fn first_search_phase(at: &Path, patterns: &[(String, Pattern)]) {
    let cancel = CancelToken::new();
    let count = |index: &Index, p: &Pattern| match index.candidates(p, &cancel) {
        Candidates::Some(c) => c.len(),
        Candidates::All => 0,
    };
    for phase in ["first_search_cold", "first_search", "after_let_go"] {
        let dropped = (phase == "first_search_cold").then(|| evict_index(at));
        reset_peak();
        let rss_before = status_kb("VmRSS:");
        let c = cpu();
        let t = Instant::now();
        let index = Index::open(at);
        let opened = t.elapsed();
        let t = Instant::now();
        let Some((query, first)) = patterns.first() else {
            return;
        };
        let named = count(&index, first);
        let first_took = t.elapsed();
        let first_cpu = cpu_since(c);
        let first_peak = status_kb("VmHWM:");
        let t = Instant::now();
        let others: usize = patterns[1..].iter().map(|(_, p)| count(&index, p)).sum();
        let others_took = t.elapsed();
        let t = Instant::now();
        let again: usize = patterns.iter().map(|(_, p)| count(&index, p)).sum();
        let again_took = t.elapsed();
        emit(&json!({
            "phase": phase, "query": query, "open_ms": ms(opened),
            "first_ms": ms(first_took), "first_cpu_ms": first_cpu, "candidates": named,
            "others": patterns.len() - 1, "others_ms": ms(others_took), "others_candidates": others,
            "all_again_ms": ms(again_took), "all_again_candidates": again,
            "rss_before_kb": rss_before, "first_peak_kb": first_peak,
            "peak_kb": status_kb("VmHWM:"), "rss_after_kb": status_kb("VmRSS:"),
            "recent_bytes": index.recent_bytes(), "dropped": dropped,
        }));
        drop(index);
    }
}

/// The patterns of `queries` (the default ones where none is given), the
/// cold query first.
fn patterns_of(queries: &[String]) -> Result<Vec<(String, Pattern)>> {
    let mut queries: Vec<String> = if queries.is_empty() {
        QUERIES.iter().map(|&q| q.to_owned()).collect()
    } else {
        queries.to_vec()
    };
    if let Some(at) = queries.iter().position(|q| q == COLD_QUERY) {
        let q = queries.remove(at);
        queries.insert(0, q);
    }
    queries
        .into_iter()
        .map(|q| {
            let pat = content_term(&q)?;
            let pattern = Pattern::new(&source(&pat), pat.case_sensitive);
            Ok((q, pattern))
        })
        .collect()
}

/// Index `bytes` of made-up text ([`synthetic`], files not kept) in a
/// scratch folder under `scratch`, as the plugin builds one, merge it as
/// the plugin does, and time the first search after it is opened: the
/// index alone, at a size no folder of made-up files is needed for.
pub fn run_synthetic(bytes: u64, scratch: &Path, opts: &Options) -> Result<()> {
    let patterns = patterns_of(&opts.queries)?;
    std::fs::create_dir_all(scratch)?;
    let at = tempfile::Builder::new()
        .prefix("trigram-synthetic-")
        .tempdir_in(scratch)?;
    emit(&json!({
        "phase": "start", "synthetic_bytes": bytes,
        "load": std::fs::read_to_string("/proc/loadavg").ok().map(|s| s.trim().to_owned()),
    }));
    reset_peak();
    let rss_before = status_kb("VmRSS:");
    let c = cpu();
    let t = Instant::now();
    let mut index = Index::open(at.path());
    let (mut docs, mut text_bytes) = (0usize, 0u64);
    synthetic_each(bytes, |text| {
        let path = PathBuf::from(format!("d{:03}/file-{docs:07}.txt", docs % 500));
        index.add(Doc {
            path: &path,
            identity: format!("1:{docs}").as_bytes(),
            version: Version {
                size: text.len() as u64,
                modified: 1,
            },
            text: &text,
        });
        docs += 1;
        text_bytes += text.len() as u64;
        if index.flush_due() {
            index.flush().context("writing a segment")?;
        }
        Ok(())
    })?;
    index.flush().context("writing a segment")?;
    emit(&json!({
        "phase": "build", "ms": ms(t.elapsed()), "cpu_ms": cpu_since(c),
        "docs": docs, "text_bytes": text_bytes,
        "segments": index.segments(), "index_bytes": index.bytes(),
        "rss_before_kb": rss_before, "peak_kb": status_kb("VmHWM:"), "rss_after_kb": status_kb("VmRSS:"),
    }));
    drop(index);
    merge_phase("merge", at.path(), MERGE_BYTES)?;
    shape_phase(&Index::open(at.path()));
    first_search_phase(at.path(), &patterns);
    Ok(())
}

/// What a file the two answers disagree on was, without its name.
fn describe_file(path: &Path, root: &Path, since: SystemTime, index: &Index) -> serde_json::Value {
    let meta = std::fs::metadata(path).ok();
    let changed = meta
        .as_ref()
        .and_then(|m| skwir_core::fs::stat::changed(path, m))
        .is_some_and(|c| c >= since);
    let version = path
        .strip_prefix(root)
        .ok()
        .and_then(|p| index.version_of(p));
    json!({
        "ext": path.extension().map(|e| e.to_string_lossy().into_owned()),
        "size": meta.as_ref().map(std::fs::Metadata::len),
        "changed_since_built": changed,
        "indexed": version.is_some(),
        "indexed_size": version.map(|v| v.size),
    })
}

// ------------------------------------------------------------- the run

pub struct Options {
    pub queries: Vec<String>,
    pub cold: bool,
    pub scan: bool,
    /// Runs of each query, by the index and by the scan.
    pub runs: usize,
}

/// `runs`' wall times (each, the least and the median) and the CPU time
/// of the median one, under `name_*` keys.
fn runs_into(line: &mut serde_json::Value, name: &str, runs: &[(Duration, Option<f64>)]) {
    let mut sorted: Vec<&(Duration, Option<f64>)> = runs.iter().collect();
    sorted.sort_by_key(|r| r.0);
    let Some(median) = sorted.get(sorted.len() / 2) else {
        return;
    };
    line[format!("{name}_ms")] = json!(runs.iter().map(|r| ms(r.0)).collect::<Vec<_>>());
    line[format!("{name}_min_ms")] = json!(ms(sorted[0].0));
    line[format!("{name}_median_ms")] = json!(ms(median.0));
    line[format!("{name}_median_cpu_ms")] = json!(median.1);
}

/// Build the index of `dir` in a scratch folder under `scratch`, cold
/// then warm, time a check of it, and answer each query from it and by
/// the scan, comparing the two.
pub fn run(dir: &Path, scratch: &Path, opts: &Options) -> Result<()> {
    let dir = skwir_core::os_path::canonical(dir)?;
    let app = crate::measure::tags_app();
    let privacy = app.privacy();
    if privacy.holds(&dir) {
        bail!("the folder is private");
    }
    let private = Arc::new(Private {
        listed: privacy.listed().to_vec(),
    });
    let queries: Vec<String> = if opts.queries.is_empty() {
        QUERIES.iter().map(|&q| q.to_owned()).collect()
    } else {
        opts.queries.clone()
    };
    let pats = queries
        .iter()
        .map(|q| content_term(q).map(|p| (q.clone(), p)))
        .collect::<Result<Vec<_>>>()?;
    let pool = readers();
    std::fs::create_dir_all(scratch)?;
    let at = tempfile::Builder::new()
        .prefix("trigram-index-")
        .tempdir_in(scratch)?;
    emit(&json!({
        "phase": "start",
        "threads": pool.current_num_threads(),
        "load": std::fs::read_to_string("/proc/loadavg").ok().map(|s| s.trim().to_owned()),
    }));

    let t = Instant::now();
    let files = walk(&dir, &private);
    emit(&json!({"phase": "walk", "files": files.len(), "ms": ms(t.elapsed())}));

    if opts.cold {
        let dropped = evict(&files);
        let c = cpu();
        let t = Instant::now();
        let (_, s) = build(&dir, at.path(), &private, &pool)?;
        emit(&json!({
            "phase": "build_cold", "dropped": dropped, "ms": ms(t.elapsed()), "cpu_ms": cpu_since(c),
            "walk_ms": ms(s.walk), "read_ms": ms(s.read), "index_ms": ms(s.index),
        }));
    }

    reset_peak();
    let rss_before = status_kb("VmRSS:");
    let since = SystemTime::now();
    let c = cpu();
    let t = Instant::now();
    let (index, s) = build(&dir, at.path(), &private, &pool)?;
    let took = t.elapsed();
    emit(&json!({
        "phase": "build_warm", "ms": ms(took), "cpu_ms": cpu_since(c),
        "walk_ms": ms(s.walk), "read_ms": ms(s.read), "index_ms": ms(s.index),
        "walked": s.walked, "docs": s.docs, "with_text": s.with_text,
        "cut_at_nul": s.cut_at_nul, "utf16": s.utf16, "text_bytes": s.text_bytes,
        "segments": index.segments(), "index_bytes": index.bytes(),
        "rss_before_kb": rss_before, "peak_kb": status_kb("VmHWM:"), "rss_after_kb": status_kb("VmRSS:"),
    }));
    drop(files);
    drop(index);

    // Merged as the plugin merges once a run ended, at most MERGE_BYTES a
    // merge; then, on a copy, every segment in one merge, as before
    // 2026-12-04 (which took all but MAX_SEGMENTS - 1 of them).
    let whole = tempfile::Builder::new()
        .prefix("trigram-whole-")
        .tempdir_in(scratch)?;
    for entry in std::fs::read_dir(at.path())? {
        let entry = entry?;
        std::fs::copy(entry.path(), whole.path().join(entry.file_name()))?;
    }
    merge_phase("merge", at.path(), MERGE_BYTES)?;
    merge_phase("merge_whole", whole.path(), u64::MAX)?;
    drop(whole);

    // As a search finds it: opened, its posting lists read when needed.
    let index = Index::open(at.path());
    shape_phase(&index);
    first_search_phase(at.path(), &patterns_of(&opts.queries)?);

    // What a search would stat to know which files changed since the
    // index was built: every file under the root, reading none.
    let c = cpu();
    let t = Instant::now();
    let again = walk(&dir, &private);
    let changed = again
        .iter()
        .filter(|w| w.changed.is_none_or(|c| c >= since))
        .count();
    emit(&json!({
        "phase": "check", "ms": ms(t.elapsed()), "cpu_ms": cpu_since(c),
        "files": again.len(), "changed_since_built": changed,
    }));

    let mut checker = privacy.checker();
    for (expr, pat) in &pats {
        // Alternated, so the machine's load weighs on both alike.
        let (mut index_runs, mut scan_runs) = (Vec::new(), Vec::new());
        let mut last = None;
        let mut found = None;
        for _ in 0..opts.runs {
            let c = cpu();
            let t = Instant::now();
            let a = answer(&index, &dir, pat, &pool);
            index_runs.push((t.elapsed(), cpu_since(c)));
            last = Some(a);
            if opts.scan {
                let c = cpu();
                let (took, f) = scan(&app, expr, &dir)?;
                scan_runs.push((took, cpu_since(c)));
                found = Some(f);
            }
        }
        let a = last.context("no run")?;
        let mut line = json!({
            "phase": "query", "query": expr, "plan": a.plan,
            "plan_us": a.planned.as_micros(), "lookup_ms": ms(a.looked_up),
            "candidates": a.candidates, "verify_ms": ms(a.verified),
            "matched": a.matched.len(),
        });
        runs_into(&mut line, "index", &index_runs);
        if let Some(mut found) = found {
            found.retain(|p| !checker.holds(p));
            let missing: Vec<&PathBuf> = found.difference(&a.matched).collect();
            let extra: Vec<&PathBuf> = a.matched.difference(&found).collect();
            runs_into(&mut line, "scan", &scan_runs);
            line["scan_matched"] = json!(found.len());
            line["same"] = json!(missing.is_empty() && extra.is_empty());
            if !missing.is_empty() || !extra.is_empty() {
                line["missing"] = json!(missing.len());
                line["extra"] = json!(extra.len());
                line["missing_files"] = missing
                    .iter()
                    .take(5)
                    .map(|p| describe_file(p, &dir, since, &index))
                    .collect();
                line["extra_files"] = extra
                    .iter()
                    .take(5)
                    .map(|p| describe_file(p, &dir, since, &index))
                    .collect();
            }
        }
        emit(&line);
    }

    if opts.cold {
        let pat = content_term(COLD_QUERY)?;
        let dropped = evict(&again);
        let t = Instant::now();
        let a = answer(&index, &dir, &pat, &pool);
        let mut line = json!({
            "phase": "cold", "query": COLD_QUERY, "dropped": dropped,
            "index_ms": ms(t.elapsed()), "candidates": a.candidates, "matched": a.matched.len(),
        });
        if opts.scan {
            evict(&again);
            let (took, found) = scan(&app, COLD_QUERY, &dir)?;
            line["scan_ms"] = json!(ms(took));
            line["scan_matched"] = json!(found.len());
        }
        emit(&line);
    }
    Ok(())
}
