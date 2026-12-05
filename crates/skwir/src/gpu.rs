//! Keep the Vulkan loader from loading drivers for hardware that is not
//! here. GPUI enumerates devices at startup, and the loader then maps every
//! installed ICD (about 40 MB of resident code on a typical Mesa install).
//! The filter is skwir's alone: a program it starts gets the environment
//! skwir was started with (`process::set_own_variables`). See ADR-002.
//!
//! Asked to draw in software (`rendering::SOFTWARE`: a window no GPU could
//! draw started skwir again, issue #34), it keeps Mesa's software
//! renderers: lavapipe among the drivers, and llvmpipe for OpenGL.

use std::collections::BTreeSet;
use std::path::Path;

/// PCI vendor ids as sysfs prints them.
const NVIDIA: &str = "0x10de";
const INTEL: &str = "0x8086";
const AMD: &str = "0x1002";
const VIRTIO: &str = "0x1af4";

/// `ICD` manifest globs that never apply on a desktop Linux machine: ARM `SoC`
/// GPUs, the Windows Direct3D layer, and the Android emulator stream.
const NEVER_HERE: &[&str] = &[
    "asahi_icd*",
    "dzn_icd*",
    "gfxstream*",
    "powervr*",
    "panfrost*",
    "freedreno*",
    "broadcom*",
];

/// Given the vendors present, the ICD manifests to disable. `None` if no
/// hardware GPU was found, in which case nothing is restricted so the
/// software rasterizer stays available; it stays too in `software`.
pub fn drivers_to_disable(vendors: &BTreeSet<String>, software: bool) -> Option<Vec<&'static str>> {
    let has = |v: &str| vendors.contains(v);
    if !(has(NVIDIA) || has(INTEL) || has(AMD) || has(VIRTIO)) {
        return None;
    }
    let mut out: Vec<&'static str> = NEVER_HERE.to_vec();
    // A hardware GPU is present: the software rasterizer is only weight,
    // unless none of them could draw.
    if !software {
        out.push("lvp_icd*");
    }
    if !has(NVIDIA) {
        out.extend(["nvidia_icd*", "nouveau_icd*"]);
    }
    if !has(INTEL) {
        out.extend(["intel_icd*", "intel_hasvk*"]);
    }
    if !has(AMD) {
        out.push("radeon_icd*");
    }
    if !has(VIRTIO) {
        out.push("virtio_icd*");
    }
    Some(out)
}

/// Vendors of the DRM cards under `sys_class_drm`.
pub fn present_vendors(sys_class_drm: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Ok(rd) = std::fs::read_dir(sys_class_drm) else {
        return out;
    };
    for e in rd.flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        if let Ok(v) = std::fs::read_to_string(e.path().join("device/vendor")) {
            out.insert(v.trim().to_ascii_lowercase());
        }
    }
    out
}

