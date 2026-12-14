//! The XDG Base Directory specification's directories, read one way for
//! every caller: a variable unset or empty takes its default, and a
//! relative path in it is ignored, as the specification requires.
//!
//! The folders themselves are Linux's alone, compiled there only: what
//! they hold (desktop entries, `mimeapps.list`, `recently-used.xbel`,
//! thumbnailers, the desktop's settings, the home trash) is freedesktop's,
//! which no other system keeps, so a caller on macOS or Windows is named
//! by the compiler and answers its own way (ADR-035, 6). What stays
//! every system's says why by its name: the type database, which a
//! package or a test may put in `$XDG_DATA_DIRS` there too
//! ([`type_database_dirs`]); the folders of the tools that follow the
//! specification wherever they run, as Skwir reads them ([`tools`]: git,
//! bat, Helix, Neovim, fish, rclone, skwird, GTK's bookmarks on a Mac) or
//! a program started from the terminal does ([`in_the_shell`], for the
//! exclusions' rules); and, off Linux, Skwir's own files kept as on Linux
//! (`until_moved`: Windows' bookmarks, and the folder 0.9.3 kept what is
//! installed in).
use std::ffi::OsString;
use std::path::PathBuf;

/// Absolute paths of a `:`-separated variable, or of its default.
fn list(name: &str, default: &str) -> Vec<PathBuf> {
    split(std::env::var_os(name), default)
}

/// The absolute paths of `value`, or of `default` when it is unset or empty.
fn split(value: Option<OsString>, default: &str) -> Vec<PathBuf> {
    let value = value
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| OsString::from(default));
    std::env::split_paths(&value)
        .filter(|p| p.is_absolute())
        .collect()
}

/// The folder a variable of the specification holds: an absolute path;
/// unset, empty or relative, none.
fn folder_of(value: Option<OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|p| p.is_absolute())
}

/// An absolute path in a variable, or `~` joined to `fallback`.
fn home(name: &str, fallback: &str) -> Option<PathBuf> {
    folder_of(std::env::var_os(name)).or_else(|| crate::os_path::home().map(|h| h.join(fallback)))
}

/// The variables of the specification that name one folder (no list).
const FOLDERS: [&str; 5] = [
    "XDG_DATA_HOME",
    "XDG_CONFIG_HOME",
    "XDG_STATE_HOME",
    "XDG_CACHE_HOME",
    "XDG_RUNTIME_DIR",
];

/// The folder `name` says as a program started from the user's terminal
/// reads it: the session's value, else what the login shell exports
/// (`environment`), read as every other is. `None` for what the shell does
/// not set, and for a name that is no folder of the specification.
///
/// For what names other programs' files (the exclusions' rules, a trash
/// they use). Skwir's own folders are this module's other functions, the
/// session's alone: chosen once as it starts, before the shell has
/// answered, they never move under it.
pub fn in_the_shell(name: &str) -> Option<PathBuf> {
    FOLDERS
        .contains(&name)
        .then(|| folder_of(crate::environment::var(name)))?
}

/// Whether `name` is a variable of the specification that names one folder:
/// read through [`in_the_shell`], never as a list.
pub fn names_a_folder(name: &str) -> bool {
    FOLDERS.contains(&name)
}

/// `$XDG_STATE_HOME`, what a program keeps between runs that is neither
/// configuration nor data worth carrying elsewhere (`~/.local/state`).
#[cfg(target_os = "linux")]
pub fn state_home() -> Option<PathBuf> {
    home("XDG_STATE_HOME", ".local/state")
}

/// `$XDG_DATA_HOME`, the user's data (`~/.local/share`).
#[cfg(target_os = "linux")]
pub fn data_home() -> Option<PathBuf> {
    home("XDG_DATA_HOME", ".local/share")
}

/// `$XDG_DATA_DIRS`, the system's data (`/usr/local/share:/usr/share`).
#[cfg(target_os = "linux")]
pub fn data_dirs() -> Vec<PathBuf> {
    list("XDG_DATA_DIRS", "/usr/local/share:/usr/share")
}

