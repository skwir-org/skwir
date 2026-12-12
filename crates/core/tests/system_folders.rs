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
    // Linux's: `$XDG_CONFIG_HOME` where it names a folder from `/` (the
    // tests set it), else `~/.config`.
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let set = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .filter(|dir| dir.is_absolute());
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        assert_eq!(
            Some(dir.clone()),
            set.or_else(|| home.map(|home| home.join(".config")))
        );
    }
    assert_eq!(folders::config(), Some(dir.join("skwir")));
}
