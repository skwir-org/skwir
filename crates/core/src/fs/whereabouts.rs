//! Where a file is now, for what opens it again after it was shown: what a
//! preview holds of it (`preview::Held`), the helpers made from that (a
//! document's engine, an archive's), and what says it keeps the file open
//! (`kept_open`). They share one [`Whereabouts`], moved once when the file
//! is renamed or moved (`Shell::sync_preview` follows the entry shown), so
//! none of them opens, stats or hands a program the name it had.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::RwLock;

/// A file's path, shared by what reads it again later and moved with it:
/// a clone is the same file, moved together. A path made one
/// (`From<PathBuf>`) is a file of its own nobody moves.
#[derive(Clone)]
pub struct Whereabouts(Arc<RwLock<PathBuf>>);

impl Whereabouts {
    pub fn new(path: PathBuf) -> Self {
        Whereabouts(Arc::new(RwLock::new(path)))
    }

    /// Where the file is now.
    pub fn now(&self) -> PathBuf {
        self.0.read().clone()
    }

    /// `f` of where the file is now, nothing copied.
    pub fn with<R>(&self, f: impl FnOnce(&Path) -> R) -> R {
        f(&self.0.read())
    }

    /// Whether the file is now at `path`.
    pub fn is(&self, path: &Path) -> bool {
        *self.0.read() == path
    }

    /// The file is now at `path`: renamed or moved, the same file, its
    /// bytes as they were. Everything sharing this follows.
    pub fn moved_to(&self, path: PathBuf) {
        *self.0.write() = path;
    }

    /// Whether `other` is the same file's, moved together.
    pub fn shares(&self, other: &Whereabouts) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl From<PathBuf> for Whereabouts {
    fn from(path: PathBuf) -> Self {
        Whereabouts::new(path)
    }
}

impl<P: AsRef<Path> + ?Sized> From<&P> for Whereabouts {
    fn from(path: &P) -> Self {
        Whereabouts::new(path.as_ref().to_path_buf())
    }
}

impl From<&Whereabouts> for Whereabouts {
    fn from(shared: &Whereabouts) -> Self {
        shared.clone()
    }
}

impl std::fmt::Debug for Whereabouts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.with(|path| f.debug_tuple("Whereabouts").field(&path).finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_move_together() {
        let shown = Whereabouts::new(PathBuf::from("/files/l'été.pdf"));
        let helper = shown.clone();
        let other = Whereabouts::from(PathBuf::from("/files/l'été.pdf"));
        shown.moved_to(PathBuf::from("/files/summer.pdf"));
        assert!(helper.is(Path::new("/files/summer.pdf")));
        assert!(helper.shares(&shown));
        assert!(other.is(Path::new("/files/l'été.pdf")), "not moved with it");
        assert!(!other.shares(&shown));
    }
}