/// Set `VK_LOADER_DRIVERS_DISABLE` unless the user already did; drawing
/// in software (`rendering::SOFTWARE`: asked, started again in place, or
/// remembered by the cache for this machine), keep lavapipe and set
/// `LIBGL_ALWAYS_SOFTWARE` unless the user did. All are skwir's own
/// (`set_own_variables`, set once), and so are `SOFTWARE`'s values skwir
/// gives it (`RESTARTED`, `REMEMBERED`); a user's own stays in what skwir
/// starts.
/// Call once, before any Vulkan or OpenGL initialization. Returns the
/// filter it set, for the caller to log once logging exists: this runs
/// before the subscriber is installed.
///
/// Setting an environment variable is unsafe in edition 2024 because other
/// threads may be reading the environment: `main` calls this before any
/// thread exists (before a launch is handed over, whose bus connection
/// starts threads), the one situation where it is sound.
#[allow(unsafe_code)]
pub fn restrict_vulkan_drivers() -> Option<String> {
    use skwir_platform::rendering;
    use std::ffi::OsStr;
    // Asked by the user, started again in place, or remembered by the
    // cache for this machine as it is (issue #34).
    let remembered = !rendering::in_software() && rendering::remembered();
    let software = rendering::in_software() || remembered;
    let chosen = std::env::var_os("VK_LOADER_DRIVERS_DISABLE").is_some()
        || std::env::var_os("VK_DRIVER_FILES").is_some()
        || std::env::var_os("VK_ICD_FILENAMES").is_some();
    let filter = (!chosen)
        .then(|| drivers_to_disable(&present_vendors(Path::new("/sys/class/drm")), software))
        .flatten()
        .map(|disabled| disabled.join(","));
    let mut own: Vec<(&'static str, &OsStr)> = Vec::new();
    if let Some(filter) = &filter {
        own.push(("VK_LOADER_DRIVERS_DISABLE", OsStr::new(filter)));
    }
    // Skwir's own values, kept from what it starts; a user's own stays.
    if rendering::restarted() {
        own.push((rendering::SOFTWARE, OsStr::new(rendering::RESTARTED)));
    } else if remembered {
        own.push((rendering::SOFTWARE, OsStr::new(rendering::REMEMBERED)));
    }
    if software && std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_none() {
        own.push(("LIBGL_ALWAYS_SOFTWARE", OsStr::new("1")));
    }
    if !own.is_empty() {
        // SAFETY: `main` calls this once, before any thread exists.
        unsafe { skwir_platform::process::set_own_variables(&own) };
    }
    filter
}

/// Say once, at the info level, that skwir draws in software and why:
/// started again as no GPU drew its first window, the cache remembering
/// this machine (and where: removed, the GPU is tried again), or the user
/// asking. Call once logging is set up.
pub fn say_software() {
    use skwir_platform::rendering;
    if !rendering::in_software() {
        return;
    }
    let value = std::env::var(rendering::SOFTWARE).unwrap_or_default();
    let why = match value.as_str() {
        rendering::RESTARTED => "no GPU drew the first window; started again",
        rendering::REMEMBERED => {
            "the cache remembers that no GPU draws here; remove it to try one again"
        }
        _ => "asked by SKWIR_SOFTWARE_RENDERING",
    };
    let kept = rendering::kept_at()
        .map(|kept| kept.display().to_string())
        .unwrap_or_default();
    tracing::info!(why, kept, "drawing in software");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn keeps_present_vendors_and_drops_the_rest() {
        let d = drivers_to_disable(&set(&[NVIDIA, INTEL]), false).unwrap();
        assert!(
            d.contains(&"lvp_icd*") && d.contains(&"radeon_icd*") && d.contains(&"virtio_icd*")
        );
        assert!(
            !d.iter()
                .any(|g| g.starts_with("nvidia") || g.starts_with("intel"))
        );
    }

    /// Asked to draw in software (a GPU none could draw with, issue #34),
    /// lavapipe stays, and the other vendors' drivers still go.
    #[test]
    fn software_keeps_the_software_rasterizer() {
        let d = drivers_to_disable(&set(&[INTEL]), true).unwrap();
        assert!(!d.contains(&"lvp_icd*"));
        assert!(d.contains(&"nvidia_icd*") && d.contains(&"radeon_icd*"));
        assert!(!d.iter().any(|g| g.starts_with("intel")));
    }

    #[test]
    fn no_hardware_means_no_restriction() {
        assert!(drivers_to_disable(&set(&[]), false).is_none());
        assert!(drivers_to_disable(&set(&["0xdead"]), false).is_none());
    }

    #[test]
    fn virtio_keeps_its_driver() {
        let d = drivers_to_disable(&set(&[VIRTIO]), false).unwrap();
        assert!(!d.contains(&"virtio_icd*"));
        assert!(d.contains(&"nvidia_icd*"));
    }

    #[test]
    fn reads_vendors_from_sysfs_layout() {
        let tmp = tempfile::tempdir().unwrap();
        for (card, vendor) in [("card0", "0x10DE\n"), ("card1", "0x8086\n")] {
            std::fs::create_dir_all(tmp.path().join(card).join("device")).unwrap();
            std::fs::write(tmp.path().join(card).join("device/vendor"), vendor).unwrap();
        }
        std::fs::create_dir_all(tmp.path().join("card0-DP-1")).unwrap();
        assert_eq!(present_vendors(tmp.path()), set(&["0x10de", "0x8086"]));
    }
}
