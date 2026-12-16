//! Raw filesystem measurements: the numbers the core's streaming listing
//! must approach. All timings are warm-cache (dropping caches needs root).
//! The raw listing and stat are the system's own: getdents and statx on
//! Linux, readdir and fstatat on other Unix systems, `std::fs` elsewhere.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use skwir_core::os_path::from_bytes_ref;

use crate::profiles::Profile;

/// One measured quantity: min and median over the runs, in microseconds,
/// and how many runs there were: none for one not measured.
#[derive(Debug, Default, Serialize)]
pub struct Stat {
    pub min_us: u64,
    pub median_us: u64,
    pub runs: usize,
}

/// All measurements for one profile.
#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub files: u64,
    pub runs: usize,
    /// Streaming listing via getdents: time until the first 1024 entries.
    pub first_batch: Stat,
    /// Full listing via getdents, names and `d_type` only, no stat.
    pub list_getdents: Stat,
    /// Full listing via `std::fs::read_dir`, names and file types.
    pub list_std: Stat,
    /// `statx` of every entry through the directory fd, single-threaded.
    pub stat_statx: Stat,
    /// `symlink_metadata` of every entry, rayon-parallel.
    pub stat_parallel: Stat,
    /// Recursive walk counting files, rayon-parallel (only meaningful for deep trees).
    pub walk_parallel: Stat,
    /// Through `skwir-core`'s path provider: time for `open` to return.
    pub stream_open: Stat,
    /// Through the provider: time until the first `Added` batch is received.
    pub stream_first_batch: Stat,
    /// Through the provider: time until `Complete`.
    pub stream_complete: Stat,
    /// Thumbnail pipeline, per image, with an empty freedesktop cache (decode + write-back).
    pub thumbs_cold_per_image: Stat,
    /// Thumbnail pipeline, per image, served from the freedesktop cache written by the cold run.
    pub thumbs_warm_per_image: Stat,
    /// Thumbnail pipeline, per drawing (SVG), with an empty cache (drawn + write-back).
    pub thumbs_cold_per_drawing: Stat,
    /// Thumbnail pipeline, per drawing, served from the cache written by the cold run.
    pub thumbs_warm_per_drawing: Stat,
    /// The tags plugin's provider over every entry of the directory (tags,
    /// rating, comment and origins from the user attributes), as hydration
    /// and a search run it.
    pub tags_fill: Stat,
    /// A `tag:` search of the whole tree through the query plugin, until
    /// `Complete`.
    pub tag_search: Stat,
    /// A search of the whole tree by a name (`f007`: a file in each of its
    /// 10,000 folders) through the query plugin, until `Complete`: its walk,
    /// the exclusions' look-ups of each folder included (ADR-125).
    pub name_search: Stat,
    /// The same walk by a name ten files of each folder hold (`f00`:
    /// 100,000 results): what the search does with each result found,
    /// beyond the walk.
    pub name_search_many: Stat,
    /// The tags of the whole tree checked again (F5 in its tag location),
    /// counted before and unchanged since: the check of what changed,
    /// until it ends.
    pub tags_check: Stat,
    /// The tags index (`skwir_plugin_tags::index`) learning 500 000
    /// tagged files, in batches as a count teaches it.
    pub tags_index_learn: Stat,
    /// Then the counts under the home folder, as a tag location asks.
    pub tags_index_tally: Stat,
    /// Then one file retagged and the index written, as after an edit.
    pub tags_index_change: Stat,
    /// The Usage view's scan of the whole tree, forced (Refresh: nothing
    /// kept is reused), until it ends.
    pub usage_scan: Stat,
    /// A listing of 100 000 entries, complete and sorted by size, hydrated
    /// in batches as a pane sorted so asks for, the order read after each
    /// batch as a frame does: the whole of it.
    pub listing_sort_hydrate: Stat,
    /// Then one file's size changed, as while a download grows, and the
    /// order read again.
    pub listing_sort_update: Stat,
    /// Every name of the folder typed by name (`mime::by_name`), as rows,
    /// the Narrow by bar and `kind:` searches type them: the whole of it.
    pub mime_by_name: Stat,
    /// Every one of 100 000 folders named with a dot asked whether it is
    /// shown as a folder or is a package (`Entry::is_dir`, ADR-158), the
    /// system's test standing in (`main`), as a sort, a lens or a
    /// selection's summary asks each on a Mac. In memory.
    pub packages_asked: Stat,
    /// The folder listed in a pane, all of it selected, and each selected
    /// entry found again in the pane by its reference
    /// (`Pane::entry_at`), as `tags.toggle` finds them: the finding alone.
    pub entry_at_selection: Stat,
    /// 10 000 items arriving in the folder listed in a pane, placed where
    /// the pane's order will have them (ADR-135, `Pane::stands`), as a
    /// pane does again each time its order or what arrives changes.
    pub arriving_stands: Stat,
    /// 100 000 items arriving in that folder, keyed once for the pane's
    /// order (`Pane::keyed`), placed again where the order will have them
    /// (`Listing::stand`), as a pane does each time its order changes while
    /// they come (each landing changes it): the placing alone.
    pub arriving_placed_again: Stat,
    /// 10 000 of 20 000 empty files in a scratch folder deleted for good
    /// by a plan, through the executor: from applying it to its end.
    pub delete_tail: Stat,
    /// The tags index holding 100 000 tagged files in one folder, told
    /// the folder went (`TagIndex::moved`).
    pub tags_forget: Stat,
    /// What an action joining a full undo history costs (ADR-079, 13): a
    /// 10 000-step action's footprint bounded as the history keeps it
    /// (`footprint::Kept`), then compared with 200 kept entries of 1 000
    /// claims each in the same folder, none meeting it.
    pub history_put: Stat,
    /// The same of actions in one folder, as files renamed, put in the
    /// trash or copied there are: 200 kept entries each naming 400 files
    /// right below one folder, and an action naming 400 others there,
    /// told apart by their names.
    pub history_put_folder: Stat,
    /// The history as the window reads it (`Executor::history`) over a
    /// full history of such entries, with four actions running and
    /// twenty waiting in the same folder: read, never compared.
    pub history_read: Stat,
    /// What joins the history, runs or waits is compared whole with what
    /// the entries before it keep: a copy of 100 000 files into that
    /// folder, its names settled later, taken whole (`Kept::exact`) and
    /// compared with the 200 entries, none meeting it.
    pub history_meets_whole: Stat,
    /// The folder's names keyed by a locale's collation (English, ICU4X's
    /// numeric keys, ADR-139, 15), as a listing keys what arrives, then
    /// sorted by their keys, as an order is made on a worker.
    pub collate_keys: Stat,
    /// The same by the folded keys the C locale keeps, the names' order
    /// before ADR-139: what the locale's is measured against.
    pub collate_keys_folded: Stat,
    /// Each of the folder's names asked whether it begins with a text none
    /// does (`file-1`, its first six characters compared in each) by the
    /// locale's collation (`collate::Prefix`): type-to-find walking the
    /// whole folder on the window's thread, reaching nothing.
    pub collate_prefix: Stat,
    /// The same by the folded beginning the C locale keeps.
    pub collate_prefix_folded: Stat,
    /// The folder opened in a pane, as the window opens one, from an empty
    /// folder: from going to it until the pane's listing is whole, filled
    /// and sorted on a worker (ADR-120), and its order read, as the window
    /// draws it. What a person waits for: its names read, keyed and
    /// placed.
    pub folder_whole: Stat,
    /// The trigram index of `content:` (ADR-090, `skwir_plugin_fulltext`):
    /// a segment of made-up text (`trigram::synthetic`, about 31 MB in
    /// some 2,500 files) built as the plugin builds one, file by file on
    /// one thread, and written.
    pub trigram_segment: Stat,
    /// Then the default queries (`trigram::QUERIES`) asked of it: each
    /// planned and its candidates looked up, its posting lists read once
    /// before. The files are not read.
    pub trigram_query: Stat,
    /// The same segment opened again and a rare word's candidates looked
    /// up (`trigram::COLD_QUERY`): the first search after an index is
    /// opened, or let go of unused, which reads only what the word needs
    /// of the segment's file (layout 1 read every list).
    pub trigram_first: Stat,
    /// A thousand text files' text through the providers
    /// (`Fields::get_all`, ADR-091), each stat-ed and read
    /// (`harvest::budgets`).
    pub extract_text: Stat,
    /// One ten-page PDF's text through the providers, by the helper beside
    /// the bench: measured only where there is one.
    pub extract_pdf: Stat,
    /// A run of the harvest (ADR-092) over some 2,600 text files, every
    /// one new, read and handed to the index of contents.
    pub harvest_text: Stat,
    /// From the user's input, as a batch of large text files begins (32
    /// MiB, or `BATCH_TIME` of reading), to the harvest asking its pace
    /// again, where it pauses.
    pub harvest_yield: Stat,
    /// The model pack the `semantic` plugin offers making vectors of
    /// 10,000 made-up names on one thread, as its index makes them
    /// (`meaning`).
    pub static_embed: Stat,
    /// A search by meaning of 100,000 names' vectors (int8, merged into
    /// one segment): the question made a vector and the 200 best rows
    /// asked in a job of a pool, warm.
    pub vector_search: Stat,
    /// Those rows written as `MERGE_WIDTH` segments merged into one: the
    /// merge alone.
    pub vector_merge: Stat,
    /// The search by meaning below a folder holding a hundredth of the
    /// rows.
    pub vector_search_below: Stat,
}

