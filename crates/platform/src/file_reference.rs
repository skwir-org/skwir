//! A Mac's references to files (`file:///.file/id=<volume>.<file>`), which
//! Finder puts on the pasteboard and gpui hands as they are (patch 0103):
//! the volume one names, read from its text, which says whose lane
//! following it is work of (`fs::reach::of_device`); and where its file is
//! now, which asks the file system, on a network volume its server.

use std::path::PathBuf;

/// The volume `url` names, a reference to a file: its file system's id,
/// which a stat of one of its files says as its device. `None` where
/// `url` is no such reference.
pub fn volume(url: &str) -> Option<u64> {
    let id = url.strip_prefix("file:///.file/id=")?;
    let (volume, file) = id.split_once('.')?;
    let file = file.trim_end_matches('/');
    if file.is_empty() || !file.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    volume.parse().ok()
}

/// Where the file `url` names is now: `None` where it leads nowhere (a file
/// since deleted, a volume gone), or is no reference. Blocking, for as
/// long as the volume's server takes: on a worker, in the volume's lane
/// ([`volume`]). Only a Mac writes references; elsewhere none is followed.
pub fn follow(url: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return followed(url);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = url;
        None
    }
}

/// Where a Mac's reference leads, by Core Foundation's file path of it.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // CoreFoundation's following of a reference.
fn followed(url: &str) -> Option<PathBuf> {
    use objc2_core_foundation::{CFStringBuiltInEncodings, CFURL};
    volume(url)?;
    let bytes = url.as_bytes();
    // SAFETY: the text's own bytes and length, read during the call; the
    // URL made from them is the one asked for its path, no error asked.
    let path_url = unsafe {
        let reference = CFURL::with_bytes(
            None,
            bytes.as_ptr(),
            isize::try_from(bytes.len()).ok()?,
            CFStringBuiltInEncodings::EncodingUTF8.0,
            None,
        )?;
        CFURL::new_file_path_url(None, Some(&reference), std::ptr::null_mut())?
    };
    path_url.to_file_path()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reference names its volume by its file system's id; what is no
    /// reference names none.
    #[test]
    fn a_reference_names_its_volume() {
        assert_eq!(volume("file:///.file/id=6571367.2773272"), Some(6_571_367));
        assert_eq!(
            volume("file:///.file/id=16777232.8796093/"),
            Some(16_777_232)
        );
        for other in [
            "file:///Users/someone/l'été.txt",
            "file:///.file/id=",
            "file:///.file/id=12",
            "file:///.file/id=12.",
            "file:///.file/id=x.12",
            "file:///.file/id=12.3/more",
            "sftp://host/.file/id=1.2",
        ] {
            assert_eq!(volume(other), None, "{other}");
        }
    }

    /// Off a Mac, nothing is followed.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_reference_is_followed_on_a_mac_alone() {
        assert_eq!(follow("file:///.file/id=6571367.2773272"), None);
    }
}
