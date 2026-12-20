//! Which mounts hold a volume read with a key, off Linux (ADR-172, 1):
//! what Skwir keeps of a file there is sealed, or not kept. Core asks it
//! (`fs::confidential::Finder`, installed by the binary) on a worker as
//! the mounts change.
//!
//! - macOS: an APFS volume `diskutil apfs list` says is behind a
//!   passphrase (`FileVault`, as it names an external drive's too), an
//!   image `hdiutil info` says is encrypted, and a folder a program
//!   decrypts (gocryptfs, `CryFS`, Cryptomator), by what its mount says it
//!   is from.
//! - Windows: a drive the shell says `BitLocker` protects
//!   (`System.Volume.BitLockerProtection`, as Explorer's padlock reads it),
//!   and one `VeraCrypt` mounted (its device's name).
//!
//! The volume holding the cache's folder is none: what is kept is as
//! protected as what it is of. Compiled only on both, and run under Wine;
//! the parsers run in the tests everywhere.

#[cfg(any(target_os = "macos", windows))]
use std::path::Path;
use std::path::PathBuf;

/// Whether a mount whose source is `from` and type `fstype` is a folder a
/// program decrypts: gocryptfs, `CryFS`, Cryptomator, by their names as
/// FUSE's mounts on a Mac carry them (`gocryptfs@/…`, `cryfs@…`).
#[cfg(any(target_os = "macos", test))]
fn is_vault(from: &str, fstype: &str) -> bool {
    let from = from.to_lowercase();
    let fuse = ["macfuse", "osxfuse", "fuse-t", "fusefs"]
        .iter()
        .any(|t| fstype.starts_with(t));
    ["gocryptfs", "cryfs", "cryptomator"]
        .iter()
        .any(|name| from.contains(name))
        && (fuse || from.contains("cryptomator"))
}

/// The APFS volumes `diskutil apfs list -plist` says are behind a
/// passphrase, each by its device (`disk5s1`) with its UUID.
#[cfg(any(target_os = "macos", test))]
fn filevault(plist: &[u8]) -> Vec<(String, String)> {
    let Ok(listing) = plist::Value::from_reader(std::io::Cursor::new(plist)) else {
        return Vec::new();
    };
    listing
        .as_dictionary()
        .and_then(|top| top.get("Containers")?.as_array())
        .into_iter()
        .flatten()
        .filter_map(|container| container.as_dictionary()?.get("Volumes")?.as_array())
        .flatten()
        .filter_map(plist::Value::as_dictionary)
        .filter(|volume| volume.get("FileVault").and_then(plist::Value::as_boolean) == Some(true))
        .filter_map(|volume| {
            let device = volume.get("DeviceIdentifier")?.as_string()?.to_owned();
            let uuid = volume
                .get("APFSVolumeUUID")
                .and_then(plist::Value::as_string)
                .map_or_else(|| format!("apfs:{device}"), str::to_owned);
            Some((device, uuid))
        })
        .collect()
}

