//! What an AppImage says of itself, read without running it: its program's
//! header says the computer it is for and where the image after it begins,
//! and the image holds the desktop entry and the icon (`squashfs`). One
//! that does not read (an older kind, an image squeezed in another way) is
//! known by its file's name: it installs all the same.

use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::Path;

use skwir_core::CancelToken;

use crate::desktop_entry::Brought;
use crate::format::Arch;
use crate::icon::Icon;
use crate::squashfs::Image;

/// The largest entry read.
const ENTRY: usize = 256 * 1024;

/// What an AppImage brings.
#[derive(Debug, Default)]
pub struct AppImage {
    pub entry: Option<Brought>,
    /// The application's identifier, as other installers take it: what
    /// its `AppStream` says, else the name of its entry's file, less
    /// `.desktop`.
    pub id: Option<String>,
    pub icon: Option<Icon>,
    pub arch: Option<Arch>,
}

/// Where an ELF program ends, by its header: after its last section's
/// entry, where an AppImage's image begins.
fn end_of_elf(head: &[u8]) -> Option<u64> {
    let little = head.get(5) != Some(&2);
    let read = |at: usize, size: usize| -> Option<u64> {
        let bytes = head.get(at..at + size)?;
        let fold = |n: u64, b: &u8| n << 8 | u64::from(*b);
        Some(if little {
            bytes.iter().rev().fold(0, fold)
        } else {
            bytes.iter().fold(0, fold)
        })
    };
    let (sections, size, count) = match head.get(4)? {
        2 => (read(40, 8)?, read(58, 2)?, read(60, 2)?),
        1 => (read(32, 4)?, read(46, 2)?, read(48, 2)?),
        _ => return None,
    };
    sections.checked_add(size.checked_mul(count)?)
}

/// What the AppImage at `path` says. Never runs it. A worker's.
///
/// # Errors
/// When the file cannot be read, or it was cancelled.
pub fn read(path: &Path, cancel: &CancelToken) -> anyhow::Result<AppImage> {
    let mut file = skwir_core::fs::file::open_regular(path)?;
    let mut head = Vec::new();
    file.by_ref().take(64).read_to_end(&mut head)?;
    let mut out = AppImage {
        arch: Arch::of_elf(&head),
        ..AppImage::default()
    };
    let Some(end) = end_of_elf(&head) else {
        return Ok(out);
    };
    file.seek(SeekFrom::Start(0))?;
    match image(file, end, cancel) {
        Ok(read) => (out.id, out.entry, out.icon) = read,
        Err(_) if cancel.is_cancelled() => return Err(skwir_core::op::Cancelled.into()),
        Err(error) => {
            tracing::debug!(%error, "an AppImage's image does not read: known by its name");
        }
    }
    Ok(out)
}

/// The entry, by its name and as read, and the icon the image from `at`
/// holds.
fn image(
    file: std::fs::File,
    at: u64,
    cancel: &CancelToken,
) -> std::io::Result<(Option<String>, Option<Brought>, Option<Icon>)> {
    let mut image = Image::open(std::io::BufReader::new(file), at, cancel)?;
    let top = image.names("")?;
    let named = top.iter().find(|name| name.ends_with(".desktop"));
    let id = component(&mut image)
        .or_else(|| named.and_then(|name| name.strip_suffix(".desktop").map(str::to_owned)));
    let entry = match named {
        Some(name) => image
            .read(name, ENTRY)?
            .and_then(|text| Brought::read(&String::from_utf8_lossy(&text))),
        None => None,
    };
    let named = entry
        .as_ref()
        .and_then(|entry| entry.icon.as_deref())
        .and_then(|icon| icon.rsplit('/').next())
        .map(|icon| {
            icon.strip_suffix(".png")
                .or_else(|| icon.strip_suffix(".svg"))
                .unwrap_or(icon)
                .to_owned()
        });
    let mut places = Vec::new();
    if let Some(name) = &named {
        places.extend([
            format!("usr/share/icons/hicolor/scalable/apps/{name}.svg"),
            format!("usr/share/icons/hicolor/256x256/apps/{name}.png"),
            format!("{name}.svg"),
            format!("{name}.png"),
        ]);
    }
    places.push(".DirIcon".to_owned());
    for place in places {
        // An icon that does not read is no reason to lose the entry.
        if let Ok(Some(bytes)) = image.read(&place, crate::icon::LARGEST)
            && let Some(icon) = Icon::of(bytes)
        {
            return Ok((id, entry, Some(icon)));
        }
    }
    Ok((id, entry, None))
}

