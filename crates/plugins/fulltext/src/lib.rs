//! skwir plugin: a trigram index of what files read as text (ADR-090),
//! answering `content:` where it proves its coverage. Being built: the
//! index of one root (`Index`), its files on disk (`segment`) and the
//! plans of patterns (`Pattern`) are here; the plugin, the harvest's
//! indexer and the hints for `content` come next.

mod index;
mod plan;
mod segment;
#[cfg(test)]
mod tests;

pub use index::{Candidates, Doc, Index, MAX_SEGMENTS, Merge, Merged, SEGMENT_BYTES};
pub use plan::Pattern;
pub use segment::{Version, Why};
