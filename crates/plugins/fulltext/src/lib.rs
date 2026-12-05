//! skwir plugin: a trigram index of what files read as text (ADR-090),
//! answering `content:` where it proves its coverage: the index of one
//! root (`Index`), its files on disk (`segment`), the plans of patterns
//! (`Pattern`), and the plugin (`plugin`): the harvest's indexer and the
//! hints for `content`.

mod index;
mod plan;
mod plugin;
mod segment;
#[cfg(test)]
mod tests;

pub use index::{
    Candidates, Doc, Index, MAX_SEGMENTS, MERGE_BYTES, Merge, Merged, SEGMENT_BYTES, Unwritten,
    merge_apart,
};
pub use plan::Pattern;
pub use plugin::{FulltextPlugin, ID};
pub use segment::{Shape, Version, Why};
