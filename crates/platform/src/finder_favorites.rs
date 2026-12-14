//! Finder's sidebar favorites, read-only: shown among a Mac's bookmarks
//! (`places::every_bookmark`), never written (the list's writing calls are
//! deprecated, and Finder owns it). Skwir's own bookmarks stay in its own
//! file, and say so.
//!
//! Finder keeps them in a shared file list, an archive of `NSKeyedArchiver`
//! (`com.apple.LSSharedFileList.FavoriteItems.sfl3`, `.sfl2` before macOS
//! 13): each item a bookmark of its folder, which Core Foundation resolves
//! without asking anything or mounting anything. Its parsing is read on
//! every system's tests; it is resolved on a Mac alone, compiled only.

#[cfg(target_os = "macos")]
use std::path::PathBuf;

/// An item of the list: what it is called there, if anything, and its
/// bookmark's bytes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub name: Option<String>,
    pub bookmark: Vec<u8>,
}

/// What `value` names among the archive's `objects`: the object a
/// reference points at, or itself.
#[cfg(any(target_os = "macos", test))]
fn named<'a>(objects: &'a [plist::Value], value: &'a plist::Value) -> Option<&'a plist::Value> {
    match value {
        plist::Value::Uid(uid) => objects.get(usize::try_from(uid.get()).ok()?),
        other => Some(other),
    }
}

/// The items of an archived list, in its order: its root's `items`, each
/// with its `Bookmark` (data, or `NSMutableData`'s `NS.data`) and its
/// `Name`; none where it is no such archive.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn items(archive: &plist::Value) -> Vec<Item> {
    let Some(archive) = archive.as_dictionary() else {
        return Vec::new();
    };
    let Some(objects) = archive.get("$objects").and_then(plist::Value::as_array) else {
        return Vec::new();
    };
    let at = |value| named(objects, value);
    let root = archive
        .get("$top")
        .and_then(plist::Value::as_dictionary)
        .and_then(|top| top.get("root"))
        .and_then(at)
        .and_then(plist::Value::as_dictionary);
    let Some(listed) = root
        .and_then(|root| root.get("items"))
        .and_then(at)
        .and_then(plist::Value::as_dictionary)
        .and_then(|items| items.get("NS.objects"))
        .and_then(plist::Value::as_array)
    else {
        return Vec::new();
    };
    listed
        .iter()
        .filter_map(|item| {
            let item = at(item)?.as_dictionary()?;
            let bookmark = match at(item.get("Bookmark")?)? {
                plist::Value::Data(bytes) => bytes.clone(),
                plist::Value::Dictionary(data) => data.get("NS.data")?.as_data()?.to_vec(),
                _ => return None,
            };
            let name = item
                .get("Name")
                .and_then(at)
                .and_then(plist::Value::as_string)
                .filter(|name| !name.is_empty() && *name != "$null")
                .map(str::to_owned);
            Some(Item { name, bookmark })
        })
        .collect()
}

