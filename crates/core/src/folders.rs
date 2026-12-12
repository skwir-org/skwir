//! skwir's own folders, where each system keeps an application's: its
//! settings, its state (the window as it was left), the user's data (what
//! they made in skwir) and its throwaway cache (ADR-035). On Linux the XDG base
//! directories, read one way (`crate::xdg`); on macOS
//! `~/Library/Application Support` and `~/Library/Caches`; on Windows the
//! roaming and the local application data (`%APPDATA%`,
//! `%LOCALAPPDATA%`). What other applications share (the desktop's
//! bookmarks, its trash, its thumbnails) is not skwir's and keeps its
//! own place.
//!
//! What a running skwir keeps for the session alone (its sockets, the
//! marker of the one that takes launches, its mount points) is in
//! [`runtime`], every folder there made through [`private`].
//!
//! What a package carries beside skwir's programs (its helpers, the type
//! database, the licences, the fonts; a helper's own libraries) is looked
//! for from the folder of the running program, [`program`], its links
//! followed: never from `current_exe`'s parent.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The folder skwir's settings are kept in (`…/skwir`).
pub fn config() -> Option<PathBuf> {
    configuration().map(|dir| dir.join("skwir"))
}

/// The folder each system keeps its applications' settings in, the
/// user's: `$XDG_CONFIG_HOME` (`~/.config`) on Linux, `~/Library/Application
/// Support` on macOS, the roaming application data (`%APPDATA%`) on
/// Windows.
pub fn configuration() -> Option<PathBuf> {
    #[cfg(any(target_os = "macos", windows))]
    let dir = dirs::config_dir();
    #[cfg(not(any(target_os = "macos", windows)))]
    let dir = crate::xdg::config_home();
    dir
}

/// The folder skwir keeps its state in (`…/skwir`): the window as it was
/// left, apart from the settings (ADR-056). `$XDG_STATE_HOME` on Linux;
/// beside the settings on macOS, which has no folder of the kind; the
/// local application data on Windows, state being this machine's.
pub fn state() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let dir = config();
    #[cfg(windows)]
    let dir = dirs::data_local_dir().map(|dir| dir.join("skwir"));
    #[cfg(not(any(target_os = "macos", windows)))]
    let dir = crate::xdg::state_home().map(|dir| dir.join("skwir"));
    dir
}

/// The folder skwir keeps what the user made in it in (`…/skwir`): saved
/// searches, pinned tags, tags' colours, apart from the settings
/// (ADR-057). `$XDG_DATA_HOME` on Linux; the settings' own folder on macOS
/// and Windows, whose application data is one folder.
pub fn data() -> Option<PathBuf> {
    #[cfg(any(target_os = "macos", windows))]
    let dir = config();
    #[cfg(not(any(target_os = "macos", windows)))]
    let dir = crate::xdg::data_home().map(|dir| dir.join("skwir"));
    dir
}

/// The folder skwir keeps what is installed into it in (`…/skwir`): model
/// packs, plugins from outside, the map's places, each a folder of its own
/// there (`models`, `plugins`, `places`). Large, and this machine's:
/// `$XDG_DATA_HOME/skwir` on Linux, as [`data`]; on macOS its data folder
/// (`~/Library/Application Support/skwir`); on Windows the local
/// application data (`%LOCALAPPDATA%\skwir`), which no roaming profile
/// carries to another machine.
pub fn installed() -> Option<PathBuf> {
    #[cfg(windows)]
    let dir = dirs::data_local_dir().map(|dir| dir.join("skwir"));
    #[cfg(not(windows))]
    let dir = data();
    dir
}

/// What [`installed`] holds, each a folder of its own.
#[cfg(any(not(target_os = "linux"), test))]
const INSTALLED: [&str; 3] = ["models", "plugins", "places"];