impl Report {
    /// Each measurement by its key in the budgets file.
    fn metrics(&self) -> [(&'static str, &Stat); 51] {
        [
            ("first_batch_us", &self.first_batch),
            ("list_getdents_us", &self.list_getdents),
            ("list_std_us", &self.list_std),
            ("stat_statx_us", &self.stat_statx),
            ("stat_parallel_us", &self.stat_parallel),
            ("walk_parallel_us", &self.walk_parallel),
            ("stream_open_us", &self.stream_open),
            ("stream_first_batch_us", &self.stream_first_batch),
            ("stream_complete_us", &self.stream_complete),
            ("thumbs_cold_per_image_us", &self.thumbs_cold_per_image),
            ("thumbs_warm_per_image_us", &self.thumbs_warm_per_image),
            ("thumbs_cold_per_drawing_us", &self.thumbs_cold_per_drawing),
            ("thumbs_warm_per_drawing_us", &self.thumbs_warm_per_drawing),
            ("tags_fill_us", &self.tags_fill),
            ("tag_search_us", &self.tag_search),
            ("name_search_us", &self.name_search),
            ("name_search_many_us", &self.name_search_many),
            ("tags_check_us", &self.tags_check),
            ("tags_index_learn_us", &self.tags_index_learn),
            ("tags_index_tally_us", &self.tags_index_tally),
            ("tags_index_change_us", &self.tags_index_change),
            ("usage_scan_us", &self.usage_scan),
            ("listing_sort_hydrate_us", &self.listing_sort_hydrate),
            ("listing_sort_update_us", &self.listing_sort_update),
            ("mime_by_name_us", &self.mime_by_name),
            ("packages_asked_us", &self.packages_asked),
            ("entry_at_selection_us", &self.entry_at_selection),
            ("arriving_stands_us", &self.arriving_stands),
            ("arriving_placed_again_us", &self.arriving_placed_again),
            ("delete_tail_us", &self.delete_tail),
            ("tags_forget_us", &self.tags_forget),
            ("history_put_us", &self.history_put),
            ("history_put_folder_us", &self.history_put_folder),
            ("history_read_us", &self.history_read),
            ("history_meets_whole_us", &self.history_meets_whole),
            ("collate_keys_us", &self.collate_keys),
            ("collate_keys_folded_us", &self.collate_keys_folded),
            ("collate_prefix_us", &self.collate_prefix),
            ("collate_prefix_folded_us", &self.collate_prefix_folded),
            ("folder_whole_us", &self.folder_whole),
            ("trigram_segment_us", &self.trigram_segment),
            ("trigram_query_us", &self.trigram_query),
            ("trigram_first_us", &self.trigram_first),
            ("extract_text_us", &self.extract_text),
            ("extract_pdf_us", &self.extract_pdf),
            ("harvest_text_us", &self.harvest_text),
            ("harvest_yield_us", &self.harvest_yield),
            ("static_embed_us", &self.static_embed),
            ("vector_search_us", &self.vector_search),
            ("vector_merge_us", &self.vector_merge),
            ("vector_search_below_us", &self.vector_search_below),
        ]
    }
}

/// The measurements made in memory or in a scratch folder of their own:
/// they read no generated tree.
const OWN_DATA: [&str; 23] = [
    "tags_index_learn_us",
    "tags_index_tally_us",
    "tags_index_change_us",
    "listing_sort_hydrate_us",
    "listing_sort_update_us",
    "packages_asked_us",
    "delete_tail_us",
    "tags_forget_us",
    "history_put_us",
    "history_put_folder_us",
    "history_read_us",
    "history_meets_whole_us",
    "trigram_segment_us",
    "trigram_query_us",
    "trigram_first_us",
    "extract_text_us",
    "extract_pdf_us",
    "harvest_text_us",
    "harvest_yield_us",
    "static_embed_us",
    "vector_search_us",
    "vector_merge_us",
    "vector_search_below_us",
];

/// The measurements of the flat tree alone.
const FLAT_ONLY: [&str; 29] = [
    "folder_whole_us",
    "collate_keys_us",
    "collate_keys_folded_us",
    "collate_prefix_us",
    "collate_prefix_folded_us",
    "listing_sort_hydrate_us",
    "listing_sort_update_us",
    "packages_asked_us",
    "entry_at_selection_us",
    "arriving_stands_us",
    "arriving_placed_again_us",
    "delete_tail_us",
    "tags_forget_us",
    "mime_by_name_us",
    "history_put_us",
    "history_put_folder_us",
    "history_read_us",
    "history_meets_whole_us",
    "trigram_segment_us",
    "trigram_query_us",
    "trigram_first_us",
    "extract_text_us",
    "extract_pdf_us",
    "harvest_text_us",
    "harvest_yield_us",
    "static_embed_us",
    "vector_search_us",
    "vector_merge_us",
    "vector_search_below_us",
];

/// The metrics a run measures, by their keys in the budgets file: those
/// named (`--only`), or every one (the default).
#[derive(Clone, Debug, Default)]
pub struct Only(Vec<String>);

impl Only {
    /// The metrics `names`, every one when empty.
    ///
    /// # Errors
    /// For a name that is no metric's.
    pub fn named(names: Vec<String>) -> anyhow::Result<Only> {
        let known = Report::default().metrics().map(|(name, _)| name);
        if let Some(unknown) = names.iter().find(|n| !known.contains(&n.as_str())) {
            anyhow::bail!("no metric is named {unknown}: {}", known.join(", "));
        }
        Ok(Only(names))
    }

    /// Whether `metric` is measured.
    pub fn wants(&self, metric: &str) -> bool {
        self.0.is_empty() || self.0.iter().any(|m| m == metric)
    }

    /// Whether a run of `profile` reads its generated tree for what it
    /// measures: not for what is measured in memory or in a scratch folder
    /// of its own, nor for what is the flat tree's alone.
    pub fn reads_tree(&self, profile: Profile) -> bool {
        Report::default().metrics().iter().any(|(name, _)| {
            self.wants(name)
                && !OWN_DATA.contains(name)
                && (profile == Profile::Flat100k || !FLAT_ONLY.contains(name))
        })
    }
}

/// `measure()` when `wanted`, nothing measured otherwise.
fn measured(wanted: bool, measure: impl FnOnce() -> Stat) -> Stat {
    if wanted { measure() } else { Stat::NONE }
}

/// Budgets file: `[profile] metric_us = max`.
#[derive(Debug, Deserialize)]
pub struct Budgets {
    #[serde(flatten)]
    pub profiles: BTreeMap<String, BTreeMap<String, u64>>,
}

impl Stat {
    /// Nothing measured: a metric that does not apply to the profile.
    pub(crate) const NONE: Stat = Stat {
        min_us: 0,
        median_us: 0,
        runs: 0,
    };

