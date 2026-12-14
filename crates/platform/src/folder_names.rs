//! What the system shows its folders as (ADR-139, 16), read once as the
//! window's program starts and installed into core
//! (`skwir_core::folder_names`): Windows' known folders as Explorer names
//! them, a Mac's as Finder does. Linux names none: `xdg-user-dirs` makes
//! the user's folders in the user's language on disk, so nothing is shown
//! apart there.

use skwir_core::folder_names::Named;

/// The folders the system shows by a name other than theirs on disk, each
/// with that name. Asks the system's shell, which loads what it names
/// them with: once, as the program starts, before the window. A folder on
/// a server (Documents redirected to a share, a home on NFS) keeps its name
/// on disk: nothing waits on a server that may not answer (`fs::reach`).
pub fn read() -> Vec<Named> {
    #[cfg(windows)]
    return windows::read();
    #[cfg(target_os = "macos")]
    return mac::read();
    // Linux makes them in the user's language on disk.
    #[cfg(not(any(windows, target_os = "macos")))]
    Vec::new()
}

/// `path`'s entry when `shown`, what the system shows it as, is no name
/// of its own: its identity read.
#[cfg(any(windows, target_os = "macos"))]
fn named(path: std::path::PathBuf, shown: String) -> Option<Named> {
    let own = path.file_name()?;
    if shown.is_empty() || own == std::ffi::OsStr::new(&shown) {
        return None;
    }
    let file = skwir_core::fs::stat::id_of(&path)?;
    Some(Named { path, file, shown })
}

/// Where Windows keeps the known folder `id`, as the registry says,
/// without the shell looking at it (a folder on a share that stopped
/// answering holds nothing): the user's folders' places too.
#[cfg(windows)]
pub(crate) use self::windows::folder as known_folder;

#[cfg(windows)]
#[allow(unsafe_code)] // The known folders, as the shell says where they are.
mod windows {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    use ::windows::Win32::System::Com::CoTaskMemFree;
    use ::windows::Win32::UI::Shell::{
        FOLDERID_Contacts, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads,
        FOLDERID_Favorites, FOLDERID_Links, FOLDERID_Music, FOLDERID_Objects3D, FOLDERID_Pictures,
        FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_Public, FOLDERID_PublicDesktop,
        FOLDERID_PublicDocuments, FOLDERID_PublicDownloads, FOLDERID_PublicMusic,
        FOLDERID_PublicPictures, FOLDERID_PublicVideos, FOLDERID_SavedGames,
        FOLDERID_SavedSearches, FOLDERID_UserProfiles, FOLDERID_Videos, KF_FLAG_DONT_VERIFY,
        SHGetKnownFolderPath, SIGDN_NORMALDISPLAY,
    };
    use ::windows::core::GUID;

    use skwir_core::folder_names::Named;

    /// The known folders Explorer may show by a name of their own: the
    /// user's, the public ones, where programs and accounts are.
    const KNOWN: [GUID; 22] = [
        FOLDERID_Desktop,
        FOLDERID_Documents,
        FOLDERID_Downloads,
        FOLDERID_Music,
        FOLDERID_Pictures,
        FOLDERID_Videos,
        FOLDERID_Objects3D,
        FOLDERID_Contacts,
        FOLDERID_Favorites,
        FOLDERID_Links,
        FOLDERID_SavedGames,
        FOLDERID_SavedSearches,
        FOLDERID_Public,
        FOLDERID_PublicDesktop,
        FOLDERID_PublicDocuments,
        FOLDERID_PublicDownloads,
        FOLDERID_PublicMusic,
        FOLDERID_PublicPictures,
        FOLDERID_PublicVideos,
        FOLDERID_UserProfiles,
        FOLDERID_ProgramFiles,
        FOLDERID_ProgramFilesX86,
    ];

    /// On a thread of its own, made an apartment for the call.
    pub(super) fn read() -> Vec<Named> {
        let met = skwir_core::fs::reach::Met::default();
        crate::quick_access::apartment(|| {
            KNOWN
                .iter()
                .filter_map(|id| {
                    let path = folder(id)?;
                    if skwir_core::fs::reach::remote_named(&path, None, &met).is_some()
                        || !path.is_dir()
                    {
                        return None;
                    }
                    let item = crate::quick_access::item_at(&path).ok()?;
                    let shown = crate::quick_access::name_of(&item, SIGDN_NORMALDISPLAY)?;
                    super::named(path, shown.to_string_lossy().into_owned())
                })
                .collect()
        })
    }

    /// Where the known folder `id` is, as the registry says, never looked
    /// at (`KF_FLAG_DONT_VERIFY`).
    pub(crate) fn folder(id: &GUID) -> Option<PathBuf> {
        // SAFETY: a known folder's id; the path the shell makes is copied,
        // then freed once.
        let path = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None) }.ok()?;
        // SAFETY: the NUL-terminated path the shell made, alive until freed.
        let units = unsafe { path.as_wide() }.to_vec();
        // SAFETY: the shell's allocation, freed once, after its copy.
        unsafe { CoTaskMemFree(Some(path.0.cast_const().cast())) };
        Some(PathBuf::from(OsString::from_wide(&units)))
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::path::PathBuf;

    use objc2_foundation::{NSFileManager, NSString};

    use skwir_core::folder_names::Named;

    /// The folders Finder shows by a name of their own (each holds a
    /// `.localized`): the user's, and the system's.
    const IN_HOME: [&str; 9] = [
        "Applications",
        "Desktop",
        "Documents",
        "Downloads",
        "Library",
        "Movies",
        "Music",
        "Pictures",
        "Public",
    ];
    const SYSTEM: [&str; 6] = [
        "/Applications",
        "/Applications/Utilities",
        "/Library",
        "/System",
        "/Users",
        "/Users/Shared",
    ];

    pub(super) fn read() -> Vec<Named> {
        let home = crate::places::home();
        let files = NSFileManager::defaultManager();
        let met = skwir_core::fs::reach::Met::default();
        home.iter()
            .flat_map(|home| IN_HOME.iter().map(|name| home.join(name)))
            .chain(SYSTEM.iter().map(PathBuf::from))
            .filter(|path| {
                skwir_core::fs::reach::remote_named(path, None, &met).is_none() && path.is_dir()
            })
            .filter_map(|path| {
                let shown = files
                    .displayNameAtPath(&NSString::from_str(path.to_str()?))
                    .to_string();
                super::named(path, shown)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    /// What the system names is a folder there, by another name than its
    /// own; Linux names none.
    #[test]
    fn the_system_names_folders_by_another_name() {
        let named = super::read();
        if cfg!(target_os = "linux") {
            assert!(named.is_empty());
        }
        for folder in named {
            assert!(folder.path.is_dir(), "{}", folder.path.display());
            assert!(!folder.shown.is_empty());
            assert_ne!(
                folder.path.file_name(),
                Some(std::ffi::OsStr::new(&folder.shown))
            );
        }
    }
}
