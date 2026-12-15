//! How many of what Skwir holds are at or below each folder: what a step
//! of Skwir's asks before it lets go of what is held below the folder it
//! moves (ADR-149, amended 2026-12-15), one look a path, whatever the
//! number of steps, folders listed and watches.

use std::path::{Path, PathBuf};

use crate::hashing;

/// How many of what is counted are at or below each folder, each path as
/// its system compares names (`os_path::as_compared`, given so): each
/// counted at its own path and at every folder above it, kept so as each
/// comes, moves and goes (a step a folder on its way). Whether anything is
/// at or below a folder is then one look.
#[derive(Default)]
pub(crate) struct Beneath {
    counts: hashing::Map<PathBuf, usize>,
}

impl Beneath {
    /// `path` counted, at it and every folder above it.
    pub(crate) fn add(&mut self, path: &Path) {
        for at in path.ancestors().filter(|at| !at.as_os_str().is_empty()) {
            if let Some(count) = self.counts.get_mut(at) {
                *count += 1;
            } else {
                self.counts.insert(at.to_path_buf(), 1);
            }
        }
    }

    /// `path`, counted before, counted no more.
    pub(crate) fn remove(&mut self, path: &Path) {
        for at in path.ancestors().filter(|at| !at.as_os_str().is_empty()) {
            if let Some(count) = self.counts.get_mut(at) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    self.counts.remove(at);
                }
            }
        }
    }

    /// Whether anything counted is at or below `folder`.
    pub(crate) fn holds(&self, folder: &Path) -> bool {
        self.counts.contains_key(folder)
    }

    /// How many counted are at or below `folder`.
    #[cfg(test)]
    pub(crate) fn count(&self, folder: &Path) -> usize {
        self.counts.get(folder).copied().unwrap_or(0)
    }

    /// Whether nothing is counted.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Beneath;

    /// Each counted at its path and above, nothing beside or below it;
    /// counted no more once removed as often as it was added.
    #[test]
    fn what_is_counted_is_found_at_and_above_it_alone() {
        let mut beneath = Beneath::default();
        beneath.add(Path::new("/a/it's b/c"));
        beneath.add(Path::new("/a/it's b/c"));
        beneath.add(Path::new("/a/d"));
        assert_eq!(beneath.count(Path::new("/a")), 3);
        assert_eq!(beneath.count(Path::new("/")), 3);
        assert_eq!(beneath.count(Path::new("/a/it's b")), 2);
        assert!(beneath.holds(Path::new("/a/it's b/c")));
        assert!(!beneath.holds(Path::new("/a/it's b/c/below")));
        assert!(!beneath.holds(Path::new("/a/it's")), "a name beside");
        assert!(!beneath.holds(Path::new("/a/e")));
        beneath.remove(Path::new("/a/it's b/c"));
        assert!(beneath.holds(Path::new("/a/it's b")));
        beneath.remove(Path::new("/a/it's b/c"));
        assert!(!beneath.holds(Path::new("/a/it's b")));
        assert_eq!(beneath.count(Path::new("/a")), 1);
        beneath.remove(Path::new("/a/d"));
        assert!(beneath.is_empty());
    }
}
