//! `skwir-bench vectors`: what an exact search of names by meaning costs
//! (ADR-094, `skwir_plugin_semantic::store`), measured on made-up vectors
//! so that the room, the time and the memory of each choice are known
//! before one is made: `f32` or `int8` rows, and a 1-bit prefilter.
//!
//! For each count of rows and dimension, in a scratch folder under
//! `--root` (removed after each case):
//!
//! - a store of each kind is written as the harvest would hand it rows,
//!   64 at a time, flushed every `--flush-every` rows (the harvest's
//!   checkpoint) and merged when due: rows a second, bytes on the disk and
//!   bytes written (merges included);
//! - searched warm (`--queries`, after one that warms the page cache and
//!   checks the vectors' hash), and cold, its files dropped from the page
//!   cache first (`fadvise`): the first search of a store opened anew,
//!   which checks what it reads, then searches of the store kept open;
//!   each search by one thread (asked outside any job, it reads every
//!   slice alone) and asked from a job of a pool of `--workers` (Skwir's
//!   count where 0), its slices shared with the idle workers; `int8` rows
//!   by the store's own code (AVX2 where the processor has it) and by the
//!   portable code; every answer checked alike to the bit; with
//!   `--slice-blocks`, warm
//!   searches by slices of each count of blocks given; the process's peak
//!   resident memory over the searches;
//! - the `int8` answers' recall against the `f32` ones;
//! - a 1-bit prefilter, here alone: each vector's signs in a file of their
//!   own, scanned by the bits that differ from the query's, the best
//!   `--candidates` scored again from the `f32` rows of a plain file, read
//!   by offset; its time and its recall against the exact answers;
//! - the plain file of `f32` rows scanned exactly by one thread and by
//!   `--threads`, each a part of the rows.
//!
//! Vectors are made-up unit vectors (seeded, the same at each run), names
//! `dir-<n>/file-<i>.txt`. Their scores are as close to one another as
//! random directions are, closer than a model's for names: the recalls
//! here are a lower bound (`skwir-bench embed` measures a model's).
//! Prints a JSON line a measurement, never a path.

use std::collections::BinaryHeap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde_json::json;
use skwir_core::CancelToken;
use skwir_core::scheduler::{Priority, Scheduler};
use skwir_plugin_semantic::store::{Kind, Store};

/// What to measure.
pub struct Options {
    pub root: PathBuf,
    pub rows: Vec<usize>,
    pub dims: Vec<usize>,
    pub queries: usize,
    pub cold: usize,
    pub k: usize,
    pub flush_every: usize,
    pub candidates: usize,
    pub threads: usize,
    pub seed: u64,
    pub int8: bool,
    pub prefilter: bool,
    /// Segments of a tier merged into one, where not the store's own.
    pub merge_width: Option<usize>,
    /// Write the stores, and search nothing.
    pub write_only: bool,
    /// The pool's workers that share a search (0: Skwir's own count).
    pub workers: usize,
    /// Blocks a slice of a search, each measured (0: a segment a slice);
    /// none measured where empty.
    pub slice_blocks: Vec<usize>,
}

/// A model's fingerprint, made up.
const PRINT: &str = "bench0123456789a";
/// Rows the harvest hands at once.
const BATCH: usize = 64;
/// What a scan reads at once, as the store does.
const BLOCK: usize = 1 << 20;
/// Above this load, a case waits for the machine to quieten, a while.
const BUSY: f64 = 12.0;

pub fn run(opts: &Options) -> Result<()> {
    std::fs::create_dir_all(&opts.root)?;
    for &dims in &opts.dims {
        for &rows in &opts.rows {
            case(opts, rows, dims)?;
        }
    }
    Ok(())
}

/// The exact answers of the `f32` store: each query's rows, by number.
type Answers = Vec<Vec<usize>>;

