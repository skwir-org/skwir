//! Thin hook interface for optional reading-progress plugins.
//!
//! Storage, bounding, and lifecycle live in the plugin rather than in core,
//! keyed by [`FileId`] so progress follows renames. `App` guards every call
//! against encrypted volumes (`App::is_unrecorded`), and nothing is exposed
//! to agents or stored in the deletable cache.

use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::entry::FileId;
use crate::location::Location;

/// Saved reading position for one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadProgress {
    /// Zero-based last read page index.
    pub page_index: u32,
    /// Total number of pages if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_count: Option<u32>,
    /// Unix timestamp in seconds when this entry was last updated.
    pub updated_at: i64,
}

impl ReadProgress {
    /// Progress fraction in `0.0..=1.0` when the document has more than one page.
    #[must_use]
    pub fn fraction(self) -> Option<f32> {
        let total = self.page_count.filter(|&total| total > 1)?;
        let current = self.page_index.saturating_add(1).min(total);
        Some((current as f32 / total as f32).clamp(0.0, 1.0))
    }

    /// Whether the reader reached the final page of a known-length document.
    #[must_use]
    pub fn is_finished(self) -> bool {
        self.page_count
            .is_some_and(|total| total > 0 && self.page_index.saturating_add(1) >= total)
    }
}

/// Trait implemented by reading-progress plugins (and reusable by embedded hosts).
pub trait ReadingProgressStore: Send + Sync {
    /// Return saved progress for `file`, if any.
    fn get(&self, file: FileId) -> Option<ReadProgress>;

    /// Record progress for `file`; returns whether stored progress changed.
    fn record(&self, file: FileId, page_index: u32, page_count: Option<u32>) -> bool;
}

/// Owner-tagged store registered on `Registry::reading_progress`.
pub type ReadingProgressHook = Arc<dyn ReadingProgressStore>;

impl App {
    /// Return saved reading progress for `(path, file)` if a reading-progress
    /// plugin is enabled and `path` is not on an encrypted volume.
    #[must_use]
    pub fn reading_progress(&self, path: &Path, file: FileId) -> Option<ReadProgress> {
        let store = self.registry.reading_progress.all().into_iter().next()?;
        let progress = store.get(file)?;
        if self.is_unrecorded(&Location::from_path(path)) {
            return None;
        }
        Some(progress)
    }

    /// Record reading progress for `(path, file)` if a reading-progress plugin
    /// is enabled and `path` is not on an encrypted volume.
    pub fn record_reading_progress(
        &self,
        path: &Path,
        file: FileId,
        page_index: u32,
        page_count: Option<u32>,
    ) -> bool {
        if self.is_unrecorded(&Location::from_path(path)) {
            return false;
        }
        let Some(store) = self.registry.reading_progress.all().into_iter().next() else {
            return false;
        };
        store.record(file, page_index, page_count)
    }
}
