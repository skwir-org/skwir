//! Where a copy is made before it is put in its place (Convert To, Reduce
//! Size): what the helpers write while they make it, the copy, its pages
//! and their own temporary files (their `TMPDIR`, `ImageMagick`'s), is
//! there in the clear until the copy is in place.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use parking_lot::Mutex;
use skwir_core::sealed::Keeper;

/// What names a folder made beside a confidential volume's copy, then the
/// process's id and a dash.
const BESIDE: &str = ".skwir-copy-";

/// The folders whose leftovers this process removed: once a folder, so
/// that a plan of many copies into it lists it once.
static SWEPT: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(Mutex::default);

/// A folder of its own for a copy of `source` that goes in the folder
/// `into`, removed when dropped. In `cache` (a plugin's corner of Skwir's
/// cache) where neither is on a confidential volume. Where one is, in
/// `into`, a hidden folder of this process's, so that nothing of the file
/// is written in the clear outside the volume that keeps it, and the copy
/// is put in place by a rename (ADR-172, 5, amended 2026-12-30); what a
/// Skwir no longer running left there is removed first. Stats both paths:
/// on a worker, in their lane.
///
/// # Errors
/// When the folder cannot be made.
pub fn folder(
    keeper: &Keeper,
    cache: &Path,
    source: &Path,
    into: &Path,
) -> std::io::Result<tempfile::TempDir> {
    if !keeper.is_private(source) && !keeper.is_private(into) {
        std::fs::create_dir_all(cache)?;
        return tempfile::Builder::new().prefix("copy-").tempdir_in(cache);
    }
    if SWEPT.lock().insert(into.to_path_buf()) {
        sweep(into);
    }
    tempfile::Builder::new()
        .prefix(&format!("{BESIDE}{}-", std::process::id()))
        .tempdir_in(into)
}

/// Remove from `into` the folders a Skwir no longer running made there for
/// its copies (one cut short, the machine stopped).
fn sweep(into: &Path) {
    let Ok(entries) = std::fs::read_dir(into) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .and_then(|name| name.strip_prefix(BESIDE))
            .and_then(|rest| rest.split('-').next())
            .and_then(|pid| pid.parse::<u32>().ok())
        else {
            continue;
        };
        let left = pid != std::process::id()
            && crate::process::runs(pid) == Some(false)
            && entry.file_type().is_ok_and(|kind| kind.is_dir());
        if left {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A copy of a confidential volume's file is made on that volume, in a
    /// folder of its own, which goes once dropped; any other file's in the
    /// cache. A leftover of a Skwir no longer running is removed, one of a
    /// running one's and a file of the user's so named are not.
    #[test]
    fn a_confidential_file_s_copy_is_made_on_its_volume() {
        let tmp = tempfile::tempdir().unwrap();
        let drive = tmp.path().join("it's a drive");
        let outside = tmp.path().join("photos, été");
        let cache = tmp.path().join("cache").join("work");
        for folder in [&drive, &outside] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let skwir_cache = skwir_core::cache::Cache::new(tmp.path().join("cache"));
        let keeper = skwir_cache.keeper();
        keeper.stand_in_at([(drive.clone(), "0011-22".to_owned())]);

        // A process that ended: its id is free (or another's, which only
        // keeps its leftover).
        #[allow(
            clippy::disallowed_methods,
            reason = "a test's program, to have an id no process holds"
        )]
        let ended = {
            let mut child = std::process::Command::new("true").spawn().unwrap();
            let pid = child.id();
            child.wait().unwrap();
            pid
        };
        let left = drive.join(format!("{BESIDE}{ended}-a1b2"));
        let running = drive.join(format!("{BESIDE}1-c3d4"));
        let users = drive.join(format!("{BESIDE}notes"));
        for folder in [&left, &running, &users] {
            std::fs::create_dir(folder).unwrap();
        }

        let work = folder(keeper, &cache, &drive.join("a.png"), &drive).unwrap();
        assert_eq!(work.path().parent(), Some(drive.as_path()));
        let name = work.path().file_name().unwrap().to_str().unwrap();
        assert!(
            name.starts_with(&format!("{BESIDE}{}-", std::process::id())),
            "{name}"
        );
        assert!(!left.exists(), "a leftover of a Skwir no longer running");
        assert!(running.exists() && users.exists());
        assert!(!cache.exists(), "nothing of it in the cache");
        let made = work.path().to_path_buf();
        drop(work);
        assert!(!made.exists());

        // From the volume to elsewhere, it is made where the copy goes too.
        let work = folder(keeper, &cache, &drive.join("a.png"), &outside).unwrap();
        assert_eq!(work.path().parent(), Some(outside.as_path()));
        drop(work);

        // Neither on one: in the cache.
        let work = folder(keeper, &cache, &outside.join("b.png"), &outside).unwrap();
        assert_eq!(work.path().parent(), Some(cache.as_path()));
    }
}
