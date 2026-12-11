//! Each system's own folders (ADR-035): where an application's settings
//! are kept is the system's, never Linux's `~/.config` wherever skwir runs.

use skwir_core::folders;

/// The user's folder of settings is Linux's XDG one, a Mac's Application
/// Support, Windows' roaming application data; skwir's own is in it.
#[test]
fn the_folder_of_settings_is_the_systems() {
    let dir = folders::configuration().expect("a folder of settings");
    #[cfg(target_os = "macos")]
    assert!(
        dir.ends_with("Library/Application Support"),
        "{}",
        dir.display()
    );
    #[cfg(windows)]
    assert_eq!(
        Some(dir.clone().into_os_string()),
        std::env::var_os("APPDATA")
    );
    #[cfg(not(any(target_os = "macos", windows)))]
    assert_eq!(Some(dir.clone()), skwir_core::xdg::config_home());
    assert_eq!(folders::config(), Some(dir.join("skwir")));
}
