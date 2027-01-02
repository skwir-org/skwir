//! `skwir-bench`: generate synthetic trees on demand and measure the raw
//! filesystem operations the core is built on. `check` compares against
//! `budgets.toml` and fails on regression.
//!
//! Trees are generated under `bench-data/` (git-ignored) and never committed.
//! The model pack a search by meaning is measured with (`meaning`) is
//! fetched once from Skwir's release into `bench-data/models/`, and kept.

mod embed;
mod generate;
mod harvest;
mod meaning;
mod measure;
mod models;
mod profiles;
mod tagged_search;
mod trigram;
mod vectors;

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

use profiles::Profile;

#[derive(Parser)]
#[command(name = "skwir-bench", version, about)]
struct Cli {
    /// Directory holding the generated trees.
    #[arg(long, default_value = "bench-data", global = true)]
    root: PathBuf,
    /// The order names are keyed in, as Skwir orders them by the system's
    /// (ADR-139, 15): a locale (`sv-SE`, `sv_SE.UTF-8`), or `C` for names
    /// folded as the C locale keeps them. English whatever this machine
    /// says, so that runs compare from one machine to another.
    #[arg(long, default_value = "en-US", global = true)]
    collation: String,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Generate synthetic trees (idempotent: existing complete trees are kept).
    Gen {
        /// Profiles to generate; all when omitted.
        profiles: Vec<Profile>,
    },
    /// Measure listing and stat throughput, print JSON.
    List {
        /// Number of repetitions; min and median are reported.
        #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u16).range(1..))]
        runs: u16,
        /// Measure only these metrics, by their keys in the budgets file
        /// (`delete_tail_us,tags_forget_us`); all when omitted.
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,
        /// Profiles to measure; all when omitted.
        profiles: Vec<Profile>,
    },
    /// Time a search of a generated tree, run by run, printing each run's
    /// time and count: the first run after dropping the page cache
    /// (`echo 3 > /proc/sys/vm/drop_caches`, as root) is the cold one.
    Search {
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u16).range(1..))]
        runs: u16,
        profile: Profile,
        /// The query, as typed in the address field (`tag:bench`).
        expr: String,
    },
    /// Time a `tag:` search over a synthetic directory of heavily tagged
    /// files in a temp dir, reporting elapsed time, RSS (Linux) and exact
    /// `Arc<str>` sharing across the retained rows.
    TaggedSearch {
        /// Number of tagged files to create.
        #[arg(long, default_value_t = 2_000)]
        files: usize,
        /// Number of distinct tag names in the shared vocabulary.
        #[arg(long, default_value_t = 100)]
        unique_tags: usize,
        /// Tags written on each file (including `bench`).
        #[arg(long, default_value_t = 20)]
        tags_per_file: usize,
        /// Search repetitions.
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u16).range(1..))]
        runs: u16,
    },
    /// Time the Usage view's scan of a generated tree, forced as Refresh
    /// asks it, printing each run's time.
    Usage {
        #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u16).range(1..))]
        runs: u16,
        profile: Profile,
    },
    /// Build the trigram index of what a `content:` search under `dir`
    /// reads (ADR-090, `skwir_plugin_fulltext`), in a scratch folder under
    /// `--root`, and time its answers against the search's own, query by
    /// query. Prints counts and times as JSON lines, never a path. Cold
    /// runs drop `dir`'s files from the page cache first.
    Trigram {
        #[arg(required_unless_present = "synthetic")]
        dir: Option<PathBuf>,
        /// Index this many megabytes of made-up text in place of `dir`'s
        /// files (`trigram::synthetic`): the index alone is measured, its
        /// answers not matched.
        #[arg(long, conflicts_with = "dir")]
        synthetic: Option<u64>,
        /// A query as typed in the address field, one `content:` term
        /// (repeatable); a default set when omitted.
        #[arg(long = "query")]
        queries: Vec<String>,
        /// Leave out the cold runs.
        #[arg(long)]
        warm_only: bool,
        /// Leave out the scans: the index's answers, unchecked.
        #[arg(long)]
        no_scan: bool,
        /// Runs of each query, by the index and by the scan, alternated.
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u16).range(1..))]
        runs: u16,
    },
    /// Measure the harvest (ADR-089, ADR-092) and the text it reads
    /// (ADR-091) on files made under `--root` (`harvest/`): text files'
    /// and a PDF's text through the providers, the harvest's runs over text
    /// files (their pages in the page cache, then dropped) and PDFs (files
    /// a second), the pause after the user's input, the CPU taken while
    /// paused. Prints JSON lines: counts, sizes and times, never a path.
    Harvest {
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u16).range(1..))]
        runs: u16,
    },
    /// Which static model finds a file by the meaning of its name
    /// (ADR-094): a made-up set of names in English and French, asked by
    /// paraphrases and translations; each model's recall, speed, memory and
    /// what smaller vectors cost. Prints JSON lines, a line a model.
    Embed {
        /// A model's folder (a pack's, model2vec's, or
        /// sentence-transformers' `StaticEmbedding`), `dir@256` to keep its
        /// first 256 dimensions (repeatable).
        #[arg(long = "model")]
        models: Vec<String>,
        /// Names in the set.
        #[arg(long, default_value_t = 100_000)]
        names: usize,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Write the set as JSON there, for a model measured elsewhere.
        #[arg(long)]
        dump: Option<PathBuf>,
    },
    /// Whether a search by meaning finds documents by their text
    /// (ADR-094): made-up text documents about the embed bench's concepts
    /// in English or French, among documents about nothing asked, ranked
    /// by their names, their passages and the two merged, with the model
    /// pack kept under `--root` (`models/`, fetched there once). Prints JSON
    /// lines: counts, scores and times.
    Documents {
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Documents about nothing asked.
        #[arg(long, default_value_t = 2_000)]
        noise: usize,
        /// How much of each document's text is read, in KiB.
        #[arg(long, default_value_t = 64)]
        cap_kib: usize,
        /// Write the set as files there (a folder empty or absent), for
        /// a run of the plugin over it.
        #[arg(long)]
        write: Option<PathBuf>,
    },
    /// Skwir's copies of the model packs the plugins offer made smaller
    /// (ADR-093): each made from its authors' files, fetched into `dir`
    /// once, by the platform's code, checked against the hashes its
    /// manifest pins, and left in `dir/skwir-models/<tag>/` to upload as
    /// its release. Prints JSON lines: each file's size and hash.
    Models {
        /// Where the originals are kept and the packs made.
        #[arg(long)]
        dir: PathBuf,
        /// Instead: the pack the plugin offers fetched as the plugin
        /// fetches it, from Skwir's release or its original, into
        /// `dir/fetched/`. Fails where Skwir's copy fell back.
        #[arg(long, value_enum)]
        fetch: Option<models::Servers>,
    },
    /// What an exact search of vectors costs (ADR-094,
    /// `skwir_plugin_semantic::store`): stores of made-up unit vectors
    /// written under `--root` (removed after each case), as `f32` and
    /// `int8`, searched warm and cold, by one thread and by a pool's
    /// workers; a 1-bit prefilter, and a scan by threads, on plain files
    /// of the same vectors. Prints JSON lines.
    Vectors {
        /// Rows of a store (repeatable).
        #[arg(long = "rows", default_values_t = [100_000usize, 1_000_000])]
        rows: Vec<usize>,
        /// Values of a vector (repeatable).
        #[arg(long = "dims", default_values_t = [256usize, 1024])]
        dims: Vec<usize>,
        /// Queries searched warm.
        #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u16).range(1..))]
        queries: u16,
        /// Queries searched cold, each after the files are dropped.
        #[arg(long, default_value_t = 5)]
        cold: u16,
        /// Rows an answer holds.
        #[arg(long, default_value_t = 50)]
        k: usize,
        /// Rows a flush: the harvest's checkpoint, 32 batches of 64.
        #[arg(long, default_value_t = 2048)]
        flush_every: usize,
        /// Rows the prefilter keeps to score again.
        #[arg(long, default_value_t = 2000)]
        candidates: usize,
        /// Threads of the plain scan, beside one.
        #[arg(long, default_value_t = 4)]
        threads: usize,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Leave out the `int8` store.
        #[arg(long)]
        no_int8: bool,
        /// Leave out the plain files: the prefilter and the scan by threads.
        #[arg(long)]
        no_prefilter: bool,
        /// Segments of a tier merged into one, in place of the store's.
        #[arg(long)]
        merge_width: Option<usize>,
        /// Write the stores, and search nothing.
        #[arg(long)]
        write_only: bool,
        /// Workers of the pool a search is asked from, which share its
        /// slices (0: Skwir's count).
        #[arg(long, default_value_t = 0)]
        workers: usize,
        /// Blocks a slice of a search, each measured warm (0: a segment a
        /// slice; repeatable, comma-separated).
        #[arg(long, value_delimiter = ',')]
        slice_blocks: Vec<usize>,
    },
    /// Measure and compare against a budgets file; exit 1 on any regression.
    Check {
        #[arg(long, default_value = "crates/bench/budgets.toml")]
        budgets: PathBuf,
        #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u16).range(1..))]
        runs: u16,
        /// Measure and check only these metrics, by their keys in the
        /// budgets file; all when omitted.
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,
        /// Say what is over its budget without failing, on a machine that
        /// is not the reference one the budgets were set on (some 3x its
        /// times), such as a shared CI runner (the full workflow).
        /// `release-check` enforces them where it runs.
        #[arg(long)]
        report: bool,
    },
}