    /// Min and median of `samples`; `NONE` for no samples.
    pub(crate) fn of(mut samples: Vec<Duration>) -> Stat {
        samples.sort();
        let us = |d: &Duration| u64::try_from(d.as_micros()).unwrap_or(u64::MAX);
        match (samples.first(), samples.get(samples.len() / 2)) {
            (Some(min), Some(median)) => Stat {
                min_us: us(min),
                median_us: us(median),
                runs: samples.len(),
            },
            _ => Stat::NONE,
        }
    }
}

fn timed<T>(runs: usize, mut f: impl FnMut() -> T) -> Stat {
    Stat::of(
        (0..runs)
            .map(|_| {
                let t = Instant::now();
                std::hint::black_box(f());
                t.elapsed()
            })
            .collect(),
    )
}

#[cfg(unix)]
fn open_dir(path: &Path) -> rustix::io::Result<rustix::fd::OwnedFd> {
    use rustix::fs::{Mode, OFlags};
    rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
}

#[cfg(unix)]
fn getdents_first_batch(path: &Path) -> usize {
    let fd = open_dir(path).expect("open dir");
    let dir = rustix::fs::Dir::read_from(&fd).expect("getdents");
    dir.take(1024).count()
}

#[cfg(not(unix))]
fn getdents_first_batch(path: &Path) -> usize {
    std::fs::read_dir(path)
        .expect("read_dir")
        .take(1024)
        .count()
}

#[cfg(unix)]
fn getdents_full(path: &Path) -> usize {
    let fd = open_dir(path).expect("open dir");
    let dir = rustix::fs::Dir::read_from(&fd).expect("getdents");
    dir.filter_map(Result::ok)
        .map(|e| (e.file_type(), e.file_name().to_bytes().len()))
        .fold(0, |n, e| {
            std::hint::black_box(e);
            n + 1
        })
}

#[cfg(not(unix))]
fn getdents_full(path: &Path) -> usize {
    std_full(path)
}

fn std_full(path: &Path) -> usize {
    std::fs::read_dir(path)
        .expect("read_dir")
        .filter_map(Result::ok)
        .map(|e| (e.file_type().ok(), e.file_name()))
        .fold(0, |n, e| {
            std::hint::black_box(e);
            n + 1
        })
}

/// The names in `path`, as `OsStr::as_encoded_bytes` gives them.
fn names(path: &Path) -> Vec<Vec<u8>> {
    std::fs::read_dir(path)
        .expect("read_dir")
        .filter_map(Result::ok)
        .map(|e| e.file_name().as_encoded_bytes().to_vec())
        .collect()
}

#[cfg(target_os = "linux")]
fn statx_all(path: &Path, names: &[Vec<u8>]) -> u64 {
    use rustix::fs::{AtFlags, StatxFlags};
    let fd = open_dir(path).expect("open dir");
    names
        .iter()
        .filter_map(|n| {
            rustix::fs::statx(
                &fd,
                &*from_bytes_ref(n),
                AtFlags::SYMLINK_NOFOLLOW,
                StatxFlags::BASIC_STATS,
            )
            .ok()
        })
        .map(|s| s.stx_size)
        .sum()
}

#[cfg(all(unix, not(target_os = "linux")))]
fn statx_all(path: &Path, names: &[Vec<u8>]) -> u64 {
    let fd = open_dir(path).expect("open dir");
    names
        .iter()
        .filter_map(|n| {
            rustix::fs::statat(
                &fd,
                &*from_bytes_ref(n),
                rustix::fs::AtFlags::SYMLINK_NOFOLLOW,
            )
            .ok()
        })
        .map(|s| u64::try_from(s.st_size).unwrap_or(0))
        .sum()
}

#[cfg(not(unix))]
fn statx_all(path: &Path, names: &[Vec<u8>]) -> u64 {
    names
        .iter()
        .filter_map(|n| std::fs::symlink_metadata(path.join(&*from_bytes_ref(n))).ok())
        .map(|m| m.len())
        .sum()
}

fn stat_parallel(path: &Path, names: &[Vec<u8>]) -> u64 {
    names
        .par_iter()
        .filter_map(|n| std::fs::symlink_metadata(path.join(&*from_bytes_ref(n))).ok())
        .map(|m| m.len())
        .sum()
}

fn walk_parallel(path: &Path) -> u64 {
    let mut count = 0u64;
    let mut dirs = vec![path.to_path_buf()];
    while !dirs.is_empty() {
        let (files, next): (Vec<u64>, Vec<Vec<std::path::PathBuf>>) = dirs
            .par_iter()
            .map(|d| {
                let mut f = 0u64;
                let mut sub = Vec::new();
                if let Ok(rd) = std::fs::read_dir(d) {
                    for e in rd.flatten() {
                        match e.file_type() {
                            Ok(t) if t.is_dir() => sub.push(e.path()),
                            Ok(_) => f += 1,
                            Err(_) => {}
                        }
                    }
                }
                (f, sub)
            })
            .unzip();
        count += files.iter().sum::<u64>();
        dirs = next.into_iter().flatten().collect();
    }
    count
}

/// The longest a listing may take before the bench gives up on it: far
/// beyond any budget, short of hanging CI.
const STREAM_DEADLINE: Duration = Duration::from_secs(120);

/// Open `path` through the core provider; return (open, first batch, complete) durations.
fn stream(app: &skwir_core::App, path: &Path) -> (Duration, Duration, Duration) {
    use skwir_core::location::{ListingEvent, Location};
    let t = Instant::now();
    let open = app.open_location(&Location::from_path(path)).expect("open");
    let opened = t.elapsed();
    let rx = open.events();
    let mut first = None;
    let complete;
    loop {
        let left = STREAM_DEADLINE.saturating_sub(t.elapsed());
        match rx
            .recv_timeout(left)
            .unwrap_or_else(|e| panic!("listing {} did not complete: {e}", path.display()))
        {
            ListingEvent::Added(_) => {
                first.get_or_insert_with(|| t.elapsed());
            }
            ListingEvent::Complete => {
                complete = t.elapsed();
                break;
            }
            ListingEvent::Error(e) => panic!("listing error: {e}"),
            _ => {}
        }
    }
    open.close();
    (opened, first.unwrap_or(complete), complete)
}

/// Request thumbnails for `paths`, of type `mime`, through a fresh app with
/// the providers the thumbnails plugin registers for images, the cache at
/// `cache`; return the time until every one is `Ready`, divided by the
/// count.
fn thumbs_pass(paths: &[std::path::PathBuf], mime: &str, cache: &Path, scratch: &Path) -> Duration {
    use skwir_core::scheduler::Priority;
    use skwir_core::thumbs::{ThumbRequest, ThumbSize, ThumbState};
    use skwir_platform::thumb_providers::{FreedesktopCache, ImageDecoder};
    use skwir_platform::thumbnails::ThumbCache;
    let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(scratch)).expect("app");
    app.thumbnails.register(
        "bench",
        std::sync::Arc::new(FreedesktopCache::at(ThumbCache::at(cache), true)),
    );
    app.thumbnails
        .register("bench", std::sync::Arc::new(ImageDecoder));
    let reqs: Vec<ThumbRequest> = paths
        .iter()
        .map(|p| ThumbRequest {
            entry: skwir_core::op::EntryRef::from_path(p).expect("stat"),
            mime: Some(mime.into()),
            mtime: None,
            size: ThumbSize::Normal,
        })
        .collect();
    let t = Instant::now();
    for r in &reqs {
        app.thumbnails.get(r.clone(), Priority::Visible);
    }
    let mut pending: Vec<&ThumbRequest> = reqs.iter().collect();
    while !pending.is_empty() {
        pending.retain(
            |r| match app.thumbnails.get((*r).clone(), Priority::Visible) {
                ThumbState::Ready(_) => false,
                ThumbState::Unavailable => {
                    panic!("thumbnail unavailable: {}", r.entry.path.display())
                }
                ThumbState::Pending => true,
            },
        );
        if !pending.is_empty() {
            std::thread::sleep(Duration::from_micros(200));
        }
    }
    let elapsed = t.elapsed();
    // Each is kept once it is shown: the warm pass that follows reads every
    // one from the cache, none drawn again.
    let kept = ThumbCache::at(cache);
    let deadline = Instant::now() + Duration::from_secs(30);
    for p in paths {
        while kept
            .lookup(p, skwir_platform::thumbnails::ThumbSize::Normal)
            .is_none()
        {
            assert!(Instant::now() < deadline, "not kept: {}", p.display());
            std::thread::sleep(Duration::from_micros(200));
        }
    }
    elapsed / u32::try_from(paths.len()).unwrap_or(1)
}

/// Cold and warm thumbnail timings over the first 200 images of `dir`.
fn thumbs(root: &Path, dir: &Path, runs: usize) -> (Stat, Stat) {
    let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .expect("images dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .collect();
    paths.sort();
    paths.truncate(200);
    thumbs_timed(root, &canonical(paths), "image/png", runs)
}

/// Cold and warm thumbnail timings of 200 drawings
/// (`generate::drawings`), written beside the trees for the measurement
/// and removed after it.
fn drawings(root: &Path, runs: usize) -> (Stat, Stat) {
    let dir = tempfile::Builder::new()
        .prefix(".drawings-")
        .tempdir_in(root)
        .expect("drawings dir");
    crate::generate::drawings(dir.path(), 200).expect("drawings");
    let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(dir.path())
        .expect("drawings dir")
        .flatten()
        .map(|e| e.path())
        .collect();
    paths.sort();
    thumbs_timed(root, &canonical(paths), "image/svg+xml", runs)
}

fn canonical(paths: Vec<std::path::PathBuf>) -> Vec<std::path::PathBuf> {
    paths
        .into_iter()
        .map(|p| skwir_core::os_path::canonical(p).expect("canonical"))
        .collect()
}

/// Cold and warm thumbnail timings of `paths`, each run with a fresh
/// thumbnail cache beside the trees, on the same disk (a cache on tmpfs
/// would make write-back look free).
fn thumbs_timed(
    root: &Path,
    paths: &[std::path::PathBuf],
    mime: &str,
    runs: usize,
) -> (Stat, Stat) {
    let mut cold = Vec::new();
    let mut warm = Vec::new();
    for _ in 0..runs {
        let scratch = tempfile::Builder::new()
            .prefix(".thumbs-")
            .tempdir_in(root)
            .expect("scratch dir");
        let cache = scratch.path().join("thumbnails");
        cold.push(thumbs_pass(paths, mime, &cache, scratch.path()));
        warm.push(thumbs_pass(paths, mime, &cache, scratch.path()));
    }
    (Stat::of(cold), Stat::of(warm))
}

/// An app with the tags plugin and every other notes store's (ADR-027),
/// as the application runs them, and the query plugin to search with it.
pub fn tags_app() -> std::sync::Arc<skwir_core::App> {
    let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(
        std::env::temp_dir().join("skwir-bench-tags"),
    ))
    .expect("app");
    app.plugins.add(
        std::sync::Arc::new(skwir_plugin_tags::TagsPlugin::default()),
        &app,
    );
    app.plugins
        .add(std::sync::Arc::new(skwir_plugin_xmp::XmpPlugin), &app);
    app.plugins.add(
        std::sync::Arc::new(skwir_plugin_tagspaces::TagSpacesPlugin),
        &app,
    );
    app.plugins.add(
        std::sync::Arc::new(skwir_plugin_name_tags::NameTagsPlugin),
        &app,
    );
    app.plugins.add(
        std::sync::Arc::new(skwir_plugin_query::QueryPlugin::default()),
        &app,
    );
    app
}