/// Move what Skwir 0.9.3 and before kept off Linux in Linux's folder
/// (`~/.local/share/skwir`, `xdg::until_moved`) into [`installed`], as
/// the system keeps it. Called as Skwir starts (`skwir::at_start`: every
/// start that adds plugins, with a window or without), before the plugins
/// from outside are looked for and anything reads a pack or the places: once
/// moved, the old folder is gone, and each start asks no more than
/// whether it is there. What could not be moved is left where it was,
/// each folder with where it should go, for a notice ([`not_moved`]);
/// nothing is replaced. To be let go of at the next major release.
#[cfg(not(target_os = "linux"))]
pub fn move_installed() -> Vec<(PathBuf, PathBuf)> {
    let (Some(old), Some(new)) = (
        crate::xdg::until_moved::data_home().map(|dir| dir.join("skwir")),
        installed(),
    ) else {
        return Vec::new();
    };
    move_installed_from(&old, &new)
}

/// How [`move_installed_from`] renames, never replacing: the system's
/// (`op::sys::rename_noreplace`), or a test's.
#[cfg(any(not(target_os = "linux"), test))]
type Rename = dyn Fn(&Path, &Path) -> std::io::Result<()>;

/// [`move_installed`] from the folder `old` into `new`.
#[cfg(any(not(target_os = "linux"), test))]
fn move_installed_from(old: &Path, new: &Path) -> Vec<(PathBuf, PathBuf)> {
    move_installed_by(old, new, &|from, to| {
        crate::op::sys::rename_noreplace(from, to)
    })
}

/// [`move_installed_from`], each rename made by `rename`.
#[cfg(any(not(target_os = "linux"), test))]
fn move_installed_by(old: &Path, new: &Path, rename: &Rename) -> Vec<(PathBuf, PathBuf)> {
    // The one question asked at each start once moved.
    if std::fs::symlink_metadata(old).is_err() || same_folder(old, new) {
        return Vec::new();
    }
    let mut left = Vec::new();
    for name in INSTALLED {
        let from = old.join(name);
        if std::fs::symlink_metadata(&from).is_err() {
            continue;
        }
        let to = new.join(name);
        if std::fs::create_dir_all(new).is_err() || !moved(&from, &to, rename) {
            left.push((from, to));
        }
    }
    // Gone once it holds nothing more: anything else in it stays.
    remove_emptied(old);
    left
}

/// Whether `a` and `b` name one folder: alike, or one file however each
/// names it (a link above one of them; a name in another case, where the
/// volume ignores case). Not where `b` is not there yet.
#[cfg(any(not(target_os = "linux"), test))]
fn same_folder(a: &Path, b: &Path) -> bool {
    let id = |path: &Path| {
        std::fs::metadata(path)
            .ok()
            .and_then(|meta| crate::fs::stat::identity(path, &meta))
    };
    a == b || id(a).is_some_and(|a| id(b) == Some(a))
}

/// Move the folder `from` to `to`: whole where `to` is not there; else
/// what it holds, name by name, a name `to` has already kept where it is.
/// Whether nothing is left behind.
#[cfg(any(not(target_os = "linux"), test))]
fn moved(from: &Path, to: &Path, rename: &Rename) -> bool {
    match rename(from, to) {
        Ok(()) => return true,
        // Another skwir starting at once moved it first.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return true,
        // Another volume, or refused: left for the user to move.
        Err(_) if std::fs::symlink_metadata(to).is_err() => return false,
        Err(_) => {}
    }
    let Ok(read) = std::fs::read_dir(from) else {
        return false;
    };
    for entry in read.flatten() {
        // Where `to` has the name already, the one there stays and this
        // one is left.
        let _ = rename(&entry.path(), &to.join(entry.file_name()));
    }
    remove_emptied(from)
}

/// What Finder writes into a folder it showed (`.DS_Store`), and Explorer
/// into one whose look was customised, its icon or picture
/// (`desktop.ini`): nothing of Skwir's, so never a name left in both nor
/// what keeps a folder moved from.
#[cfg(any(not(target_os = "linux"), test))]
const LITTER: [&str; 2] = [".DS_Store", "desktop.ini"];

