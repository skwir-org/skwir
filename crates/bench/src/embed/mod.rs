//! `skwir-bench embed`: which static model finds a file by the meaning of
//! its name (ADR-094, `docs/indexing-and-ai.md`, "Measuring first").
//!
//! A made-up set of names ([`concepts`]): files of a concept named in
//! English, in French or both, with what names carry (years, months,
//! copies, a camera's numbering under a folder that says what it holds),
//! among names that mean nothing a search asks (cameras' files, code,
//! music, downloads). Each concept is asked twice, in English and in
//! French, by a way of saying it no file uses: a paraphrase where its
//! files are of the query's language, a translation where they are all of
//! the other. A file is found when its concept's: hit at 10 (one in the
//! first ten), precision at 10, reciprocal rank of the first.
//!
//! For each model: its load (time, memory), names embedded a second on
//! one thread (each row read by offset, as Skwir reads it, and the matrix
//! held), the bytes of a vector, a search's time over every vector (f32,
//! int8), and what int8 vectors, fewer dimensions and a 1-bit first pass
//! cost in recall. A line for words alone (the name search's way, a word
//! matched whatever its case and accents) says what meaning adds. Counts,
//! sizes and times, never a name of the machine's.

mod concepts;
pub(crate) mod documents;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use rayon::prelude::*;
use serde::Serialize;
use skwir_platform::embed::{Layout, StaticModel, unit};

use concepts::{CONCEPTS, Concept, Kind};

/// What to measure.
pub struct Options {
    /// Names in the set.
    pub names: usize,
    pub seed: u64,
    /// Model folders, each `dir` or `dir@dims` (the first dims kept).
    pub models: Vec<String>,
    /// Where to write the set as JSON (names, queries, what each finds),
    /// for a model measured elsewhere.
    pub dump: Option<PathBuf>,
}

/// A file of the set: its path under the root, and its concept's index
/// where it has one.
pub(crate) struct Named {
    pub(crate) path: String,
    pub(crate) concept: Option<usize>,
}

/// A question of the set.
#[derive(Serialize)]
pub(crate) struct Query {
    pub(crate) text: String,
    concept: usize,
    /// `en` or `fr`.
    lang: &'static str,
    /// Whether the concept's files are named in the query's language too
    /// (a paraphrase), or only in the other (a translation).
    same: bool,
}

pub fn run(opts: &Options) -> Result<()> {
    let (files, langs) = generate(opts.names, opts.seed);
    let chunks: Vec<String> = files.iter().map(|f| chunk_of(&f.path)).collect();
    let queries = queries(&langs);
    eprintln!(
        "{} names, {} of them of {} concepts; {} queries",
        files.len(),
        files.iter().filter(|f| f.concept.is_some()).count(),
        CONCEPTS.len(),
        queries.len()
    );
    let relevant: Vec<usize> = (0..CONCEPTS.len())
        .map(|c| files.iter().filter(|f| f.concept == Some(c)).count())
        .collect();
    if let Some(dump) = &opts.dump {
        #[derive(Serialize)]
        struct Dump<'a> {
            chunks: &'a [String],
            concepts: Vec<Option<usize>>,
            queries: &'a [Query],
        }
        let dump_data = Dump {
            chunks: &chunks,
            concepts: files.iter().map(|f| f.concept).collect(),
            queries: &queries,
        };
        std::fs::write(dump, serde_json::to_vec(&dump_data)?)
            .with_context(|| format!("writing {}", dump.display()))?;
    }
    let concept_of: Vec<Option<usize>> = files.iter().map(|f| f.concept).collect();
    words_alone(&chunks, &concept_of, &queries, &relevant);
    for spec in &opts.models {
        measure(spec, &chunks, &concept_of, &queries, &relevant)
            .with_context(|| format!("measuring {spec}"))?;
    }
    Ok(())
}

/// A deterministic generator (SplitMix64): the same set from one run to
/// the next, on any machine.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// The languages a concept's files are named in.
#[derive(Clone, Copy)]
pub(crate) struct Langs {
    en: bool,
    fr: bool,
}

