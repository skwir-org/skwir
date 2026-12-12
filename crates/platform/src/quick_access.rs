//! Quick Access, Explorer's pinned folders: Skwir's bookmarks on Windows,
//! both ways (`places::every_bookmark`, `places::edit_bookmarks`).
//!
//! What is pinned is read from its shell folder
//! (`shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}`), which lists the
//! folders pinned and those used often alike: a pinned one is the one whose
//! menu offers to unpin it (`unpinfromhome`), a frequent one offering to
//! pin it. A folder is pinned and unpinned by the shell's own verbs
//! (`pintohome`, `unpinfromhome`), as Explorer's menu does. Each folder's
//! menu asks its shell extensions: read on a thread of its own, in an
//! apartment of its own, never on the window's (`places::read_system_bookmarks`).
//!
//! Wine has no Quick Access: nothing is read there, and Skwir's own list
//! stands alone, as where the shell does not answer.

#![allow(unsafe_code)] // The shell's items and their menus, through COM.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use ::windows::Win32::UI::Shell::{
    BHID_EnumItems, BHID_SFUIObject, CMF_NORMAL, CMINVOKECOMMANDINFO, GCS_VERBW, IContextMenu,
    IEnumShellItems, IShellItem, SHCreateItemFromParsingName, SIGDN, SIGDN_FILESYSPATH,
    SIGDN_NORMALDISPLAY,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyMenu, GetMenuItemCount, GetMenuItemID, SW_HIDE,
};
use ::windows::core::{PCSTR, PCWSTR, PSTR, w};

/// Quick Access's shell folder.
const HOME: PCWSTR = w!("shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}");

/// The verbs that pin a folder to Quick Access and unpin it.
const PIN: &str = "pintohome";
const UNPIN: &str = "unpinfromhome";

/// A menu invoked without asking anything (`CMIC_MASK_FLAG_NO_UI`), which
/// the `windows` crate does not name.
const NO_UI: u32 = 0x0000_0400;

/// The first and last command ids a folder's menu is given.
const FIRST: u32 = 1;
const LAST: u32 = 0x7fff;

/// A folder pinned to Quick Access: its path, and what Explorer calls it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pinned {
    pub title: String,
    pub path: PathBuf,
}

/// The folders pinned to Quick Access, in its order: `None` where the
/// shell does not answer (Wine, a shell without Quick Access). Blocking,
/// for a long while where a shell extension is slow: on a worker.
pub fn pinned() -> Option<Vec<Pinned>> {
    in_apartment("skwir-quick-access", || {
        // SAFETY: the shell's folder, by its documented name.
        let home: IShellItem = unsafe { SHCreateItemFromParsingName(HOME, None) }.ok()?;
        // SAFETY: its items, as the folder enumerates them.
        let items: IEnumShellItems = unsafe { home.BindToHandler(None, &BHID_EnumItems) }.ok()?;
        let mut pinned = Vec::new();
        loop {
            let mut one = [None];
            let mut fetched = 0u32;
            // SAFETY: one item written where asked.
            if unsafe { items.Next(&mut one, Some(&raw mut fetched)) }.is_err() || fetched == 0 {
                break;
            }
            let Some(item) = one[0].take() else { break };
            let Some(path) = name_of(&item, SIGDN_FILESYSPATH).map(PathBuf::from) else {
                continue;
            };
            if !path.is_dir() || !offers(&item, UNPIN) {
                continue;
            }
            let title = name_of(&item, SIGDN_NORMALDISPLAY)
                .map(|name| name.to_string_lossy().into_owned())
                .or_else(|| path.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_else(|| path.display().to_string());
            pinned.push(Pinned { title, path });
        }
        Some(pinned)
    })
    .flatten()
}

/// Pin `folder` to Quick Access, as its menu's "Pin to Quick access" does.
pub fn pin(folder: &Path) -> std::io::Result<()> {
    let folder = folder.to_owned();
    in_apartment("skwir-quick-access", move || {
        let item = item_at(&folder)?;
        invoke(&item, PIN)
    })
    .unwrap_or_else(|| Err(std::io::Error::other("Quick Access did not answer")))
}

/// Unpin `folder` from Quick Access: its item there, whose menu unpins it.
pub fn unpin(folder: &Path) -> std::io::Result<()> {
    let folder = folder.to_owned();
    in_apartment("skwir-quick-access", move || {
        // SAFETY: the shell's folder and its items, as `pinned` reads them.
        let home: IShellItem = unsafe { SHCreateItemFromParsingName(HOME, None) }?;
        let items: IEnumShellItems = unsafe { home.BindToHandler(None, &BHID_EnumItems) }?;
        loop {
            let mut one = [None];
            let mut fetched = 0u32;
            // SAFETY: one item written where asked.
            if unsafe { items.Next(&mut one, Some(&raw mut fetched)) }.is_err() || fetched == 0 {
                return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
            }
            let Some(item) = one[0].take() else {
                return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
            };
            if name_of(&item, SIGDN_FILESYSPATH).is_some_and(|path| Path::new(&path) == folder) {
                return invoke(&item, UNPIN);
            }
        }
    })
    .unwrap_or_else(|| Err(std::io::Error::other("Quick Access did not answer")))
}

/// `work` on a thread of its own, in a single-threaded apartment, as the
/// shell's menus need: `None` where the thread could not be made or
/// panicked.
pub(crate) fn in_apartment<T: Send + 'static>(
    name: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            // SAFETY: COM for this thread alone, left as it ends.
            let joined =
                unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
                    .is_ok();
            let done = work();
            if joined {
                // SAFETY: the apartment joined above, left once.
                unsafe { CoUninitialize() };
            }
            done
        })
        .ok()?
        .join()
        .ok()
}

