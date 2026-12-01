//! macOS application bundles: the name suffixes and on-disk markers that
//! make a directory open as an application (ADR-158). No UTI lookup.

use std::ffi::OsStr;
use std::path::Path;

use crate::entry::EntryKind;

/// The suffixes Skwir treats as bundles, declared once (ADR-158).
const SUFFIXES: [&str; 6] = [
    ".app",
    ".framework",
    ".plugin",
    ".prefPane",
    ".workflow",
    ".bundle",
];

/// Whether `name` has a declared bundle suffix, case-insensitively.
pub(crate) fn named(name: &OsStr) -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let bytes = name.as_encoded_bytes();
    SUFFIXES.iter().any(|suffix| {
        let suffix = suffix.as_bytes();
        bytes.len() > suffix.len()
            && bytes[bytes.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
    })
}

/// The marker a bundle of this suffix carries inside its directory.
#[cfg(target_os = "macos")]
fn marker(name: &OsStr) -> &'static str {
    let bytes = name.as_encoded_bytes();
    if bytes.len() >= ".framework".len()
        && bytes[bytes.len() - ".framework".len()..].eq_ignore_ascii_case(b".framework")
    {
        "Versions"
    } else {
        "Contents/Info.plist"
    }
}

/// Whether `name` in the folder `dir` is a real bundle directory. The extra
/// check is made only for a name with a bundle suffix, on the worker that
/// lists or stats the folder (ADR-158).
#[cfg(unix)]
pub(crate) fn in_dir(dir: rustix::fd::BorrowedFd<'_>, name: &OsStr, kind: EntryKind) -> bool {
    if !kind.is_folder() || !named(name) {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        rustix::fs::statat(
            dir,
            Path::new(name).join(marker(name)),
            rustix::fs::AtFlags::SYMLINK_NOFOLLOW,
        )
        .is_ok()
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (dir, name);
        false
    }
}

/// Whether the entry at `path` is a bundle. Callers on a worker or in the
/// target's lane; never on the UI thread (ADR-158).
#[cfg(unix)]
pub fn is_bundle_path(path: &Path) -> bool {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return false;
    };
    if !named(name) {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        let Ok(dir) = crate::fs::Dir::open(parent) else {
            return false;
        };
        in_dir(dir.fd(), name, EntryKind::Directory)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = parent;
        false
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::ffi::OsStr;
    use std::path::Path;

    use super::{is_bundle_path, named};

    #[test]
    fn bundle_suffixes_are_recognised_case_insensitively() {
        #[cfg(target_os = "macos")]
        for name in [
            "App.app",
            "App.APP",
            "Kit.framework",
            "Plug.plugin",
            "Pref.prefPane",
            "Flow.workflow",
            "Thing.bundle",
        ] {
            assert!(named(OsStr::new(name)), "{name}");
        }
        for name in ["App", "notes.app.txt", ".app", "Apps", "App.apples"] {
            assert!(!named(OsStr::new(name)), "{name}");
        }
    }

    #[test]
    fn a_bundle_directory_is_told_from_a_folder_with_the_same_suffix() {
        let tmp = tempfile::tempdir().unwrap();
        let app = tmp.path().join("App.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::write(app.join("Contents").join("Info.plist"), "{}").unwrap();
        let plain = tmp.path().join("notes.app");
        std::fs::create_dir(&plain).unwrap();
        let framework = tmp.path().join("Kit.framework");
        std::fs::create_dir_all(framework.join("Versions")).unwrap();

        #[cfg(target_os = "macos")]
        {
            assert!(is_bundle_path(&app));
            assert!(is_bundle_path(&framework));
        }
        #[cfg(not(target_os = "macos"))]
        {
            assert!(!is_bundle_path(&app));
            assert!(!is_bundle_path(&framework));
        }
        assert!(!is_bundle_path(&plain));
        assert!(!is_bundle_path(Path::new("/")));
    }
}