const MONTHS_EN: &[&str] = &[
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
const MONTHS_FR: &[&str] = &[
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];
const PARENTS: &[&str] = &[
    "Documents",
    "Documents/Admin",
    "Documents/Perso",
    "Downloads",
    "Téléchargements",
    "Desktop",
    "Bureau",
    "Archives",
    "Mes documents/Papiers",
    "Work",
    "Travail",
    "Scans",
    "Inbox",
    "old",
    "tmp",
    "Documents/2021",
    "Documents/A trier",
];

/// The set: `n` names, those of the concepts first, then names that mean
/// nothing asked; and the languages each concept's files are named in.
pub(crate) fn generate(n: usize, seed: u64) -> (Vec<Named>, Vec<Langs>) {
    let mut rng = Rng(seed);
    let mut files = Vec::with_capacity(n);
    let mut langs = Vec::with_capacity(CONCEPTS.len());
    for (i, concept) in CONCEPTS.iter().enumerate() {
        // A third in French alone, a third in English alone, a third both.
        let l = match i % 3 {
            0 => Langs {
                en: false,
                fr: true,
            },
            1 => Langs {
                en: true,
                fr: false,
            },
            _ => Langs { en: true, fr: true },
        };
        langs.push(l);
        concept_files(concept, i, l, &mut rng, &mut files);
    }
    while files.len() < n {
        files.push(Named {
            path: noise(&mut rng),
            concept: None,
        });
    }
    files.truncate(n.max(files.iter().filter(|f| f.concept.is_some()).count()));
    (files, langs)
}

/// The ways a concept's files may be named: all but the last way of each
/// of its languages.
fn file_forms(concept: &Concept, l: Langs) -> Vec<(&'static str, bool)> {
    let mut forms = Vec::new();
    if l.en {
        forms.extend(
            concept.en[..concept.en.len() - 1]
                .iter()
                .map(|f| (*f, false)),
        );
    }
    if l.fr {
        forms.extend(
            concept.fr[..concept.fr.len() - 1]
                .iter()
                .map(|f| (*f, true)),
        );
    }
    forms
}

fn concept_files(concept: &Concept, i: usize, l: Langs, rng: &mut Rng, out: &mut Vec<Named>) {
    let forms = file_forms(concept, l);
    if concept.kind == Kind::Album {
        for _ in 0..3 + rng.below(4) {
            let (form, fr) = *rng.pick(&forms);
            let year = 2008 + rng.below(18);
            let folder = match rng.below(4) {
                0 => format!("{year} {}", styled(form, fr, rng)),
                1 => format!("{year}-{:02} {}", 1 + rng.below(12), styled(form, fr, rng)),
                2 => format!("{} {year}", styled(form, fr, rng)),
                _ => styled(form, fr, rng),
            };
            let root = *rng.pick(&["Pictures", "Images", "Photos", "Pictures/Camera roll"]);
            let start = rng.below(9000);
            for k in 0..15 + rng.below(30) {
                let name = match rng.below(3) {
                    0 => format!("IMG_{:04}.jpg", start + k),
                    1 => format!("DSC{:05}.JPG", start + k),
                    _ => format!(
                        "PXL_{year}0{}1{}_{:06}.jpg",
                        1 + rng.below(9),
                        rng.below(10),
                        start * 7 + k
                    ),
                };
                out.push(Named {
                    path: format!("{root}/{folder}/{name}"),
                    concept: Some(i),
                });
            }
        }
        return;
    }
    for _ in 0..30 + rng.below(60) {
        let (form, fr) = *rng.pick(&forms);
        let mut name = styled(form, fr, rng);
        let sep = if name.contains(' ') {
            " "
        } else if name.contains('-') {
            "-"
        } else {
            "_"
        };
        if rng.chance(55) {
            let year = 2008 + rng.below(18);
            if rng.chance(40) {
                let month = if rng.chance(50) {
                    format!("{:02}", 1 + rng.below(12))
                } else if fr {
                    rng.pick(MONTHS_FR).to_string()
                } else {
                    rng.pick(MONTHS_EN).to_string()
                };
                name = format!("{name}{sep}{month}{sep}{year}");
            } else if rng.chance(50) {
                name = format!("{year}{sep}{name}");
            } else {
                name = format!("{name}{sep}{year}");
            }
        }
        if rng.chance(20) {
            let tail = *rng.pick(&[
                " (1)", " (2)", "_v2", "-final", "_copie", " copy", "_signé", "_signed", "_scan",
            ]);
            name.push_str(tail);
        }
        if rng.chance(15) {
            name = format!("{name}{sep}{}", 100 + rng.below(90_000));
        }
        let ext = *rng.pick(extensions(concept.kind));
        let parent = *rng.pick(PARENTS);
        out.push(Named {
            path: format!("{parent}/{name}.{ext}"),
            concept: Some(i),
        });
    }
}

fn extensions(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Document => &["pdf", "pdf", "pdf", "docx", "odt", "txt", "doc"],
        Kind::Sheet => &["xlsx", "ods", "csv"],
        Kind::Slides => &["pptx", "odp", "pdf"],
        Kind::Picture | Kind::Album => &["jpg", "png", "pdf", "jpeg"],
        Kind::Sound => &["mp3", "m4a", "ogg", "wav"],
        Kind::Video => &["mp4", "mov", "mkv"],
        Kind::Code => &["zip", "tar.gz", "sql", "7z"],
    }
}