/// The item of the folder at `path`.
pub(crate) fn item_at(path: &Path) -> std::io::Result<IShellItem> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a path ended by its NUL, read during the call.
    Ok(unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }?)
}

/// What `item` is called as `how` asks (its path, its display name).
pub(crate) fn name_of(item: &IShellItem, how: SIGDN) -> Option<OsString> {
    // SAFETY: a name the shell allocated, freed once copied.
    unsafe {
        let name = item.GetDisplayName(how).ok()?;
        let copied = OsString::from_wide(name.as_wide());
        CoTaskMemFree(Some(name.0.cast_const().cast()));
        Some(copied)
    }
}

/// `item`'s menu, its commands numbered from [`FIRST`], and the menu they
/// are in, destroyed with it.
struct Menu {
    menu: IContextMenu,
    handle: ::windows::Win32::UI::WindowsAndMessaging::HMENU,
}

impl Menu {
    fn of(item: &IShellItem) -> Option<Menu> {
        // SAFETY: the item's menu handler, filled into a menu of its own.
        unsafe {
            let menu: IContextMenu = item.BindToHandler(None, &BHID_SFUIObject).ok()?;
            let handle = CreatePopupMenu().ok()?;
            let filled = Menu { menu, handle };
            filled
                .menu
                .QueryContextMenu(filled.handle, 0, FIRST, LAST, CMF_NORMAL)
                .ok()
                .ok()?;
            Some(filled)
        }
    }

    /// Whether one of its commands is `verb`.
    fn offers(&self, verb: &str) -> bool {
        // SAFETY: the menu filled above; each command's verb written into
        // a buffer of the length given.
        unsafe {
            let count = GetMenuItemCount(Some(self.handle));
            (0..count).any(|at| {
                let id = GetMenuItemID(self.handle, at);
                if id == u32::MAX || id < FIRST {
                    return false;
                }
                let mut name = [0u16; 64];
                let length = u32::try_from(name.len()).unwrap_or(0);
                self.menu
                    .GetCommandString(
                        (id - FIRST) as usize,
                        GCS_VERBW,
                        None,
                        PSTR(name.as_mut_ptr().cast()),
                        length,
                    )
                    .is_ok()
                    // A verb that fills the buffer, its end cut, is not one
                    // asked.
                    && name.iter().position(|&u| u == 0).is_some_and(|end| {
                        String::from_utf16_lossy(&name[..end]).eq_ignore_ascii_case(verb)
                    })
            })
        }
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        // SAFETY: the menu made in `of`, destroyed once.
        let _ = unsafe { DestroyMenu(self.handle) };
    }
}

/// Whether `item`'s menu offers `verb`.
fn offers(item: &IShellItem, verb: &str) -> bool {
    Menu::of(item).is_some_and(|menu| menu.offers(verb))
}

/// Run `verb` of `item`'s menu, asking nothing.
fn invoke(item: &IShellItem, verb: &str) -> std::io::Result<()> {
    let menu = Menu::of(item).ok_or_else(|| std::io::Error::other("no menu"))?;
    let verb = std::ffi::CString::new(verb).map_err(std::io::Error::other)?;
    let info = CMINVOKECOMMANDINFO {
        cbSize: u32::try_from(std::mem::size_of::<CMINVOKECOMMANDINFO>()).unwrap_or(0),
        fMask: NO_UI,
        hwnd: HWND::default(),
        lpVerb: PCSTR(verb.as_ptr().cast()),
        nShow: SW_HIDE.0,
        ..CMINVOKECOMMANDINFO::default()
    };
    // SAFETY: the verb, ended by its NUL, read during the call.
    unsafe { menu.menu.InvokeCommand(&raw const info) }?;
    Ok(())
}
