//! What a search by meaning costs (ADR-094, step D's "done when"),
//! measured with the model pack the `semantic` plugin offers, the real
//! one: fetched once from Skwir's release into `bench-data/models/` by the
//! plugin's own fetch (each file checked against its pinned size and hash
//! as it comes), found there after and checked again at each run. Where
//! Skwir's release cannot be read, nothing is measured: its authors'
//! original is never fetched for the bench.
//!
//! The names are the embed bench's made-up set (`embed::generate`: files
//! of its concepts named in English, French or both, among names that mean
//! nothing asked), 100,000 of them, each made a vector as the plugin makes
//! one (`chunk::of_path`, then `model::vector_of`) and kept as it keeps
//! them (`vectors::Shape`: int8, the model's columns), each under one of a
//! hundred folders (`f00/` to `f99/`, a thousandth of them each).
//!
//! - `static_embed_us`: a tenth of the names (every tenth) made vectors on
//!   one thread, as the plugin's index makes them.
//! - `vector_merge_us` (reported): the 100,000 rows written as
//!   `MERGE_WIDTH` segments, each of every eighth row (each holding names
//!   of every folder, as rows added at different times do), 64 rows an add
//!   as the harvest hands them, then merged into one (`Store::merge`): the
//!   merge alone.
//! - `vector_search_us`: a search by meaning of the merged rows: a question
//!   made a vector and the `MEANING_LIMIT` best rows asked below the root,
//!   in a job of a pool as Skwir asks it (its slices shared with the
//!   pool's idle workers), warm. The questions are the embed bench's
//!   paraphrases and translations, one a run.
//! - `vector_search_below_us` (reported): the same below one folder, a
//!   hundredth of the rows.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail, ensure};
use rayon::prelude::*;
use skwir_core::cancel::CancelToken;
use skwir_core::scheduler::{Priority, Scheduler};
use skwir_platform::packs::{self, Fetched, Pack, Source};
use skwir_plugin_query::provider::MEANING_LIMIT;
use skwir_plugin_semantic::model::{Embed, Model, vector_of};
use skwir_plugin_semantic::store::{MERGE_WIDTH, Store};
use skwir_plugin_semantic::{Shape, chunk};

use crate::measure::Stat;

/// The rows searched.
const ROWS: usize = 100_000;
/// The names `static_embed_us` makes vectors of: every tenth.
const EMBEDDED: usize = 10_000;
/// The folders the rows are under, each holding a hundredth of them.
const FOLDERS: usize = 100;
/// The rows the harvest hands an index at once.
const BATCH: usize = 64;
/// The embed bench's set, by its default seed.
const SEED: u64 = 1;

/// The metrics, in the order [`budgets`] answers them.
pub const METRICS: [&str; 4] = [
    "static_embed_us",
    "vector_search_us",
    "vector_merge_us",
    "vector_search_below_us",
];

/// The measurements `want` names, in the order of [`METRICS`]: none for
/// what is not wanted, nor any where the pack could not be had (said on
/// the error output, which a budget then fails as not measured).
pub fn budgets(root: &Path, runs: usize, want: impl Fn(&str) -> bool) -> [Stat; 4] {
    if !METRICS.iter().any(|metric| want(metric)) {
        return [Stat::NONE, Stat::NONE, Stat::NONE, Stat::NONE];
    }
    match measured(root, runs, &want) {
        Ok(stats) => stats,
        Err(error) => {
            eprintln!("bench: a search by meaning: {error:#}");
            [Stat::NONE, Stat::NONE, Stat::NONE, Stat::NONE]
        }
    }
}