/// The folders of Finder's favorites, in its order, each with what Finder
/// calls it: `None` where its list cannot be read. What a bookmark resolves
/// to that is no folder on disk (`AirDrop`, Recents, a server not mounted)
/// is left out; a folder on a server mounted (`fs::reach`) is never looked
/// at, and taken for the folder Finder keeps. Blocking (a bookmark
/// resolved may look at its volume): on a thread of its own
/// (`places::read_system_bookmarks`'s).
#[cfg(target_os = "macos")]
pub(crate) fn favorites() -> Option<Vec<(String, PathBuf)>> {
    let folder =
        crate::places::home()?.join("Library/Application Support/com.apple.sharedfilelist");
    let archive = [
        "com.apple.LSSharedFileList.FavoriteItems.sfl3",
        "com.apple.LSSharedFileList.FavoriteItems.sfl2",
    ]
    .iter()
    .find_map(|name| plist::Value::from_file(folder.join(name)).ok())?;
    let met = skwir_core::fs::reach::Met::default();
    Some(
        items(&archive)
            .into_iter()
            .filter_map(|item| {
                let path = resolved(&item.bookmark)?;
                if skwir_core::fs::reach::remote_named(&path, None, &met).is_none()
                    && !path.is_dir()
                {
                    return None;
                }
                // Unnamed, as Finder shows the folder (`/Applications`,
                // ADR-139, 16), else its name.
                let title = item
                    .name
                    .or_else(|| skwir_core::folder_names::at(&path).map(str::to_owned))
                    .or_else(|| path.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .unwrap_or_else(|| path.display().to_string());
                Some((title, path))
            })
            .collect(),
    )
}

/// Where a bookmark leads, a file's path: asking nothing, mounting
/// nothing.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // CoreFoundation's resolution of a bookmark.
fn resolved(bookmark: &[u8]) -> Option<PathBuf> {
    use objc2_core_foundation::{CFData, CFURL, CFURLBookmarkResolutionOptions};
    let data = CFData::from_bytes(bookmark);
    let mut stale = 0u8;
    let mut error = std::ptr::null_mut();
    // SAFETY: the bookmark's bytes, read during the call; whether it is
    // stale and its error written where asked (an error left unreleased:
    // CoreFoundation's, rare, and small).
    let url = unsafe {
        CFURL::new_by_resolving_bookmark_data(
            None,
            Some(&data),
            CFURLBookmarkResolutionOptions::CFURLBookmarkResolutionWithoutUIMask
                | CFURLBookmarkResolutionOptions::CFURLBookmarkResolutionWithoutMountingMask,
            None,
            None,
            &raw mut stale,
            &raw mut error,
        )
    }?;
    url.to_file_path()
}

#[cfg(test)]
mod tests {
    use super::*;
    use plist::{Dictionary, Uid, Value};

    /// An archive as Finder writes one: its root's items, each a bookmark
    /// (data, or `NSMutableData`'s) and maybe a name, `$null` for none.
    #[test]
    fn finders_favorites_are_read_in_their_order() {
        let uid = |n: u64| Value::Uid(Uid::new(n));
        let dict = |pairs: Vec<(&str, Value)>| {
            Value::Dictionary(
                pairs
                    .into_iter()
                    .map(|(k, v)| (k.to_owned(), v))
                    .collect::<Dictionary>(),
            )
        };
        let objects = vec![
            Value::String("$null".into()),
            // 1: the root.
            dict(vec![("items", uid(2)), ("$class", uid(9))]),
            // 2: its items.
            dict(vec![(
                "NS.objects",
                Value::Array(vec![uid(3), uid(6), uid(8)]),
            )]),
            // 3: an item named, its bookmark as data.
            dict(vec![("Bookmark", uid(4)), ("Name", uid(5))]),
            Value::Data(b"book one".to_vec()),
            Value::String("l'été, it's".into()),
            // 6: an item unnamed, its bookmark as `NSMutableData`.
            dict(vec![("Bookmark", uid(7)), ("Name", uid(0))]),
            dict(vec![("NS.data", Value::Data(b"book two".to_vec()))]),
            // 8: no bookmark: left out.
            dict(vec![("Name", uid(5))]),
            dict(vec![("$classname", Value::String("SFLListItem".into()))]),
        ];
        let archive = dict(vec![
            ("$archiver", Value::String("NSKeyedArchiver".into())),
            ("$objects", Value::Array(objects)),
            ("$top", dict(vec![("root", uid(1))])),
        ]);
        assert_eq!(
            items(&archive),
            [
                Item {
                    name: Some("l'été, it's".into()),
                    bookmark: b"book one".to_vec()
                },
                Item {
                    name: None,
                    bookmark: b"book two".to_vec()
                },
            ]
        );
        assert!(items(&Value::String("no archive".into())).is_empty());
    }
}