/// `$XDG_DATA_DIRS` as [`data_dirs`], on every system, for the type
/// database alone (`skwir_platform::mime`, ADR-037): off Linux a package
/// manager (Homebrew) or the tests' harness may put it there, which is no
/// desktop's.
pub fn type_database_dirs() -> Vec<PathBuf> {
    list("XDG_DATA_DIRS", "/usr/local/share:/usr/share")
}

/// Where data is looked for, the user's first: `data_home`, then
/// `data_dirs`.
#[cfg(target_os = "linux")]
pub fn data_search() -> Vec<PathBuf> {
    data_home().into_iter().chain(data_dirs()).collect()
}

/// `$XDG_CONFIG_HOME`, the user's configuration (`~/.config`).
#[cfg(target_os = "linux")]
pub fn config_home() -> Option<PathBuf> {
    home("XDG_CONFIG_HOME", ".config")
}

/// `$XDG_CACHE_HOME`, what can be made again (`~/.cache`).
#[cfg(target_os = "linux")]
pub fn cache_home() -> Option<PathBuf> {
    home("XDG_CACHE_HOME", ".cache")
}

/// `$XDG_RUNTIME_DIR`, the user's private files for this session, which
/// has no default.
pub fn runtime_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// The specification's folders where the programs that follow it on every
/// system keep their own files: git (`git/config`, on Windows too), bat,
/// Helix and the tree-sitter CLI, Neovim, fish, rclone, skwird, and GTK
/// on a Mac, whose `GLib` keeps its bookmarks there as on Linux
/// (`gtk-3.0/bookmarks`, which the GTK programs there share; ADR-035, 6):
/// they take `~/.config` and `~/.local/share` on a Mac as on Linux. The
/// same folders as the module's own on Linux; never for the desktop's
/// files a Mac and Windows do not keep (desktop entries, `mimeapps.list`,
/// thumbnailers), nor for Skwir's own (`folders`).
pub mod tools {
    use std::path::PathBuf;

    /// `$XDG_CONFIG_HOME` (`~/.config`), as the tools read it.
    pub fn config_home() -> Option<PathBuf> {
        super::home("XDG_CONFIG_HOME", ".config")
    }

    /// `$XDG_CACHE_HOME` (`~/.cache`), as the tools read it.
    pub fn cache_home() -> Option<PathBuf> {
        super::home("XDG_CACHE_HOME", ".cache")
    }

    /// `$XDG_DATA_HOME` (`~/.local/share`), as the tools read it.
    pub fn data_home() -> Option<PathBuf> {
        super::home("XDG_DATA_HOME", ".local/share")
    }

    /// `$XDG_STATE_HOME` (`~/.local/state`), as the tools read it.
    pub fn state_home() -> Option<PathBuf> {
        super::home("XDG_STATE_HOME", ".local/state")
    }
}

/// The specification's folders off Linux, where Skwir kept files of its
/// own until 0.9.3 as it does on Linux rather than in the system's
/// folders: model packs, plugins from outside and the map's places in
/// `~/.local/share/skwir`; on Windows the bookmarks, in GTK's
/// `~\.config\gtk-3.0`. Moved from there as Skwir starts
/// (`folders::move_earlier`, until the next major release).
#[cfg(not(target_os = "linux"))]
pub mod until_moved {
    use std::path::PathBuf;

    /// `$XDG_DATA_HOME` (`~/.local/share`).
    pub fn data_home() -> Option<PathBuf> {
        super::home("XDG_DATA_HOME", ".local/share")
    }

    /// `$XDG_CONFIG_HOME` (`~/.config`).
    pub fn config_home() -> Option<PathBuf> {
        super::home("XDG_CONFIG_HOME", ".config")
    }

    /// Whether `$XDG_CONFIG_HOME` is set: on Windows GTK's programs
    /// (GIMP, Inkscape) then keep GTK's files there too, so GTK's
    /// bookmarks there are theirs as well as an earlier Skwir's
    /// (`folders::move_earlier` copies them); unset, they keep theirs in
    /// the local application data, and `~\.config` is Skwir's alone.
    pub fn config_home_set() -> bool {
        super::folder_of(std::env::var_os("XDG_CONFIG_HOME")).is_some()
    }
}

