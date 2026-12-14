//! Keep the Vulkan loader from loading drivers for hardware that is not
//! here, or that sleeps. GPUI enumerates devices at startup, and the loader
//! then maps every installed ICD (about 40 MB of resident code on a typical
//! Mesa install). A GPU the system has put to sleep (a hybrid laptop's
//! discrete one, runtime-suspended) is woken by its driver's enumeration,
//! which took 1.9 s before the first frame on a laptop's RTX 2060 (issue
//! #43): asleep, it draws no screen, so it is not the compositor's GPU.
//! GPUI picks the compositor's GPU where the display says which it is
//! (DRI3 on X11, the dmabuf feedback on Wayland), and a discrete GPU first
//! where it does not: there, the one asleep is left for the GPU awake,
//! which the compositor draws with. The filter is skwir's alone: a program
//! it starts gets the environment skwir was started with
//! (`process::set_own_variables`). See ADR-002.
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

/// What asks for a GPU other than the compositor's: then a sleeping one is
/// woken, as asked. Mesa's choice (`DRI_PRIME`, `MESA_VK_DEVICE_SELECT`),
/// NVIDIA's (`__NV_PRIME_RENDER_OFFLOAD`, and `__VK_LAYER_NV_optimus`,
/// whose `NVIDIA_only` hides every other GPU: its driver left out, Vulkan
/// would have none), and gpui's own (`ZED_DEVICE_ID`, which it tries
/// before any other).
const ASKS_A_GPU: &[&str] = &[
    "DRI_PRIME",
    "MESA_VK_DEVICE_SELECT",
    "__NV_PRIME_RENDER_OFFLOAD",
    "__VK_LAYER_NV_optimus",
    "ZED_DEVICE_ID",
];

/// A DRM card as sysfs tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// Its PCI vendor, lowercase (`0x10de`).
    pub vendor: String,
    /// Runtime-suspended (`device/power/runtime_status`).
    pub asleep: bool,
    /// A screen is connected to one of its outputs.
    pub shows: bool,
}

impl Card {
    /// Asleep with no screen on it: what only its driver would wake.
    fn idle(&self) -> bool {
        self.asleep && !self.shows
    }
}

/// The vendors whose driver the loader should load: those with a card,
/// less those whose every card is idle, unless that leaves no hardware
/// vendor, a GPU is asked for (`asked`), or Skwir draws in software
/// (`software`: the GPUs awake could not draw its window, and one asleep
/// may).
fn kept_vendors(cards: &[Card], software: bool, asked: bool) -> BTreeSet<&str> {
    let present: BTreeSet<&str> = cards.iter().map(|c| c.vendor.as_str()).collect();
    if asked || software {
        return present;
    }
    let awake: BTreeSet<&str> = cards
        .iter()
        .filter(|c| !c.idle())
        .map(|c| c.vendor.as_str())
        .collect();
    let hardware =
        |set: &BTreeSet<&str>| [NVIDIA, INTEL, AMD, VIRTIO].iter().any(|v| set.contains(v));
    if hardware(&awake) { awake } else { present }
}

/// Given the cards present, the ICD manifests to disable. `None` if no
/// hardware GPU was found, in which case nothing is restricted so the
/// software rasterizer stays available; it stays too in `software`. A
/// vendor whose every card sleeps without a screen is left out too, unless
/// it is all there is, `asked` (a GPU asked for by the user) or `software`.
pub fn drivers_to_disable(
    cards: &[Card],
    software: bool,
    asked: bool,
) -> Option<Vec<&'static str>> {
    let kept = kept_vendors(cards, software, asked);
    let has = |v: &str| kept.contains(v);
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

/// The DRM cards under `sys_class_drm`. Nothing read here wakes a card:
/// its vendor and power state are the kernel's, and an output's `status`
/// is what was last detected, not a new detection.
pub fn present_cards(sys_class_drm: &Path) -> Vec<Card> {
    let Ok(rd) = std::fs::read_dir(sys_class_drm) else {
        return Vec::new();
    };
    let mut cards: Vec<(String, Card)> = Vec::new();
    let mut connected: BTreeSet<String> = BTreeSet::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("card") {
            continue;
        }
        let read = |rel: &str| {
            std::fs::read_to_string(e.path().join(rel))
                .map(|v| v.trim().to_ascii_lowercase())
                .ok()
        };
        if let Some((card, _output)) = name.split_once('-') {
            if read("status").as_deref() == Some("connected") {
                connected.insert(card.to_owned());
            }
            continue;
        }
        if let Some(vendor) = read("device/vendor") {
            let asleep = read("device/power/runtime_status").as_deref() == Some("suspended");
            cards.push((
                name,
                Card {
                    vendor,
                    asleep,
                    shows: false,
                },
            ));
        }
    }
    cards
        .into_iter()
        .map(|(name, mut card)| {
            card.shows = connected.contains(&name);
            card
        })
        .collect()
}