/// The metadata providers over every entry of `dir`: stat-ed once, then
/// filled afresh each run.
fn tags_fill(app: &skwir_core::App, dir: &Path, runs: usize) -> Stat {
    let entries: Vec<skwir_core::Entry> = std::fs::read_dir(dir)
        .expect("read dir")
        .flatten()
        .filter_map(|e| skwir_core::fs::stat_path(&e.path()))
        .collect();
    Stat::of(
        (0..runs)
            .map(|_| {
                let mut batch = entries.clone();
                let t = Instant::now();
                app.metadata.fill(dir, &mut batch);
                let took = t.elapsed();
                std::hint::black_box(batch);
                took
            })
            .collect(),
    )
}

/// A search measured: until its first file, until `Complete`, and how
/// many it found.
pub struct Searched {
    pub first: Option<Duration>,
    pub complete: Duration,
    pub found: usize,
}

/// Search `expr` under `root` through the query plugin.
pub fn search(app: &skwir_core::App, expr: &str, root: &Path) -> Searched {
    use skwir_core::location::ListingEvent;
    let t = Instant::now();
    let location = skwir_plugin_query::location_for(expr, Some(root));
    let open = app.open_location(&location).expect("open search");
    let mut found = 0;
    let mut first = None;
    loop {
        let left = STREAM_DEADLINE.saturating_sub(t.elapsed());
        match open
            .events()
            .recv_timeout(left)
            .unwrap_or_else(|e| panic!("search {expr} did not complete: {e}"))
        {
            ListingEvent::Added(batch) => {
                first.get_or_insert_with(|| t.elapsed());
                found += batch.len();
            }
            ListingEvent::Complete => break,
            ListingEvent::Error(e) => panic!("search error: {e}"),
            _ => {}
        }
    }
    let complete = t.elapsed();
    open.close();
    Searched {
        first,
        complete,
        found,
    }
}

/// `tag:` over the whole of `profile`'s tree, when the generator could tag
/// it: only the deep tree, `NONE` otherwise. Measured once every other
/// measurement is done: reading a million files' attributes leaves the
/// kernel reclaiming for a moment, which would slow what comes next.
pub fn tag_search(root: &Path, profile: Profile, runs: usize) -> Stat {
    let dir = root.join(profile.name());
    if profile != Profile::Deep1m || !tagged(&dir) {
        return Stat::NONE;
    }
    let tags = tags_app();
    let root = skwir_core::os_path::canonical(&dir).expect("tree");
    let expr = format!("tag:{}", crate::generate::TAG);
    Stat::of(
        (0..runs)
            .map(|_| {
                let searched = search(&tags, &expr, &root);
                assert_eq!(searched.found, 1000, "one file in a thousand is tagged");
                searched.complete
            })
            .collect(),
    )
}

/// The whole tree searched by a name, through the query plugin: one file
/// in each of its folders found, the walk timed until it completes.
pub fn name_search(root: &Path, profile: Profile, runs: usize) -> Stat {
    let dir = root.join(profile.name());
    if profile != Profile::Deep1m || !dir.is_dir() {
        return Stat::NONE;
    }
    let app = tags_app();
    let root = skwir_core::os_path::canonical(&dir).expect("tree");
    Stat::of(
        (0..runs)
            .map(|_| {
                let searched = search(&app, "f007", &root);
                assert_eq!(searched.found, 10_000, "f007 in each of the leaf folders");
                searched.complete
            })
            .collect(),
    )
}

/// The whole tree searched by a name ten files of each folder hold: 100,000
/// results, the walk timed until it completes.
pub fn name_search_many(root: &Path, profile: Profile, runs: usize) -> Stat {
    let dir = root.join(profile.name());
    if profile != Profile::Deep1m || !dir.is_dir() {
        return Stat::NONE;
    }
    let app = tags_app();
    let root = skwir_core::os_path::canonical(&dir).expect("tree");
    Stat::of(
        (0..runs)
            .map(|_| {
                let searched = search(&app, "f00", &root);
                assert_eq!(
                    searched.found, 100_000,
                    "f000 to f009 in each of the leaf folders"
                );
                searched.complete
            })
            .collect(),
    )
}

/// The tags of the whole tree browsed as folders (ADR-032): counted once in
/// full, then checked again `runs` times (F5), each check finding nothing
/// changed, timed until it ends.
pub fn tags_check(root: &Path, profile: Profile, runs: usize) -> Stat {
    use skwir_core::command::{Invocation, Outcome};
    let dir = root.join(profile.name());
    if profile != Profile::Deep1m || !tagged(&dir) {
        return Stat::NONE;
    }
    let app = tags_app();
    let root = skwir_core::os_path::canonical(&dir).expect("tree");
    let pane = app.workspace.read().active_id();
    let call = |name: &str, args: serde_json::Value| {
        app.dispatch(&Invocation::with_args(name, &args))
            .expect(name)
    };
    let counted = || {
        let Outcome::Value(v) = call(
            "tags.counted",
            serde_json::json!({ "root": skwir_core::os_path::PathArg::from(root.as_path()) }),
        ) else {
            panic!("tags.counted answers a value");
        };
        v
    };
    let location = skwir_plugin_tags::location::Address {
        scope: Some(root.clone()),
        ..Default::default()
    }
    .location();
    app.navigate(pane, &location).expect("navigate");
    // Its listing completes once the full count ends.
    assert!(app.pump_until_complete(pane, Duration::from_secs(600)));
    assert!(
        counted()["counted"].is_u64(),
        "a full count covers the tree"
    );
    Stat::of(
        (0..runs)
            .map(|_| {
                let t = Instant::now();
                call("refresh", serde_json::json!({ "pane": pane }));
                while counted()["counting"] == true {
                    app.pump();
                    std::thread::sleep(Duration::from_millis(1));
                }
                t.elapsed()
            })
            .collect(),
    )
}

/// The tags index at the scale of a large library: 500 000 tagged files
/// in 20 000 folders under a home folder, learned, counted, changed. The
/// index writes to a cache of its own, emptied first.
pub fn tags_index(profile: Profile, runs: usize) -> (Stat, Stat, Stat) {
    use skwir_plugin_tags::index::TagIndex;
    if profile != Profile::Deep1m {
        return (Stat::NONE, Stat::NONE, Stat::NONE);
    }
    let app = tags_app();
    let home = std::env::home_dir().expect("home");
    let words = [
        "vacation", "alps", "work", "family", "2024", "todo", "receipts", "kids",
    ];
    let file = |i: usize| {
        home.join(format!(
            "Pictures/{}/{}/IMG_{i:06}.jpg",
            2000 + i % 25,
            i % 800
        ))
    };
    let tags = |i: usize| -> Vec<String> {
        (0..=(i % 3))
            .map(|k| words[(i + k * 3) % 8].to_owned())
            .collect()
    };
    let (mut learn, mut tally, mut change) = (Vec::new(), Vec::new(), Vec::new());
    for run in 0..runs {
        // A cache of its own each run: the last run's index may still be
        // writing to its own.
        let cache = std::env::temp_dir().join(format!("skwir-bench-tags-index-{run}"));
        let _ = std::fs::remove_dir_all(&cache);
        let slot = skwir_core::cache::Cache::new(&cache).namespace("tags");
        let index = TagIndex::new(Some(slot), &app, skwir_core::CancelToken::new());
        let t = Instant::now();
        for batch in (0..500_000).collect::<Vec<usize>>().chunks(2_000) {
            index.learn(batch.iter().map(|&i| (file(i), tags(i))).collect());
        }
        learn.push(t.elapsed());
        let t = Instant::now();
        let (counted, files) = index.tally(&home);
        tally.push(t.elapsed());
        assert_eq!((counted.len(), files), (8, 500_000));
        index.write_now();
        let t = Instant::now();
        index.learn(vec![(file(run), vec!["changed".into()])]);
        index.write_now();
        change.push(t.elapsed());
    }
    (Stat::of(learn), Stat::of(tally), Stat::of(change))
}

/// The Usage view's scan of the whole tree through `usage.scan`, as
/// Refresh asks it (`force`), until the status says it ended. The first
/// scan, which places the watches, is not timed.
pub fn usage_scan(root: &Path, profile: Profile, runs: usize) -> Stat {
    if profile == Profile::Images10k {
        return Stat::NONE;
    }
    Stat::of(usage_scans(root, profile, runs))
}

