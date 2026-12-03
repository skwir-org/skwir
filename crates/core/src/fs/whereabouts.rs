//! Where a file is now, for what opens it again after it was shown: what a
//! preview holds of it (`preview::Held`), the helpers made from that (a
//! document's engine, an archive's), and what says it keeps the file open
//! (`kept_open`). They share one [`Whereabouts`], moved once when the file
//! is renamed or moved (`Shell::sync_preview` follows the entry shown), so
//! none of them opens, stats or hands a program the name it had.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::RwLock;

/// A file's path, shared by what reads it again later and moved with it:
/// a clone is the same file, moved together. A path made one
/// (`From<PathBuf>`) is a file of its own nobody moves.
#[derive(Clone)]
pub struct Whereabouts(Arc<Inner>);

struct Inner {
    path: RwLock<PathBuf>,
    /// How many times it moved: what kept a version of the file says the
    /// change a move makes (its inode's change time) is no rewrite.
    moves: AtomicU64,
}

impl Whereabouts {
    pub fn new(path: PathBuf) -> Self {
        Whereabouts(Arc::new(Inner {
            path: RwLock::new(path),
            moves: AtomicU64::new(0),
        }))
    }

    /// Where the file is now.
    pub fn now(&self) -> PathBuf {
        self.0.path.read().clone()
    }

    /// `f` of where the file is now, nothing copied.
    pub fn with<R>(&self, f: impl FnOnce(&Path) -> R) -> R {
        f(&self.0.path.read())
    }

    /// Whether the file is now at `path`.
    pub fn is(&self, path: &Path) -> bool {
        *self.0.path.read() == path
    }

    /// The file is now at `path`: renamed or moved, the same file, its
    /// bytes as they were. Everything sharing this follows.
    pub fn moved_to(&self, path: PathBuf) {
        let mut at = self.0.path.write();
        if *at != path {
            *at = path;
            self.0.moves.fetch_add(1, Ordering::Release);
        }
    }

    /// How many times it moved: compared with the count when a version of
    /// the file was taken, it says whether a change of the file's change
    /// time came with a move.
    pub fn moves(&self) -> u64 {
        self.0.moves.load(Ordering::Acquire)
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
    fn clones_move_together_and_count_moves() {
        let shown = Whereabouts::new(PathBuf::from("/files/l'été.pdf"));
        let helper = shown.clone();
        let other = Whereabouts::from(PathBuf::from("/files/l'été.pdf"));
        assert_eq!(shown.moves(), 0);
        shown.moved_to(PathBuf::from("/files/summer.pdf"));
        assert!(helper.is(Path::new("/files/summer.pdf")));
        assert_eq!(helper.moves(), 1);
        assert!(helper.shares(&shown));
        assert!(other.is(Path::new("/files/l'été.pdf")), "not moved with it");
        assert!(!other.shares(&shown));
        // Told where it already is: no move.
        helper.moved_to(PathBuf::from("/files/summer.pdf"));
        assert_eq!(shown.moves(), 1);
    }
}