/// A way of saying a concept, written as names are: spaces, underscores,
/// dashes or words run together, accents dropped now and then.
fn styled(form: &str, fr: bool, rng: &mut Rng) -> String {
    let form = if fr && rng.chance(40) {
        unaccented(form)
    } else {
        form.to_owned()
    };
    let words: Vec<&str> = form.split_whitespace().collect();
    let cap = |w: &str| {
        let mut c = w.chars();
        c.next()
            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
            .unwrap_or_default()
    };
    match rng.below(6) {
        0 => words.join(" "),
        1 => {
            let mut s = words.join(" ");
            if let Some(first) = words.first() {
                s = cap(first) + &s[first.len()..];
            }
            s
        }
        2 => words.join("_").to_lowercase(),
        3 => words.join("-").to_lowercase(),
        4 => words.iter().map(|w| cap(w)).collect::<String>(),
        _ => words.iter().map(|w| cap(w)).collect::<Vec<_>>().join(" "),
    }
}

/// `s` without the accents of French.
fn unaccented(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' | 'œ' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// A made-up word, of syllables.
fn made_up(rng: &mut Rng) -> String {
    const C: &[&str] = &[
        "b", "d", "f", "g", "k", "l", "m", "n", "p", "r", "s", "t", "v", "z", "ch", "tr",
    ];
    const V: &[&str] = &["a", "e", "i", "o", "u", "ou", "ai"];
    (0..2 + rng.below(2)).fold(String::new(), |mut word, _| {
        word.push_str(rng.pick(C));
        word.push_str(rng.pick(V));
        word
    })
}

/// A name that means nothing a query asks: a camera's, code, music,
/// downloads, data, documents left untitled.
fn noise(rng: &mut Rng) -> String {
    let year = 2008 + rng.below(18);
    match rng.below(10) {
        0 | 1 => format!(
            "DCIM/Camera/IMG_{year}{:02}{:02}_{:06}.jpg",
            1 + rng.below(12),
            1 + rng.below(28),
            rng.below(240_000)
        ),
        2 => format!("Pictures/{year}/DSC{:05}.JPG", rng.below(99_999)),
        3 => {
            const DIRS: &[&str] = &[
                "src",
                "src/core",
                "lib",
                "tests",
                "crates/app/src",
                "node_modules/pkg/dist",
                "scripts",
            ];
            const WORDS: &[&str] = &[
                "parser", "client", "server", "config", "handler", "model", "view", "widget",
                "helpers", "utils", "index", "main", "mod", "lib", "types",
            ];
            const EXT: &[&str] = &["rs", "py", "js", "ts", "go", "c", "h", "json", "toml"];
            format!(
                "Projects/{}/{}/{}_{}.{}",
                made_up(rng),
                rng.pick(DIRS),
                rng.pick(WORDS),
                made_up(rng),
                rng.pick(EXT)
            )
        }
        4 => format!(
            "Music/{} {}/{}/{:02} - {} {}.{}",
            cap(&made_up(rng)),
            cap(&made_up(rng)),
            cap(&made_up(rng)),
            1 + rng.below(14),
            cap(&made_up(rng)),
            made_up(rng),
            rng.pick(&["flac", "mp3", "ogg"])
        ),
        5 => format!(
            "{}/{}",
            rng.pick(&["Downloads", "Téléchargements"]),
            match rng.below(5) {
                0 => format!("setup-{}-x64.exe", made_up(rng)),
                1 => format!(
                    "{}-{}.{}.{}.tar.gz",
                    made_up(rng),
                    rng.below(5),
                    rng.below(30),
                    rng.below(10)
                ),
                2 => format!("archive ({}).zip", rng.below(20)),
                3 => format!("file-{}.tmp", rng.below(999_999)),
                _ => format!("{}_{}.iso", made_up(rng), year),
            }
        ),
        6 => format!(
            "{}/{}",
            rng.pick(PARENTS),
            match rng.below(6) {
                0 => format!("Document ({}).docx", rng.below(30)),
                1 => format!("Untitled {}.odt", rng.below(30)),
                2 => format!("scan{:04}.pdf", rng.below(9999)),
                3 => format!("doc{}.pdf", rng.below(999_999)),
                4 => format!("Nouveau document {}.txt", rng.below(30)),
                _ => format!("new {}.txt", rng.below(30)),
            }
        ),
        7 => format!(
            "Books/{} {}.{}",
            cap(&made_up(rng)),
            made_up(rng),
            rng.pick(&["epub", "mobi", "pdf"])
        ),
        8 => format!(
            "Data/{}_{year}_{:02}.{}",
            made_up(rng),
            1 + rng.below(12),
            rng.pick(&["csv", "json", "parquet", "log"])
        ),
        _ => format!(
            "Videos/{}/{}_{:04}.{}",
            year,
            rng.pick(&["VID", "MVI", "GOPR"]),
            rng.below(9999),
            rng.pick(&["mp4", "MOV"])
        ),
    }
}

fn cap(w: &str) -> String {
    let mut c = w.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// What is embedded of a file: the `semantic` plugin's chunk of its
/// path (ADR-094, 2), so what is measured is what the plugin embeds.
pub fn chunk_of(path: &str) -> String {
    skwir_plugin_semantic::chunk::of_path(std::path::Path::new(path))
}

pub(crate) fn queries(langs: &[Langs]) -> Vec<Query> {
    let mut out = Vec::new();
    for (i, (concept, l)) in CONCEPTS.iter().zip(langs).enumerate() {
        out.push(Query {
            text: (*concept.en.last().unwrap_or(&"")).to_owned(),
            concept: i,
            lang: "en",
            same: l.en,
        });
        out.push(Query {
            text: (*concept.fr.last().unwrap_or(&"")).to_owned(),
            concept: i,
            lang: "fr",
            same: l.fr,
        });
    }
    out
}

/// What a set of rankings scored, by kind of query.
#[derive(Default, Serialize, Clone, Copy)]
struct Score {
    queries: usize,
    hit10: f64,
    p10: f64,
    mrr: f64,
}

#[derive(Default, Serialize)]
struct Scores {
    paraphrase: Score,
    translation: Score,
    all: Score,
}

impl Scores {
    /// Scores `top` (each query's first ten, best first).
    fn of(
        top: &[Vec<usize>],
        concept_of: &[Option<usize>],
        queries: &[Query],
        relevant: &[usize],
    ) -> Self {
        let mut s = Scores::default();
        for (q, top) in queries.iter().zip(top) {
            let found: Vec<bool> = top
                .iter()
                .map(|&i| concept_of[i] == Some(q.concept))
                .collect();
            let hit = f64::from(u8::from(found.iter().any(|f| *f)));
            let wanted = relevant[q.concept].clamp(1, 10);
            #[allow(clippy::cast_precision_loss)]
            let p = found.iter().filter(|f| **f).count() as f64 / wanted as f64;
            #[allow(clippy::cast_precision_loss)]
            let rr = found
                .iter()
                .position(|f| *f)
                .map_or(0.0, |r| 1.0 / (r + 1) as f64);
            for score in [
                &mut s.all,
                if q.same {
                    &mut s.paraphrase
                } else {
                    &mut s.translation
                },
            ] {
                score.queries += 1;
                score.hit10 += hit;
                score.p10 += p;
                score.mrr += rr;
            }
        }
        for score in [&mut s.paraphrase, &mut s.translation, &mut s.all] {
            #[allow(clippy::cast_precision_loss)]
            let n = score.queries.max(1) as f64;
            score.hit10 = round3(score.hit10 / n);
            score.p10 = round3(score.p10 / n);
            score.mrr = round3(score.mrr / n);
        }
        s
    }
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

/// The words of a text as the name search matches them: lowercased,
/// accents dropped.
fn plain_words(s: &str) -> Vec<String> {
    unaccented(&s.to_lowercase())
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Words alone: each name scored by the query's words it holds, a rare
/// word counting more (IDF), as a search by words would rank them.
fn words_alone(
    chunks: &[String],
    concept_of: &[Option<usize>],
    queries: &[Query],
    relevant: &[usize],
) {
    let words: Vec<HashSet<String>> = chunks
        .iter()
        .map(|c| plain_words(c).into_iter().collect())
        .collect();
    let mut df: HashMap<&str, usize> = HashMap::new();
    for w in &words {
        for word in w {
            *df.entry(word.as_str()).or_default() += 1;
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let n = chunks.len() as f64;
    let top: Vec<Vec<usize>> = queries
        .iter()
        .map(|q| {
            let qw = plain_words(&q.text);
            let scores: Vec<f32> = words
                .iter()
                .map(|w| {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                    qw.iter()
                        .filter(|word| w.contains(*word))
                        .map(|word| {
                            (n / (1 + df.get(word.as_str()).copied().unwrap_or(0)) as f64).ln()
                                as f32
                        })
                        .sum()
                })
                .collect();
            top_k(&scores, 10)
        })
        .collect();
    let scores = Scores::of(&top, concept_of, queries, relevant);
    let line = serde_json::json!({"model": "words alone", "scores": scores});
    println!("{line}");
}

/// The indices of the `k` best of `scores`, best first; a score of zero
/// (nothing in common) is never among them.
fn top_k(scores: &[f32], k: usize) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..scores.len()).filter(|&i| scores[i] > 0.0).collect();
    if idx.len() > k {
        idx.select_nth_unstable_by(k - 1, |&a, &b| scores[b].total_cmp(&scores[a]));
        idx.truncate(k);
    }
    idx.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
    idx
}

/// A model of `spec` (`dir` or `dir@dims`) opened as its folder says: a
/// pack's (`model.toml`, `skwir_platform::packs`), model2vec's
/// (`config.json`) or sentence-transformers' (`0_StaticEmbedding/`).
fn open(spec: &str) -> Result<(StaticModel, String)> {
    let (dir, dims) = match spec.rsplit_once('@') {
        Some((dir, dims)) => (dir, Some(dims.parse::<usize>()?)),
        None => (spec, None),
    };
    let dir = Path::new(dir);
    let name = format!(
        "{}{}",
        dir.file_name().unwrap_or_default().to_string_lossy(),
        dims.map(|d| format!("@{d}")).unwrap_or_default()
    );
    let st = dir.join("0_StaticEmbedding");
    let layout = if dir.join(skwir_platform::packs::MANIFEST).is_file() {
        let id = dir.file_name().unwrap_or_default().to_string_lossy();
        let pack =
            skwir_platform::packs::find_in(&[dir.parent().unwrap_or(dir).to_owned()], None, &id)
                .context("not a whole pack")?;
        let layout = pack.static_layout().context("not a static model")?;
        Layout {
            dims: dims.or(layout.dims),
            ..layout
        }
    } else if st.is_dir() {
        Layout {
            tokenizer: st.join("tokenizer.json"),
            matrix: st.join("model.safetensors"),
            tensor: "embedding.weight".to_owned(),
            scales: None,
            normalize: true,
            dims,
        }
    } else {
        let config: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("config.json"))?)?;
        Layout {
            tokenizer: dir.join("tokenizer.json"),
            matrix: dir.join("model.safetensors"),
            tensor: "embeddings".to_owned(),
            scales: None,
            normalize: config
                .get("normalize")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true),
            dims,
        }
    };
    Ok((StaticModel::open(&layout)?, name))
}

/// The resident memory of this process, in MiB (`/proc/self/statm`).
fn resident_mib() -> f64 {
    let pages = std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| {
            s.split_whitespace()
                .nth(1)
                .and_then(|p| p.parse::<u64>().ok())
        })
        .unwrap_or(0);
    #[allow(clippy::cast_precision_loss)]
    let mib = (pages * 4096) as f64 / f64::from(1 << 20);
    (mib * 10.0).round() / 10.0
}