/// Each of `runs` scans of [`usage_scan`].
pub fn usage_scans(root: &Path, profile: Profile, runs: usize) -> Vec<Duration> {
    use skwir_core::command::{Invocation, Outcome};
    let dir = skwir_core::os_path::canonical(root.join(profile.name())).expect("tree");
    let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(
        std::env::temp_dir().join("skwir-bench-usage"),
    ))
    .expect("app");
    app.plugins.add(
        std::sync::Arc::new(skwir_plugin_usage::UsagePlugin::default()),
        &app,
    );
    let pane = app.workspace.read().active_id();
    let scan = || {
        let t = Instant::now();
        app.dispatch(&Invocation::with_args(
            "usage.scan",
            &serde_json::json!({
                "pane": pane,
                "path": skwir_core::os_path::PathArg::from(dir.as_path()),
                "force": true,
            }),
        ))
        .expect("usage.scan");
        loop {
            let Ok(Outcome::Value(status)) = app.dispatch(&Invocation::with_args(
                "usage.status",
                &serde_json::json!({ "pane": pane }),
            )) else {
                panic!("usage.status answers a value");
            };
            if status["scanning"] == false {
                // The generator's markers are files too.
                assert!(
                    status["files"].as_u64() >= Some(profile.file_count()),
                    "every file counted"
                );
                return t.elapsed();
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    scan();
    (0..runs).map(|_| scan()).collect()
}

/// The listing's own work at the scale of a big folder, in memory: see
/// `Report::listing_sort_hydrate` and `listing_sort_update`.
pub fn listing_sort(profile: Profile, runs: usize) -> (Stat, Stat) {
    use skwir_core::entry::{Entry, EntryId, EntryKind, Provenance, Value, keys};
    use skwir_core::location::{Listing, ListingEvent, SortKey, SortSpec};
    if profile != Profile::Flat100k {
        return (Stat::NONE, Stat::NONE);
    }
    let n: u64 = 100_000;
    let bare = |ino: u64| {
        Entry::new(
            EntryId {
                file: skwir_core::FileId::new(1, ino),
                at: 0,
            },
            format!("IMG_{:06}.jpg", ino.wrapping_mul(7_919) % n),
            EntryKind::File,
        )
    };
    let stated = |ino: u64, size: u64| {
        let mut e = bare(ino);
        e.metadata
            .set(keys::SIZE, Value::UInt(size), Provenance::Filesystem);
        e
    };
    let spec = SortSpec {
        key: SortKey::Size,
        ..SortSpec::default()
    };
    let (mut hydrate, mut update) = (Vec::new(), Vec::new());
    for _ in 0..runs {
        let mut listing = Listing::default();
        for batch in (0..n).collect::<Vec<u64>>().chunks(1_024) {
            listing.apply(ListingEvent::Added(
                batch.iter().map(|&i| bare(i)).collect(),
            ));
        }
        listing.apply(ListingEvent::Complete);
        std::hint::black_box(listing.sorted(spec));
        let batches: Vec<Vec<Entry>> = (0..n)
            .collect::<Vec<u64>>()
            .chunks(1_024)
            .map(|batch| {
                batch
                    .iter()
                    .map(|&i| stated(i, i.wrapping_mul(2_654_435_761) % 1_000_000))
                    .collect()
            })
            .collect();
        let grown = stated(n / 2, 2_000_000);
        let t = Instant::now();
        for batch in batches {
            listing.apply(ListingEvent::Updated(batch));
            std::hint::black_box(listing.sorted(spec));
        }
        hydrate.push(t.elapsed());
        let t = Instant::now();
        listing.apply(ListingEvent::Updated(vec![grown]));
        std::hint::black_box(listing.sorted(spec));
        update.push(t.elapsed());
    }
    (Stat::of(hydrate), Stat::of(update))
}

/// [`Report::packages_asked`]. The folders are named as a store of
/// packages' versions names them (`/nix/store`'s), a few hundred
/// extensions among them, one in ten an application.
pub fn packages_asked(profile: Profile, runs: usize) -> Stat {
    use skwir_core::entry::{Entry, EntryId, EntryKind};
    if profile != Profile::Flat100k {
        return Stat::NONE;
    }
    let n: u64 = 100_000;
    let folders: Vec<Entry> = (0..n)
        .map(|i| {
            let extension = if i % 10 == 0 {
                "app".to_owned()
            } else {
                (i % 300).to_string()
            };
            Entry::new(
                EntryId {
                    file: skwir_core::FileId::new(1, i),
                    at: 0,
                },
                format!("{:032x}-name-1.{extension}", i.wrapping_mul(2_654_435_761)),
                EntryKind::Directory,
            )
        })
        .collect();
    let ask = || folders.iter().filter(|e| e.is_dir()).count();
    // The first pass asks the test once an extension.
    assert_eq!(ask(), 90_000, "the test standing in is installed");
    let samples = (0..runs)
        .map(|_| {
            let t = Instant::now();
            std::hint::black_box(ask());
            t.elapsed()
        })
        .collect();
    Stat::of(samples)
}

/// [`Report::folder_whole`]: `dir` gone to in the pane of an app of its
/// own each run (one that went there before keeps its listing, for Back),
/// until the pane's listing is whole and its order read.
fn folder_whole(dir: &Path, runs: usize) -> Stat {
    use skwir_core::location::Location;
    let dir = skwir_core::os_path::canonical(dir).expect("tree");
    let samples = (0..runs)
        .map(|_| {
            let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(
                std::env::temp_dir().join("skwir-bench"),
            ))
            .expect("app");
            let pane = app.workspace.read().active_id();
            let t = Instant::now();
            app.navigate(pane, &Location::from_path(&dir))
                .expect("navigate");
            assert!(
                app.pump_until_complete(pane, STREAM_DEADLINE),
                "listing {} did not complete",
                dir.display()
            );
            let shown = {
                let ws = app.workspace.read();
                let pane = ws.pane(pane).expect("pane");
                pane.listing.order_shown(pane.sorting()).len()
            };
            let took = t.elapsed();
            assert!(
                u64::try_from(shown).unwrap_or(u64::MAX) >= Profile::Flat100k.file_count(),
                "every file shown"
            );
            took
        })
        .collect();
    Stat::of(samples)
}

/// [`Report::collate_keys`] and the three after it, in their order: the
/// names of `dir`, read once before, keyed by English's collation and by
/// the folded one, then sorted; and each tested against a beginning none
/// has. Says what the keys weigh, beside the names.
fn collate(dir: &Path, runs: usize, want: impl Fn(&str) -> bool) -> [Stat; 4] {
    use skwir_core::collate::Collation;
    let names: Vec<std::ffi::OsString> = std::fs::read_dir(dir)
        .expect("tree")
        .map(|e| e.expect("entry").file_name())
        .collect();
    let english = Collation::of(Some("en-US"));
    let folded = Collation::folded();
    let keys = |collation: &Collation| {
        let mut keys: Vec<Box<[u8]>> = names.iter().map(|n| collation.sort_key(n)).collect();
        keys.sort_unstable();
        keys
    };
    let weigh = |collation: &Collation| -> usize { keys(collation).iter().map(|k| k.len()).sum() };
    let name_bytes: usize = names.iter().map(|n| n.len()).sum();
    if want("collate_keys_us") || want("collate_keys_folded_us") {
        eprintln!(
            "bench: {} names of {name_bytes} bytes keyed in {} bytes by English's collation, {} folded",
            names.len(),
            weigh(&english),
            weigh(&folded)
        );
    }
    if want("collate_prefix_us") {
        // Its first beginning reads the locale's ASCII once (`Prefix`).
        let t = Instant::now();
        std::hint::black_box(Collation::of(Some("en-US")).prefix("f"));
        eprintln!(
            "bench: English's collation and its first beginning made in {} us",
            t.elapsed().as_micros()
        );
    }
    let begun = |collation: &Collation| {
        let prefix = collation.prefix("file-1");
        timed(runs, || names.iter().filter(|n| prefix.begins(n)).count())
    };
    [
        measured(want("collate_keys_us"), || {
            timed(runs, || keys(&english).len())
        }),
        measured(want("collate_keys_folded_us"), || {
            timed(runs, || keys(&folded).len())
        }),
        measured(want("collate_prefix_us"), || begun(&english)),
        measured(want("collate_prefix_folded_us"), || begun(&folded)),
    ]
}

/// [`Report::mime_by_name`]: the names of `dir`, typed one by one, the
/// database loaded before.
fn mime_by_name(dir: &Path, profile: Profile, runs: usize) -> Stat {
    if profile == Profile::Deep1m {
        return Stat::NONE;
    }
    let names: Vec<std::ffi::OsString> = std::fs::read_dir(dir)
        .expect("tree")
        .map(|e| e.expect("entry").file_name())
        .collect();
    std::hint::black_box(skwir_platform::mime::by_name(std::ffi::OsStr::new(
        "warm.txt",
    )));
    timed(runs, || {
        names
            .iter()
            .filter(|name| skwir_platform::mime::by_name(name).is_some())
            .count()
    })
}

/// [`Report::entry_at_selection`]: `dir` listed in a pane of `app`, all
/// of it selected; then each selected entry found by its reference, as
/// `tags.toggle` finds what it toggles. Only the finding is timed.
fn entry_at_selection(app: &skwir_core::App, dir: &Path, runs: usize) -> Stat {
    use skwir_core::command::Invocation;
    use skwir_core::location::Location;
    let dir = skwir_core::os_path::canonical(dir).expect("tree");
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::from_path(&dir))
        .expect("navigate");
    assert!(
        app.pump_until_complete(pane, STREAM_DEADLINE),
        "listing {} did not complete",
        dir.display()
    );
    app.dispatch(&Invocation::with_args(
        "select_all",
        &serde_json::json!({ "pane": pane }),
    ))
    .expect("select_all");
    let refs = app.selected_refs(pane);
    assert!(
        u64::try_from(refs.len()).unwrap_or(u64::MAX) >= Profile::Flat100k.file_count(),
        "every file selected"
    );
    timed(runs, || {
        let ws = app.workspace.read();
        let found = refs
            .iter()
            .filter(|r| {
                ws.pane(pane)
                    .and_then(|p| p.entry_at(r.id, &r.path))
                    .is_some()
            })
            .count();
        assert_eq!(found, refs.len(), "every selected entry found");
        found
    })
}

