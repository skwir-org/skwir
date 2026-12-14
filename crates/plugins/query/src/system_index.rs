//! The system's own index as a hint for a search by name (`hints::NAME`,
//! ADR-026): Windows Search's, Spotlight's (`system_index` of the
//! platform). Asked where no names index answered, beside the walk, which
//! waits for neither: what it names is considered by the walk's first
//! thread to pass once it answered, and the walk goes on as it would
//! have, as neither says how far it covers a folder.

use std::path::{Path, PathBuf};

use skwir_core::cancel::CancelToken;
use skwir_core::hints::HintProvider;

/// The system's index of names, as a hint.
pub struct Hint;

impl HintProvider for Hint {
    fn id(&self) -> &'static str {
        "query.system-index"
    }

    fn answers_names(&self) -> bool {
        true
    }

    fn candidates(
        &self,
        key: &str,
        value: &str,
        root: &Path,
        cancel: &CancelToken,
    ) -> Option<Vec<PathBuf>> {
        if key != skwir_core::hints::NAME {
            return None;
        }
        skwir_platform::system_index::names_holding(root, value, cancel)
    }
}