/// Remove the folder `folder` where it holds nothing but [`LITTER`], that
/// with it: whether it is gone.
#[cfg(any(not(target_os = "linux"), test))]
fn remove_emptied(folder: &Path) -> bool {
    let is_litter = |entry: &std::fs::DirEntry| {
        let name = entry.file_name();
        LITTER.iter().any(|litter| {
            name.as_encoded_bytes()
                .eq_ignore_ascii_case(litter.as_bytes())
        }) && entry.file_type().is_ok_and(|kind| kind.is_file())
    };
    let mut litter = Vec::new();
    if let Ok(read) = std::fs::read_dir(folder) {
        for entry in read.flatten() {
            if !is_litter(&entry) {
                return false;
            }
            litter.push(entry.path());
        }
    }
    for file in litter {
        let _ = std::fs::remove_file(file);
    }
    std::fs::remove_dir(folder).is_ok()
}

/// Why a folder of Skwir's own was left in Linux's folder off Linux:
/// `from` could not be moved to `to` ([`move_installed`]).
#[cfg(not(target_os = "linux"))]
pub fn not_moved(from: &Path, to: &Path) -> crate::words::Words {
    crate::words!(
        folders_not_moved = "{ $from } was not moved to { $to }, where Skwir now keeps it: move what it holds there yourself to keep using it",
        from = from,
        to = to,
        note = "A notice as Skwir starts on macOS or Windows: earlier versions kept model packs, plugins from outside and the map's places in a Linux-style folder (~/.local/share/skwir), and this one could not be moved, whole or in part, to the system's folder (another drive, a name already there). Both are folder paths."
    )
}

/// The folder of skwir's throwaway cache: `…/skwir` on Linux and macOS,
/// `%LOCALAPPDATA%\skwir\cache` on Windows, whose local application data
/// is every application's folder of its own.
pub fn cache() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let dir = dirs::cache_dir().map(|dir| dir.join("skwir"));
    #[cfg(windows)]
    let dir = dirs::cache_dir().map(|dir| dir.join("skwir").join("cache"));
    #[cfg(not(any(target_os = "macos", windows)))]
    let dir = crate::xdg::cache_home().map(|dir| dir.join("skwir"));
    dir
}

/// The folder holding the running program, its links followed: the one
/// place what its package carries is looked for from (the module's
/// header), by skwir and by its helpers alike. On macOS `current_exe` is
/// the path the program was started by, so an app started through a link
/// on `PATH` (Homebrew's cask links `skwir` into its `bin`) finds its
/// bundle only so; Linux's is the program's own already. The path as the
/// system gave it where it cannot be followed, and on Windows, where a
/// followed path is a verbatim one (`\\?\`) and the program's own
/// already. Read once, from the disk: the first call is off the window's
/// thread.
pub fn program() -> Option<&'static Path> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| program_of(&std::env::current_exe().ok()?))
        .as_deref()
}

/// The folder holding `program`, as [`program`] finds the running one's:
/// for a test, given the path a program was started by.
pub fn program_of(program: &Path) -> Option<PathBuf> {
    #[cfg(unix)]
    if let Ok(followed) = std::fs::canonicalize(program) {
        return followed.parent().map(Path::to_path_buf);
    }
    program.parent().map(Path::to_path_buf)
}