/// Measure what `only` names of `profiles` in order, then the searches,
/// which would slow what followed them (`measure::tag_search`). A tree is
/// generated only where what is measured reads it.
fn measure_all(
    root: &std::path::Path,
    profiles: &[Profile],
    runs: u16,
    only: &measure::Only,
) -> Result<Vec<(Profile, measure::Report)>> {
    let runs = usize::from(runs);
    let mut reports = Vec::new();
    for &p in profiles {
        if only.reads_tree(p) {
            generate::generate(root, p)?;
        }
        reports.push((p, measure::run(root, p, runs, only)));
    }
    for (p, r) in &mut reports {
        if only.wants("tag_search_us") {
            r.tag_search = measure::tag_search(root, *p, runs);
        }
        if only.wants("name_search_us") {
            r.name_search = measure::name_search(root, *p, runs);
        }
        if only.wants("name_search_many_us") {
            r.name_search_many = measure::name_search_many(root, *p, runs);
        }
        if only.wants("tags_check_us") {
            r.tags_check = measure::tags_check(root, *p, runs);
        }
        if [
            "tags_index_learn_us",
            "tags_index_tally_us",
            "tags_index_change_us",
        ]
        .iter()
        .any(|m| only.wants(m))
        {
            (r.tags_index_learn, r.tags_index_tally, r.tags_index_change) =
                measure::tags_index(*p, runs);
        }
    }
    Ok(reports)
}

