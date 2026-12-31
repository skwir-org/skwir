//! What a file held when it was looked at, as one SHA-256, and a copy of
//! it held to that. A file's size and time say that it is most likely the
//! same; what is installed is the very bytes the review spoke of: summed
//! as they are copied, and only the copy used.

use std::fmt::Write as _;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use sha2::Digest as _;
use skwir_core::fs::file::open_regular;
use skwir_core::op::StepContext;

use crate::subject::changed;

/// Read the file at `path` whole, into `to` where it is given: its sum.
/// Each part read is told to `tick`, which may end it.
fn pour(
    path: &Path,
    mut to: Option<&mut std::fs::File>,
    tick: &dyn Fn(u64) -> anyhow::Result<()>,
) -> anyhow::Result<String> {
    let mut hash = sha2::Sha256::new();
    let mut from = open_regular(path)?;
    let mut buffer = vec![0u8; 256 * 1024];
    loop {
        tick(0)?;
        let read = from.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
        if let Some(to) = &mut to {
            to.write_all(&buffer[..read])?;
        }
        tick(read as u64)?;
    }
    Ok(hash.finalize().iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    }))
}

/// The sum of the file at `path`.
///
/// # Errors
/// When it does not read, or `tick` ends it.
pub fn of(path: &Path, tick: &dyn Fn(u64) -> anyhow::Result<()>) -> anyhow::Result<String> {
    pour(path, None, tick)
}

/// Copy the file at `source` into a new folder `beside`, which only its
/// user enters, held to the sum `sha256` of what was looked at: the
/// copy's path. Counts for `ctx`, waits while it is paused.
///
/// # Errors
/// When it is no longer that, cannot be copied, or was cancelled.
pub fn copy(
    source: &Path,
    beside: &Path,
    sha256: &str,
    ctx: &StepContext,
) -> anyhow::Result<PathBuf> {
    std::fs::create_dir(beside)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(beside, std::fs::Permissions::from_mode(0o700))?;
    }
    let path = beside.join(source.file_name().context("no name")?);
    let mut to = std::fs::File::create_new(&path)?;
    let sum = pour(source, Some(&mut to), &|read| {
        ctx.check_cancelled()?;
        ctx.advance(read);
        Ok(())
    })?;
    to.sync_all()?;
    anyhow::ensure!(sum == sha256, changed(source));
    Ok(path)
}
