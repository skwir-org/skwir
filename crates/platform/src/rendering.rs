//! Drawing in software where no GPU can draw Skwir's window (issue #34):
//! a GPU too old for what gpui asks of it (Intel's HD Graphics 2000, no
//! Vulkan driver, an OpenGL without compute shaders or storage buffers).
//! Mesa's software renderers draw it then: lavapipe, which the driver
//! filter otherwise leaves out where a GPU is present (ADR-002), and
//! llvmpipe for OpenGL (`LIBGL_ALWAYS_SOFTWARE`). The filter is set before
//! any thread exists, so a window that could not open starts Skwir again,
//! once, the same way, asking for software ([`SOFTWARE`]); a user may set
//! it too.

/// The variable that asks Skwir to draw in software: set by
/// [`start_again_in_software`], or by the user.
pub const SOFTWARE: &str = "SKWIR_SOFTWARE_RENDERING";

/// Whether Skwir was asked to draw in software ([`SOFTWARE`] set, and not
/// to `0`).
pub fn in_software() -> bool {
    std::env::var_os(SOFTWARE).is_some_and(|value| !value.is_empty() && value != "0")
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
        .env(SOFTWARE, "1")
        .exec()
}