fn case(opts: &Options, rows: usize, dims: usize) -> Result<()> {
    let queries: Vec<Vec<f32>> = (0..opts.queries)
        .map(|q| vector(opts.seed ^ 0x5EED_0000, q as u64, dims))
        .collect();
    let exact = store_case(opts, rows, dims, Kind::F32, &queries, None)?;
    if opts.int8 {
        store_case(opts, rows, dims, Kind::Int8, &queries, Some(&exact))?;
    }
    if opts.prefilter && !opts.write_only {
        flat_case(opts, rows, dims, &queries, &exact)?;
    }
    Ok(())
}

/// Write, search and drop a store of `kind`: its answers.
fn store_case(
    opts: &Options,
    rows: usize,
    dims: usize,
    kind: Kind,
    queries: &[Vec<f32>],
    exact: Option<&Answers>,
) -> Result<Answers> {
    let scratch = tempfile::Builder::new()
        .prefix("vectors-")
        .tempdir_in(&opts.root)?;
    let dir = scratch.path().join("store");
    let kind_name = match kind {
        Kind::F32 => "f32",
        Kind::Int8 => "int8",
    };
    eprintln!("vectors: {rows} rows of {dims} as {kind_name}: writing");
    let load_write = quiet();
    let rss_write = status_kb("VmRSS:");
    reset_peak();
    let built = build(&dir, kind, rows, dims, opts)?;
    let peak_write = status_kb("VmHWM:");
    let write = json!({
        "load": load_write,
        "rows_per_s": (rows as f64 / built.time().as_secs_f64()).round(),
        "add_s": secs(built.add),
        "flush_s": secs(built.flush),
        "merge_s": secs(built.merge),
        "merge_width": opts.merge_width.unwrap_or(skwir_plugin_semantic::store::MERGE_WIDTH),
        "merges": built.merges,
        "flushes": built.flushes,
        "bytes": built.bytes,
        "bytes_a_row": (built.bytes as f64 / rows as f64 * 10.0).round() / 10.0,
        "written": built.written,
        "written_over_bytes": (built.written as f64 / built.bytes as f64 * 100.0).round() / 100.0,
        "segments": built.segments,
        "rss_before_kb": rss_write,
        "peak_kb": peak_write,
    });
    if opts.write_only {
        println!(
            "{}",
            json!({ "case": "store", "rows": rows, "dims": dims, "kind": kind_name, "write": write })
        );
        return Ok(Vec::new());
    }
    let cancel = CancelToken::new();
    let pool = Scheduler::new(opts.workers);
    let k = opts.k;
    let open = |portable: bool| -> Result<Arc<Store>> {
        let mut store = Store::open(&dir, PRINT, dims, kind)?;
        store.portable(portable);
        Ok(Arc::new(store))
    };
    // The code that scores the rows, the store's own; beside it, for `int8`
    // rows where the processor has AVX2, the portable code.
    let kernels: Vec<bool> = if open(false)?.kernel() == "portable" {
        vec![false]
    } else {
        vec![false, true]
    };

    eprintln!("vectors: searching warm");
    let load_warm = quiet();
    let t = Instant::now();
    let mut stores = vec![open(kernels[0])?];
    let open_warm = t.elapsed();
    for &portable in &kernels[1..] {
        stores.push(open(portable)?);
    }
    let names: Vec<&'static str> = stores.iter().map(|s| s.kernel()).collect();
    anyhow::ensure!(
        stores.iter().all(|s| s.holds() && s.len() == rows as u64),
        "the store lost rows"
    );
    let rss_before = status_kb("VmRSS:");
    reset_peak();
    // The first of each reads the page cache's copy and checks the
    // vectors' hashes.
    let mut first_warm = Vec::new();
    for store in &stores {
        first_warm.push(ask(None, store, &queries[0], k, &cancel)?.1);
    }
    // Each kernel's times by one thread and by the workers, in turn for
    // each query, so that what the machine does meanwhile falls on all.
    let mut warm = vec![[Vec::new(), Vec::new()]; stores.len()];
    let mut answers = Vec::new();
    for q in queries {
        let mut first: Option<Vec<(PathBuf, f32)>> = None;
        for (store, times) in stores.iter().zip(&mut warm) {
            let (hits, took) = ask(None, store, q, k, &cancel)?;
            times[0].push(took);
            let (by_workers, took) = ask(Some(&pool), store, q, k, &cancel)?;
            times[1].push(took);
            let want = first.get_or_insert_with(|| hits.clone());
            anyhow::ensure!(
                bits_of(&hits) == bits_of(want) && bits_of(&by_workers) == bits_of(want),
                "an answer of the workers or of another kernel is not one thread's"
            );
        }
        answers.push(
            first
                .unwrap_or_default()
                .iter()
                .map(|(p, _)| number_of(p))
                .collect::<Result<Vec<_>>>()?,
        );
    }
    let peak_warm = status_kb("VmHWM:");
    let scanned = built.bytes as f64;
    let warm_of = |times: &[Duration]| {
        let median = median(times);
        json!({
            "median_ms": ms(median),
            "p95_ms": ms(percentile(times, 95)),
            "gb_per_s": (scanned / median.as_secs_f64() / 1e9 * 100.0).round() / 100.0,
        })
    };
    let slices = if opts.slice_blocks.is_empty() {
        None
    } else {
        eprintln!("vectors: searching warm by slices");
        Some(by_slices(
            opts,
            &mut stores[0],
            queries,
            &pool,
            &cancel,
            scanned,
        )?)
    };

    eprintln!("vectors: searching cold");
    let load_cold = quiet();
    let files = stores[0].files();
    drop(stores);
    // The first search of a store opened anew, which checks what it reads:
    // by one thread, then by the workers, for each kernel.
    let mut evicted = None;
    let mut open_cold = Duration::ZERO;
    let mut first_cold = Vec::new();
    for (i, &portable) in kernels.iter().enumerate() {
        evicted = evict(&files);
        let t = Instant::now();
        let store = open(portable)?;
        if i == 0 {
            open_cold = t.elapsed();
        }
        let one = ask(None, &store, &queries[0], k, &cancel)?.1;
        drop(store);
        evict(&files);
        let store = open(portable)?;
        let shared = ask(Some(&pool), &store, &queries[0], k, &cancel)?.1;
        first_cold.push((one, shared));
    }
    // Then searches of stores kept open, checked already.
    let stores = kernels
        .iter()
        .map(|&portable| open(portable))
        .collect::<Result<Vec<_>>>()?;
    for store in &stores {
        ask(None, store, &queries[0], k, &cancel)?;
    }
    let mut cold = vec![[Vec::new(), Vec::new()]; stores.len()];
    for q in queries.iter().take(opts.cold) {
        for (store, times) in stores.iter().zip(&mut cold) {
            evict(&files);
            times[0].push(ask(None, store, q, k, &cancel)?.1);
            evict(&files);
            times[1].push(ask(Some(&pool), store, q, k, &cancel)?.1);
        }
    }
    let peak_all = status_kb("VmHWM:");
    drop(stores);

    let mut warm_line = serde_json::Map::new();
    warm_line.insert("load".into(), json!(load_warm));
    warm_line.insert("open_ms".into(), json!(ms(open_warm)));
    warm_line.insert("queries".into(), json!(queries.len()));
    let mut cold_line = serde_json::Map::new();
    cold_line.insert("load".into(), json!(load_cold));
    cold_line.insert("files_dropped".into(), json!(evicted));
    cold_line.insert("open_ms".into(), json!(ms(open_cold)));
    cold_line.insert("queries".into(), json!(opts.cold.min(queries.len())));
    for (i, name) in names.iter().enumerate() {
        warm_line.insert(
            (*name).to_owned(),
            json!({
                "first_ms": ms(first_warm[i]),
                "one": warm_of(&warm[i][0]),
                "workers": warm_of(&warm[i][1]),
            }),
        );
        cold_line.insert(
            (*name).to_owned(),
            json!({
                "one": { "first_ms": ms(first_cold[i].0), "median_ms": ms(median(&cold[i][0])) },
                "workers": { "first_ms": ms(first_cold[i].1), "median_ms": ms(median(&cold[i][1])) },
            }),
        );
    }
    let line = json!({
        "case": "store",
        "rows": rows,
        "dims": dims,
        "kind": kind_name,
        "k": k,
        "threads": pool.workers(),
        "kernels": names,
        "write": write,
        "warm": warm_line,
        "cold": cold_line,
        "slices": slices,
        "memory": {
            "rss_before_kb": rss_before,
            "peak_warm_kb": peak_warm,
            "peak_kb": peak_all,
        },
        "recall_vs_f32": exact.map(|exact| recall(&answers, exact, k)),
    });
    println!("{line}");
    drop(scratch);
    Ok(answers)
}