/// How many items arrive in [`arriving_stands`].
const ARRIVING: usize = 10_000;

/// [`Report::arriving_stands`]: `dir` listed in a pane of `app` (sorted by
/// name), and `ARRIVING` items arriving in it, named after every tenth of
/// its files so they stand all along its order, each a file with a size,
/// as what a copy brings is read; only the placing is timed.
fn arriving_stands(app: &skwir_core::App, dir: &Path, runs: usize) -> Stat {
    let (pane, likes) = arriving_likes(app, dir, 10, ARRIVING);
    timed(runs, || {
        let ws = app.workspace.read();
        let pane = ws.pane(pane).expect("pane");
        let likes: Vec<&skwir_core::Entry> = likes.iter().collect();
        let stands = pane.stands(&likes);
        assert!(stands.iter().all(Option::is_some), "each shown");
        stands.len()
    })
}

/// How many items arrive in [`arriving_placed_again`].
const ARRIVING_AGAIN: usize = 100_000;

/// [`Report::arriving_placed_again`]: `dir` listed in a pane of `app`, and
/// `ARRIVING_AGAIN` items arriving in it, one beside each of its files,
/// keyed once for the pane's order as a pane keys them; only the placing
/// again is timed.
fn arriving_placed_again(app: &skwir_core::App, dir: &Path, runs: usize) -> Stat {
    let (pane, likes) = arriving_likes(app, dir, 1, ARRIVING_AGAIN);
    let (sort, keyed) = {
        let ws = app.workspace.read();
        let pane = ws.pane(pane).expect("pane");
        let (sort, _) = pane.keying(&pane.listing);
        let likes: Vec<&skwir_core::Entry> = likes.iter().collect();
        let keyed: Vec<skwir_core::location::Keyed> = pane
            .keyed(&sort, &likes)
            .into_iter()
            .map(|keyed| keyed.expect("each shown"))
            .collect();
        (sort, keyed)
    };
    let mut keyed: Vec<&skwir_core::location::Keyed> = keyed.iter().collect();
    keyed.sort_by(|a, b| a.against(b));
    timed(runs, || {
        let ws = app.workspace.read();
        let pane = ws.pane(pane).expect("pane");
        let at = pane.listing.stand(&sort, &keyed).expect("keyed for it");
        assert!(at.windows(2).all(|two| two[0] <= two[1]), "in order");
        at.len()
    })
}

/// `dir` listed in a pane of `app`, sorted by name, and `count` items
/// arriving in it, named after every `every`th of its files so they stand
/// all along its order, each a file with a size, as what a copy brings is
/// read.
fn arriving_likes(
    app: &skwir_core::App,
    dir: &Path,
    every: usize,
    count: usize,
) -> (skwir_core::workspace::PaneId, Vec<skwir_core::Entry>) {
    use skwir_core::entry::{Entry, EntryKind, Provenance, Value, keys};
    use skwir_core::location::Location;
    let dir = skwir_core::os_path::canonical(dir).expect("tree");
    let pane = app.workspace.read().active_id();
    app.navigate(pane, &Location::from_path(&dir))
        .expect("navigate");
    assert!(
        app.pump_until_complete(pane, STREAM_DEADLINE),
        "listing {} did not complete",
        dir.display()
    );
    let likes: Vec<Entry> = {
        let ws = app.workspace.read();
        let listing = &ws.pane(pane).expect("pane").listing;
        // Shown ones alone: the tree's marker (`.skwir-bench-complete`) is
        // hidden, and where a filesystem lists it among the first (ext4
        // does) its copy would be one no pane shows.
        listing
            .iter()
            .filter(|e| !e.is_hidden())
            .step_by(every)
            .take(count)
            .map(|e| {
                let mut name = e.name.clone();
                name.push(" (copy)");
                let mut like = Entry::new(e.id, name, EntryKind::File);
                like.metadata
                    .set(keys::SIZE, Value::UInt(4096), Provenance::Filesystem);
                like
            })
            .collect()
    };
    assert_eq!(likes.len(), count, "as many arriving");
    (pane, likes)
}

/// How many empty files [`delete_tail`] makes, and deletes every other of.
const DELETE_TAIL_FILES: usize = 20_000;

/// [`Report::delete_tail`]: each run in a scratch folder of its own under
/// the tests' folder of the cache (a real disk, never tmpfs), made afresh
/// and removed after.
fn delete_tail(runs: usize) -> Stat {
    use skwir_core::op::{Delete, EntryRef, Operation, Plan};
    // The tests' folder, `~/.cache/skwir-tests` on every system.
    let base = skwir_core::xdg::tools::cache_home()
        .expect("a cache folder")
        .join("skwir-tests");
    std::fs::create_dir_all(&base).expect("tests' folder");
    let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(
        std::env::temp_dir().join("skwir-bench-delete"),
    ))
    .expect("app");
    Stat::of(
        (0..runs)
            .map(|_| {
                let scratch = tempfile::Builder::new()
                    .prefix("bench-delete-tail-")
                    .tempdir_in(&base)
                    .expect("scratch folder");
                let name = |i: usize| scratch.path().join(format!("file-{i:05}"));
                for i in 0..DELETE_TAIL_FILES {
                    std::fs::File::create(name(i)).expect("file");
                }
                let steps: Vec<Box<dyn Operation>> = (0..DELETE_TAIL_FILES)
                    .step_by(2)
                    .map(|i| -> Box<dyn Operation> {
                        Box::new(Delete {
                            entry: EntryRef::from_path(name(i)).expect("stat"),
                        })
                    })
                    .collect();
                let plan = Plan::with_steps(skwir_core::words::Words::as_written("Delete"), steps);
                let t = Instant::now();
                let done = app.executor.execute_blocking(&plan, app.lifetime());
                let took = t.elapsed();
                assert_eq!(
                    (done.applied, done.error),
                    (DELETE_TAIL_FILES / 2, None),
                    "every step deleted its file"
                );
                took
            })
            .collect(),
    )
}

/// [`Report::tags_forget`]: 100 000 tagged files in one folder learned
/// by an index writing to a cache of its own, emptied first, then the
/// folder said gone.
fn tags_forget(runs: usize) -> Stat {
    use skwir_plugin_tags::index::TagIndex;
    let app = tags_app();
    let folder = std::env::home_dir()
        .expect("home")
        .join("Pictures/bench-forget");
    let words = ["vacation", "alps", "work", "family"];
    Stat::of(
        (0..runs)
            .map(|run| {
                let cache = std::env::temp_dir().join(format!("skwir-bench-tags-forget-{run}"));
                let _ = std::fs::remove_dir_all(&cache);
                let slot = skwir_core::cache::Cache::new(&cache).namespace("tags");
                let index = TagIndex::new(Some(slot), &app, skwir_core::CancelToken::new());
                for batch in (0..100_000).collect::<Vec<usize>>().chunks(2_000) {
                    index.learn(
                        batch
                            .iter()
                            .map(|&i| {
                                (
                                    folder.join(format!("IMG_{i:06}.jpg")),
                                    vec![words[i % 4].to_owned()],
                                )
                            })
                            .collect(),
                    );
                }
                index.write_now();
                let t = Instant::now();
                index.moved(&[(folder.clone(), None)]);
                let took = t.elapsed();
                let (_, files) = index.tally(&folder);
                assert_eq!(files, 0, "the folder's files forgotten");
                took
            })
            .collect(),
    )
}

/// [`Report::history_put`]: what `Executor`'s journal does as an action
/// joins it, through the footprints it keeps: 200 entries each of a file
/// made in 1 000 folders of its own (bounded to those folders, the most a
/// kept footprint holds, all in one folder, so no quick answer), then an
/// action of 10 000 files made in 1 000 folders of its own, bounded so,
/// and compared with each.
fn history_put(runs: usize) -> Stat {
    use skwir_core::op::footprint::{Footprint, KEPT_CLAIMS, Kept};
    let root = Path::new("/bench/history");
    let action = |n: usize, files: usize| {
        Footprint::of_steps((0..files).map(|i| {
            let folder = root.join(format!("{n}-{}", i % KEPT_CLAIMS));
            Some(Footprint::default().made(&folder.join(format!("it's {i}.txt"))))
        }))
    };
    let entries: Vec<Kept> = (0..200)
        .map(|n| Kept::new(&action(n, KEPT_CLAIMS)))
        .collect();
    let new = action(200, 10 * KEPT_CLAIMS);
    Stat::of(
        (0..runs)
            .map(|_| {
                let t = Instant::now();
                let kept = Kept::new(&new);
                let met = entries.iter().filter(|e| e.conflicts(&kept)).count();
                let took = t.elapsed();
                assert_eq!(met, 0, "folders of their own: none meets it");
                took
            })
            .collect(),
    )
}

