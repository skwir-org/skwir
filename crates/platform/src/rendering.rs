//! Drawing in software where no GPU can draw Skwir's window (issue #34):
//! a GPU too old for what gpui asks of it (Intel's HD Graphics 2000, no
//! Vulkan driver, an OpenGL without compute shaders or storage buffers).
//! Mesa's software renderers draw it then: lavapipe, which the driver
//! filter otherwise leaves out where a GPU is present (ADR-002), and
//! llvmpipe for OpenGL (`LIBGL_ALWAYS_SOFTWARE`). The filter is set before
//! any thread exists, so on Linux a window that could not open starts
//! Skwir again, once, the same way, asking for software ([`SOFTWARE`] set
//! to [`RESTARTED`]); once its window drew, the cache remembers this
//! machine as it is ([`remember`]), so later starts draw in software at
//! once ([`REMEMBERED`]) and only the very first one ever starts twice. A
//! user may ask for it too, on Linux, by setting [`SOFTWARE`]: theirs, it
//! stays in what Skwir starts; Skwir's own values do not.

/// The variable that asks Skwir to draw in software: set to [`RESTARTED`]
/// or [`REMEMBERED`] by Skwir, or to anything else by the user.
pub const SOFTWARE: &str = "SKWIR_SOFTWARE_RENDERING";

/// [`SOFTWARE`]'s value when Skwir started again in place, no GPU having
/// drawn its first window.
pub const RESTARTED: &str = "restarted";

/// [`SOFTWARE`]'s value when the cache remembers that this machine draws
/// in software ([`remembered`]).
pub const REMEMBERED: &str = "remembered";

/// Whether Skwir draws in software ([`SOFTWARE`] set, and not to `0`).
pub fn in_software() -> bool {
    std::env::var_os(SOFTWARE).is_some_and(|value| !value.is_empty() && value != "0")
}

/// Whether this process started again in place to draw in software.
pub fn restarted() -> bool {
    std::env::var_os(SOFTWARE).is_some_and(|value| value == RESTARTED)
}

/// Whether the user asked for software ([`SOFTWARE`] set to a value of
/// theirs), which what Skwir starts keeps.
pub fn asked_by_user() -> bool {
    in_software()
        && std::env::var_os(SOFTWARE).is_some_and(|value| value != RESTARTED && value != REMEMBERED)
}

/// Start this program again in place, with the same name and arguments,
/// asking it to draw in software. Returns only where it could not, with
/// why. Linux alone, where Mesa's renderers are.
#[cfg(target_os = "linux")]
pub fn start_again_in_software() -> std::io::Error {
    use std::os::unix::process::CommandExt;
    let mut args = std::env::args_os();
    let name = args.next().unwrap_or_default();
    let program = match std::env::current_exe() {
        Ok(program) => program,
        Err(error) => return error,
    };
    // What Skwir set for itself alone is left out (`process::command`):
    // the program started again sets it anew.
    crate::process::command(program)
        .arg0(name)
        .args(args)
        .env(SOFTWARE, RESTARTED)
        .exec()
}

/// Where the cache remembers that this machine draws in software.
#[cfg(target_os = "linux")]
fn kept() -> Option<std::path::PathBuf> {
    skwir_core::folders::cache().map(|cache| cache.join("software-rendering"))
}

/// What this machine draws with, as the cache remembers it: its graphics
/// cards (the DRM cards' PCI vendor and device), and the Vulkan drivers
/// installed (each manifest where the loader looks, with where it really
/// is and when it changed). Another card, or a driver installed or
/// upgraded, tries the GPU again.
#[cfg(target_os = "linux")]
fn machine() -> String {
    use std::path::{Path, PathBuf};
    let mut said: Vec<String> = Vec::new();
    if let Ok(cards) = std::fs::read_dir("/sys/class/drm") {
        for card in cards.flatten() {
            let name = card.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with("card") || name.contains('-') {
                continue;
            }
            let read = |what: &str| {
                std::fs::read_to_string(card.path().join("device").join(what))
                    .map(|value| value.trim().to_ascii_lowercase())
                    .unwrap_or_default()
            };
            said.push(format!("card {} {}", read("vendor"), read("device")));
        }
    }
    let mut folders: Vec<PathBuf> = skwir_core::xdg::config_dirs();
    folders.push(PathBuf::from("/etc"));
    folders.extend(skwir_core::xdg::data_home());
    folders.extend(skwir_core::xdg::data_dirs());
    let mut folders: Vec<PathBuf> = folders
        .into_iter()
        .map(|folder| folder.join("vulkan/icd.d"))
        .collect();
    // NixOS's loader looks where the system's drivers are linked.
    folders.push(PathBuf::from("/run/opengl-driver/share/vulkan/icd.d"));
    for folder in folders {
        let Ok(manifests) = std::fs::read_dir(&folder) else {
            continue;
        };
        for manifest in manifests.flatten() {
            let path = manifest.path();
            let real = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            let changed = std::fs::metadata(&real)
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |since| since.as_secs());
            said.push(format!(
                "driver {} {} {changed}",
                path.display(),
                Path::new(&real).display()
            ));
        }
    }
    said.sort();
    said.dedup();
    said.join("\n")
}

/// Whether the cache remembers that this machine, as it is, draws only in
/// software. Reads a few small files: `main` asks before any thread exists.
pub fn remembered() -> bool {
    #[cfg(target_os = "linux")]
    {
        kept()
            .and_then(|kept| std::fs::read_to_string(kept).ok())
            .is_some_and(|kept| kept == machine())
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Remember that this machine, as it is now, draws only in software: its
/// window drew once Skwir started again in place ([`restarted`]). Writes
/// a file: call from a worker.
pub fn remember() -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        let Some(kept) = kept() else {
            return Ok(());
        };
        if let Some(folder) = kept.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(kept, machine())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    /// The machine as remembered says its cards and its drivers, the same
    /// each time it is read.
    #[test]
    fn the_machine_is_said_the_same_each_time() {
        let said = super::machine();
        assert_eq!(said, super::machine());
        assert!(
            said.lines()
                .all(|line| line.starts_with("card ") || line.starts_with("driver "))
        );
    }
}
