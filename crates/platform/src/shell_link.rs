//! What a Windows shortcut (`.lnk`, MS-SHLLINK) names, read from its bytes
//! here, with no shell: the Recent folder's shortcuts are read in their
//! folder's lane, never on the shell's thread, which opens files and may
//! be held there by a handler.
//!
//! A shortcut to a file of a drive or a share says where it is in its link
//! information (`LinkInfo`): the drive's path, or the share's name, and
//! what follows (in the system's code page, and in Unicode where that one
//! cannot say it). One without (a page of Settings, a printer, what only
//! the shell's namespace holds), or whose link information its header says
//! to ignore (`ForceNoLinkInfo`), names no file. Whether what it names is a
//! folder is said by the attributes it was written with, or by its last
//! item in the shell's namespace.

use std::ffi::OsString;
use std::path::PathBuf;

/// What a shortcut names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// A file, at this path.
    File(PathBuf),
    /// A folder, at this path.
    Folder(PathBuf),
    /// No file: what the shell's namespace alone holds.
    Nothing,
}

/// The header's size, and the class every shortcut names
/// (`00021401-0000-0000-C000-000000000046`, as its bytes are laid).
const HEADER: usize = 0x4C;
const HEADER_SIZE: u32 = 0x4C;
const CLASS: [u8; 16] = [
    0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46,
];

/// The header's flags read here.
const HAS_ID_LIST: u32 = 0x1;
const HAS_LINK_INFO: u32 = 0x2;
/// The link information, where there is one, is ignored.
const FORCE_NO_LINK_INFO: u32 = 0x100;
/// A folder, among the attributes the target was written with.
const DIRECTORY: u32 = 0x10;

/// The link information's flags: a drive's path, a share's name.
const ON_A_DRIVE: u32 = 0x1;
const ON_A_SHARE: u32 = 0x2;
/// A share's link: the drive letter it was reached by is given.
const VALID_DEVICE: u32 = 0x1;

/// What the shortcut `bytes` names, its texts in the system's code page
/// read by `ansi`; `None` where they are no whole shortcut (one being
/// written, or another file named `.lnk`).
pub(crate) fn target(bytes: &[u8], ansi: impl Fn(&[u8]) -> Option<OsString>) -> Option<Target> {
    if bytes.len() < HEADER || u32_at(bytes, 0)? != HEADER_SIZE || bytes[4..20] != CLASS {
        return None;
    }
    let flags = u32_at(bytes, 0x14)?;
    let attributes = u32_at(bytes, 0x18)?;
    let mut at = HEADER;
    let mut last_item = None;
    if flags & HAS_ID_LIST != 0 {
        let size = usize::from(u16_at(bytes, at)?);
        let list = bytes.get(at + 2..at + 2 + size)?;
        last_item = last_item_type(list);
        at += 2 + size;
    }
    if flags & HAS_LINK_INFO == 0 || flags & FORCE_NO_LINK_INFO != 0 {
        return Some(Target::Nothing);
    }
    let info = link_info(bytes.get(at..)?)?;
    let Some(path) = path_in(info, &ansi) else {
        return Some(Target::Nothing);
    };
    // A folder's item in the namespace is a file system's item (0x30 to
    // 0x3F) whose low bit is set.
    let folder = attributes & DIRECTORY != 0
        || last_item.is_some_and(|kind| kind & 0x70 == 0x30 && kind & 0x01 != 0);
    Some(if folder {
        Target::Folder(path)
    } else {
        Target::File(path)
    })
}

/// The link information at the start of `rest`, whole.
fn link_info(rest: &[u8]) -> Option<&[u8]> {
    let size = usize::try_from(u32_at(rest, 0)?).ok()?;
    if size < 0x1C {
        return None;
    }
    rest.get(..size)
}