/// The files an action of [`history_put_folder`] and [`history_read`]
/// names right below their one folder: as many claims as a kept footprint
/// holds without being widened (a name made claims the file and its name).
const FOLDER_ACTION_FILES: usize = 400;

/// The folder [`history_put_folder`] and [`history_read`] name files in.
const HISTORY_FOLDER: &str = "/bench/history/photos";

/// The footprint of action `n` of [`history_put_folder`]: its files made
/// right below one folder, names of its own.
fn folder_action(n: usize) -> skwir_core::op::footprint::Footprint {
    use skwir_core::op::footprint::Footprint;
    let folder = Path::new(HISTORY_FOLDER);
    Footprint::of_steps(
        (0..FOLDER_ACTION_FILES)
            .map(|i| Some(Footprint::default().made(&folder.join(format!("it's {n}-{i}.jpg"))))),
    )
}

/// [`Report::history_put_folder`]: 200 kept entries of actions in one
/// folder, then a new one bounded and compared with each.
fn history_put_folder(runs: usize) -> Stat {
    use skwir_core::op::footprint::Kept;
    let entries: Vec<Kept> = (0..200).map(|n| Kept::new(&folder_action(n))).collect();
    let new = folder_action(200);
    Stat::of(
        (0..runs)
            .map(|_| {
                let t = Instant::now();
                let kept = Kept::new(&new);
                let met = entries.iter().filter(|e| e.conflicts(&kept)).count();
                let took = t.elapsed();
                assert_eq!(met, 0, "names of their own: none meets it");
                took
            })
            .collect(),
    )
}

/// [`Report::history_meets_whole`]: 200 kept entries of actions in one
/// folder, and a copy of 100 000 files into it compared with each whole.
fn history_meets_whole(runs: usize) -> Stat {
    use skwir_core::op::footprint::{Footprint, Kept};
    let entries: Vec<Kept> = (0..200).map(|n| Kept::new(&folder_action(n))).collect();
    let folder = Path::new(HISTORY_FOLDER);
    let copy = std::sync::Arc::new(Footprint::of_steps((0..100_000).map(|i| {
        Some(
            Footprint::default()
                .read(&Path::new("/bench/card").join(format!("IMG_{i:06}.jpg")))
                .settles_name(&folder.join(format!("IMG_{i:06}.jpg")), true),
        )
    })));
    Stat::of(
        (0..runs)
            .map(|_| {
                let t = Instant::now();
                let whole = Kept::exact(&copy);
                let met = entries.iter().filter(|e| e.conflicts(&whole)).count();
                let took = t.elapsed();
                assert_eq!(met, 0, "names of their own: none meets it");
                took
            })
            .collect(),
    )
}

/// A step of [`history_read`]: action `n`'s files made in one folder, on
/// no disk, waiting for `open` where one is given.
#[derive(Clone, Debug)]
struct Marks {
    n: usize,
    open: Option<std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>>,
}

impl skwir_core::op::Operation for Marks {
    fn kind(&self) -> &'static str {
        "bench.marks"
    }
    fn args(&self) -> serde_json::Value {
        serde_json::json!({ "n": self.n })
    }
    fn describe(&self) -> skwir_core::op::Change {
        skwir_core::op::Change::Create {
            path: Path::new(HISTORY_FOLDER).join(format!("it's {}-0.jpg", self.n)),
            directory: false,
            words: None,
        }
    }
    fn check(&self, _: &skwir_core::op::StepContext) -> skwir_core::op::StepStatus {
        skwir_core::op::StepStatus::Pending { reversible: true }
    }
    fn apply(
        &self,
        _: &skwir_core::op::StepContext,
    ) -> anyhow::Result<Option<Box<dyn skwir_core::op::Operation>>> {
        if let Some(open) = &self.open {
            let mut opened = open.0.lock().expect("gate");
            while !*opened {
                opened = open.1.wait(opened).expect("gate");
            }
        }
        Ok(Some(Box::new(Marks {
            n: self.n,
            open: None,
        })))
    }
    fn clone_box(&self) -> Box<dyn skwir_core::op::Operation> {
        Box::new(self.clone())
    }
    fn footprint(
        &self,
        _: &skwir_core::op::footprint::Volumes,
    ) -> Option<skwir_core::op::footprint::Footprint> {
        Some(folder_action(self.n))
    }
}

/// [`Report::history_read`]: a full history of actions in one folder,
/// four more running and twenty waiting there, the history read as the
/// window reads it when it may say otherwise.
fn history_read(runs: usize) -> Stat {
    use skwir_core::cancel::CancelToken;
    use skwir_core::op::{Executor, HISTORY_ENTRIES, Plan};
    let executor = Executor::new(skwir_core::scheduler::Scheduler::new(2));
    let plan = |n: usize, open: Option<&std::sync::Arc<_>>| {
        Plan::with_steps(
            skwir_core::words::Words::as_written(format!("action {n}")),
            vec![Box::new(Marks {
                n,
                open: open.cloned(),
            })],
        )
    };
    for n in 0..HISTORY_ENTRIES {
        let done = executor.execute_blocking(&plan(n, None), &CancelToken::new());
        assert_eq!(done.error, None, "action {n}");
    }
    let open = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    for n in 0..24 {
        executor.execute(plan(HISTORY_ENTRIES + n, Some(&open)), CancelToken::new());
    }
    let deadline = Instant::now() + Duration::from_secs(60);
    while executor.history().rows.len() < HISTORY_ENTRIES + 24 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    let samples = (0..runs)
        .map(|_| {
            let t = Instant::now();
            let history = executor.history();
            let took = t.elapsed();
            assert_eq!(
                history.rows.len(),
                HISTORY_ENTRIES + 24,
                "every action read"
            );
            took
        })
        .collect();
    *open.0.lock().expect("gate") = true;
    open.1.notify_all();
    let deadline = Instant::now() + Duration::from_secs(60);
    while executor.is_busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    Stat::of(samples)
}

/// Whether the generator could tag `dir` (see `generate::tag`).
fn tagged(dir: &Path) -> bool {
    dir.join(".skwir-bench-tagged").exists()
}