/// The identifier the image's `AppStream` file says.
fn component(image: &mut Image<std::io::BufReader<std::fs::File>>) -> Option<String> {
    for folder in ["usr/share/appdata", "usr/share/metainfo"] {
        let mut names = image.names(folder).ok()?;
        names.retain(|name| {
            Path::new(name)
                .extension()
                .is_some_and(|kind| kind == "xml")
        });
        names.sort();
        let Some(name) = names.first() else { continue };
        let text = image.read(&format!("{folder}/{name}"), ENTRY).ok()??;
        let text = String::from_utf8_lossy(&text);
        let (_, said) = text.split_once("<component")?;
        let (_, said) = said.split_once("<id")?;
        let (said, _) = said.split_once('>')?.1.split_once("</id>")?;
        let said = said.trim();
        let id = said.strip_suffix(".desktop").unwrap_or(said);
        return (!id.is_empty()).then(|| id.to_owned());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    #[test]
    fn an_appimage_says_its_name_version_and_icon_without_running() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.AppImage");
        std::fs::write(&path, fixtures::appimage("Pixel Garden", "2.4.1")).unwrap();
        let read = read(&path, &CancelToken::new()).unwrap();
        let entry = read.entry.unwrap();
        assert_eq!(entry.name, "Pixel Garden");
        assert_eq!(entry.version.as_deref(), Some("2.4.1"));
        assert_eq!(read.arch, Some(Arch::here()));
        // `.DirIcon` and the entry's own are the same picture, a link.
        assert_eq!(read.icon.unwrap().folder(), "64x64");
    }

    #[test]
    fn a_damaged_image_is_known_by_its_name_and_never_hangs() {
        let dir = tempfile::tempdir().unwrap();
        let whole = fixtures::appimage("Pixel Garden", "2.4.1");
        let path = dir.path().join("x.AppImage");
        // Cut short anywhere, and each byte of its tables turned over.
        for cut in (0..whole.len()).step_by(97) {
            std::fs::write(&path, &whole[..cut]).unwrap();
            drop(read(&path, &CancelToken::new()));
        }
        for at in (64..whole.len()).step_by(7) {
            let mut damaged = whole.clone();
            damaged[at] ^= 0xff;
            std::fs::write(&path, &damaged).unwrap();
            drop(read(&path, &CancelToken::new()));
        }
    }

    /// Both installers know one application by one name.
    #[test]
    fn its_appstream_names_it_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.AppImage");
        std::fs::write(&path, fixtures::appimage_of("org.example.Garden.desktop")).unwrap();
        let read = read(&path, &CancelToken::new()).unwrap();
        assert_eq!(read.id.as_deref(), Some("org.example.Garden"));
        assert_eq!(read.entry.unwrap().name, "Garden");
    }

    /// An image whose top is in itself, and links that go round in it: read
    /// for ever by one that only counts links.
    #[test]
    fn an_image_made_to_be_read_for_ever_is_given_up_soon() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.AppImage");
        std::fs::write(&path, fixtures::endless()).unwrap();
        let started = std::time::Instant::now();
        let said = read(&path, &CancelToken::new()).unwrap();
        assert_eq!(said.icon, None);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        let cancel = CancelToken::new();
        cancel.cancel();
        read(&path, &cancel).unwrap_err();
    }
}