fn measured(root: &Path, runs: usize, want: &dyn Fn(&str) -> bool) -> Result<[Stat; 4]> {
    let pack = pack(&root.join("models"))?;
    let model = Arc::new(Model::of_pack(&pack).context("the pack offered is no static model's")?);
    let embed = model.embedder()?;
    let shape = Shape::of(&pack.fingerprint(), pack.manifest.dimension);
    let (names, questions) = set();
    ensure!(
        names.len() >= ROWS,
        "{} names made, {ROWS} wanted",
        names.len()
    );
    let names = &names[..ROWS];

    let static_embed = if want(METRICS[0]) {
        let sample: Vec<&Path> = names
            .iter()
            .step_by(ROWS / EMBEDDED)
            .map(Path::new)
            .collect();
        embedded(&*embed, &sample, runs)?
    } else {
        Stat::NONE
    };
    if !METRICS[1..].iter().any(|metric| want(metric)) {
        return Ok([static_embed, Stat::NONE, Stat::NONE, Stat::NONE]);
    }

    let rows = rows(&*embed, names)?;
    let scratch = tempfile::Builder::new()
        .prefix("meaning-")
        .tempdir_in(root)?;
    let mut merges = Vec::new();
    let mut store = None;
    // Each merge of segments written anew; the last one's rows searched.
    let merges_made = if want(METRICS[2]) { runs } else { 1 };
    for run in 0..merges_made {
        let dir = scratch.path().join(format!("store-{run}"));
        let (made, took) = merged(&dir, &shape, &rows)?;
        merges.push(took);
        if let Some((before, dir)) = store.replace((made, dir)) {
            drop(before);
            std::fs::remove_dir_all(&dir)?;
        }
    }
    let (store, _) = store.context("no store written")?;
    let store = Arc::new(store);
    let pool = Scheduler::new(0);
    let vector_search = if want(METRICS[1]) {
        searched(&pool, &store, &embed, &questions, Path::new(""), runs)?
    } else {
        Stat::NONE
    };
    let vector_merge = if want(METRICS[2]) {
        Stat::of(merges)
    } else {
        Stat::NONE
    };
    let vector_search_below = if want(METRICS[3]) {
        let below = PathBuf::from(folder(ROWS / 2));
        searched(&pool, &store, &embed, &questions, &below, runs)?
    } else {
        Stat::NONE
    };
    Ok([
        static_embed,
        vector_search,
        vector_merge,
        vector_search_below,
    ])
}

/// The pack the plugin offers, in `dir`: the one there where it is whole
/// and the one offered (its files' hashes the offer's), or fetched there
/// first from Skwir's release, as the plugin fetches it. A fetch that falls
/// back to its authors' original is cancelled and fails.
pub(crate) fn pack(dir: &Path) -> Result<Pack> {
    let offer = skwir_plugin_semantic::pack::offered();
    let cancel = CancelToken::new();
    if let Some(found) = packs::find_in(&[dir.to_owned()], None, &offer.id) {
        let offered = found.manifest.files.len() == offer.files.len()
            && found
                .manifest
                .files
                .iter()
                .zip(&offer.files)
                .all(|(a, b)| a.path == b.path && a.size == b.size && a.sha256 == b.sha256);
        if offered && packs::verify(&found, &cancel).is_ok() {
            return Ok(found);
        }
        eprintln!(
            "bench: the model pack kept is not the one offered, or is damaged: fetched again"
        );
    }
    std::fs::create_dir_all(dir)?;
    let bytes: u64 = offer.files.iter().map(|file| file.size).sum();
    eprintln!(
        "bench: fetching the model pack {} from Skwir's release, once ({} MB)",
        offer.id,
        bytes / 1_000_000
    );
    let fell_back = Mutex::new(None::<String>);
    let progress = |fetched: &Fetched| {
        if let Some(why) = &fetched.fell_back {
            fell_back
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_or_insert_with(|| why.english());
            cancel.cancel();
        }
    };
    let fetched =
        skwir_plugin_semantic::fetch::from_servers(dir, Source::Offered, &cancel, &progress);
    let again =
        "run it again online; `just models-check --fetch skwir` tries the same download alone";
    if let Some(why) = fell_back
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
    {
        bail!(
            "the model pack could not be fetched from Skwir's release ({why}), and its original is not fetched for the bench: {again}"
        );
    }
    fetched.with_context(|| {
        format!(
            "the model pack is not kept with the bench's data, and could not be fetched: {again}"
        )
    })
}

/// The embed bench's names, distinct, each once, and its questions.
fn set() -> (Vec<String>, Vec<String>) {
    // A tenth more than is needed: a name may be made twice.
    let (files, langs) = crate::embed::generate(ROWS + ROWS / 10, SEED);
    let mut seen = HashSet::with_capacity(files.len());
    let names = files
        .into_iter()
        .map(|file| file.path)
        .filter(|path| seen.insert(path.clone()))
        .collect();
    let questions = crate::embed::queries(&langs)
        .into_iter()
        .map(|query| query.text)
        .collect();
    (names, questions)
}

/// The folder the `i`th row is under.
fn folder(i: usize) -> String {
    format!("f{:02}", i * FOLDERS / ROWS)
}