/// `$XDG_CONFIG_DIRS`, the system's configuration (`/etc/xdg`).
#[cfg(target_os = "linux")]
pub fn config_dirs() -> Vec<PathBuf> {
    list("XDG_CONFIG_DIRS", "/etc/xdg")
}

/// The specification's folders as another program reads them, from its
/// environment (the desktop portal's, read in `/proc`): by the rules
/// above, its `HOME` for the defaults. For what decides as that program
/// does (which configuration it reads), never for skwir's own folders.
#[cfg(target_os = "linux")]
#[derive(Clone, Debug, Default)]
pub struct Elsewhere {
    vars: std::collections::HashMap<OsString, OsString>,
}

#[cfg(target_os = "linux")]
impl Elsewhere {
    /// A program's environment, as its variables' names and values.
    pub fn new(vars: impl IntoIterator<Item = (OsString, OsString)>) -> Elsewhere {
        Elsewhere {
            vars: vars.into_iter().collect(),
        }
    }

    /// Variable `name` there, if set.
    pub fn var(&self, name: &str) -> Option<OsString> {
        self.vars.get(std::ffi::OsStr::new(name)).cloned()
    }

    fn home(&self, name: &str, fallback: &str) -> Option<PathBuf> {
        folder_of(self.var(name)).or_else(|| folder_of(self.var("HOME")).map(|h| h.join(fallback)))
    }

    /// Its data folders, its own first (`data_search`).
    pub fn data_search(&self) -> Vec<PathBuf> {
        self.home("XDG_DATA_HOME", ".local/share")
            .into_iter()
            .chain(split(
                self.var("XDG_DATA_DIRS"),
                "/usr/local/share:/usr/share",
            ))
            .collect()
    }

    /// Its configuration folder (`config_home`).
    pub fn config_home(&self) -> Option<PathBuf> {
        self.home("XDG_CONFIG_HOME", ".config")
    }

    /// The system's configuration folders, as it reads them (`config_dirs`).
    pub fn config_dirs(&self) -> Vec<PathBuf> {
        split(self.var("XDG_CONFIG_DIRS"), "/etc/xdg")
    }
}

// Unix's path lists (`:`-separated, `/`-rooted).
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Another program's folders are read by the same rules, its own home
    /// giving the defaults.
    #[cfg(target_os = "linux")]
    #[test]
    fn another_programs_folders_are_its_own() {
        let elsewhere = Elsewhere::new([
            ("HOME".into(), "/home/other".into()),
            ("XDG_DATA_DIRS".into(), "relative:/opt/share".into()),
            ("XDG_CONFIG_HOME".into(), "".into()),
        ]);
        assert_eq!(
            elsewhere.data_search(),
            [
                PathBuf::from("/home/other/.local/share"),
                PathBuf::from("/opt/share")
            ]
        );
        assert_eq!(
            elsewhere.config_home(),
            Some(PathBuf::from("/home/other/.config"))
        );
        assert_eq!(elsewhere.config_dirs(), [PathBuf::from("/etc/xdg")]);
        assert_eq!(
            Elsewhere::default().config_home(),
            None,
            "no home, no default"
        );
    }

    // Unix's path lists (`:`-separated, `/`-rooted).

    #[cfg(unix)]
    #[test]
    fn empty_takes_the_default_and_relative_paths_are_ignored() {
        let paths = |value: Option<&str>| split(value.map(OsString::from), "/default");
        assert_eq!(paths(None), [PathBuf::from("/default")]);
        assert_eq!(paths(Some("")), [PathBuf::from("/default")]);
        assert_eq!(paths(Some("relative:/abs::")), [PathBuf::from("/abs")]);
    }

    #[test]
    fn a_folder_is_a_whole_path_and_no_list() {
        let folder = |value: &str| folder_of(Some(OsString::from(value)));
        assert_eq!(folder(""), None);
        assert_eq!(folder("relative/x"), None);
        assert_eq!(folder("/a:/b"), Some(PathBuf::from("/a:/b")));
        assert_eq!(folder_of(None), None);
        assert!(names_a_folder("XDG_DATA_HOME"));
        assert!(!names_a_folder("XDG_DATA_DIRS"), "a list");
        assert_eq!(in_the_shell("CARGO_HOME"), None, "no folder of the XDG's");
    }
}