fn main() -> Result<()> {
    // The allocator the application ships with (ADR-011).
    skwir_alloc::tune();
    let mut cli = Cli::parse();
    // Before any name is keyed, as Skwir sets it as it starts.
    skwir_core::collate::set_locale(skwir_platform::locale::bcp47(&cli.collation).as_deref());
    // Folders asked whether they are packages as a Mac asks (ADR-158),
    // whatever the system: a test stands for macOS's.
    skwir_core::package::stand_in();
    // Locations are absolute paths: a relative one is the folder shown's,
    // which the bench has none of.
    cli.root = std::path::absolute(&cli.root)?;
    match cli.cmd {
        Cmd::Gen { profiles } => {
            for p in profiles::or_all(profiles) {
                generate::generate(&cli.root, p)?;
            }
        }
        Cmd::List {
            runs,
            only,
            profiles,
        } => {
            let only = measure::Only::named(only)?;
            let mut all = serde_json::Map::new();
            for (p, r) in measure_all(&cli.root, &profiles::or_all(profiles), runs, &only)? {
                all.insert(p.name().to_owned(), serde_json::to_value(r)?);
            }
            println!("{}", serde_json::to_string_pretty(&all)?);
        }
        Cmd::Search {
            runs,
            profile,
            expr,
        } => {
            let dir = generate::generate(&cli.root, profile)?;
            let dir = skwir_core::os_path::canonical(dir)?;
            let app = measure::tags_app();
            for run in 1..=runs {
                let s = measure::search(&app, &expr, &dir);
                let us = |d: std::time::Duration| u64::try_from(d.as_micros()).unwrap_or(u64::MAX);
                println!(
                    "{}",
                    serde_json::json!({
                        "run": run,
                        "first_us": s.first.map(us),
                        "complete_us": us(s.complete),
                        "found": s.found,
                    })
                );
            }
        }
        Cmd::TaggedSearch {
            files,
            unique_tags,
            tags_per_file,
            runs,
        } => tagged_search::run(&tagged_search::Options {
            files,
            unique_tags,
            tags_per_file,
            runs: usize::from(runs),
        })?,
        Cmd::Usage { runs, profile } => {
            generate::generate(&cli.root, profile)?;
            for (run, took) in measure::usage_scans(&cli.root, profile, usize::from(runs))
                .into_iter()
                .enumerate()
            {
                let us = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
                println!("{}", serde_json::json!({ "run": run + 1, "us": us }));
            }
        }
        Cmd::Trigram {
            dir,
            synthetic,
            queries,
            warm_only,
            no_scan,
            runs,
        } => {
            let opts = trigram::Options {
                queries,
                cold: !warm_only,
                scan: !no_scan,
                runs: usize::from(runs),
            };
            match (dir, synthetic) {
                (Some(dir), _) => trigram::run(&dir, &cli.root, &opts)?,
                (None, Some(mb)) => trigram::run_synthetic(mb << 20, &cli.root, &opts)?,
                (None, None) => anyhow::bail!("a folder, or --synthetic"),
            }
        }
        Cmd::Embed {
            models,
            names,
            seed,
            dump,
        } => embed::run(&embed::Options {
            names,
            seed,
            models,
            dump,
        })?,
        Cmd::Documents {
            seed,
            noise,
            cap_kib,
            write,
        } => embed::documents::run(&embed::documents::Options {
            root: cli.root.clone(),
            seed,
            noise,
            cap_kib,
            write,
        })?,
        Cmd::Models { dir, fetch } => models::run(&models::Options { dir, fetch })?,
        Cmd::Harvest { runs } => harvest::report(&cli.root, usize::from(runs))?,
        Cmd::Vectors {
            rows,
            dims,
            queries,
            cold,
            k,
            flush_every,
            candidates,
            threads,
            seed,
            no_int8,
            no_prefilter,
            merge_width,
            write_only,
            workers,
            slice_blocks,
        } => vectors::run(&vectors::Options {
            root: cli.root.clone(),
            rows,
            dims,
            queries: usize::from(queries),
            cold: usize::from(cold),
            k,
            flush_every: flush_every.max(1),
            candidates,
            threads,
            seed,
            int8: !no_int8,
            prefilter: !no_prefilter,
            merge_width,
            write_only,
            workers,
            slice_blocks,
        })?,
        Cmd::Check {
            budgets,
            runs,
            only,
            report,
        } => {
            let only = measure::Only::named(only)?;
            let text = std::fs::read_to_string(&budgets)
                .with_context(|| format!("reading {}", budgets.display()))?;
            let budgets: measure::Budgets = toml::from_str(&text)?;
            let mut failed = false;
            for (p, r) in measure_all(&cli.root, &Profile::ALL, runs, &only)? {
                failed |= !measure::check(p, &r, &budgets, &only);
            }
            // The budgets are Linux's, measured on its reference machine:
            // elsewhere they are reported, not enforced, until 5b sets that
            // system's own (ADR-038).
            if failed && cfg!(target_os = "linux") && !report {
                eprintln!("bench: BUDGET REGRESSION");
                std::process::exit(1);
            }
            if failed && report {
                eprintln!(
                    "bench: over budget, reported only (--report): not the reference machine"
                );
            } else if failed {
                eprintln!("bench: over Linux's budgets, reported only on this system (ADR-038)");
            } else {
                eprintln!("bench: all budgets met");
            }
        }
    }
    Ok(())
}