/// Set `VK_LOADER_DRIVERS_DISABLE` unless the user already did (a GPU
/// asked for, `ASKS_A_GPU`, keeps a sleeping one's driver); drawing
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
    let asked = ASKS_A_GPU.iter().any(|v| std::env::var_os(v).is_some());
    let filter = (!chosen)
        .then(|| drivers_to_disable(&present_cards(Path::new("/sys/class/drm")), software, asked))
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

    fn awake(vendor: &str) -> Card {
        Card {
            vendor: vendor.to_owned(),
            asleep: false,
            shows: true,
        }
    }

    fn asleep(vendor: &str) -> Card {
        Card {
            vendor: vendor.to_owned(),
            asleep: true,
            shows: false,
        }
    }

    fn cards(v: &[&str]) -> Vec<Card> {
        v.iter().map(|v| awake(v)).collect()
    }

    #[test]
    fn keeps_present_vendors_and_drops_the_rest() {
        let d = drivers_to_disable(&cards(&[NVIDIA, INTEL]), false, false).unwrap();
        assert!(
            d.contains(&"lvp_icd*") && d.contains(&"radeon_icd*") && d.contains(&"virtio_icd*")
        );
        assert!(
            !d.iter()
                .any(|g| g.starts_with("nvidia") || g.starts_with("intel"))
        );
    }

    /// A hybrid laptop's discrete GPU, runtime-suspended with no screen, is
    /// not the compositor's: its driver, which would wake it (1.9 s on an
    /// RTX 2060, issue #43), is left out.
    #[test]
    fn a_gpu_asleep_without_a_screen_is_left_out() {
        let d = drivers_to_disable(&[awake(INTEL), asleep(NVIDIA)], false, false).unwrap();
        assert!(d.contains(&"nvidia_icd*") && d.contains(&"nouveau_icd*"));
        assert!(!d.iter().any(|g| g.starts_with("intel")));
    }

    /// Asleep with a screen on it, or awake without one, a GPU stays.
    #[test]
    fn a_gpu_awake_or_showing_stays() {
        let showing = Card {
            shows: true,
            ..asleep(NVIDIA)
        };
        let unshown = Card {
            asleep: false,
            ..asleep(NVIDIA)
        };
        for nvidia in [showing, unshown] {
            let d = drivers_to_disable(&[awake(INTEL), nvidia], false, false).unwrap();
            assert!(!d.iter().any(|g| g.starts_with("nvidia")));
        }
    }

    /// One card of a vendor awake keeps the vendor's driver: drivers go by
    /// vendor, so two of one vendor cannot be told apart.
    #[test]
    fn a_vendor_with_a_card_awake_stays() {
        let d = drivers_to_disable(&[awake(AMD), asleep(AMD)], false, false).unwrap();
        assert!(!d.contains(&"radeon_icd*"));
    }

    /// Every GPU asleep (no screen anywhere, as over SSH), a GPU asked for
    /// by the user, or drawing in software (the GPU awake could not draw):
    /// a sleeping GPU's driver stays.
    #[test]
    fn sleeping_gpus_stay_when_nothing_else_would_or_one_is_asked() {
        let all_asleep =
            drivers_to_disable(&[asleep(INTEL), asleep(NVIDIA)], false, false).unwrap();
        assert!(
            !all_asleep
                .iter()
                .any(|g| g.starts_with("nvidia") || g.starts_with("intel"))
        );
        let hybrid = [awake(INTEL), asleep(NVIDIA)];
        for (software, asked) in [(false, true), (true, false)] {
            let d = drivers_to_disable(&hybrid, software, asked).unwrap();
            assert!(!d.iter().any(|g| g.starts_with("nvidia")));
        }
    }

    /// Asked to draw in software (a GPU none could draw with, issue #34),
    /// lavapipe stays, and the other vendors' drivers still go.
    #[test]
    fn software_keeps_the_software_rasterizer() {
        let d = drivers_to_disable(&cards(&[INTEL]), true, false).unwrap();
        assert!(!d.contains(&"lvp_icd*"));
        assert!(d.contains(&"nvidia_icd*") && d.contains(&"radeon_icd*"));
        assert!(!d.iter().any(|g| g.starts_with("intel")));
    }

    #[test]
    fn no_hardware_means_no_restriction() {
        assert!(drivers_to_disable(&cards(&[]), false, false).is_none());
        assert!(drivers_to_disable(&cards(&["0xdead"]), false, false).is_none());
    }

    #[test]
    fn virtio_keeps_its_driver() {
        let d = drivers_to_disable(&cards(&[VIRTIO]), false, false).unwrap();
        assert!(!d.contains(&"virtio_icd*"));
        assert!(d.contains(&"nvidia_icd*"));
    }

    #[test]
    fn reads_cards_from_sysfs_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let write = |rel: &str, value: &str| {
            let path = tmp.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, value).unwrap();
        };
        write("card0/device/vendor", "0x10DE\n");
        write("card0/device/power/runtime_status", "suspended\n");
        write("card0-HDMI-A-1/status", "disconnected\n");
        write("card1/device/vendor", "0x8086\n");
        write("card1/device/power/runtime_status", "active\n");
        write("card1-eDP-1/status", "connected\n");
        let mut found = present_cards(tmp.path());
        found.sort_by(|a, b| a.vendor.cmp(&b.vendor));
        assert_eq!(
            found,
            [
                asleep(NVIDIA),
                Card {
                    asleep: false,
                    shows: true,
                    vendor: INTEL.to_owned()
                }
            ]
        );
    }
}