/// The time `sample` takes to be made vectors on this thread, as the
/// plugin's index makes them, at each of `runs`.
fn embedded(embed: &dyn Embed, sample: &[&Path], runs: usize) -> Result<Stat> {
    let mut took = Vec::with_capacity(runs);
    for _ in 0..runs {
        let t = Instant::now();
        let mut made = 0;
        for path in sample {
            if let Some(vector) = vector_of(embed, &chunk::of_path(path), path)? {
                std::hint::black_box(vector);
                made += 1;
            }
        }
        took.push(t.elapsed());
        ensure!(
            made == sample.len(),
            "{made} of {} names made vectors",
            sample.len()
        );
    }
    Ok(Stat::of(took))
}

/// The rows of `names`, each made a vector of its own name (on every
/// thread: not measured) and kept under its folder, in the order they are
/// written: every [`MERGE_WIDTH`]th row a segment, one after another.
fn rows(embed: &dyn Embed, names: &[String]) -> Result<Vec<(PathBuf, Vec<f32>)>> {
    let vectors = names
        .par_iter()
        .map(|name| {
            let path = Path::new(name);
            vector_of(embed, &chunk::of_path(path), path)?
                .with_context(|| format!("no vector made of the made-up name {name:?}"))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut rows: Vec<(usize, PathBuf, Vec<f32>)> = vectors
        .into_iter()
        .zip(names)
        .enumerate()
        .map(|(i, (vector, name))| (i, Path::new(&folder(i)).join(name), vector))
        .collect();
    rows.sort_by_key(|(i, ..)| (i % MERGE_WIDTH, *i));
    Ok(rows
        .into_iter()
        .map(|(_, path, vector)| (path, vector))
        .collect())
}

/// `rows` written in `dir` as [`MERGE_WIDTH`] segments, then merged into
/// one: the store, and the time the merge alone took.
fn merged(dir: &Path, shape: &Shape, rows: &[(PathBuf, Vec<f32>)]) -> Result<(Store, Duration)> {
    let mut store = Store::open(dir, &shape.print, shape.dims, shape.kind)?;
    for segment in rows.chunks(rows.len().div_ceil(MERGE_WIDTH)) {
        for batch in segment.chunks(BATCH) {
            store.add(batch)?;
        }
        store.flush()?;
    }
    ensure!(
        store.segments() == MERGE_WIDTH && store.merge_due(),
        "{} segments written, a merge due: {}",
        store.segments(),
        store.merge_due()
    );
    let cancel = CancelToken::new();
    let t = Instant::now();
    let merged = store.merge(&cancel)?;
    let took = t.elapsed();
    ensure!(
        merged && store.segments() == 1 && store.len() == rows.len() as u64,
        "merged into {} segments of {} rows",
        store.segments(),
        store.len()
    );
    Ok((store, took))
}

/// The time of a search by meaning below `below` (the root where empty),
/// at each of `runs`, after one that warms it (and checks what it reads).
fn searched(
    pool: &Scheduler,
    store: &Arc<Store>,
    embed: &Arc<dyn Embed>,
    questions: &[String],
    below: &Path,
    runs: usize,
) -> Result<Stat> {
    ensure!(!questions.is_empty(), "no question");
    ask(pool, store, embed, &questions[0], below)?;
    let mut took = Vec::with_capacity(runs);
    for run in 0..runs {
        let (found, time) = ask(pool, store, embed, &questions[run % questions.len()], below)?;
        ensure!(
            found == MEANING_LIMIT,
            "{found} rows found, {MEANING_LIMIT} asked"
        );
        took.push(time);
    }
    Ok(Stat::of(took))
}

/// How many rows a search by meaning of `question` below `below` found,
/// and the time it took: asked in a job of `pool`, as Skwir asks it, the
/// question made a vector there.
fn ask(
    pool: &Scheduler,
    store: &Arc<Store>,
    embed: &Arc<dyn Embed>,
    question: &str,
    below: &Path,
) -> Result<(usize, Duration)> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (store, embed) = (Arc::clone(store), Arc::clone(embed));
    let (question, below) = (question.to_owned(), below.to_owned());
    pool.spawn(Priority::Visible, "bench", CancelToken::new(), move || {
        let cancel = CancelToken::new();
        let t = Instant::now();
        let found = embed
            .embed(&question)
            .and_then(|query| query.context("a question the model knows nothing of"))
            .and_then(|query| store.search_below(&query, MEANING_LIMIT, &below, &cancel));
        let took = t.elapsed();
        drop(store);
        let _ = tx.send(
            found
                .map(|found| (found.len(), took))
                .map_err(|error| format!("{error:#}")),
        );
    });
    rx.recv()?.map_err(|error| anyhow!(error))
}