/// Measure `profile` under `root`: what `only` names of it.
pub fn run(root: &Path, profile: Profile, runs: usize, only: &Only) -> Report {
    let dir = root.join(profile.name());
    // Walk is over the whole tree; the per-directory measurements target the
    // largest single directory (the root for flat profiles, a leaf for deep).
    let single = match profile {
        Profile::Deep1m => dir.join("d0/d0/d0/d0"),
        _ => dir.clone(),
    };
    let want = |metric: &str| only.wants(metric);
    let n = if want("stat_statx_us") || want("stat_parallel_us") {
        names(&single)
    } else {
        Vec::new()
    };
    let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(
        std::env::temp_dir().join("skwir-bench"),
    ))
    .expect("app");
    let mut opens = Vec::new();
    let mut firsts = Vec::new();
    let mut completes = Vec::new();
    if want("stream_open_us") || want("stream_first_batch_us") || want("stream_complete_us") {
        for _ in 0..runs {
            let (o, f, c) = stream(&app, &single);
            opens.push(o);
            firsts.push(f);
            completes.push(c);
        }
    }
    let (thumbs_cold_per_image, thumbs_warm_per_image) = if profile == Profile::Images10k
        && (want("thumbs_cold_per_image_us") || want("thumbs_warm_per_image_us"))
    {
        thumbs(root, &dir, runs)
    } else {
        (Stat::NONE, Stat::NONE)
    };
    let (thumbs_cold_per_drawing, thumbs_warm_per_drawing) = if profile == Profile::Images10k
        && (want("thumbs_cold_per_drawing_us") || want("thumbs_warm_per_drawing_us"))
    {
        drawings(root, runs)
    } else {
        (Stat::NONE, Stat::NONE)
    };
    let tags_fill = measured(profile != Profile::Deep1m && want("tags_fill_us"), || {
        tags_fill(&tags_app(), &single, runs)
    });
    let (listing_sort_hydrate, listing_sort_update) =
        if want("listing_sort_hydrate_us") || want("listing_sort_update_us") {
            listing_sort(profile, runs)
        } else {
            (Stat::NONE, Stat::NONE)
        };
    let mime_by_name = measured(want("mime_by_name_us"), || {
        mime_by_name(&single, profile, runs)
    });
    let packages_asked = measured(want("packages_asked_us"), || packages_asked(profile, runs));
    let flat = profile == Profile::Flat100k;
    let [
        collate_keys,
        collate_keys_folded,
        collate_prefix,
        collate_prefix_folded,
    ] = if flat
        && [
            "collate_keys_us",
            "collate_keys_folded_us",
            "collate_prefix_us",
            "collate_prefix_folded_us",
        ]
        .iter()
        .any(|m| want(m))
    {
        collate(&single, runs, want)
    } else {
        [Stat::NONE, Stat::NONE, Stat::NONE, Stat::NONE]
    };
    // After the listings: it leaves the pane's listing of the folder open.
    let entry_at_selection = measured(flat && want("entry_at_selection_us"), || {
        entry_at_selection(&app, &single, runs)
    });
    let arriving_stands = measured(flat && want("arriving_stands_us"), || {
        arriving_stands(&app, &single, runs)
    });
    let arriving_placed_again = measured(flat && want("arriving_placed_again_us"), || {
        arriving_placed_again(&app, &single, runs)
    });
    let (trigram_segment, trigram_first, trigram_query) = if flat
        && ["trigram_segment_us", "trigram_query_us", "trigram_first_us"]
            .iter()
            .any(|m| want(m))
    {
        crate::trigram::budgets(runs)
    } else {
        (Stat::NONE, Stat::NONE, Stat::NONE)
    };
    let harvest = [
        "extract_text_us",
        "extract_pdf_us",
        "harvest_text_us",
        "harvest_yield_us",
    ];
    let [extract_text, extract_pdf, harvest_text, harvest_yield] =
        if flat && harvest.iter().any(|m| want(m)) {
            crate::harvest::budgets(root, runs, want)
        } else {
            [Stat::NONE, Stat::NONE, Stat::NONE, Stat::NONE]
        };
    let [
        static_embed,
        vector_search,
        vector_merge,
        vector_search_below,
    ] = if flat && crate::meaning::METRICS.iter().any(|m| want(m)) {
        crate::meaning::budgets(root, runs, want)
    } else {
        [Stat::NONE, Stat::NONE, Stat::NONE, Stat::NONE]
    };
    Report {
        files: profile.file_count(),
        runs,
        first_batch: measured(want("first_batch_us"), || {
            timed(runs, || getdents_first_batch(&single))
        }),
        list_getdents: measured(want("list_getdents_us"), || {
            timed(runs, || getdents_full(&single))
        }),
        list_std: measured(want("list_std_us"), || timed(runs, || std_full(&single))),
        stat_statx: measured(want("stat_statx_us"), || {
            timed(runs, || statx_all(&single, &n))
        }),
        stat_parallel: measured(want("stat_parallel_us"), || {
            timed(runs, || stat_parallel(&single, &n))
        }),
        walk_parallel: measured(want("walk_parallel_us"), || {
            timed(runs, || walk_parallel(&dir))
        }),
        stream_open: Stat::of(opens),
        stream_first_batch: Stat::of(firsts),
        stream_complete: Stat::of(completes),
        thumbs_cold_per_image,
        thumbs_warm_per_image,
        thumbs_cold_per_drawing,
        thumbs_warm_per_drawing,
        tags_fill,
        // Measured after every profile (`tag_search`, `tags_check`).
        tag_search: Stat::NONE,
        name_search: Stat::NONE,
        name_search_many: Stat::NONE,
        tags_check: Stat::NONE,
        tags_index_learn: Stat::NONE,
        tags_index_tally: Stat::NONE,
        tags_index_change: Stat::NONE,
        usage_scan: measured(want("usage_scan_us"), || usage_scan(root, profile, runs)),
        listing_sort_hydrate,
        listing_sort_update,
        mime_by_name,
        packages_asked,
        entry_at_selection,
        arriving_stands,
        arriving_placed_again,
        delete_tail: measured(flat && want("delete_tail_us"), || delete_tail(runs)),
        tags_forget: measured(flat && want("tags_forget_us"), || tags_forget(runs)),
        history_put: measured(flat && want("history_put_us"), || history_put(runs)),
        history_put_folder: measured(flat && want("history_put_folder_us"), || {
            history_put_folder(runs)
        }),
        history_read: measured(flat && want("history_read_us"), || history_read(runs)),
        history_meets_whole: measured(flat && want("history_meets_whole_us"), || {
            history_meets_whole(runs)
        }),
        collate_keys,
        collate_keys_folded,
        collate_prefix,
        collate_prefix_folded,
        folder_whole: measured(flat && want("folder_whole_us"), || {
            folder_whole(&single, runs)
        }),
        trigram_segment,
        trigram_query,
        trigram_first,
        extract_text,
        extract_pdf,
        harvest_text,
        harvest_yield,
        static_embed,
        vector_search,
        vector_merge,
        vector_search_below,
    }
}

/// Compare `report` against `budgets`, for what `only` names; prints one
/// line per metric. Returns false on regression, and for a budget it
/// cannot hold to: one of a metric not measured here (a tree the generator
/// could not tag), or of none it knows (a misspelled key). A metric
/// without a budget is measured and passes.
pub fn check(profile: Profile, report: &Report, budgets: &Budgets, only: &Only) -> bool {
    let Some(b) = budgets.profiles.get(profile.name()) else {
        eprintln!("bench: {}: no budgets, skipped", profile.name());
        return true;
    };
    let measured = report.metrics();
    let mut ok = true;
    for key in b.keys() {
        if !measured.iter().any(|(name, _)| name == key) {
            eprintln!("bench: {}.{key}: no such metric FAIL", profile.name());
            ok = false;
        }
    }
    for (key, stat) in measured {
        if !only.wants(key) {
            continue;
        }
        if let Some(&max) = b.get(key) {
            if stat.runs == 0 {
                eprintln!(
                    "bench: {}.{key}: not measured (budget {max}) FAIL",
                    profile.name()
                );
                ok = false;
                continue;
            }
            // Compare the min: the budget is about what the machine can do, not scheduler noise.
            let pass = stat.min_us <= max;
            ok &= pass;
            eprintln!(
                "bench: {}.{key}: {} us (budget {max}) {}",
                profile.name(),
                stat.min_us,
                if pass { "ok" } else { "FAIL" }
            );
        } else if stat.runs > 0 {
            eprintln!(
                "bench: {}.{key}: {} us (no budget)",
                profile.name(),
                stat.min_us
            );
        }
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A budget holds only for what was measured: one of a metric not
    /// measured, or of none, fails.
    #[test]
    fn a_budget_not_measured_or_of_no_metric_fails() {
        let budgets: Budgets = toml::from_str("[flat100k]\ntags_fill_us = 10\n").unwrap();
        let all = Only::default();
        let mut report = Report::default();
        assert!(
            !check(Profile::Flat100k, &report, &budgets, &all),
            "not measured"
        );
        report.tags_fill = Stat::of(vec![Duration::from_micros(5)]);
        assert!(check(Profile::Flat100k, &report, &budgets, &all));
        report.tags_fill = Stat::of(vec![Duration::from_micros(50)]);
        assert!(!check(Profile::Flat100k, &report, &budgets, &all), "over");
        let misspelled: Budgets = toml::from_str("[flat100k]\ntag_fill_us = 10\n").unwrap();
        assert!(!check(Profile::Flat100k, &report, &misspelled, &all));
    }

    /// A metric measured without a budget passes: a new measurement runs
    /// before its budget is set.
    #[test]
    fn a_measurement_without_a_budget_passes() {
        let budgets: Budgets = toml::from_str("[flat100k]\ntags_fill_us = 10\n").unwrap();
        let report = Report {
            tags_fill: Stat::of(vec![Duration::from_micros(5)]),
            delete_tail: Stat::of(vec![Duration::from_secs(60)]),
            ..Report::default()
        };
        assert!(check(
            Profile::Flat100k,
            &report,
            &budgets,
            &Only::default()
        ));
    }

    /// Run with `--only`, what is not named is neither measured nor held
    /// to its budget, and a name that is no metric's is refused.
    #[test]
    fn only_what_is_named_is_held_to_its_budget() {
        let budgets: Budgets =
            toml::from_str("[flat100k]\ntags_fill_us = 10\nlist_std_us = 10\n").unwrap();
        let only = Only::named(vec!["delete_tail_us".into()]).unwrap();
        let report = Report {
            delete_tail: Stat::of(vec![Duration::from_micros(5)]),
            ..Report::default()
        };
        assert!(check(Profile::Flat100k, &report, &budgets, &only));
        assert!(!only.wants("tags_fill_us"));
        assert!(!only.reads_tree(Profile::Flat100k), "a scratch folder");
        assert!(!only.reads_tree(Profile::Deep1m));
        // The harvest's files are its own (`harvest::data`), not a tree's.
        let harvest =
            Only::named(vec!["harvest_yield_us".into(), "extract_text_us".into()]).unwrap();
        assert!(!harvest.reads_tree(Profile::Flat100k));
        // A search by meaning's rows are made up (`meaning`), not a tree's.
        let meaning = Only::named(vec!["vector_search_us".into()]).unwrap();
        assert!(!meaning.reads_tree(Profile::Flat100k));
        let selection = Only::named(vec!["entry_at_selection_us".into()]).unwrap();
        assert!(selection.reads_tree(Profile::Flat100k));
        assert!(!selection.reads_tree(Profile::Images10k), "the flat tree's");
        assert!(Only::default().reads_tree(Profile::Deep1m));
        assert!(Only::named(vec!["delete_tail".into()]).is_err());
    }
}