/// An answer with its scores' bits, to compare two.
fn bits_of(hits: &[(PathBuf, f32)]) -> Vec<(&Path, u32)> {
    hits.iter()
        .map(|(p, s)| (p.as_path(), s.to_bits()))
        .collect()
}

/// `store`'s answer to `query` and the time it took: asked from a job of
/// `pool`, as Skwir asks it, its slices shared with the pool's idle
/// workers; or from this thread, outside any job, which reads every slice
/// alone.
fn ask(
    pool: Option<&Scheduler>,
    store: &Arc<Store>,
    query: &[f32],
    k: usize,
    cancel: &CancelToken,
) -> Result<(Vec<(PathBuf, f32)>, Duration)> {
    let Some(pool) = pool else {
        let t = Instant::now();
        let hits = store.search(query, k, cancel)?;
        return Ok((hits, t.elapsed()));
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let (store, query, cancel) = (Arc::clone(store), query.to_vec(), cancel.clone());
    pool.spawn(Priority::Visible, "bench", CancelToken::new(), move || {
        let t = Instant::now();
        let hits = store.search(&query, k, &cancel);
        let took = t.elapsed();
        // Let go of before it answers: the caller may want it alone.
        drop(store);
        let _ = tx.send(hits.map(|h| (h, took)).map_err(|e| e.to_string()));
    });
    rx.recv()?.map_err(|e| anyhow::anyhow!(e))
}

/// Warm searches of `store` by slices of each of `opts.slice_blocks`
/// blocks, by one thread and by the workers: what a slice costs.
fn by_slices(
    opts: &Options,
    store: &mut Arc<Store>,
    queries: &[Vec<f32>],
    pool: &Scheduler,
    cancel: &CancelToken,
    scanned: f64,
) -> Result<serde_json::Value> {
    let load = quiet();
    let mut by = Vec::new();
    for &blocks in &opts.slice_blocks {
        Arc::get_mut(store)
            .context("the store is shared")?
            .slice_blocks(if blocks == 0 { usize::MAX } else { blocks });
        ask(None, store, &queries[0], opts.k, cancel)?;
        let (mut one, mut shared) = (Vec::new(), Vec::new());
        for q in queries {
            one.push(ask(None, store, q, opts.k, cancel)?.1);
            shared.push(ask(Some(pool), store, q, opts.k, cancel)?.1);
        }
        let (one, shared) = (median(&one), median(&shared));
        by.push(json!({
            "blocks": if blocks == 0 { "segment".to_owned() } else { blocks.to_string() },
            "one_ms": ms(one),
            "one_gb_per_s": (scanned / one.as_secs_f64() / 1e9 * 100.0).round() / 100.0,
            "workers_ms": ms(shared),
        }));
    }
    Arc::get_mut(store)
        .context("the store is shared")?
        .slice_blocks(skwir_plugin_semantic::store::SLICE_BLOCKS);
    Ok(json!({ "load": load, "by": by }))
}

/// What writing a store took.
struct Built {
    add: Duration,
    flush: Duration,
    merge: Duration,
    flushes: usize,
    merges: usize,
    bytes: u64,
    written: u64,
    segments: usize,
}

impl Built {
    fn time(&self) -> Duration {
        self.add + self.flush + self.merge
    }
}

/// A store of `rows` rows written as the harvest would: `BATCH` at a time,
/// flushed every `opts.flush_every`, merged when due. The vectors are made
/// outside the time.
fn build(dir: &Path, kind: Kind, rows: usize, dims: usize, opts: &Options) -> Result<Built> {
    let mut store = Store::open(dir, PRINT, dims, kind)?;
    if let Some(width) = opts.merge_width {
        store.merge_width(width);
    }
    let cancel = CancelToken::new();
    let mut built = Built {
        add: Duration::ZERO,
        flush: Duration::ZERO,
        merge: Duration::ZERO,
        flushes: 0,
        merges: 0,
        bytes: 0,
        written: 0,
        segments: 0,
    };
    let mut since = 0;
    let mut batch = Vec::with_capacity(BATCH);
    let flush = |store: &mut Store, built: &mut Built| -> Result<()> {
        let t = Instant::now();
        store.flush()?;
        built.flush += t.elapsed();
        built.flushes += 1;
        if store.merge_due() {
            let t = Instant::now();
            store.merge(&cancel)?;
            built.merge += t.elapsed();
            built.merges += 1;
        }
        Ok(())
    };
    for start in (0..rows).step_by(BATCH) {
        batch.clear();
        for i in start..(start + BATCH).min(rows) {
            batch.push((name(i), vector(opts.seed, i as u64, dims)));
        }
        let t = Instant::now();
        store.add(&batch)?;
        built.add += t.elapsed();
        since += batch.len();
        if since >= opts.flush_every {
            flush(&mut store, &mut built)?;
            since = 0;
        }
    }
    flush(&mut store, &mut built)?;
    built.bytes = store.bytes();
    built.written = store.written();
    built.segments = store.segments();
    Ok(built)
}

/// The prefilter, and the exact scan by threads, on plain files of the
/// same vectors.
fn flat_case(
    opts: &Options,
    rows: usize,
    dims: usize,
    queries: &[Vec<f32>],
    exact: &Answers,
) -> Result<()> {
    let scratch = tempfile::Builder::new()
        .prefix("vectors-")
        .tempdir_in(&opts.root)?;
    let rows_path = scratch.path().join("rows.f32");
    let signs_path = scratch.path().join("signs.bits");
    eprintln!("vectors: {rows} rows of {dims}: plain files");
    let words = dims.div_ceil(64);
    {
        let mut rows_out = BufWriter::with_capacity(BLOCK, File::create(&rows_path)?);
        let mut signs_out = BufWriter::with_capacity(BLOCK, File::create(&signs_path)?);
        for i in 0..rows {
            let v = vector(opts.seed, i as u64, dims);
            for x in &v {
                rows_out.write_all(&x.to_le_bytes())?;
            }
            for w in signs(&v, words) {
                signs_out.write_all(&w.to_le_bytes())?;
            }
        }
        rows_out.into_inner()?.sync_all()?;
        signs_out.into_inner()?.sync_all()?;
    }
    let files = [rows_path.clone(), signs_path.clone()];
    let flat = Flat {
        rows: File::open(&rows_path)?,
        signs: File::open(&signs_path)?,
        count: rows,
        dims,
        words,
    };

    eprintln!("vectors: prefilter, warm");
    let load_warm = quiet();
    flat.prefilter(&queries[0], opts.k, opts.candidates)?;
    let mut warm = Vec::new();
    let mut answers = Vec::new();
    for q in queries {
        let t = Instant::now();
        let hits = flat.prefilter(q, opts.k, opts.candidates)?;
        warm.push(t.elapsed());
        answers.push(hits);
    }
    eprintln!("vectors: prefilter, cold");
    let load_cold = quiet();
    let mut cold = Vec::new();
    for q in queries.iter().take(opts.cold) {
        evict(&files);
        let t = Instant::now();
        flat.prefilter(q, opts.k, opts.candidates)?;
        cold.push(t.elapsed());
    }
    let signs_bytes = (rows * words * 8) as u64;
    println!(
        "{}",
        json!({
            "case": "prefilter",
            "rows": rows,
            "dims": dims,
            "k": opts.k,
            "candidates": opts.candidates,
            "signs_bytes": signs_bytes,
            "warm": {
                "load": load_warm,
                "median_ms": ms(median(&warm)),
                "p95_ms": ms(percentile(&warm, 95)),
            },
            "cold": { "load": load_cold, "median_ms": ms(median(&cold)), "queries": cold.len() },
            "recall_vs_exact": recall(&answers, exact, opts.k),
        })
    );

    eprintln!("vectors: exact scan by threads");
    let load_threads = quiet();
    let mut by = serde_json::Map::new();
    for threads in [1, opts.threads.max(1)] {
        flat.exact(&queries[0], opts.k, threads)?;
        let mut times = Vec::new();
        for q in queries {
            let t = Instant::now();
            let hits = flat.exact(q, opts.k, threads)?;
            times.push(t.elapsed());
            std::hint::black_box(hits);
        }
        by.insert(
            threads.to_string(),
            json!({ "median_ms": ms(median(&times)), "p95_ms": ms(percentile(&times, 95)) }),
        );
    }
    let mut check = Vec::new();
    for q in queries {
        check.push(flat.exact(q, opts.k, opts.threads.max(1))?);
    }
    println!(
        "{}",
        json!({
            "case": "plain_scan",
            "rows": rows,
            "dims": dims,
            "k": opts.k,
            "load": load_threads,
            "bytes": (rows * dims * 4) as u64,
            "threads": by,
            "recall_vs_store": recall(&check, exact, opts.k),
        })
    );
    drop(flat);
    drop(scratch);
    Ok(())
}

/// Vectors in plain files: `f32` rows, and their signs.
struct Flat {
    rows: File,
    signs: File,
    count: usize,
    dims: usize,
    words: usize,
}

impl Flat {
    /// The best `k` rows of the `candidates` whose signs differ least from
    /// the query's, scored again from their rows.
    fn prefilter(&self, query: &[f32], k: usize, candidates: usize) -> Result<Vec<usize>> {
        let bits = signs(query, self.words);
        let row_bytes = self.words * 8;
        let block_rows = (BLOCK / row_bytes).max(1);
        let mut buf = vec![0u8; block_rows * row_bytes];
        // The worst kept on top: the most bits apart.
        let mut near: BinaryHeap<(u32, usize)> = BinaryHeap::with_capacity(candidates + 1);
        let mut row = 0;
        while row < self.count {
            let n = block_rows.min(self.count - row);
            let bytes = &mut buf[..n * row_bytes];
            read_exact_at(&self.signs, bytes, (row * row_bytes) as u64)?;
            for (r, chunk) in bytes.chunks_exact(row_bytes).enumerate() {
                let apart: u32 = chunk
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .zip(&bits)
                    .map(|(w, q)| (u64::from_le_bytes(*w) ^ q).count_ones())
                    .sum();
                if near.len() < candidates {
                    near.push((apart, row + r));
                } else if near.peek().is_some_and(|&(worst, _)| apart < worst) {
                    near.pop();
                    near.push((apart, row + r));
                }
            }
            row += n;
        }
        let mut picked: Vec<usize> = near.into_iter().map(|(_, i)| i).collect();
        picked.sort_unstable();
        let mut top = Top::new(k);
        let mut v = vec![0u8; self.dims * 4];
        for i in picked {
            read_exact_at(&self.rows, &mut v, (i * self.dims * 4) as u64)?;
            top.offer(dot(&v, query), i);
        }
        Ok(top.into_rows())
    }

    /// The best `k` rows, every row scored, by `threads` threads each
    /// scanning a part of them.
    fn exact(&self, query: &[f32], k: usize, threads: usize) -> Result<Vec<usize>> {
        let per = self.count.div_ceil(threads);
        let parts: Vec<Result<Top>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|t| {
                    let from = (t * per).min(self.count);
                    let to = ((t + 1) * per).min(self.count);
                    scope.spawn(move || self.scan(query, k, from, to))
                })
                .collect();
            handles
                .into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|_| Err(anyhow::anyhow!("a thread panicked")))
                })
                .collect()
        });
        let mut top = Top::new(k);
        for part in parts {
            for (score, i) in part?.heap.into_iter().map(|std::cmp::Reverse(e)| e) {
                top.offer(score.0, i);
            }
        }
        Ok(top.into_rows())
    }

    fn scan(&self, query: &[f32], k: usize, from: usize, to: usize) -> Result<Top> {
        let row_bytes = self.dims * 4;
        let block_rows = (BLOCK / row_bytes).max(1);
        let mut buf = vec![0u8; block_rows * row_bytes];
        let mut top = Top::new(k);
        let mut row = from;
        while row < to {
            let n = block_rows.min(to - row);
            let bytes = &mut buf[..n * row_bytes];
            read_exact_at(&self.rows, bytes, (row * row_bytes) as u64)?;
            for (r, chunk) in bytes.chunks_exact(row_bytes).enumerate() {
                let s = dot(chunk, query);
                if s >= top.floor {
                    top.offer(s, row + r);
                }
            }
            row += n;
        }
        Ok(top)
    }
}