fn ms(since: Instant) -> f64 {
    (since.elapsed().as_secs_f64() * 1e4).round() / 10.0
}

/// The int8 form of a unit vector: each value over the largest's
/// magnitude, times 127, and that scale.
fn quantized(v: &[f32]) -> (Vec<i8>, f32) {
    let max = v.iter().fold(0f32, |m, x| m.max(x.abs()));
    if max == 0.0 {
        return (vec![0; v.len()], 0.0);
    }
    let scale = max / 127.0;
    #[allow(clippy::cast_possible_truncation)]
    let q = v.iter().map(|x| (x / scale).round() as i8).collect();
    (q, scale)
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn dot_i8(a: &[i8], b: &[i8]) -> i32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| i32::from(*x) * i32::from(*y))
        .sum()
}

/// The sign bits of `v`, 64 dimensions a word.
fn bits(v: &[f32]) -> Vec<u64> {
    v.chunks(64)
        .map(|c| {
            c.iter()
                .enumerate()
                .fold(0u64, |w, (i, x)| w | (u64::from(*x > 0.0) << i))
        })
        .collect()
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(f64::total_cmp);
    xs.get(xs.len() / 2).copied().unwrap_or(0.0)
}

fn measure(
    spec: &str,
    chunks: &[String],
    concept_of: &[Option<usize>],
    queries: &[Query],
    relevant: &[usize],
) -> Result<()> {
    let before = resident_mib();
    let started = Instant::now();
    let (mut model, name) = open(spec)?;
    let load_ms = ms(started);
    let load_mib = resident_mib() - before;
    let dims = model.dims();
    // Names a second on one thread, each row read by offset.
    let sample = &chunks[..chunks.len().min(5_000)];
    let started = Instant::now();
    for c in sample {
        model.embed(c)?;
    }
    #[allow(clippy::cast_precision_loss)]
    let by_offset = (sample.len() as f64 / started.elapsed().as_secs_f64()).round();
    model.hold()?;
    let held_mib = resident_mib() - before;
    let started = Instant::now();
    for c in sample {
        model.embed(c)?;
    }
    #[allow(clippy::cast_precision_loss)]
    let held = (sample.len() as f64 / started.elapsed().as_secs_f64()).round();
    let tokens: f64 = {
        let n: usize = sample
            .iter()
            .map(|c| model.token_ids(c).map_or(0, |t| t.len()))
            .sum();
        #[allow(clippy::cast_precision_loss)]
        let mean = n as f64 / sample.len().max(1) as f64;
        (mean * 10.0).round() / 10.0
    };
    // Every name's vector, of length 1 (none: zeros, found by nothing).
    let vectors: Vec<Vec<f32>> = chunks
        .par_iter()
        .map(|c| {
            let mut v = model
                .embed(c)
                .ok()
                .flatten()
                .unwrap_or_else(|| vec![0.0; dims]);
            unit(&mut v);
            v
        })
        .collect();
    let empty = vectors
        .iter()
        .filter(|v| v.iter().all(|x| *x == 0.0))
        .count();
    let qv: Vec<Vec<f32>> = queries
        .iter()
        .map(|q| {
            let mut v = model
                .embed(&q.text)
                .ok()
                .flatten()
                .unwrap_or_else(|| vec![0.0; dims]);
            unit(&mut v);
            v
        })
        .collect();
    // f32, exact.
    let mut times = Vec::new();
    let top: Vec<Vec<usize>> = qv
        .iter()
        .map(|q| {
            let started = Instant::now();
            let scores: Vec<f32> = vectors.iter().map(|v| dot(q, v)).collect();
            let t = top_k(&scores, 10);
            times.push(ms(started));
            t
        })
        .collect();
    let f32_scores = Scores::of(&top, concept_of, queries, relevant);
    let f32_ms = median(times);
    // int8, a scale a vector.
    let q8: Vec<(Vec<i8>, f32)> = vectors.iter().map(|v| quantized(v)).collect();
    let mut times = Vec::new();
    let top: Vec<Vec<usize>> = qv
        .iter()
        .map(|q| {
            let (qq, qs) = quantized(q);
            let started = Instant::now();
            #[allow(clippy::cast_precision_loss)]
            let scores: Vec<f32> = q8
                .iter()
                .map(|(v, s)| dot_i8(&qq, v) as f32 * s * qs)
                .collect();
            let t = top_k(&scores, 10);
            times.push(ms(started));
            t
        })
        .collect();
    let int8_scores = Scores::of(&top, concept_of, queries, relevant);
    let int8_ms = median(times);
    // A 1-bit first pass (Hamming distance), its best 1,000 ranked again
    // by int8.
    let b: Vec<Vec<u64>> = vectors.iter().map(|v| bits(v)).collect();
    let mut times = Vec::new();
    let top: Vec<Vec<usize>> = qv
        .iter()
        .map(|q| {
            let qb = bits(q);
            let (qq, qs) = quantized(q);
            let started = Instant::now();
            #[allow(clippy::cast_precision_loss)]
            let near: Vec<f32> = b
                .iter()
                .zip(&vectors)
                .map(|(v, full)| {
                    if full.iter().all(|x| *x == 0.0) {
                        return 0.0;
                    }
                    (dims as u32 + 1
                        - v.iter()
                            .zip(&qb)
                            .map(|(x, y)| (x ^ y).count_ones())
                            .sum::<u32>()) as f32
                })
                .collect();
            let first = top_k(&near, 1000);
            #[allow(clippy::cast_precision_loss)]
            let mut scores: Vec<(usize, f32)> = first
                .iter()
                .map(|&i| (i, dot_i8(&qq, &q8[i].0) as f32 * q8[i].1 * qs))
                .collect();
            scores.sort_by(|a, b| b.1.total_cmp(&a.1));
            times.push(ms(started));
            scores
                .into_iter()
                .filter(|s| s.1 > 0.0)
                .take(10)
                .map(|s| s.0)
                .collect()
        })
        .collect();
    let bit_scores = Scores::of(&top, concept_of, queries, relevant);
    let bit_ms = median(times);
    // Half the dimensions, where the first ones carry the most (a
    // Matryoshka model's, or one made by PCA): kept and made of length 1.
    let half = dims / 2;
    let halved = |v: &[f32]| {
        let mut h = v[..half].to_vec();
        unit(&mut h);
        h
    };
    let hv: Vec<Vec<f32>> = vectors.iter().map(|v| halved(v)).collect();
    let top: Vec<Vec<usize>> = qv
        .iter()
        .map(|q| {
            let q = halved(q);
            let scores: Vec<f32> = hv.iter().map(|v| dot(&q, v)).collect();
            top_k(&scores, 10)
        })
        .collect();
    let half_scores = Scores::of(&top, concept_of, queries, relevant);
    let line = serde_json::json!({
        "model": name,
        "dims": dims,
        "tokens": model.tokens(),
        "load_ms": load_ms,
        "load_mib": (load_mib * 10.0).round() / 10.0,
        "held_mib": (held_mib * 10.0).round() / 10.0,
        "tokens_a_name": tokens,
        "names_a_second_by_offset": by_offset,
        "names_a_second_held": held,
        "names_without_vector": empty,
        "vector_bytes_int8": dims + 4,
        "search_ms_f32": f32_ms,
        "search_ms_int8": int8_ms,
        "search_ms_bits_then_int8": bit_ms,
        "names": chunks.len(),
        "f32": f32_scores,
        "int8": int8_scores,
        "bits_then_int8": bit_scores,
        "half_dims": half_scores,
    });
    println!("{line}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The set is the same from one run to the next, every concept has
    /// files, and no query is a way its files are named.
    #[test]
    fn the_set_is_the_same_each_run_and_queries_name_no_file() {
        let (a, langs) = generate(20_000, 7);
        let (b, _) = generate(20_000, 7);
        assert_eq!(a.len(), 20_000);
        assert!(a.iter().zip(&b).all(|(x, y)| x.path == y.path));
        for c in 0..CONCEPTS.len() {
            assert!(a.iter().any(|f| f.concept == Some(c)), "concept {c}");
        }
        for q in queries(&langs) {
            let forms = file_forms(&CONCEPTS[q.concept], langs[q.concept]);
            assert!(!forms.iter().any(|(f, _)| *f == q.text), "{}", q.text);
        }
    }
}
