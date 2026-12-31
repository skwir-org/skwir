//! What two Skwirs of this machine, or two threads of one, never do at
//! once (ADR-181, 6): a pass over one folder, and what changes the sync
//! folder, the user's command among it (git fails, or stops half way,
//! where a file is written while it runs). Each is a file locked in the
//! runtime folder, let go of by the system where a Skwir ends badly.

use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

use skwir_core::cancel::CancelToken;

use crate::step::Of;

/// Held until dropped. `None` inside: no lock could be made, no other can
/// tell, and the turn is taken.
pub(crate) struct Turn(#[allow(dead_code, reason = "let go of when dropped")] Option<File>);

impl Turn {
    /// `None` while another holds it.
    pub(crate) fn take(name: &str) -> Option<Turn> {
        let Some(file) = open(name) else {
            return Some(Turn(None));
        };
        match file.try_lock() {
            Err(TryLockError::WouldBlock) => None,
            _ => Some(Turn(Some(file))),
        }
    }

    /// Waits for it; taken all the same after `longest`, or `cancel`led:
    /// what held it hangs, and each file is written whole whoever writes.
    pub(crate) fn wait(name: &str, longest: Duration, cancel: Option<&CancelToken>) -> Turn {
        let begun = Instant::now();
        loop {
            if let Some(turn) = Turn::take(name) {
                return turn;
            }
            if begun.elapsed() >= longest || cancel.is_some_and(CancelToken::is_cancelled) {
                return Turn(None);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn open(name: &str) -> Option<File> {
    let folder = skwir_core::folders::runtime()?;
    skwir_core::folders::private(&folder).ok()?;
    let at = folder.join(format!("notes-sync-{name}.lock"));
    let mut open = std::fs::OpenOptions::new();
    open.create(true).truncate(false).write(true).open(at).ok()
}

fn named(what: &str, parts: &[&[u8]]) -> String {
    let hash = blake3::hash(&parts.join(&0));
    format!("{what}-{}", &hash.to_hex()[..16])
}

/// The passes over one folder: a server that stops answering holds its
/// folder's alone.
pub(crate) fn folder(of: &Of) -> String {
    let folder = of.folder.as_os_str().as_encoded_bytes();
    let place = of.place.as_os_str().as_encoded_bytes();
    named("folder", &[of.id.as_bytes(), folder, place])
}

/// What changes the sync folder `dir`.
pub(crate) fn place(dir: &Path) -> String {
    named("place", &[dir.as_os_str().as_encoded_bytes()])
}

/// The tags' choices kept there.
pub(crate) fn tags(dir: &Path) -> String {
    named("tags", &[dir.as_os_str().as_encoded_bytes()])
}