/// Where `hdiutil info -plist` says the volumes of encrypted images are
/// mounted, each with what knows the image again (its path).
#[cfg(any(target_os = "macos", test))]
fn encrypted_images(plist: &[u8]) -> Vec<(PathBuf, String)> {
    let Ok(info) = plist::Value::from_reader(std::io::Cursor::new(plist)) else {
        return Vec::new();
    };
    info.as_dictionary()
        .and_then(|top| top.get("images")?.as_array())
        .into_iter()
        .flatten()
        .filter_map(plist::Value::as_dictionary)
        .filter(|image| {
            image
                .get("image-encrypted")
                .and_then(plist::Value::as_boolean)
                == Some(true)
        })
        .flat_map(|image| {
            let id = image
                .get("image-path")
                .and_then(plist::Value::as_string)
                .map(|path| format!("image:{path}"));
            image
                .get("system-entities")
                .and_then(plist::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(plist::Value::as_dictionary)
                .filter_map(|entity| entity.get("mount-point")?.as_string())
                .filter_map(move |point| Some((PathBuf::from(point), id.clone()?)))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether what the shell says of a drive's `BitLocker` protection
/// (`System.Volume.BitLockerProtection`) is a key: on, encrypting,
/// decrypting, suspended or locked (1, 3, 4, 5, 6); off (2) or none to
/// have (0) is not.
#[cfg(any(windows, test))]
fn bitlocker_protects(value: i32) -> bool {
    matches!(value, 1 | 3..=6)
}

/// Whether the device a drive letter stands for (`QueryDosDevice`) is a
/// volume `VeraCrypt` mounted (`\Device\VeraCryptVolumeE`).
#[cfg(any(windows, test))]
fn is_veracrypt(device: &str) -> bool {
    device.starts_with(r"\Device\VeraCryptVolume")
}

/// The mounts among `points` that hold a volume read with a key, each
/// with what knows it again; the cache, in `cache`, holds none. Runs
/// `diskutil` and `hdiutil`: on a worker.
#[cfg(target_os = "macos")]
pub fn find(points: &[PathBuf], cache: &Path) -> Vec<(PathBuf, String)> {
    use std::os::unix::ffi::OsStrExt;
    /// What one of the system's tools is given to answer.
    const WAIT: std::time::Duration = std::time::Duration::from_secs(10);
    let said = |c_chars: &[std::ffi::c_char]| {
        let bytes: Vec<u8> = c_chars
            .iter()
            .map(|c| c.cast_unsigned())
            .take_while(|b| *b != 0)
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let of = |path: &Path| {
        let st = rustix::fs::statfs(path).ok()?;
        Some((said(&st.f_mntfromname), said(&st.f_fstypename)))
    };
    let cache_from = cache
        .ancestors()
        .find(|folder| folder.exists())
        .and_then(of)
        .map(|(from, _)| from);
    let mounts: Vec<(PathBuf, String, String)> = points
        .iter()
        .filter_map(|point| of(point).map(|(from, fstype)| (point.clone(), from, fstype)))
        .filter(|(_, from, _)| Some(from) != cache_from.as_ref())
        .collect();
    let run = |program: &str, args: &[&str]| {
        let finished = crate::process::run_to_exit(
            crate::process::command(program).args(args),
            None,
            &skwir_core::CancelToken::new(),
            WAIT,
        )
        .ok()?;
        finished.status.success().then_some(finished.stdout)
    };
    let disks = mounts
        .iter()
        .any(|(_, from, _)| from.starts_with("/dev/disk"));
    let filevault = disks
        .then(|| run("diskutil", &["apfs", "list", "-plist"]))
        .flatten()
        .map(|plist| filevault(&plist))
        .unwrap_or_default();
    let images = disks
        .then(|| run("hdiutil", &["info", "-plist"]))
        .flatten()
        .map(|plist| encrypted_images(&plist))
        .unwrap_or_default();
    let mut found = Vec::new();
    for (point, from, fstype) in mounts {
        let device = from.strip_prefix("/dev/").unwrap_or(&from);
        let id = if is_vault(&from, &fstype) {
            Some(format!("{fstype}:{from}"))
        } else if let Some((_, uuid)) = filevault.iter().find(|(d, _)| d == device) {
            Some(uuid.clone())
        } else {
            let same = |at: &PathBuf| at.as_os_str().as_bytes() == point.as_os_str().as_bytes();
            images
                .iter()
                .find(|(at, _)| same(at))
                .map(|(_, id)| id.clone())
        };
        if let Some(id) = id {
            found.push((point, id));
        }
    }
    found
}

/// The mounts among `points` that hold a volume read with a key, each
/// with what knows it again; the cache, in `cache`, holds none. Asks the
/// shell: on a worker.
#[cfg(windows)]
pub fn find(points: &[PathBuf], cache: &Path) -> Vec<(PathBuf, String)> {
    let compared = |path: &Path| skwir_core::os_path::as_compared(path).into_owned();
    let cache = compared(cache);
    let cache_point = points
        .iter()
        .filter(|point| cache.starts_with(compared(point)))
        .max_by_key(|point| point.components().count());
    points
        .iter()
        .filter(|point| Some(*point) != cache_point)
        .filter(|point| win::veracrypt(point) || win::bitlocker(point))
        .map(|point| (point.clone(), win::volume_id(point)))
        .collect()
}

#[cfg(windows)]
#[allow(unsafe_code)] // The shell's and the volume manager's C calls, each on buffers of the size given.
mod win {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::Path;

    use ::windows::Win32::Foundation::PROPERTYKEY;
    use ::windows::Win32::System::Com::StructuredStorage::PropVariantToInt32;
    use ::windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, IBindCtx};
    use ::windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName;
    use ::windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};
    use ::windows::core::{HSTRING, w};

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(Some(0)).collect()
    }

    /// Whether the shell says `BitLocker` protects the drive at `point`.
    pub(super) fn bitlocker(point: &Path) -> bool {
        // SAFETY: COM for this thread, as the shell needs it; a thread
        // already in it gets S_FALSE, which is no failure.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut key = PROPERTYKEY::default();
        // SAFETY: a NUL-ended name, a key to fill.
        if unsafe {
            PSGetPropertyKeyFromName(w!("System.Volume.BitLockerProtection"), &raw mut key)
        }
        .is_err()
        {
            return false;
        }
        let name = HSTRING::from(point.as_os_str());
        // SAFETY: a NUL-ended path, and no bind context.
        let Ok(item) =
            (unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&name, None::<&IBindCtx>) })
        else {
            return false;
        };
        // SAFETY: the key filled above; a value the shell hands, read as a
        // number and dropped (it clears itself).
        let value = unsafe { item.GetProperty(&raw const key) }
            .and_then(|value| unsafe { PropVariantToInt32(&raw const value) });
        value.is_ok_and(super::bitlocker_protects)
    }

    /// Whether the drive at `point` (a letter's root) is `VeraCrypt`'s.
    pub(super) fn veracrypt(point: &Path) -> bool {
        use windows_sys::Win32::Storage::FileSystem::QueryDosDeviceW;
        let text = point.as_os_str().to_string_lossy();
        let Some(letter) = text.get(..2).filter(|l| l.ends_with(':')) else {
            return false;
        };
        let letter: Vec<u16> = letter.encode_utf16().chain(Some(0)).collect();
        let mut device = [0u16; 512];
        // SAFETY: a NUL-ended drive name; a buffer of the length given.
        let len = unsafe {
            QueryDosDeviceW(
                letter.as_ptr(),
                device.as_mut_ptr(),
                u32::try_from(device.len()).unwrap_or(0),
            )
        };
        let end = device.iter().position(|c| *c == 0).unwrap_or(0);
        len != 0 && super::is_veracrypt(&String::from_utf16_lossy(&device[..end]))
    }

    /// What knows the volume at `point` again wherever it is mounted: its
    /// volume's GUID, else its file system's serial number, else where it
    /// is.
    pub(super) fn volume_id(point: &Path) -> String {
        use windows_sys::Win32::Storage::FileSystem::{
            GetVolumeInformationW, GetVolumeNameForVolumeMountPointW,
        };
        let mut root = wide(point);
        if root.len() >= 2 && root[root.len() - 2] != u16::from(b'\\') {
            root.insert(root.len() - 1, u16::from(b'\\'));
        }
        let mut name = [0u16; 64];
        // SAFETY: a NUL-ended root ending in a backslash; a buffer of the
        // length given.
        let ok = unsafe {
            GetVolumeNameForVolumeMountPointW(
                root.as_ptr(),
                name.as_mut_ptr(),
                u32::try_from(name.len()).unwrap_or(0),
            )
        };
        if ok != 0 {
            let end = name.iter().position(|c| *c == 0).unwrap_or(0);
            let text = std::ffi::OsString::from_wide(&name[..end]);
            if let Some(guid) = text.to_string_lossy().split(['{', '}']).nth(1) {
                return format!("{{{guid}}}");
            }
        }
        let mut serial = 0u32;
        // SAFETY: a NUL-ended root; the serial alone asked.
        let ok = unsafe {
            GetVolumeInformationW(
                root.as_ptr(),
                std::ptr::null_mut(),
                0,
                &raw mut serial,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            )
        };
        if ok != 0 {
            return format!("serial-{serial:08X}");
        }
        point.display().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A volume `diskutil` says is behind a passphrase is one, whatever
    /// its role; others are not.
    #[test]
    fn diskutil_s_passphrase_volumes_are_found() {
        let plist = br#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Containers</key><array><dict><key>Volumes</key><array>
<dict><key>DeviceIdentifier</key><string>disk5s1</string><key>APFSVolumeUUID</key><string>A-UUID</string><key>FileVault</key><true/></dict>
<dict><key>DeviceIdentifier</key><string>disk5s2</string><key>FileVault</key><false/></dict>
<dict><key>DeviceIdentifier</key><string>disk6s1</string><key>FileVault</key><true/></dict>
</array></dict></array></dict></plist>"#;
        assert_eq!(
            filevault(plist),
            [
                ("disk5s1".to_owned(), "A-UUID".to_owned()),
                ("disk6s1".to_owned(), "apfs:disk6s1".to_owned()),
            ]
        );
        assert!(filevault(b"not a plist").is_empty());
    }

    /// Where an encrypted image's volumes are mounted is found, by the
    /// image; an image not encrypted, or a volume not mounted, is not.
    #[test]
    fn hdiutil_s_encrypted_images_are_found() {
        let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>images</key><array>
<dict><key>image-path</key><string>/Users/someone/l'été.dmg</string><key>image-encrypted</key><true/>
<key>system-entities</key><array>
<dict><key>dev-entry</key><string>/dev/disk7</string></dict>
<dict><key>dev-entry</key><string>/dev/disk8s1</string><key>mount-point</key><string>/Volumes/A Diary</string></dict>
</array></dict>
<dict><key>image-path</key><string>/Users/someone/plain.dmg</string><key>image-encrypted</key><false/>
<key>system-entities</key><array><dict><key>mount-point</key><string>/Volumes/Plain</string></dict></array></dict>
</array></dict></plist>"#;
        assert_eq!(
            encrypted_images(plist.as_bytes()),
            [(
                PathBuf::from("/Volumes/A Diary"),
                "image:/Users/someone/l'été.dmg".to_owned()
            )]
        );
    }

    #[test]
    fn a_vault_is_told_by_its_source() {
        assert!(is_vault("gocryptfs@/Users/someone/Vault.enc", "macfuse"));
        assert!(is_vault("cryfs@/Users/someone/v", "osxfuse"));
        assert!(is_vault("fuse-t:/Cryptomator", "nfs"));
        assert!(!is_vault("/dev/disk4s1", "apfs"));
        assert!(!is_vault("sshfs@host:/srv", "macfuse"));
    }

    #[test]
    fn bitlocker_and_veracrypt_are_told() {
        for on in [1, 3, 4, 5, 6] {
            assert!(bitlocker_protects(on), "{on}");
        }
        assert!(!bitlocker_protects(0) && !bitlocker_protects(2));
        assert!(is_veracrypt(r"\Device\VeraCryptVolumeE"));
        assert!(!is_veracrypt(r"\Device\HarddiskVolume3"));
    }

    /// Under Wine, which knows no `BitLocker` nor `VeraCrypt`: the drives
    /// are asked and none is said to be read with a key.
    #[cfg(windows)]
    #[test]
    fn the_drives_are_asked_without_failing() {
        let points: Vec<PathBuf> = skwir_core::fs::reach::points()
            .into_iter()
            .map(|mount| mount.point)
            .collect();
        let cache = std::env::temp_dir();
        let found = find(&points, &cache);
        if skwir_core::system::under_wine("BitLocker and VeraCrypt") {
            assert!(found.is_empty(), "{found:?}");
        }
    }
}
