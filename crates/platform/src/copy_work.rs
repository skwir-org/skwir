//! Where a copy is made before it is put in its place (Convert To, Reduce
//! Size): what the helpers write while they make it, the copy, its pages
//! and their own temporary files (their `TMPDIR`, `ImageMagick`'s), is
//! there in the clear until the copy is in place. Always in a staging
//! folder of the step's (`StepContext::stage`), whose lock and note have
//! what a Skwir cut short left there swept by a later one, on Linux alone
//! yet (core's `op::staging`), in the folder said here ([`folder`]).

use std::fs::File;
use std::path::{Path, PathBuf};

use skwir_core::sealed::Keeper;

use crate::shrink_job::Copy;

/// The folder to stage the making of a copy of `source` in, the copy
/// going in the folder `into`: `cache` (a plugin's corner of Skwir's
/// cache, on a disk of this machine's, made here) where neither is on a
/// confidential volume. Where one is, `into` itself, so that nothing of
/// the file is written in the clear outside the volume that keeps it, and
/// the copy is put in place by a rename (ADR-172, 5, amended 2026-12-31).
/// Stats both paths: on a worker, in their lane.
///
/// # Errors
/// When the cache's folder cannot be made.
pub fn folder(
    keeper: &Keeper,
    cache: &Path,
    source: &Path,
    into: &Path,
) -> std::io::Result<PathBuf> {
    if keeper.is_private(source) || keeper.is_private(into) {
        return Ok(into.to_path_buf());
    }
    std::fs::create_dir_all(cache)?;
    Ok(cache.to_path_buf())
}

/// `copy`, as it was checked, at `at`, a name nothing has in the staging
/// folder `staging` it is placed from: renamed where it was made in that
/// folder, else what it holds written there. Never what else its name
/// leads to by now, which the helper could have left a link at: only the
/// file opened is renamed, and any other name's file is read from the one
/// open. The copy has the permissions of any new file there, whatever the
/// helper gave it, and is on its disk.
///
/// # Errors
/// When it cannot be renamed or written.
pub fn keep(mut copy: Copy, staging: &Path, at: &Path) -> std::io::Result<()> {
    let mut new = File::create_new(at)?;
    if !(copy.path.starts_with(staging) && names(&copy.path, &copy.file)?) {
        std::io::copy(&mut copy.file, &mut new)?;
        return new.sync_all();
    }
    #[cfg(unix)]
    {
        let given = new.metadata()?.permissions();
        if copy.file.metadata()?.permissions() != given {
            copy.file.set_permissions(given)?;
        }
    }
    // Closed first: Windows replaces no file held open.
    drop((new, copy.file));
    std::fs::rename(&copy.path, at)?;
    File::options().write(true).open(at)?.sync_all()
}

/// Whether `path` names `file` itself, and is its only name.
fn names(path: &Path, file: &File) -> std::io::Result<bool> {
    let (there, open) = (std::fs::symlink_metadata(path)?, file.metadata()?);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok((there.dev(), there.ino()) == (open.dev(), open.ino()) && open.nlink() == 1)
    }
    #[cfg(not(unix))]
    {
        Ok(there.is_file()
            && there.len() == open.len()
            && there.modified().ok() == open.modified().ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A copy of a confidential volume's file, or one going there, is made
    /// where it goes; any other in the cache.
    #[test]
    fn a_confidential_file_s_copy_is_made_where_it_goes() {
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
        let made_in = |source: &Path, into: &Path| folder(keeper, &cache, source, into).unwrap();
        assert_eq!(made_in(&drive.join("a.png"), &drive), drive);
        assert_eq!(made_in(&drive.join("a.png"), &outside), outside);
        assert_eq!(made_in(&outside.join("b.png"), &drive), drive);
        assert!(!cache.exists(), "nothing of it in the cache");
        assert_eq!(made_in(&outside.join("b.png"), &outside), cache);
        assert!(cache.is_dir());
    }

    fn made(path: PathBuf, holding: &str) -> Copy {
        std::fs::write(&path, holding).unwrap();
        let file = skwir_core::fs::file::open_regular_unfollowed(&path).unwrap();
        Copy {
            path,
            file,
            size: holding.len() as u64,
        }
    }

    /// A copy made in the folder it is placed from is renamed, not written
    /// a second time; one made elsewhere is written there.
    #[test]
    fn a_copy_is_renamed_where_it_was_made_beside() {
        let tmp = tempfile::tempdir().unwrap();
        let (staging, cache) = (tmp.path().join("staging"), tmp.path().join("cache"));
        std::fs::create_dir_all(staging.join("copy")).unwrap();
        std::fs::create_dir(&cache).unwrap();
        let read = |at: &Path| std::fs::read_to_string(at).unwrap();

        let copy = made(staging.join("copy/l'été.png"), "beside");
        let from = copy.path.clone();
        #[cfg(unix)]
        let (id, plain) = {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            let plain = copy.file.metadata().unwrap().permissions();
            // As a program that makes its files the user's alone leaves it.
            std::fs::set_permissions(&from, std::fs::Permissions::from_mode(0o600)).unwrap();
            (copy.file.metadata().unwrap().ino(), plain)
        };
        keep(copy, &staging, &staging.join("made")).unwrap();
        assert_eq!(read(&staging.join("made")), "beside");
        assert!(!from.exists(), "renamed");
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let meta = staging.join("made").metadata().unwrap();
            assert_eq!(meta.ino(), id, "the same file");
            assert_eq!(meta.permissions(), plain, "as any new file");
        }

        let copy = made(cache.join("copy.png"), "elsewhere");
        keep(copy, &staging, &staging.join("second")).unwrap();
        assert_eq!(read(&staging.join("second")), "elsewhere");
    }

    /// What was checked is what is kept, whatever takes its name after.
    #[cfg(unix)]
    #[test]
    fn a_link_left_at_a_copy_s_name_is_never_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let secret = tmp.path().join("secret");
        std::fs::write(&secret, "not theirs").unwrap();
        let staging = tmp.path().join("staging");
        std::fs::create_dir(&staging).unwrap();
        let copy = made(staging.join("copy.png"), "the copy");
        std::fs::rename(&copy.path, staging.join("moved")).unwrap();
        std::os::unix::fs::symlink(&secret, &copy.path).unwrap();
        let at = staging.join("made");
        keep(copy, &staging, &at).unwrap();
        assert!(!at.is_symlink());
        assert_eq!(std::fs::read_to_string(&at).unwrap(), "the copy");
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "not theirs");
    }
}