/// A score, ordered whole (`total_cmp`).
#[derive(Clone, Copy)]
struct Score(f32);

impl PartialEq for Score {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}

impl Eq for Score {}

impl PartialOrd for Score {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Score {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// The best `k` rows by score, the worst on top.
struct Top {
    k: usize,
    heap: BinaryHeap<std::cmp::Reverse<(Score, usize)>>,
    floor: f32,
}

impl Top {
    fn new(k: usize) -> Top {
        Top {
            k,
            heap: BinaryHeap::with_capacity(k + 1),
            floor: f32::NEG_INFINITY,
        }
    }

    fn offer(&mut self, score: f32, row: usize) {
        let entry = std::cmp::Reverse((Score(score), row));
        if self.heap.len() < self.k {
            self.heap.push(entry);
        } else if self.heap.peek().is_some_and(|worst| entry < *worst) {
            self.heap.pop();
            self.heap.push(entry);
        } else {
            return;
        }
        if self.heap.len() == self.k {
            self.floor = self.heap.peek().map_or(f32::NEG_INFINITY, |w| (w.0).0.0);
        }
    }

    /// Its rows, best first.
    fn into_rows(self) -> Vec<usize> {
        self.heap
            .into_sorted_vec()
            .into_iter()
            .map(|std::cmp::Reverse((_, i))| i)
            .collect()
    }
}

/// The dot product of `row` (`f32`s, little-endian) with `query`, in
/// lanes as the store does it.
fn dot(row: &[u8], query: &[f32]) -> f32 {
    const LANES: usize = 16;
    let (rows, _) = row.as_chunks::<{ 4 * LANES }>();
    let (qs, _) = query.as_chunks::<LANES>();
    let mut acc = [0f32; LANES];
    for (r, q) in rows.iter().zip(qs) {
        for ((a, r), q) in acc.iter_mut().zip(r.as_chunks::<4>().0).zip(q) {
            *a += f32::from_le_bytes(*r) * q;
        }
    }
    acc.iter().sum()
}

/// The signs of `v`, a bit a value, in `words` words.
fn signs(v: &[f32], words: usize) -> Vec<u64> {
    let mut out = vec![0u64; words];
    for (i, x) in v.iter().enumerate() {
        if *x > 0.0 {
            out[i / 64] |= 1 << (i % 64);
        }
    }
    out
}

/// The share of `exact`'s rows each answer found, on average.
fn recall(answers: &[Vec<usize>], exact: &Answers, k: usize) -> f64 {
    let mut found = 0usize;
    let mut asked = 0usize;
    for (got, want) in answers.iter().zip(exact) {
        let want: std::collections::HashSet<usize> = want.iter().take(k).copied().collect();
        found += got.iter().filter(|i| want.contains(i)).count();
        asked += want.len();
    }
    if asked == 0 {
        return 1.0;
    }
    (found as f64 / asked as f64 * 1000.0).round() / 1000.0
}

/// Row `i`'s name.
fn name(i: usize) -> PathBuf {
    PathBuf::from(format!("dir-{}/file-{i}.txt", i / 1000))
}

/// The row a name names.
fn number_of(path: &Path) -> Result<usize> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .context("a name")?;
    name.strip_prefix("file-")
        .and_then(|n| n.strip_suffix(".txt"))
        .and_then(|n| n.parse().ok())
        .context("a name not the bench's")
}

/// Row `i`'s vector of `dims` values, of length one.
fn vector(seed: u64, i: u64, dims: usize) -> Vec<f32> {
    let mut state = seed ^ i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let mut v = Vec::with_capacity(dims);
    while v.len() < dims {
        let z = next();
        for half in [z as u32, (z >> 32) as u32] {
            if v.len() < dims {
                v.push(half as f32 / 2_147_483_648.0 - 1.0);
            }
        }
    }
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    for x in &mut v {
        *x /= norm;
    }
    v
}

/// The load now, waiting while it is above [`BUSY`] (ten minutes at most):
/// the machine is shared.
fn quiet() -> Option<f64> {
    for _ in 0..20 {
        match load() {
            Some(l) if l > BUSY => {
                eprintln!("vectors: load {l}, waiting");
                std::thread::sleep(Duration::from_secs(30));
            }
            other => return other,
        }
    }
    load()
}

fn load() -> Option<f64> {
    std::fs::read_to_string("/proc/loadavg")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// Drop `files` from the page cache, written out first: how many were
/// dropped, `None` where there is no `fadvise`.
#[cfg(target_os = "linux")]
#[allow(clippy::unnecessary_wraps)] // `None` on the other systems.
fn evict(files: &[PathBuf]) -> Option<usize> {
    Some(
        files
            .iter()
            .filter(|path| {
                File::open(path).is_ok_and(|f| {
                    f.sync_all().is_ok()
                        && rustix::fs::fadvise(&f, 0, None, rustix::fs::Advice::DontNeed).is_ok()
                })
            })
            .count(),
    )
}

#[cfg(not(target_os = "linux"))]
fn evict(_: &[PathBuf]) -> Option<usize> {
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

fn median(times: &[Duration]) -> Duration {
    percentile(times, 50)
}

fn percentile(times: &[Duration], p: usize) -> Duration {
    let mut sorted = times.to_vec();
    sorted.sort_unstable();
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    // The nearest rank.
    sorted[(sorted.len() * p).div_ceil(100).max(1) - 1]
}

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1e5).round() / 100.0
}

fn secs(d: Duration) -> f64 {
    (d.as_secs_f64() * 1000.0).round() / 1000.0
}

/// Fills `buf` from `file` at `offset`.
fn read_exact_at(file: &File, buf: &mut [u8], offset: u64) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::FileExt::read_exact_at(file, buf, offset)
    }
    #[cfg(windows)]
    {
        let mut done = 0;
        while done < buf.len() {
            let n = std::os::windows::fs::FileExt::seek_read(
                file,
                &mut buf[done..],
                offset + done as u64,
            )?;
            if n == 0 {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            done += n;
        }
        Ok(())
    }
}