/// The path the link information `info` names: the drive's path, or the
/// share's (by its drive letter where it was reached by one), each with
/// what follows it. None where it names neither.
fn path_in(info: &[u8], ansi: &impl Fn(&[u8]) -> Option<OsString>) -> Option<PathBuf> {
    let header = usize::try_from(u32_at(info, 4)?).ok()?;
    let flags = u32_at(info, 8)?;
    let offset = |at: usize| -> Option<usize> {
        usize::try_from(u32_at(info, at)?)
            .ok()
            .filter(|offset| *offset != 0)
    };
    // Unicode beside, where the header is long enough to say where.
    let unicode = header >= 0x24;
    let suffix = || -> Option<OsString> {
        if unicode && let Some(at) = offset(0x20) {
            return wide_at(info, at);
        }
        ansi(text_at(info, offset(0x18)?)?)
    };
    let base = if flags & ON_A_DRIVE != 0 {
        if unicode && let Some(at) = offset(0x1C) {
            wide_at(info, at)?
        } else {
            ansi(text_at(info, offset(0x10)?)?)?
        }
    } else if flags & ON_A_SHARE != 0 {
        share(info.get(offset(0x14)?..)?, ansi)?
    } else {
        return None;
    };
    Some(joined(base, suffix().unwrap_or_default()))
}

/// The share's part of a path: the drive letter it was reached by, else
/// its name (`\\server\share`).
fn share(link: &[u8], ansi: &impl Fn(&[u8]) -> Option<OsString>) -> Option<OsString> {
    let size = usize::try_from(u32_at(link, 0)?).ok()?;
    let link = link.get(..size)?;
    let flags = u32_at(link, 4)?;
    let name_at = usize::try_from(u32_at(link, 8)?).ok()?;
    let device_at = usize::try_from(u32_at(link, 12)?).ok()?;
    // Unicode beside where the name is laid past the fields that say so.
    let unicode = name_at > 0x14;
    let text = |ansi_at: usize, wide_field: usize| -> Option<OsString> {
        if unicode
            && let Some(at) = u32_at(link, wide_field).and_then(|at| usize::try_from(at).ok())
            && at != 0
        {
            return wide_at(link, at);
        }
        ansi(text_at(link, ansi_at)?)
    };
    if flags & VALID_DEVICE != 0
        && let Some(device) = text(device_at, 0x18).filter(|device| !device.is_empty())
    {
        return Some(device);
    }
    text(name_at, 0x14)
}

/// `base` and `suffix` as one path: a separator between them where
/// neither ends or begins with one, and after a drive's letter alone
/// (`Z:`, a share's drive): without, it names the folder that drive was
/// last in.
fn joined(mut base: OsString, suffix: OsString) -> PathBuf {
    if let [letter, b':'] = base.as_encoded_bytes()
        && letter.is_ascii_alphabetic()
    {
        base.push("\\");
    }
    if suffix.is_empty() {
        return PathBuf::from(base);
    }
    let ends = base
        .as_encoded_bytes()
        .last()
        .is_some_and(|last| *last == b'\\' || *last == b'/');
    let begins = suffix
        .as_encoded_bytes()
        .first()
        .is_some_and(|first| *first == b'\\' || *first == b'/');
    if !ends && !begins {
        base.push("\\");
    }
    base.push(suffix);
    PathBuf::from(base)
}

/// The type of the last item of the shell's namespace in `list`, where it
/// is whole.
fn last_item_type(list: &[u8]) -> Option<u8> {
    let mut at = 0;
    let mut kind = None;
    loop {
        let size = usize::from(u16_at(list, at)?);
        if size == 0 {
            return kind;
        }
        let item = list.get(at..at + size)?;
        kind = item.get(2).copied();
        at += size;
    }
}

/// The text at `at`, up to its NUL, in the system's code page.
fn text_at(bytes: &[u8], at: usize) -> Option<&[u8]> {
    let rest = bytes.get(at..)?;
    let end = rest.iter().position(|byte| *byte == 0)?;
    Some(&rest[..end])
}

