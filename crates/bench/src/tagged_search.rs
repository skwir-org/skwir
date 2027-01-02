//! Measure a `tag:` search over a synthetic directory of heavily tagged files.
//!
//! Reports elapsed search time, process RSS (when `/proc/self/status` is
//! available), and exact `Arc<str>` sharing across the retained result rows.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use skwir_core::entry::{Entry, Value, keys};
use skwir_core::location::ListingEvent;

use crate::generate::TAG;
use crate::measure::tags_app;

/// Parameters for `skwir-bench tagged-search`.
pub struct Options {
    pub files: usize,
    pub unique_tags: usize,
    pub tags_per_file: usize,
    pub runs: usize,
}

#[derive(Default)]
struct TextStats {
    total_refs: usize,
    unique_arcs: HashSet<usize>,
    total_bytes: usize,
    unique_bytes: usize,
}

impl TextStats {
    fn visit_value(&mut self, value: &Value) {
        match value {
            Value::Text(s) => {
                self.total_refs += 1;
                self.total_bytes += s.len();
                let ptr = Arc::as_ptr(s).cast::<()>() as usize;
                if self.unique_arcs.insert(ptr) {
                    self.unique_bytes += s.len();
                }
            }
            Value::List(items) => {
                for item in items {
                    self.visit_value(item);
                }
            }
            _ => {}
        }
    }

    fn record_entry(&mut self, entry: &Entry) {
        for key in [
            keys::TAGS,
            keys::TAG_COLORS,
            keys::NOTES_KEPT,
            keys::NOTES_DIFFER,
        ] {
            if let Some(value) = entry.metadata.value(key) {
                self.visit_value(value);
            }
        }
    }
}

fn status_kb(field: &str) -> Option<u64> {
    let text = fs::read_to_string("/proc/self/status").ok()?;
    text.lines().find_map(|line| {
        let rest = line.strip_prefix(field)?;
        rest.split_whitespace().next()?.parse().ok()
    })
}

fn write_corpus(
    dir: &Path,
    files: usize,
    unique_tags: usize,
    tags_per_file: usize,
) -> Result<bool> {
    let probe = dir.join(".probe");
    fs::write(&probe, b"")?;
    let supported = skwir_core::fs::xattr::set(&probe, "user.xdg.tags", TAG.as_bytes()).is_ok();
    fs::remove_file(&probe)?;
    if !supported {
        return Ok(false);
    }
    let vocab: Vec<String> = (0..unique_tags.max(1))
        .map(|i| format!("synthetic_tag_{i:06}"))
        .collect();
    let extra = tags_per_file.saturating_sub(1);
    for i in 0..files {
        let path = dir.join(format!("item_{i:06}.txt"));
        fs::write(&path, b"")?;
        let mut tags = String::from(TAG);
        for k in 0..extra {
            tags.push(',');
            tags.push_str(&vocab[(i.wrapping_mul(31).wrapping_add(k)) % vocab.len()]);
        }
        skwir_core::fs::xattr::set(&path, "user.xdg.tags", tags.as_bytes())?;
    }
    Ok(true)
}

fn search_collecting(app: &skwir_core::App, expr: &str, root: &Path) -> (Duration, Vec<Entry>) {
    let deadline = Duration::from_secs(120);
    let started = Instant::now();
    let location = skwir_plugin_query::location_for(expr, Some(root));
    let open = app.open_location(&location).expect("open tagged search");
    let mut rows = Vec::new();
    loop {
        let left = deadline.saturating_sub(started.elapsed());
        match open
            .events()
            .recv_timeout(left)
            .unwrap_or_else(|e| panic!("search {expr} did not complete: {e}"))
        {
            ListingEvent::Added(batch) => rows.extend(batch),
            ListingEvent::Complete => break,
            ListingEvent::Error(e) => panic!("search error: {e}"),
            _ => {}
        }
    }
    let elapsed = started.elapsed();
    open.close();
    (elapsed, rows)
}

pub fn run(opts: &Options) -> Result<()> {
    let dir = tempfile::tempdir()?;
    if !write_corpus(dir.path(), opts.files, opts.unique_tags, opts.tags_per_file)? {
        eprintln!(
            "bench: no user attributes under {}, skipping tagged-search",
            dir.path().display()
        );
        return Ok(());
    }
    let root = skwir_core::os_path::canonical(dir.path())?;
    let expr = format!("tag:{TAG}");
    let app = tags_app();
    let rss_before_kb = status_kb("VmRSS:");
    let mut times_us = Vec::with_capacity(opts.runs.max(1));
    let mut last_rows = Vec::new();
    for _ in 0..opts.runs.max(1) {
        let (elapsed, rows) = search_collecting(&app, &expr, &root);
        assert_eq!(
            rows.len(),
            opts.files,
            "expected every tagged file to match"
        );
        times_us.push(elapsed.as_micros() as u64);
        last_rows = rows;
    }
    let rss_after_kb = status_kb("VmRSS:");
    let peak_kb = status_kb("VmHWM:");
    let mut stats = TextStats::default();
    for row in &last_rows {
        stats.record_entry(row);
    }
    times_us.sort_unstable();
    let min_us = times_us[0];
    let median_us = times_us[times_us.len() / 2];
    let line = serde_json::json!({
        "bench": "tagged_search",
        "files": opts.files,
        "unique_tags": opts.unique_tags,
        "tags_per_file": opts.tags_per_file,
        "runs": times_us.len(),
        "found": last_rows.len(),
        "min_us": min_us,
        "median_us": median_us,
        "total_text_refs": stats.total_refs,
        "unique_text_arcs": stats.unique_arcs.len(),
        "total_text_bytes": stats.total_bytes,
        "unique_text_bytes": stats.unique_bytes,
        "duplicated_bytes_saved": stats.total_bytes.saturating_sub(stats.unique_bytes),
        "rss_before_kb": rss_before_kb,
        "rss_after_kb": rss_after_kb,
        "peak_kb": peak_kb,
    });
    println!("{line}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::entry::Provenance;
    use skwir_core::fs::stat_path;

    #[test]
    fn text_stats_counts_shared_arcs_once() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        fs::write(&file, b"").unwrap();
        let mut entry = stat_path(&file).unwrap();
        let shared: Arc<str> = Arc::from("alpha");
        let list = Value::List(vec![
            Value::Text(Arc::clone(&shared)),
            Value::Text(Arc::clone(&shared)),
        ]);
        entry.metadata.set(keys::TAGS, list, Provenance::User);
        let mut stats = TextStats::default();
        stats.record_entry(&entry);
        assert_eq!(stats.total_refs, 2);
        assert_eq!(stats.unique_arcs.len(), 1);
        assert_eq!(stats.total_bytes, 10);
        assert_eq!(stats.unique_bytes, 5);
    }
}