/// The folder a running skwir keeps what is the session's alone in:
/// `$XDG_RUNTIME_DIR/skwir`, where the session has a runtime folder; else,
/// on Unix, one of the user's in the temporary folder: macOS's own
/// `$TMPDIR/skwir` (the user's alone), elsewhere `/tmp/skwir-<uid>`, a
/// name no other user's skwir takes. None on Windows, which has none.
/// Anything there may be a socket another program of the user's connects
/// to, so what makes it, or a folder in it, makes it with [`private`]: one
/// made with the default mode is open to all, and a socket made there
/// reachable by them. Every part of skwir names it through here, so all
/// agree on one folder.
///
/// The folder it is in is named as the mount table names what is in it,
/// once ([`session_runtime`], the temporary folder likewise): a mount's
/// point made there is found where it was made (`fs::reach::of`), and
/// known for skwir's. macOS's `$TMPDIR` (`/var/folders/…`) is
/// `/private/var/folders/…` there, `/var` being a link. Not `skwir`
/// itself: a link in its place is refused, never followed ([`private`]).
pub fn runtime() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            #[cfg(unix)]
            {
                Some(runtime_of(session_runtime()))
            }
            #[cfg(not(unix))]
            {
                session_runtime().map(|dir| dir.join("skwir"))
            }
        })
        .clone()
}

/// The session's runtime folder (`$XDG_RUNTIME_DIR`, `xdg::runtime_dir`)
/// as the mount table names what is mounted in it: its links resolved
/// (`fs::reach::as_listed`), read once. skwir's mounts are made there
/// ([`runtime`]), GVfs and kio-fuse mount their bridges there, and each
/// is found by its point's text, which the kernel keeps resolved: a
/// runtime folder reached through a link (`/var/run/user/…`, a sandbox's)
/// would find none of them otherwise. A few stats of the session's own
/// folder, a `tmpfs`, the first time it is asked.
pub fn session_runtime() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| crate::xdg::runtime_dir().map(|dir| crate::fs::reach::as_listed(&dir)))
        .clone()
}

/// [`runtime`] on Unix, the session's runtime folder being `session`,
/// named as the mount table names it already.
#[cfg(unix)]
fn runtime_of(session: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = session {
        return dir.join("skwir");
    }
    let temporary = crate::fs::reach::as_listed(&std::env::temp_dir());
    #[cfg(target_os = "macos")]
    {
        temporary.join("skwir")
    }
    #[cfg(not(target_os = "macos"))]
    {
        temporary.join(format!("skwir-{}", rustix::process::getuid().as_raw()))
    }
}

/// `folder` made the user's alone: made where it is missing, with any
/// folder above it that is missing (mode 0700 on Unix), and refused unless
/// it is a folder of the user's (a link to one is refused). One of the
/// user's that is open to others, as a plain `create_dir_all` made
/// [`runtime`] before 0.4.0, is closed to them: only the user could have
/// put anything in it. On Windows, made where it is missing: the
/// folders skwir keeps there are the user's own already.
///
/// # Errors
/// When it cannot be made or closed, or is not the user's folder.
pub fn private(folder: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        let metadata = std::fs::symlink_metadata(folder)?;
        if !metadata.is_dir() || metadata.uid() != rustix::process::getuid().as_raw() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                crate::words!(
                    folders_not_private = "{ $path } is not the user's alone",
                    path = folder.display().to_string(),
                    note = "Why Skwir will not keep its session's files (its sockets, its mounts) in a folder: someone else owns it. The folder's path."
                ),
            ));
        }
        if metadata.mode() & 0o077 != 0 {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok(())
}

// The move off Linux, tried on every system: Windows' renames under Wine
// (`just test-windows`), a Mac's on GitHub's runner.
#[cfg(test)]
mod moving {
    use std::path::Path;

    use super::{move_installed_by, move_installed_from};

