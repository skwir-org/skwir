//! Drawing in software where no GPU can draw Skwir's window (issue #34):
//! a GPU too old for what gpui asks of it (Intel's HD Graphics 2000, no
//! Vulkan driver, an OpenGL without compute shaders or storage buffers).
//! Mesa's software renderers draw it then: lavapipe, which the driver
//! filter otherwise leaves out where a GPU is present (ADR-002), and
//! llvmpipe for OpenGL (`LIBGL_ALWAYS_SOFTWARE`). The filter is set before
//! any thread exists, so on Linux a window that could not open starts
//! Skwir again, once, the same way, asking for software ([`SOFTWARE`] set
//! to [`RESTARTED`]); once its window drew, the cache remembers this
//! machine as it is, on this display ([`remember`]: never from a display
//! of another machine, where the GPU may not draw what it would here), so
//! later starts draw in software at once ([`REMEMBERED`]) and only the
//! very first one ever starts twice. A user may ask for it too, on Linux,
//! by setting [`SOFTWARE`], or keep it from being remembered by setting it
//! to `0`: theirs, it stays in what Skwir starts; Skwir's own values do
//! not.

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
    // What draws here: the display it is shown on (another one, a
    // virtual X server, may take no GPU's drawing), the kernel and
    // NVIDIA's module loaded (upgraded, before a reboot, the drivers on
    // disk are already the new ones).
    for variable in ["WAYLAND_DISPLAY", "DISPLAY"] {
        if let Some(value) = std::env::var_os(variable) {
            said.push(format!("display {variable} {}", value.to_string_lossy()));
        }
    }
    for (what, file) in [
        ("kernel", "/proc/sys/kernel/osrelease"),
        ("nvidia", "/sys/module/nvidia/version"),
    ] {
        if let Ok(version) = std::fs::read_to_string(file) {
            said.push(format!("{what} {}", version.trim()));
        }
    }
    said.sort();
    said.dedup();
    said.join("\n")
}

/// Whether the window is shown on another machine's display: over SSH, or
/// an X display named with a host (`host:10.0`, ssh's forwarding's
/// `localhost:10.0`), where what draws is not what would draw here.
#[cfg(target_os = "linux")]
fn display_elsewhere() -> bool {
    elsewhere(
        std::env::var_os("SSH_CONNECTION").is_some(),
        std::env::var("DISPLAY").ok().as_deref(),
    )
}

/// [`display_elsewhere`] of what the session says: over SSH, and its X
/// display's name.
#[cfg(target_os = "linux")]
fn elsewhere(ssh: bool, display: Option<&str>) -> bool {
    ssh || display.is_some_and(|display| {
        display
            .split_once(':')
            .is_some_and(|(host, _)| !host.is_empty() && host != "unix")
    })
}

/// Where the cache remembers that this machine draws in software, for
/// the log to say.
pub fn kept_at() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "linux")]
    {
        kept()
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Whether the cache remembers that this machine, as it is, on this
/// display, draws only in software; never where the user set [`SOFTWARE`]
/// (`0` keeps software out). Reads a few small files: `main` asks before
/// any thread exists.
pub fn remembered() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::env::var_os(SOFTWARE).is_none()
            && kept()
                .and_then(|kept| std::fs::read_to_string(kept).ok())
                .is_some_and(|kept| kept == machine())
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Remember that this machine, as it is now, on this display, draws only
/// in software: its window drew once Skwir started again in place
/// ([`restarted`]). Not from another machine's display (`ssh -X`), where
/// what fails says nothing of this one's. Writes a file: call from a
/// worker.
pub fn remember() -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        if display_elsewhere() {
            return Ok(());
        }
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
    /// Another machine's display is never remembered from: over SSH, or an
    /// X display named with a host; this machine's own are.
    #[test]
    fn a_display_elsewhere_is_told_apart() {
        use super::elsewhere;
        assert!(elsewhere(true, Some(":0")), "over SSH");
        assert!(elsewhere(false, Some("localhost:10.0")), "ssh -X's");
        assert!(elsewhere(false, Some("example.org:0")));
        assert!(!elsewhere(false, Some(":0")));
        assert!(!elsewhere(false, Some(":1.0")));
        assert!(!elsewhere(false, Some("unix:0")));
        assert!(!elsewhere(false, None), "Wayland alone");
    }

    /// The machine as remembered says its cards, its drivers, its display,
    /// its kernel and NVIDIA's module, the same each time it is read.
    #[test]
    fn the_machine_is_said_the_same_each_time() {
        let said = super::machine();
        assert_eq!(said, super::machine());
        assert!(said.lines().all(|line| {
            ["card ", "driver ", "display ", "kernel ", "nvidia "]
                .iter()
                .any(|start| line.starts_with(start))
        }));
    }
}