/// The UTF-16 text at `at`, up to its NUL.
fn wide_at(bytes: &[u8], at: usize) -> Option<OsString> {
    let rest = bytes.get(at..)?;
    let units: Vec<u16> = rest
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    // The NUL itself must be there: a text cut short is no text.
    if rest.len() < units.len() * 2 + 2 {
        return None;
    }
    Some(from_wide(&units))
}

#[cfg(windows)]
fn from_wide(units: &[u16]) -> OsString {
    std::os::windows::ffi::OsStringExt::from_wide(units)
}

#[cfg(not(windows))]
fn from_wide(units: &[u16]) -> OsString {
    OsString::from(String::from_utf16_lossy(units))
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// The system's code page's text `bytes` as Windows reads it
/// (`MultiByteToWideChar`, `CP_ACP`).
#[cfg(windows)]
#[allow(unsafe_code)] // The system's conversion from its code page.
pub(crate) fn system_code_page(bytes: &[u8]) -> Option<OsString> {
    use windows_sys::Win32::Globalization::{CP_ACP, MultiByteToWideChar};
    if bytes.is_empty() {
        return Some(OsString::new());
    }
    let length = i32::try_from(bytes.len()).ok()?;
    // SAFETY: the bytes and their length; no output asks only its length.
    let needed =
        unsafe { MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), length, std::ptr::null_mut(), 0) };
    let mut units = vec![0u16; usize::try_from(needed).ok().filter(|n| *n > 0)?];
    // SAFETY: as above, and a buffer of the length asked for.
    let written = unsafe {
        MultiByteToWideChar(
            CP_ACP,
            0,
            bytes.as_ptr(),
            length,
            units.as_mut_ptr(),
            needed,
        )
    };
    units.truncate(usize::try_from(written).ok().filter(|n| *n > 0)?);
    Some(from_wide(&units))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Text in Latin-1, as a Western code page holds it.
    #[allow(clippy::unnecessary_wraps)] // As the reader takes it.
    fn latin1(bytes: &[u8]) -> Option<OsString> {
        Some(OsString::from(
            bytes
                .iter()
                .map(|byte| char::from(*byte))
                .collect::<String>(),
        ))
    }

    fn wide(text: &str) -> Vec<u8> {
        text.encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect()
    }

    fn ansi(text: &str) -> Vec<u8> {
        let mut bytes: Vec<u8> = text
            .chars()
            .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
            .collect();
        bytes.push(0);
        bytes
    }

    /// A header with `flags` and `attributes`.
    fn header(flags: u32, attributes: u32) -> Vec<u8> {
        let mut bytes = vec![0u8; HEADER];
        bytes[..4].copy_from_slice(&HEADER_SIZE.to_le_bytes());
        bytes[4..20].copy_from_slice(&CLASS);
        bytes[0x14..0x18].copy_from_slice(&flags.to_le_bytes());
        bytes[0x18..0x1C].copy_from_slice(&attributes.to_le_bytes());
        bytes
    }

    /// An item list of items of these types, each with a few bytes.
    fn id_list(types: &[u8]) -> Vec<u8> {
        let mut list = Vec::new();
        for kind in types {
            list.extend_from_slice(&6u16.to_le_bytes());
            list.extend_from_slice(&[*kind, 0, 0xAB, 0xCD]);
        }
        list.extend_from_slice(&0u16.to_le_bytes());
        let mut bytes = u16::try_from(list.len()).unwrap().to_le_bytes().to_vec();
        bytes.extend(list);
        bytes
    }

    /// Link information on a drive: `base` and `suffix` in the code page,
    /// and in Unicode too where `unicode` names them.
    fn on_a_drive(base: &str, suffix: &str, unicode: Option<(&str, &str)>) -> Vec<u8> {
        let header: usize = if unicode.is_some() { 0x24 } else { 0x1C };
        let volume = [16u8, 0, 0, 0, 3, 0, 0, 0, 0xEF, 0xBE, 0, 0, 16, 0, 0, 0, 0];
        let mut body = Vec::new();
        let volume_at = header;
        body.extend_from_slice(&volume);
        let base_at = header + body.len();
        body.extend(ansi(base));
        let suffix_at = header + body.len();
        body.extend(ansi(suffix));
        let (mut base_wide_at, mut suffix_wide_at) = (0, 0);
        if let Some((base, suffix)) = unicode {
            if (header + body.len()) % 2 == 1 {
                body.push(0);
            }
            base_wide_at = header + body.len();
            body.extend(wide(base));
            suffix_wide_at = header + body.len();
            body.extend(wide(suffix));
        }
        let mut info = Vec::new();
        let size = header + body.len();
        let fields = [
            size,
            header,
            ON_A_DRIVE as usize,
            volume_at,
            base_at,
            0,
            suffix_at,
        ];
        for field in fields {
            info.extend_from_slice(&u32::try_from(field).unwrap().to_le_bytes());
        }
        if unicode.is_some() {
            info.extend_from_slice(&u32::try_from(base_wide_at).unwrap().to_le_bytes());
            info.extend_from_slice(&u32::try_from(suffix_wide_at).unwrap().to_le_bytes());
        }
        info.extend(body);
        info
    }

    /// Link information on a share named `name`, reached by `device`
    /// where one is given, `suffix` after.
    fn on_a_share(name: &str, device: Option<&str>, suffix: &str) -> Vec<u8> {
        let mut link = Vec::new();
        let name_at = 0x14usize;
        let mut strings = ansi(name);
        let device_at = device.map_or(0, |_| name_at + strings.len());
        if let Some(device) = device {
            strings.extend(ansi(device));
        }
        let size = 0x14 + strings.len();
        for field in [
            size,
            usize::from(device.is_some()),
            name_at,
            device_at,
            0x0002_0000,
        ] {
            link.extend_from_slice(&u32::try_from(field).unwrap().to_le_bytes());
        }
        link.extend(strings);
        let header = 0x1Cusize;
        let link_at = header;
        let suffix_at = header + link.len();
        let mut body = link;
        body.extend(ansi(suffix));
        let mut info = Vec::new();
        for field in [
            header + body.len(),
            header,
            ON_A_SHARE as usize,
            0,
            0,
            link_at,
            suffix_at,
        ] {
            info.extend_from_slice(&u32::try_from(field).unwrap().to_le_bytes());
        }
        info.extend(body);
        info
    }

    fn shortcut(
        flags: u32,
        attributes: u32,
        list: Option<Vec<u8>>,
        info: Option<Vec<u8>>,
    ) -> Vec<u8> {
        let mut bytes = header(flags, attributes);
        bytes.extend(list.unwrap_or_default());
        bytes.extend(info.unwrap_or_default());
        // What follows the link information (its texts, its data blocks)
        // is not read.
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        bytes
    }

    /// A file on a drive, its path in the code page alone, or in Unicode
    /// beside where the code page cannot say it.
    #[test]
    fn a_shortcut_names_its_file_on_a_drive() {
        let file = shortcut(
            HAS_ID_LIST | HAS_LINK_INFO,
            0x20,
            Some(id_list(&[0x1F, 0x2F, 0x31, 0x32])),
            Some(on_a_drive(
                r"C:\Users\Ann\Documents\café notes.txt",
                "",
                None,
            )),
        );
        assert_eq!(
            target(&file, latin1),
            Some(Target::File(PathBuf::from(
                r"C:\Users\Ann\Documents\café notes.txt"
            )))
        );
        let unicode = shortcut(
            HAS_LINK_INFO,
            0x20,
            None,
            Some(on_a_drive(
                r"C:\d\l?t? ?.txt",
                "",
                Some((r"C:\d\", "l'été ☂ מסמך.txt")),
            )),
        );
        assert_eq!(
            target(&unicode, latin1),
            Some(Target::File(PathBuf::from(r"C:\d\l'été ☂ מסמך.txt")))
        );
    }

    /// A folder, said by its attributes or, where they say nothing, by its
    /// last item in the namespace.
    #[test]
    fn a_folders_shortcut_names_a_folder() {
        let by_attributes = shortcut(
            HAS_LINK_INFO,
            DIRECTORY,
            None,
            Some(on_a_drive(r"C:\a folder", "", None)),
        );
        assert_eq!(
            target(&by_attributes, latin1),
            Some(Target::Folder(PathBuf::from(r"C:\a folder")))
        );
        let by_item = shortcut(
            HAS_ID_LIST | HAS_LINK_INFO,
            0,
            Some(id_list(&[0x1F, 0x2F, 0x31])),
            Some(on_a_drive(r"C:\a folder", "", None)),
        );
        assert_eq!(
            target(&by_item, latin1),
            Some(Target::Folder(PathBuf::from(r"C:\a folder")))
        );
    }

    /// A file on a share: by the drive letter it was reached by, else by
    /// the share's name.
    #[test]
    fn a_shortcut_names_its_file_on_a_share() {
        let mapped = shortcut(
            HAS_LINK_INFO,
            0x20,
            None,
            Some(on_a_share(r"\\server\team", Some("Z:"), r"plans\2026.ods")),
        );
        assert_eq!(
            target(&mapped, latin1),
            Some(Target::File(PathBuf::from(r"Z:\plans\2026.ods")))
        );
        let named = shortcut(
            HAS_LINK_INFO,
            0x20,
            None,
            Some(on_a_share(r"\\server\team", None, r"plans\2026.ods")),
        );
        assert_eq!(
            target(&named, latin1),
            Some(Target::File(PathBuf::from(r"\\server\team\plans\2026.ods")))
        );
        // The share itself, by its drive: the drive's root, never the
        // folder that drive was last in (`Z:`).
        let whole = shortcut(
            HAS_LINK_INFO,
            DIRECTORY,
            None,
            Some(on_a_share(r"\\server\team", Some("Z:"), "")),
        );
        assert_eq!(
            target(&whole, latin1),
            Some(Target::Folder(PathBuf::from(r"Z:\")))
        );
    }

    /// Link information its header says to ignore (`ForceNoLinkInfo`)
    /// names no file, whatever it says.
    #[test]
    fn link_information_ignored_names_nothing() {
        let ignored = shortcut(
            HAS_ID_LIST | HAS_LINK_INFO | FORCE_NO_LINK_INFO,
            0x20,
            Some(id_list(&[0x1F, 0x2F, 0x32])),
            Some(on_a_drive(r"C:\d\x.txt", "", None)),
        );
        assert_eq!(target(&ignored, latin1), Some(Target::Nothing));
    }

    /// No link information (a page of Settings, a printer): no file.
    #[test]
    fn a_shortcut_to_no_file_names_nothing() {
        let settings = shortcut(HAS_ID_LIST, 0, Some(id_list(&[0x1F, 0x00])), None);
        assert_eq!(target(&settings, latin1), Some(Target::Nothing));
    }

    /// What is no whole shortcut is no answer, at every length it is cut
    /// at: read again later, never taken for one naming nothing.
    #[test]
    fn what_is_cut_short_is_no_shortcut() {
        let file = shortcut(
            HAS_ID_LIST | HAS_LINK_INFO,
            0x20,
            Some(id_list(&[0x1F, 0x2F, 0x32])),
            Some(on_a_drive(r"C:\d\x.txt", "", Some((r"C:\d\", "☂.txt")))),
        );
        // The trailing bytes after the link information are not read.
        for cut in 0..file.len() - 4 {
            assert_eq!(target(&file[..cut], latin1), None, "cut at {cut}");
        }
        assert_eq!(target(b"not a shortcut", latin1), None);
        let mut other_class = file.clone();
        other_class[4] ^= 1;
        assert_eq!(target(&other_class, latin1), None);
    }
}