    /// A folder of its own under the tests' (`~/.cache/skwir-tests`).
    fn root() -> tempfile::TempDir {
        let tests = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
        std::fs::create_dir_all(&tests).unwrap();
        tempfile::tempdir_in(tests).unwrap()
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    /// What earlier versions kept in Linux's folder off Linux moves into
    /// the system's, whole where nothing is there, name by name where
    /// something is; nothing there is replaced, and what stays is said.
    /// What Finder and Explorer leave in a folder they showed is no name
    /// in both, and keeps no folder. The old folder goes once empty; a
    /// start after asks nothing more.
    #[test]
    fn what_was_kept_as_on_linux_moves_into_the_systems_folder() {
        let root = root();
        let old = root.path().join("local").join("share").join("skwir");
        let new = root.path().join("Application Support").join("skwir");
        write(&old.join("models").join("pack a").join("model.toml"), "a");
        // The places' folder is there already, only Explorer's file in both.
        write(&old.join("places").join("geonames.bin"), "p");
        write(&old.join("places").join("desktop.ini"), "old");
        write(&new.join("places").join("desktop.ini"), "new");
        // The plugins' folder is there already, one name in both.
        write(&old.join("plugins").join("hex").join("plugin.toml"), "old");
        std::fs::create_dir_all(old.join("plugins").join("netpbm")).unwrap();
        write(&new.join("plugins").join("hex").join("plugin.toml"), "new");
        // Finder showed the old folder.
        write(&old.join(".DS_Store"), "");

        let left = move_installed_from(&old, &new);
        assert_eq!(
            left,
            [(old.join("plugins"), new.join("plugins"))],
            "the name in both is left, and said; Explorer's file is no name"
        );
        assert_eq!(
            read(&new.join("models").join("pack a").join("model.toml")),
            "a"
        );
        assert_eq!(read(&new.join("places").join("geonames.bin")), "p");
        assert_eq!(read(&new.join("places").join("desktop.ini")), "new");
        assert!(new.join("plugins").join("netpbm").is_dir());
        assert_eq!(
            read(&new.join("plugins").join("hex").join("plugin.toml")),
            "new"
        );
        assert_eq!(
            read(&old.join("plugins").join("hex").join("plugin.toml")),
            "old"
        );
        assert!(!old.join("models").exists() && !old.join("places").exists());

        // Once what was left is moved by hand, the old folder goes, with
        // what Finder left in it.
        std::fs::remove_dir_all(old.join("plugins")).unwrap();
        assert!(move_installed_from(&old, &new).is_empty());
        assert!(!old.exists());
        assert!(move_installed_from(&old, &new).is_empty(), "nothing to ask");
    }

    /// What cannot be renamed into the system's folder (it is on another
    /// volume) is left whole where it was, and said; nothing is copied.
    #[test]
    fn what_another_volume_holds_is_left_and_said() {
        let root = root();
        let old = root.path().join("old");
        let new = root.path().join("new");
        write(&old.join("models").join("pack").join("model.toml"), "a");
        write(&old.join("plugins").join("hex").join("plugin.toml"), "a");
        write(&new.join("plugins").join("netpbm").join("plugin.toml"), "b");
        let elsewhere = |_: &Path, _: &Path| -> std::io::Result<()> {
            Err(std::io::ErrorKind::CrossesDevices.into())
        };

        let left = move_installed_by(&old, &new, &elsewhere);
        assert_eq!(
            left,
            [
                (old.join("models"), new.join("models")),
                (old.join("plugins"), new.join("plugins"))
            ]
        );
        assert_eq!(
            read(&old.join("models").join("pack").join("model.toml")),
            "a"
        );
        assert_eq!(
            read(&old.join("plugins").join("hex").join("plugin.toml")),
            "a"
        );
        assert!(!new.join("models").exists(), "nothing copied");
    }

    /// One folder named two ways (a link above Linux's folder leading to
    /// the system's) is not moved onto itself, nor said left at each start.
    #[cfg(unix)]
    #[test]
    fn one_folder_named_two_ways_is_not_moved_onto_itself() {
        let root = root();
        let system = root.path().join("Application Support");
        let new = system.join("skwir");
        write(&new.join("models").join("pack").join("model.toml"), "a");
        std::fs::create_dir_all(root.path().join("local")).unwrap();
        std::os::unix::fs::symlink(&system, root.path().join("local").join("share")).unwrap();
        let old = root.path().join("local").join("share").join("skwir");

        assert!(move_installed_from(&old, &new).is_empty(), "nothing left");
        assert_eq!(
            read(&new.join("models").join("pack").join("model.toml")),
            "a"
        );
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::{private, program_of, runtime_of};

    /// A program started through a link is in the folder of the file the
    /// link names, not the link's: a Mac's app linked into Homebrew's
    /// `bin` is in its bundle's `MacOS`. A path that cannot be followed is
    /// taken as given.
    #[test]
    fn a_program_started_through_a_link_is_in_its_own_folder() {
        let root = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(root.path()).unwrap();
        let macos = root.join("skwir.app/Contents/MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::write(macos.join("skwir"), "").unwrap();
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::os::unix::fs::symlink(macos.join("skwir"), bin.join("skwir")).unwrap();
        assert_eq!(program_of(&bin.join("skwir")), Some(macos.clone()));
        assert_eq!(program_of(&macos.join("skwir")), Some(macos));
        assert_eq!(program_of(&bin.join("gone/skwir")), Some(bin.join("gone")));
    }

    /// The session's runtime folder holds skwir's; where it has none, the
    /// user's own in the temporary folder, named for the user on Linux, as
    /// the mount table names it (macOS's `$TMPDIR`, `/var/folders/…`, is
    /// `/private/var/…` in its mount table). skwir's own folder a link:
    /// not followed, refused.
    #[test]
    fn the_runtime_folder_is_the_session_s_else_the_user_s_own() {
        let root = tempfile::tempdir().unwrap();
        let session = std::fs::canonicalize(root.path()).unwrap();
        assert_eq!(runtime_of(Some(session.clone())), session.join("skwir"));
        std::os::unix::fs::symlink(session.join("elsewhere"), session.join("skwir")).unwrap();
        assert_eq!(runtime_of(Some(session.clone())), session.join("skwir"));
        assert!(private(&session.join("skwir")).is_err());
        let fallback = runtime_of(None);
        assert_eq!(
            fallback.parent(),
            Some(
                std::fs::canonicalize(std::env::temp_dir())
                    .unwrap()
                    .as_path()
            )
        );
        #[cfg(not(target_os = "macos"))]
        assert_eq!(
            fallback.file_name().and_then(|n| n.to_str()),
            Some(format!("skwir-{}", rustix::process::getuid().as_raw()).as_str())
        );
    }

    fn mode(path: &std::path::Path) -> u32 {
        std::fs::symlink_metadata(path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777
    }

    #[test]
    fn a_private_folder_is_made_the_users_alone_with_the_folders_above_it() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("skwir").join("rc");
        private(&folder).unwrap();
        assert_eq!(mode(&folder), 0o700);
        assert_eq!(mode(&root.path().join("skwir")), 0o700);
        // Made again: nothing to do.
        private(&folder).unwrap();
        assert_eq!(mode(&folder), 0o700);
    }

    #[test]
    fn a_folder_of_the_users_made_open_to_others_is_closed() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("skwir");
        // As `create_dir_all` makes it, under the usual umask.
        std::fs::create_dir(&folder).unwrap();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(folder.join("running-test"), "1\n").unwrap();
        private(&folder).unwrap();
        assert_eq!(mode(&folder), 0o700);
        assert!(folder.join("running-test").exists(), "what it held stays");
    }

    #[test]
    fn a_link_or_a_file_is_refused_and_left_alone() {
        let root = tempfile::tempdir().unwrap();
        let elsewhere = root.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o755)).unwrap();
        let link = root.path().join("skwir");
        std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
        assert!(private(&link).is_err());
        assert_eq!(mode(&elsewhere), 0o755, "the link's target is not closed");
        let file = root.path().join("file");
        std::fs::write(&file, "").unwrap();
        assert!(private(&file).is_err());
    }
}
