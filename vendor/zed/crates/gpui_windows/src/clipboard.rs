use std::{borrow::Cow, cell::Cell, mem::ManuallyDrop, sync::LazyLock};

use anyhow::Result;
use collections::FxHashMap;
use itertools::Itertools;
use windows::Win32::{
    Foundation::{
        DATA_S_SAMEFORMATETC, DV_E_DVASPECT, DV_E_FORMATETC, DV_E_TYMED, E_NOTIMPL, E_OUTOFMEMORY,
        E_POINTER, HANDLE, HGLOBAL, HWND, LPARAM, OLE_E_ADVISENOTSUPPORTED, S_OK, WPARAM,
    },
    System::{
        Com::{
            DATADIR_GET, DVASPECT_CONTENT, FORMATETC, IAdviseSink, IDataObject, IDataObject_Impl,
            IEnumFORMATETC, IEnumSTATDATA, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
        },
        DataExchange::{
            CloseClipboard, CountClipboardFormats, EmptyClipboard, EnumClipboardFormats,
            GetClipboardData, GetClipboardFormatNameW, OpenClipboard, RegisterClipboardFormatW,
            SetClipboardData,
        },
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        Ole::{
            CF_DIB, CF_HDROP, CF_UNICODETEXT, OleFlushClipboard, OleGetClipboard, OleInitialize,
            OleSetClipboard, OleUninitialize, ReleaseStgMedium,
        },
    },
    UI::{
        Shell::SHCreateStdEnumFmtEtc,
        WindowsAndMessaging::{PostMessageW, WM_APP},
    },
};
use windows::core::{BOOL, HRESULT, Interface, Owned, PCWSTR, Ref, implement};

use gpui::{
    ClipboardEntry, ClipboardFiles, ClipboardItem, ClipboardString, ExternalPaths, Image,
    ImageFormat, hash,
};

static CLIPBOARD_HASH_FORMAT: LazyLock<u32> =
    LazyLock::new(|| register_clipboard_format(windows::core::w!("GPUI internal text hash")));
static CLIPBOARD_METADATA_FORMAT: LazyLock<u32> =
    LazyLock::new(|| register_clipboard_format(windows::core::w!("GPUI internal metadata")));
static CLIPBOARD_SVG_FORMAT: LazyLock<u32> =
    LazyLock::new(|| register_clipboard_format(windows::core::w!("image/svg+xml")));
static CLIPBOARD_GIF_FORMAT: LazyLock<u32> =
    LazyLock::new(|| register_clipboard_format(windows::core::w!("GIF")));
static CLIPBOARD_PNG_FORMAT: LazyLock<u32> =
    LazyLock::new(|| register_clipboard_format(windows::core::w!("PNG")));
static CLIPBOARD_JPG_FORMAT: LazyLock<u32> =
    LazyLock::new(|| register_clipboard_format(windows::core::w!("JFIF")));

/// What a paste of the files on the clipboard does to them, as Explorer
/// says it: a move for a cut.
static PREFERRED_DROP_EFFECT: LazyLock<u32> =
    LazyLock::new(|| register_clipboard_format(windows::core::w!("Preferred DropEffect")));
const DROPEFFECT_NONE: u32 = 0;
const DROPEFFECT_COPY: u32 = 1;
const DROPEFFECT_MOVE: u32 = 2;

/// How a paste went, as the application that pasted files tells the one
/// that put them on the clipboard (Microsoft's "Handling Delete-on-Paste
/// Operations"): the paste is over, with the effect it had ("Paste
/// Succeeded"); what it did itself ("Performed DropEffect": none for a move
/// it made, a move where it copied them for their source to delete); and
/// what the user saw ("Logical Performed DropEffect").
static PASTE_SUCCEEDED: LazyLock<u32> =
    LazyLock::new(|| register_clipboard_format(windows::core::w!("Paste Succeeded")));
static PERFORMED_DROP_EFFECT: LazyLock<u32> =
    LazyLock::new(|| register_clipboard_format(windows::core::w!("Performed DropEffect")));
static LOGICAL_PERFORMED_DROP_EFFECT: LazyLock<u32> =
    LazyLock::new(|| register_clipboard_format(windows::core::w!("Logical Performed DropEffect")));

/// Posted to the window [`write_clipboard_files`] names once the
/// application that pasted the files it put there, cut, said it moved them:
/// `wparam` the write's number, `lparam` 1 where it copied them for this
/// one to delete ("Performed DropEffect" a move), else 0.
pub(crate) const WM_CLIPBOARD_FILES_PASTED: u32 = WM_APP + 0x99;

static IMAGE_FORMATS_MAP: LazyLock<FxHashMap<u32, ImageFormat>> = LazyLock::new(|| {
    let mut map = FxHashMap::default();
    map.insert(*CLIPBOARD_PNG_FORMAT, ImageFormat::Png);
    map.insert(*CLIPBOARD_GIF_FORMAT, ImageFormat::Gif);
    map.insert(*CLIPBOARD_JPG_FORMAT, ImageFormat::Jpeg);
    map.insert(*CLIPBOARD_SVG_FORMAT, ImageFormat::Svg);
    map
});

fn register_clipboard_format(format: PCWSTR) -> u32 {
    let ret = unsafe { RegisterClipboardFormatW(format) };
    if ret == 0 {
        panic!(
            "Error when registering clipboard format: {}",
            std::io::Error::last_os_error()
        );
    }
    log::debug!(
        "Registered clipboard format {} as {}",
        unsafe { format.display() },
        ret
    );
    ret
}

fn get_clipboard_data(format: u32) -> Option<LockedGlobal> {
    let global = HGLOBAL(unsafe { GetClipboardData(format).ok() }?.0);
    LockedGlobal::lock(global)
}

pub(crate) fn write_to_clipboard(item: ClipboardItem) {
    let Some(_clip) = ClipboardGuard::open() else {
        return;
    };

    let result: Result<()> = (|| {
        unsafe { EmptyClipboard()? };
        for entry in item.entries() {
            match entry {
                ClipboardEntry::String(string) => write_string(string)?,
                ClipboardEntry::Image(image) => write_image(image)?,
                ClipboardEntry::ExternalPaths(_) => {}
            }
        }
        Ok(())
    })();

    if let Err(e) = result {
        log::error!("Failed to write to clipboard: {e}");
    }
}

/// Every format the clipboard holds, as the platform reads another
/// application's (SKWIR: the platform itself reads through
/// [`read_clipboard`]).
#[cfg(test)]
pub(crate) fn read_from_clipboard() -> Option<ClipboardItem> {
    read_clipboard(true)
}

/// What the clipboard holds, its list of files (`CF_HDROP`) read only
/// where `files` says so (SKWIR): the platform's own files are answered by
/// their text alone, so a paste of text makes no path for each of 100,000
/// on the main thread (`Platform::read_from_clipboard`, 0099).
pub(crate) fn read_clipboard(files: bool) -> Option<ClipboardItem> {
    let _clip = ClipboardGuard::open()?;

    let mut entries = Vec::new();
    let mut have_text = false;
    let mut have_image = false;
    let mut have_files = false;

    let count = unsafe { CountClipboardFormats() };
    let mut format = 0;
    for _ in 0..count {
        format = unsafe { EnumClipboardFormats(format) };

        if !have_text && format == CF_UNICODETEXT.0 as u32 {
            if let Some(entry) = read_string() {
                entries.push(entry);
                have_text = true;
            }
        } else if !have_image && is_image_format(format) {
            if let Some(entry) = read_image(format) {
                entries.push(entry);
                have_image = true;
            }
        } else if files && !have_files && format == CF_HDROP.0 as u32 {
            if let Some(entry) = read_files() {
                entries.push(entry);
                have_files = true;
            }
        }
    }

    if entries.is_empty() {
        log_unsupported_clipboard_formats();
        return None;
    }
    Some(ClipboardItem { entries })
}

/// SKWIR: the clipboard's text, else its picture, as Linux's asynchronous
/// read gives them, for a paste that makes a file of it. A picture is
/// asked for only where there is no text: a spreadsheet offers its cells as
/// both, and may draw the picture only once it is asked for (delayed
/// rendering).
/// What another program holding the clipboard meanwhile (a clipboard
/// manager, a remote desktop) made unreadable is `Unavailable`, not `None`.
pub(crate) fn read_clipboard_content()
-> std::result::Result<Option<ClipboardItem>, gpui::ClipboardReadError> {
    let Some(_clip) = ClipboardGuard::open_patiently() else {
        return Err(gpui::ClipboardReadError::Unavailable);
    };

    let mut pictures = Vec::new();
    let count = unsafe { CountClipboardFormats() };
    let mut format = 0;
    for _ in 0..count {
        format = unsafe { EnumClipboardFormats(format) };
        if format == CF_UNICODETEXT.0 as u32 {
            if let Some(entry) = read_string() {
                return Ok(Some(ClipboardItem {
                    entries: vec![entry],
                }));
            }
        } else if is_image_format(format) {
            pictures.push(format);
        }
    }
    Ok(pictures
        .into_iter()
        .find_map(read_image)
        .map(|entry| ClipboardItem {
            entries: vec![entry],
        }))
}

/// Puts `files` on the clipboard as Explorer does: their paths (`CF_HDROP`),
/// what a paste does to them ("Preferred DropEffect", a move for a cut),
/// and `text` for the applications that take text, as a data object of
/// this application's (OLE's clipboard, `OleSetClipboard`), as Explorer's
/// are: each format is given as a reader asks for it, by OLE's window on
/// this thread, which must hand its messages on; and the application that
/// pastes them can say how its paste went. A cut it moved is said to
/// `told` ([`WM_CLIPBOARD_FILES_PASTED`], with `written`, this write's
/// number). The clipboard holds them while it holds the object
/// ([`clipboard_holds`]). `None` where they could not be put there
/// (another program holding the clipboard). On a thread OLE started on.
pub(crate) fn write_clipboard_files(
    files: &ClipboardFiles,
    text: &str,
    told: HWND,
    written: usize,
) -> Option<IDataObject> {
    let effect = if files.cut {
        DROPEFFECT_MOVE
    } else {
        DROPEFFECT_COPY
    };
    // CF_UNICODETEXT ends with a NUL: one within is a space, as gpui's text.
    let text: Vec<u8> = text
        .replace('\0', " ")
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_ne_bytes)
        .collect();
    let object: IDataObject = FilesObject {
        formats: vec![
            (CF_HDROP.0 as u32, drop_files(&files.paths)),
            (*PREFERRED_DROP_EFFECT, effect.to_ne_bytes().to_vec()),
            (CF_UNICODETEXT.0 as u32, text),
        ],
        cut: files.cut,
        told,
        written,
        copied: Cell::new(false),
    }
    .into();
    match unsafe { OleSetClipboard(&object) } {
        Ok(()) => Some(object),
        Err(e) => {
            log::error!("Failed to write files to clipboard: {e}");
            None
        }
    }
}

/// SKWIR: files dragged out of a window (`start_external_drag`), offered as
/// Explorer offers them: their list (CF_HDROP), and their paths as text, one
/// a line, for the applications that take text. Each given as it is asked,
/// on the window's thread; what a target says of its drop is left.
pub(crate) fn drag_files_object(paths: &[std::path::PathBuf], told: HWND) -> IDataObject {
    use std::os::windows::ffi::OsStrExt;
    let mut text: Vec<u16> = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        if index > 0 {
            text.extend("\r\n".encode_utf16());
        }
        text.extend(path.as_os_str().encode_wide());
    }
    text.push(0);
    FilesObject {
        formats: vec![
            (CF_HDROP.0 as u32, drop_files(paths)),
            (
                CF_UNICODETEXT.0 as u32,
                text.into_iter().flat_map(u16::to_ne_bytes).collect(),
            ),
        ],
        cut: false,
        told,
        written: 0,
        copied: Cell::new(false),
    }
    .into()
}

/// Files this application put on the clipboard ([`write_clipboard_files`]):
/// each format's bytes, given as a reader asks; and what the application
/// that pastes them says of its paste (`SetData`). Called on the thread
/// that wrote the clipboard, another program's calls marshalled there.
#[implement(IDataObject, Agile = false)]
struct FilesObject {
    /// Each format offered, by its number, with its bytes.
    formats: Vec<(u32, Vec<u8>)>,
    cut: bool,
    /// The window told of a cut pasted, and the write's number.
    told: HWND,
    written: usize,
    /// Whether the application that pasted them said it copied them, for
    /// this one to delete ("Performed DropEffect" a move).
    copied: Cell<bool>,
}

impl FilesObject {
    /// The bytes of `format`, where it is one offered, as a block of memory.
    fn offered(&self, format: &FORMATETC) -> std::result::Result<&[u8], HRESULT> {
        let Some((_, bytes)) = self
            .formats
            .iter()
            .find(|(number, _)| *number == u32::from(format.cfFormat))
        else {
            return Err(DV_E_FORMATETC);
        };
        if format.dwAspect != DVASPECT_CONTENT.0 {
            return Err(DV_E_DVASPECT);
        }
        if format.tymed & TYMED_HGLOBAL.0 as u32 == 0 {
            return Err(DV_E_TYMED);
        }
        Ok(bytes)
    }
}

impl IDataObject_Impl for FilesObject_Impl {
    fn GetData(&self, format: *const FORMATETC) -> windows::core::Result<STGMEDIUM> {
        let format = unsafe { format.as_ref() }.ok_or(E_POINTER)?;
        global_medium(self.offered(format)?)
    }

    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn QueryGetData(&self, format: *const FORMATETC) -> HRESULT {
        match unsafe { format.as_ref() } {
            Some(format) => self
                .offered(format)
                .map_or_else(|refused| refused, |_| S_OK),
            None => E_POINTER,
        }
    }

    fn GetCanonicalFormatEtc(&self, asked: *const FORMATETC, canonical: *mut FORMATETC) -> HRESULT {
        // No rendering is for a device: the canonical format is the one
        // asked, for none.
        match unsafe { (asked.as_ref(), canonical.as_mut()) } {
            (Some(asked), Some(canonical)) => {
                *canonical = FORMATETC {
                    ptd: std::ptr::null_mut(),
                    ..*asked
                };
                DATA_S_SAMEFORMATETC
            }
            _ => E_POINTER,
        }
    }

    /// What the application that pasted them says of its paste. A format
    /// another says (a drag's) is taken and left.
    fn SetData(
        &self,
        format: *const FORMATETC,
        medium: *const STGMEDIUM,
        release: BOOL,
    ) -> windows::core::Result<()> {
        let (Some(format), Some(medium)) = (unsafe { format.as_ref() }, unsafe { medium.as_ref() })
        else {
            return Err(E_POINTER.into());
        };
        let effect = (medium.tymed == TYMED_HGLOBAL.0 as u32)
            .then(|| {
                let locked = LockedGlobal::lock(unsafe { medium.u.hGlobal })?;
                Some(u32::from_ne_bytes(
                    locked.as_bytes().get(..4)?.try_into().ok()?,
                ))
            })
            .flatten();
        if release.as_bool() {
            // Given: this object frees it, once read.
            unsafe { ReleaseStgMedium(std::ptr::from_ref(medium).cast_mut()) };
        }
        let format = u32::from(format.cfFormat);
        match effect {
            Some(effect) if format == *PERFORMED_DROP_EFFECT => {
                self.copied.set(effect & DROPEFFECT_MOVE != 0);
            }
            Some(effect)
                if format == *PASTE_SUCCEEDED && self.cut && effect & DROPEFFECT_MOVE != 0 =>
            {
                // Told on the window's own turn: the call may come in the
                // middle of anything this thread does.
                unsafe {
                    PostMessageW(
                        Some(self.told),
                        WM_CLIPBOARD_FILES_PASTED,
                        WPARAM(self.written),
                        LPARAM(isize::from(self.copied.get())),
                    )
                }?;
            }
            _ => {}
        }
        Ok(())
    }

    fn EnumFormatEtc(&self, direction: u32) -> windows::core::Result<IEnumFORMATETC> {
        if direction != DATADIR_GET.0 as u32 {
            return Err(E_NOTIMPL.into());
        }
        let formats: Vec<FORMATETC> = self
            .formats
            .iter()
            .map(|(number, _)| FORMATETC {
                cfFormat: *number as u16,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            })
            .collect();
        unsafe { SHCreateStdEnumFmtEtc(&formats) }
    }

    fn DAdvise(
        &self,
        _: *const FORMATETC,
        _: u32,
        _: Ref<IAdviseSink>,
    ) -> windows::core::Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn DUnadvise(&self, _: u32) -> windows::core::Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn EnumDAdvise(&self) -> windows::core::Result<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}

/// `bytes` in a block of memory of its own, given whole to who asked.
fn global_medium(bytes: &[u8]) -> windows::core::Result<STGMEDIUM> {
    unsafe {
        let global = Owned::new(GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1))?);
        let at = GlobalLock(*global);
        if at.is_null() {
            return Err(E_OUTOFMEMORY.into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at.cast::<u8>(), bytes.len());
        let _ = GlobalUnlock(*global);
        let given = *global;
        // The medium's now: whoever takes it frees it.
        std::mem::forget(global);
        Ok(STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: given },
            pUnkForRelease: ManuallyDrop::new(None),
        })
    }
}

/// What follows this application's move of the files another put on the
/// clipboard, cut (`clipboard_files_moved`), on a thread of its own: that
/// application is told ([`tell_clipboard_files_moved`]), then the
/// clipboard is emptied of the cut where it holds those files still, cut
/// ([`empty_clipboard_cut`]), tried again every `every` while another
/// program holds the clipboard open, `tries` times. A cut pasted is over,
/// whatever that application does with what it is told (Wine's clipboard
/// object takes nothing said to it), as this application's own cut is
/// once pasted. Whether that application was told.
pub(crate) fn clipboard_cut_pasted(
    paths: &[std::path::PathBuf],
    every: std::time::Duration,
    tries: u32,
) -> windows::core::Result<bool> {
    let told = tell_clipboard_files_moved(paths);
    for _ in 0..tries {
        if empty_clipboard_cut(paths).is_some() {
            break;
        }
        std::thread::sleep(every);
    }
    told
}

/// Empties the clipboard where it holds `paths`, cut ("Preferred
/// DropEffect" a move), held meanwhile so that none writes between the look
/// and the emptying: what another application put there since stays.
/// Whether it emptied it; `None` where another program held it open.
fn empty_clipboard_cut(paths: &[std::path::PathBuf]) -> Option<bool> {
    unsafe { OpenClipboard(None) }.ok()?;
    let _clip = ClipboardGuard;
    let held = get_clipboard_data(CF_HDROP.0 as u32).map(|list| paths_in(list.as_bytes()));
    let cut = get_clipboard_data(*PREFERRED_DROP_EFFECT)
        .and_then(|effect| {
            Some(u32::from_ne_bytes(
                effect.as_bytes().get(..4)?.try_into().ok()?,
            ))
        })
        .is_some_and(|effect| effect & DROPEFFECT_MOVE != 0);
    if held.as_deref() != Some(paths) || !cut {
        return Some(false);
    }
    match unsafe { EmptyClipboard() } {
        Ok(()) => Some(true),
        Err(e) => {
            log::debug!("Could not empty the clipboard of the cut pasted: {e}");
            Some(false)
        }
    }
}

/// Tells the application that put `paths` on the clipboard, cut, that this
/// one moved them, as Explorer tells it as it pastes a cut (Microsoft's
/// delete-on-paste): it moved them itself ("Performed DropEffect" none:
/// nothing is left to delete), the user saw a move ("Logical Performed
/// DropEffect"), and the paste is over ("Paste Succeeded" a move), so that
/// application forgets its cut. Only while the clipboard holds those
/// files still, cut: what another put there since is told nothing. Whether
/// it was told. OLE is started on this thread for the call alone: a thread
/// of its own, which waits for that application's answers.
pub(crate) fn tell_clipboard_files_moved(
    paths: &[std::path::PathBuf],
) -> windows::core::Result<bool> {
    unsafe { OleInitialize(None)? };
    // An error keeps what COM said of it (`IErrorInfo`), let go of here,
    // before COM ends on this thread.
    let told = told_moved(paths).map_err(|e| windows::core::Error::from_hresult(e.code()));
    unsafe { OleUninitialize() };
    told
}

fn told_moved(paths: &[std::path::PathBuf]) -> windows::core::Result<bool> {
    let object = unsafe { OleGetClipboard()? };
    let held = data_of(&object, CF_HDROP.0 as u32).map(|list| paths_in(&list));
    let effect = data_of(&object, *PREFERRED_DROP_EFFECT)
        .and_then(|effect| Some(u32::from_ne_bytes(effect.get(..4)?.try_into().ok()?)));
    if held.as_deref() != Some(paths) || !effect.is_some_and(|effect| effect & DROPEFFECT_MOVE != 0)
    {
        return Ok(false);
    }
    // As the steps are ordered; one that takes neither of the first two is
    // still told the paste is over.
    let _ = say_effect(&object, *PERFORMED_DROP_EFFECT, DROPEFFECT_NONE);
    let _ = say_effect(&object, *LOGICAL_PERFORMED_DROP_EFFECT, DROPEFFECT_MOVE);
    say_effect(&object, *PASTE_SUCCEEDED, DROPEFFECT_MOVE)?;
    Ok(true)
}

/// The bytes `object` gives for `format`, in a block of memory.
fn data_of(object: &IDataObject, format: u32) -> Option<Vec<u8>> {
    let asked = FORMATETC {
        cfFormat: format as u16,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let mut medium = unsafe { object.GetData(&asked) }.ok()?;
    let bytes = (medium.tymed == TYMED_HGLOBAL.0 as u32)
        .then(|| {
            Some(
                LockedGlobal::lock(unsafe { medium.u.hGlobal })?
                    .as_bytes()
                    .to_vec(),
            )
        })
        .flatten();
    unsafe { ReleaseStgMedium(&mut medium) };
    bytes
}

/// Says `effect` as `format` to `object` (`SetData`), the medium kept
/// here and freed once said.
fn say_effect(object: &IDataObject, format: u32, effect: u32) -> windows::core::Result<()> {
    let said = FORMATETC {
        cfFormat: format as u16,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let mut medium = global_medium(&effect.to_ne_bytes())?;
    let result = unsafe { object.SetData(&said, &medium, false) };
    unsafe { ReleaseStgMedium(&mut medium) };
    result
}

/// `paths` as `CF_HDROP` holds them: a `DROPFILES` header, then each path
/// in UTF-16 ending with a NUL, then a NUL.
fn drop_files(paths: &[std::path::PathBuf]) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt as _;
    // pFiles (the list's offset), pt (x, y), fNC, fWide.
    const HEADER: u32 = 20;
    let mut bytes = Vec::new();
    for value in [HEADER, 0, 0, 0, 1] {
        bytes.extend_from_slice(&value.to_ne_bytes());
    }
    for path in paths {
        for unit in path.as_os_str().encode_wide().chain([0]) {
            bytes.extend_from_slice(&unit.to_ne_bytes());
        }
    }
    bytes.extend_from_slice(&0u16.to_ne_bytes());
    bytes
}

/// The files on the clipboard (`CF_HDROP`), each named whatever its name,
/// cut where "Preferred DropEffect" says a move; `None` where it names
/// none. Any thread may ask: the clipboard is opened for the read alone,
/// and closed before the names are read from what was copied out of it,
/// so a list of many keeps no other program waiting for it.
pub(crate) fn read_clipboard_files() -> Option<ClipboardFiles> {
    let (list, effect) = {
        // SKWIR: held by another program meanwhile, whatever it holds is
        // said unread, never taken for no files.
        let Some(_clip) = ClipboardGuard::open_patiently() else {
            return Some(ClipboardFiles {
                unread: true,
                ..ClipboardFiles::default()
            });
        };
        let list = get_clipboard_data(CF_HDROP.0 as u32)?.as_bytes().to_vec();
        let effect = get_clipboard_data(*PREFERRED_DROP_EFFECT).and_then(|locked| {
            Some(u32::from_ne_bytes(
                locked.as_bytes().get(..4)?.try_into().ok()?,
            ))
        });
        (list, effect)
    };
    let paths = paths_in(&list);
    if paths.is_empty() {
        return None;
    }
    Some(ClipboardFiles {
        paths,
        cut: effect.is_some_and(|effect| effect & DROPEFFECT_MOVE != 0),
        ..ClipboardFiles::default()
    })
}

/// The files a `CF_HDROP` global names (a drop's: `DragEnter`'s), each
/// whatever its name, read once ([`drop_file_names`]).
pub(crate) fn drop_paths(global: HGLOBAL) -> Vec<std::path::PathBuf> {
    LockedGlobal::lock(global).map_or_else(Vec::new, |locked| paths_in(locked.as_bytes()))
}

/// The files a `CF_HDROP` block names (`bytes`), each whatever its name: an
/// unpaired surrogate is kept, never the name left out.
fn paths_in(bytes: &[u8]) -> Vec<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt as _;
    drop_file_names(bytes, ansi_to_wide)
        .into_iter()
        .map(|name| std::path::PathBuf::from(std::ffi::OsString::from_wide(&name)))
        .collect()
}

/// The names a `CF_HDROP` block holds (`bytes`: a `DROPFILES` header, then
/// from `pFiles` on each name ending with a NUL, the list with another),
/// each as UTF-16 units, read once from the first to the last:
/// `DragQueryFileW` walks the list from its start for each name asked, so
/// reading every name with it takes a time that grows with their number
/// squared. A list in the system's code page (`fWide` false: an old
/// program's) is made UTF-16 by `ansi`. A name the block ends within is
/// left out, as is every name of a block too short for its header.
fn drop_file_names(bytes: &[u8], ansi: impl Fn(&[u8]) -> Vec<u16>) -> Vec<Vec<u16>> {
    let field = |at: usize| {
        let field: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_ne_bytes(field))
    };
    // pFiles, the list's offset, and fWide, after pt (x, y) and fNC.
    let (Some(start), Some(wide)) = (field(0), field(16)) else {
        return Vec::new();
    };
    let Some(list) = usize::try_from(start)
        .ok()
        .and_then(|start| bytes.get(start..))
    else {
        return Vec::new();
    };
    if wide != 0 {
        let units: Vec<u16> = list
            .chunks_exact(2)
            .map(|unit| u16::from_ne_bytes([unit[0], unit[1]]))
            .collect();
        names_ending_with_zero(&units)
    } else {
        names_ending_with_zero(list)
            .iter()
            .map(|name| ansi(name))
            .filter(|name| !name.is_empty())
            .collect()
    }
}

/// The names of `list`, each ending with a zero, the list with another:
/// what follows the first empty name is none.
fn names_ending_with_zero<T: Copy + Default + PartialEq>(list: &[T]) -> Vec<Vec<T>> {
    let mut names = Vec::new();
    let mut rest = list;
    while let Some(end) = rest.iter().position(|unit| *unit == T::default()) {
        if end == 0 {
            break;
        }
        names.push(rest[..end].to_vec());
        rest = &rest[end + 1..];
    }
    names
}

/// `name`, in the system's code page (`CP_ACP`), as UTF-16 units.
fn ansi_to_wide(name: &[u8]) -> Vec<u16> {
    use windows::Win32::Globalization::{
        CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar,
    };
    let flags = MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0);
    let length = unsafe { MultiByteToWideChar(CP_ACP, flags, name, None) };
    let mut wide = vec![0u16; usize::try_from(length).unwrap_or(0)];
    if wide.is_empty() {
        return wide;
    }
    let written = unsafe { MultiByteToWideChar(CP_ACP, flags, name, Some(&mut wide)) };
    wide.truncate(usize::try_from(written).unwrap_or(0));
    wide
}

/// Whether the clipboard holds `object` still (`OleIsCurrentClipboard`):
/// whoever empties the clipboard (another application's write, or this
/// one's text, which has no data object) takes it away, and OLE lets go of
/// it.
pub(crate) fn clipboard_holds(object: &IDataObject) -> bool {
    // The windows crate's answer takes S_FALSE ("not on the clipboard") for
    // a success: asked as it is.
    windows_core::link!("ole32.dll" "system" fn OleIsCurrentClipboard(pdataobj: *mut core::ffi::c_void) -> HRESULT);
    let answer = unsafe { OleIsCurrentClipboard(object.as_raw()) };
    answer == S_OK
}

/// Empties the clipboard while it holds `object`: what another application
/// put there since stays. The clipboard is held meanwhile, opened for
/// `opener`, so none writes between the look and the emptying. False where
/// it could not be opened (another program, or this one's reading on
/// another thread, holding it), to be tried again: said by the answer, not
/// logged at each try.
pub(crate) fn empty_clipboard_files_of(opener: HWND, object: &IDataObject) -> bool {
    if unsafe { OpenClipboard(Some(opener)) }.is_err() {
        return false;
    }
    let _clip = ClipboardGuard;
    if clipboard_holds(object)
        && let Err(e) = unsafe { EmptyClipboard() }
    {
        log::error!("Failed to empty clipboard: {e}");
    }
    true
}

/// Leaves the files of `object` on the clipboard as data of their own
/// (`OleFlushClipboard`), where it holds them still, as this application
/// ends: they stay there after it, as Explorer's do, and no paste can say
/// how it went any more.
pub(crate) fn flush_clipboard_files(object: &IDataObject) {
    if clipboard_holds(object)
        && let Err(e) = unsafe { OleFlushClipboard() }
    {
        log::error!("Failed to leave files on the clipboard: {e}");
    }
}

fn set_clipboard_bytes<T>(data: &[T], format: u32) -> Result<()> {
    unsafe {
        let global = Owned::new(GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(data))?);
        let ptr = GlobalLock(*global);
        anyhow::ensure!(!ptr.is_null(), "GlobalLock returned null");
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr as _, data.len());
        GlobalUnlock(*global).ok();
        SetClipboardData(format, Some(HANDLE(global.0)))?;
        // SetClipboardData succeeded — the system now owns the memory.
        std::mem::forget(global);
    }
    Ok(())
}

fn get_clipboard_string(format: u32) -> Option<String> {
    let locked = get_clipboard_data(format)?;
    let bytes = locked.as_bytes();
    let words_len = bytes.len() / std::mem::size_of::<u16>();
    if words_len == 0 {
        return Some(String::new());
    }
    let slice = unsafe { std::slice::from_raw_parts(bytes.as_ptr() as *const u16, words_len) };
    let actual_len = slice.iter().position(|&c| c == 0).unwrap_or(words_len);
    Some(String::from_utf16_lossy(&slice[..actual_len]))
}

fn is_image_format(format: u32) -> bool {
    IMAGE_FORMATS_MAP.contains_key(&format) || format == CF_DIB.0 as u32
}

fn write_string(item: &ClipboardString) -> Result<()> {
    // CF_UNICODETEXT is null-terminated, so replace embedded NUL characters with spaces.
    let text = if item.text.contains('\0') {
        Cow::Owned(item.text.replace('\0', " "))
    } else {
        Cow::Borrowed(item.text.as_str())
    };
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect_vec();
    set_clipboard_bytes(&wide, CF_UNICODETEXT.0 as u32)?;

    if let Some(metadata) = item.metadata.as_ref() {
        let hash_bytes = ClipboardString::text_hash(&text).to_ne_bytes();
        set_clipboard_bytes(&hash_bytes, *CLIPBOARD_HASH_FORMAT)?;

        let wide: Vec<u16> = metadata.encode_utf16().chain(Some(0)).collect_vec();
        set_clipboard_bytes(&wide, *CLIPBOARD_METADATA_FORMAT)?;
    }
    Ok(())
}

fn write_image(item: &Image) -> Result<()> {
    let native_format = match item.format {
        ImageFormat::Svg => Some(*CLIPBOARD_SVG_FORMAT),
        ImageFormat::Gif => Some(*CLIPBOARD_GIF_FORMAT),
        ImageFormat::Png => Some(*CLIPBOARD_PNG_FORMAT),
        ImageFormat::Jpeg => Some(*CLIPBOARD_JPG_FORMAT),
        _ => None,
    };
    if let Some(format) = native_format {
        set_clipboard_bytes(item.bytes(), format)?;
    }

    // Also provide a PNG copy for broad compatibility.
    // SVG can't be rasterized by the image crate, so skip it.
    if item.format != ImageFormat::Svg && native_format != Some(*CLIPBOARD_PNG_FORMAT) {
        if let Some(png_bytes) = convert_to_png(item.bytes(), item.format) {
            set_clipboard_bytes(&png_bytes, *CLIPBOARD_PNG_FORMAT)?;
        }
    }
    Ok(())
}

fn convert_to_png(bytes: &[u8], format: ImageFormat) -> Option<Vec<u8>> {
    let img_format = gpui_to_image_format(format)?;
    let image = image::load_from_memory_with_format(bytes, img_format)
        .map_err(|e| log::warn!("Failed to decode image for PNG conversion: {e}"))
        .ok()?;
    let mut buf = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
        .map_err(|e| log::warn!("Failed to encode PNG: {e}"))
        .ok()?;
    Some(buf)
}

fn read_string() -> Option<ClipboardEntry> {
    let text = get_clipboard_string(CF_UNICODETEXT.0 as u32)?;
    let metadata = read_clipboard_metadata(&text);
    Some(ClipboardEntry::String(ClipboardString { text, metadata }))
}

fn read_clipboard_metadata(text: &str) -> Option<String> {
    let locked = get_clipboard_data(*CLIPBOARD_HASH_FORMAT)?;
    let hash_bytes: [u8; 8] = locked.as_bytes().get(..8)?.try_into().ok()?;
    let hash = u64::from_ne_bytes(hash_bytes);
    if hash != ClipboardString::text_hash(text) {
        return None;
    }
    get_clipboard_string(*CLIPBOARD_METADATA_FORMAT)
}

fn read_image(format: u32) -> Option<ClipboardEntry> {
    let locked = get_clipboard_data(format)?;
    let (bytes, image_format) = if format == CF_DIB.0 as u32 {
        (convert_dib_to_bmp(locked.as_bytes())?, ImageFormat::Bmp)
    } else {
        let image_format = *IMAGE_FORMATS_MAP.get(&format)?;
        (locked.as_bytes().to_vec(), image_format)
    };
    let id = hash(&bytes);
    Some(ClipboardEntry::Image(Image {
        format: image_format,
        bytes,
        id,
    }))
}

/// The files on the clipboard, beside its text and its pictures: read once
/// ([`paths_in`]), as every text paste reads every format.
fn read_files() -> Option<ClipboardEntry> {
    let locked = get_clipboard_data(CF_HDROP.0 as u32)?;
    Some(ClipboardEntry::ExternalPaths(ExternalPaths(
        paths_in(locked.as_bytes()).into(),
    )))
}

/// DIB is BMP without the 14-byte BITMAPFILEHEADER. Prepend one.
fn convert_dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }

    let header_size = u32::from_le_bytes(dib[0..4].try_into().ok()?);
    let bit_count = u16::from_le_bytes(dib[14..16].try_into().ok()?);
    let compression = u32::from_le_bytes(dib[16..20].try_into().ok()?);

    let color_table_size = if bit_count <= 8 {
        let colors_used = u32::from_le_bytes(dib[32..36].try_into().ok()?);
        (if colors_used == 0 {
            1u32 << bit_count
        } else {
            colors_used
        }) * 4
    } else if compression == 3 {
        12 // BI_BITFIELDS
    } else {
        0
    };

    let pixel_offset = 14 + header_size + color_table_size;
    let file_size = 14 + dib.len() as u32;

    let mut bmp = Vec::with_capacity(file_size as usize);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&[0u8; 4]); // reserved
    bmp.extend_from_slice(&pixel_offset.to_le_bytes());
    bmp.extend_from_slice(dib);
    Some(bmp)
}

fn log_unsupported_clipboard_formats() {
    let count = unsafe { CountClipboardFormats() };
    let mut format = 0;
    for _ in 0..count {
        format = unsafe { EnumClipboardFormats(format) };
        let mut buffer = [0u16; 64];
        unsafe { GetClipboardFormatNameW(format, &mut buffer) };
        let format_name = String::from_utf16_lossy(&buffer);
        log::warn!(
            "Try to paste with unsupported clipboard format: {}, {}.",
            format,
            format_name
        );
    }
}

fn gpui_to_image_format(value: ImageFormat) -> Option<image::ImageFormat> {
    match value {
        ImageFormat::Png => Some(image::ImageFormat::Png),
        ImageFormat::Jpeg => Some(image::ImageFormat::Jpeg),
        ImageFormat::Webp => Some(image::ImageFormat::WebP),
        ImageFormat::Gif => Some(image::ImageFormat::Gif),
        ImageFormat::Bmp => Some(image::ImageFormat::Bmp),
        ImageFormat::Tiff => Some(image::ImageFormat::Tiff),
        other => {
            log::warn!("No image crate equivalent for format: {other:?}");
            None
        }
    }
}

struct ClipboardGuard;

impl ClipboardGuard {
    fn open() -> Option<Self> {
        Self::open_for(None)
    }

    /// SKWIR: [`Self::open`], tried again for a while where another
    /// program holds the clipboard (a clipboard manager reading what was
    /// just copied, a remote desktop): off the main thread alone.
    fn open_patiently() -> Option<Self> {
        for _ in 0..10 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Some(Self);
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        Self::open()
    }

    /// Opened for `owner`, which owns it once it is emptied.
    fn open_for(owner: Option<HWND>) -> Option<Self> {
        match unsafe { OpenClipboard(owner) } {
            Ok(()) => Some(Self),
            Err(e) => {
                log::error!("Failed to open clipboard: {e}");
                None
            }
        }
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        if let Err(e) = unsafe { CloseClipboard() } {
            log::error!("Failed to close clipboard: {e}");
        }
    }
}

struct LockedGlobal {
    global: HGLOBAL,
    ptr: *const u8,
    size: usize,
}

impl LockedGlobal {
    fn lock(global: HGLOBAL) -> Option<Self> {
        let size = unsafe { GlobalSize(global) };
        let ptr = unsafe { GlobalLock(global) };
        if ptr.is_null() {
            return None;
        }
        Some(Self {
            global,
            ptr: ptr as *const u8,
            size,
        })
    }

    fn as_bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.size) }
    }
}

impl Drop for LockedGlobal {
    fn drop(&mut self) {
        unsafe { GlobalUnlock(self.global).ok() };
    }
}

#[cfg(test)]
mod clipboard_files_tests {
    use std::cell::{Cell, RefCell};
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt as _;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use gpui::Platform as _;

    use super::*;

    /// This thread's messages handed on (the platform window's and OLE's
    /// among them) until `done`, for five seconds at most; whether it was.
    fn messages_until(done: impl Fn() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done() {
            if Instant::now() >= deadline {
                return false;
            }
            messages();
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }

    /// This thread's messages handed on for `time`.
    fn messages_for(time: Duration) {
        let until = Instant::now() + time;
        while Instant::now() < until {
            messages();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn messages() {
        use windows::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
        };
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }

    /// A window of the test's own, another application's as it writes the
    /// clipboard: a message-only one.
    fn another() -> HWND {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
        };
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                windows::core::w!("STATIC"),
                None,
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .expect("a window")
    }

    /// Whether this runs under Wine, whose `ntdll` says its version.
    fn under_wine() -> bool {
        use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
        let ntdll = unsafe { GetModuleHandleW(windows::core::w!("ntdll.dll")) };
        ntdll.is_ok_and(|ntdll| {
            unsafe { GetProcAddress(ntdll, windows::core::s!("wine_get_version")) }.is_some()
        })
    }

    /// `paths` pasted elsewhere as a cut ([`clipboard_cut_pasted`]) from a
    /// thread of its own, as the platform says it, this thread's messages
    /// handed on meanwhile: the clipboard's data object is this thread's.
    fn cut_pasted_elsewhere(paths: &[PathBuf]) -> windows::core::Result<bool> {
        let paths = paths.to_vec();
        let telling = std::thread::spawn(move || {
            clipboard_cut_pasted(&paths, Duration::from_millis(100), 30)
        });
        assert!(messages_until(|| telling.is_finished()), "never told");
        telling.join().expect("told")
    }

    /// One test, on one thread: the clipboard is the system's, and OLE's
    /// window, which gives what the platform put there as it is asked, is
    /// the thread's that first wrote it (Wine keeps one a process).
    /// SKWIR (0126): a paste's read takes the text, else the picture, and
    /// waits for a clipboard another holds a moment.
    #[test]
    fn clipboard_content_is_the_text_else_the_picture() {
        let png = Image {
            format: ImageFormat::Png,
            bytes: b"\x89PNG\r\n\x1a\npixels".to_vec(),
            id: 1,
        };
        write_to_clipboard(ClipboardItem {
            entries: vec![
                ClipboardEntry::Image(png.clone()),
                ClipboardEntry::String(ClipboardString::new("a\tb".to_owned())),
            ],
        });
        let item = read_clipboard_content().expect("read").expect("an item");
        let [ClipboardEntry::String(cells)] = item.entries() else {
            panic!("the text alone: {item:?}");
        };
        assert_eq!(cells.text(), "a\tb");

        write_to_clipboard(ClipboardItem {
            entries: vec![ClipboardEntry::Image(png)],
        });
        let (held, holding) = std::sync::mpsc::channel();
        let holder = std::thread::spawn(move || {
            let guard = ClipboardGuard::open().expect("held");
            held.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(60));
            drop(guard);
        });
        holding.recv().unwrap();
        let item = read_clipboard_content()
            .expect("read once let go")
            .expect("an item");
        assert!(
            matches!(item.entries(), [ClipboardEntry::Image(_)]),
            "the picture: {item:?}"
        );
        holder.join().unwrap();
    }

    #[test]
    fn clipboard_files_come_back_and_go_as_the_platform_hears() {
        let platform = crate::WindowsPlatform::new(true).expect("a platform");
        let gone = Rc::new(Cell::new(false));
        // What the platform asked to remove, and whether they were said
        // gone by then.
        let to_remove = Rc::new(RefCell::new(Vec::<(ClipboardFiles, bool)>::new()));
        platform.on_clipboard_files_gone(Box::new({
            let gone = gone.clone();
            move || gone.set(true)
        }));
        platform.on_clipboard_files_to_remove(Box::new({
            let (gone, to_remove) = (gone.clone(), to_remove.clone());
            move |files| to_remove.borrow_mut().push((files, gone.get()))
        }));
        // A name Windows keeps that is no Unicode: an unpaired surrogate.
        let mut odd: Vec<u16> = r"C:\data\odd ".encode_utf16().collect();
        odd.push(0xD800);
        let paths = vec![
            PathBuf::from(r"C:\data\a b.txt"),
            PathBuf::from("C:\\data\\l’été ✓"),
            PathBuf::from(OsString::from_wide(&odd)),
        ];

        // Copied, then cut: read back as they were put there, with the text,
        // and emptied as the platform's.
        for cut in [false, true] {
            let files = ClipboardFiles {
                paths: paths.clone(),
                cut,
                ..ClipboardFiles::default()
            };
            platform.write_files_to_clipboard(files.clone(), "the paths".into());
            let object = platform.clipboard_object().expect("put there");
            assert!(clipboard_holds(&object));
            assert_eq!(read_clipboard_files(), Some(files));
            let item = read_from_clipboard().expect("the clipboard holds them");
            assert_eq!(item.text().as_deref(), Some("the paths"));
            // The platform's read, a paste of text, takes their text alone.
            let item = platform
                .read_from_clipboard()
                .expect("the clipboard holds them");
            assert_eq!(item.text().as_deref(), Some("the paths"));
            let listed = item.entries().iter();
            let listed = listed.filter(|entry| matches!(entry, ClipboardEntry::ExternalPaths(_)));
            assert_eq!(listed.count(), 0, "{item:?}");
            assert!(clipboard_holds(&object));
            platform.clear_clipboard_files();
            assert!(!clipboard_holds(&object));
            assert_eq!(read_clipboard_files(), None);
        }
        messages_for(Duration::from_millis(100));
        assert!(!gone.get(), "emptied, not taken by another");

        let cut = ClipboardFiles {
            paths: paths.clone(),
            cut: true,
            ..ClipboardFiles::default()
        };
        // Another window writes the clipboard: said gone (the listener's
        // message handled), and what it wrote stays. So does gpui's text,
        // written with no window.
        platform.write_files_to_clipboard(cut.clone(), "the paths".into());
        {
            let _clip = ClipboardGuard::open_for(Some(another())).expect("the clipboard");
            unsafe { EmptyClipboard() }.expect("emptied");
            write_string(&ClipboardString::new("another's".into())).expect("written");
        }
        assert!(messages_until(|| gone.get()), "never said gone");
        let item = read_from_clipboard().expect("another's text stays");
        assert_eq!(item.text().as_deref(), Some("another's"));
        gone.set(false);
        platform.write_files_to_clipboard(cut.clone(), "the paths".into());
        write_to_clipboard(ClipboardItem::new_string("gpui's".into()));
        assert!(messages_until(|| gone.get()), "never said gone");

        // Cleared while another thread holds the clipboard open: tried
        // again once it lets go.
        gone.set(false);
        platform.write_files_to_clipboard(cut.clone(), "the paths".into());
        assert_eq!(read_clipboard_files(), Some(cut.clone()));
        let (opened, open) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let holder = std::thread::spawn(move || {
            unsafe { OpenClipboard(None) }.expect("held");
            opened.send(()).unwrap();
            let _ = released.recv();
            unsafe { CloseClipboard() }.expect("let go");
        });
        open.recv().unwrap();
        platform.clear_clipboard_files();
        release.send(()).unwrap();
        holder.join().unwrap();
        assert!(
            messages_until(|| read_clipboard_files().is_none()),
            "never emptied"
        );
        assert!(!gone.get(), "emptied, not taken by another");

        // Pasted as a move, as Explorer says it (another program's calls
        // come to this thread, OLE's): the cut is over, the clipboard
        // emptied of it. A paste said a copy is no news, nor one said of an
        // earlier write, nor one of files copied.
        platform.write_files_to_clipboard(cut.clone(), "the paths".into());
        let earlier = platform.clipboard_object().expect("put there");
        platform.write_files_to_clipboard(cut.clone(), "the paths".into());
        let object = platform.clipboard_object().expect("put there");
        say_effect(&object, *PASTE_SUCCEEDED, DROPEFFECT_COPY).expect("said");
        say_effect(&earlier, *PASTE_SUCCEEDED, DROPEFFECT_MOVE).expect("said");
        messages_for(Duration::from_millis(200));
        assert!(!gone.get(), "no move said of these");
        assert_eq!(read_clipboard_files(), Some(cut.clone()));
        say_effect(&object, *PERFORMED_DROP_EFFECT, DROPEFFECT_NONE).expect("said");
        say_effect(&object, *LOGICAL_PERFORMED_DROP_EFFECT, DROPEFFECT_MOVE).expect("said");
        say_effect(&object, *PASTE_SUCCEEDED, DROPEFFECT_MOVE).expect("said");
        assert!(messages_until(|| gone.get()), "the cut never ended");
        assert_eq!(read_clipboard_files(), None);
        assert!(to_remove.borrow().is_empty(), "moved by who pasted them");
        gone.set(false);

        // Pasted as a copy for this one to remove (delete-on-paste: a zip
        // folder's, a phone's): the files cut are asked to be removed, once
        // and before they are said gone, then the cut is over.
        platform.write_files_to_clipboard(cut.clone(), "the paths".into());
        let object = platform.clipboard_object().expect("put there");
        say_effect(&object, *PERFORMED_DROP_EFFECT, DROPEFFECT_MOVE).expect("said");
        say_effect(&object, *PASTE_SUCCEEDED, DROPEFFECT_MOVE).expect("said");
        assert!(messages_until(|| gone.get()), "the cut never ended");
        assert_eq!(read_clipboard_files(), None);
        assert_eq!(*to_remove.borrow(), [(cut.clone(), false)]);
        say_effect(&object, *PASTE_SUCCEEDED, DROPEFFECT_MOVE).expect("said");
        messages_for(Duration::from_millis(200));
        assert_eq!(to_remove.borrow().len(), 1, "asked once");
        to_remove.borrow_mut().clear();
        gone.set(false);
        let copied = ClipboardFiles {
            cut: false,
            ..cut.clone()
        };
        platform.write_files_to_clipboard(copied.clone(), "the paths".into());
        let object = platform.clipboard_object().expect("put there");
        say_effect(&object, *PERFORMED_DROP_EFFECT, DROPEFFECT_MOVE).expect("said");
        say_effect(&object, *PASTE_SUCCEEDED, DROPEFFECT_MOVE).expect("said");
        messages_for(Duration::from_millis(200));
        assert!(!gone.get(), "a copy pasted ends nothing");
        assert!(to_remove.borrow().is_empty(), "nothing copied is removed");
        assert_eq!(read_clipboard_files(), Some(copied.clone()));

        // This platform telling another application it moved the files it
        // cut, through OLE's clipboard, from a thread of its own: other
        // files are not told; those there are, where the clipboard's object
        // takes what is said to it. Wine's (`OleGetClipboard`'s) takes
        // nothing (`SetData` is not implemented there), so only Windows
        // tells the files' application: under Wine the answer is that.
        // Either way the cut is over: the clipboard is emptied of it, as
        // long as it holds those files, cut, and only then.
        assert_eq!(cut_pasted_elsewhere(&copied.paths), Ok(false));
        assert_eq!(read_clipboard_files(), Some(copied), "a copy stays");
        platform.write_files_to_clipboard(cut.clone(), "the paths".into());
        assert_eq!(
            cut_pasted_elsewhere(&[PathBuf::from(r"C:\data\another.txt")]),
            Ok(false)
        );
        messages_for(Duration::from_millis(200));
        assert!(!gone.get(), "other files pasted leave these");
        assert_eq!(read_clipboard_files(), Some(cut.clone()));
        let told = cut_pasted_elsewhere(&cut.paths);
        if under_wine() {
            assert_eq!(told.map_err(|e| e.code()), Err(E_NOTIMPL));
        } else {
            assert_eq!(told, Ok(true));
        }
        assert!(messages_until(|| gone.get()), "the cut never ended");
        assert_eq!(read_clipboard_files(), None);
        gone.set(false);

        // A list that names no file is none.
        {
            let _clip = ClipboardGuard::open().expect("the clipboard");
            unsafe { EmptyClipboard() }.expect("emptied");
            set_clipboard_bytes(&drop_files(&[]), CF_HDROP.0 as u32).expect("an empty list");
        }
        assert_eq!(read_clipboard_files(), None);

        // Many names are read back at once: `DragQueryFileW` for each one
        // took minutes for these, the clipboard held the while.
        let many: Vec<PathBuf> = (0..50_000)
            .map(|n| PathBuf::from(format!(r"C:\data\many\file {n}.txt")))
            .collect();
        let files = ClipboardFiles {
            paths: many,
            ..ClipboardFiles::default()
        };
        platform.write_files_to_clipboard(files.clone(), "many files".into());
        let asked = Instant::now();
        assert_eq!(read_clipboard_files(), Some(files.clone()));
        assert!(
            asked.elapsed() < Duration::from_secs(10),
            "read in {:?}",
            asked.elapsed()
        );
        // And by a read of every format the clipboard holds, as another
        // application's list is read on the window's thread.
        let asked = Instant::now();
        let item = read_from_clipboard().expect("the clipboard holds them");
        assert!(
            asked.elapsed() < Duration::from_secs(10),
            "read in {:?}",
            asked.elapsed()
        );
        let read = item.entries().iter().find_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(paths) => Some(paths.paths().to_vec()),
            _ => None,
        });
        assert_eq!(read, Some(files.paths));
        // A paste of text, the platform's read of its own files, makes no
        // path for any of them.
        let item = platform
            .read_from_clipboard()
            .expect("the clipboard holds them");
        assert_eq!(item.text().as_deref(), Some("many files"));
        assert_eq!(item.entries().len(), 1, "{:?}", item.entries().first());

        // Left on the clipboard as data of their own as the platform's loop
        // ends, whether or not the platform is dropped after.
        let files = ClipboardFiles {
            paths,
            ..ClipboardFiles::default()
        };
        platform.write_files_to_clipboard(files.clone(), "the paths".into());
        let object = platform.clipboard_object().expect("put there");
        platform.run(Box::new(|| unsafe {
            windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0)
        }));
        assert!(!clipboard_holds(&object), "still the platform's");
        assert!(platform.clipboard_object().is_none());
        assert_eq!(read_clipboard_files(), Some(files));
        drop(object);

        // A cut being emptied as the platform ends (cleared while another
        // held the clipboard, not tried again yet) is emptied, not left for
        // another application to paste again: here as it is dropped, where
        // no message is handed on first.
        platform.write_files_to_clipboard(cut.clone(), "the paths".into());
        let (opened, open) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let holder = std::thread::spawn(move || {
            unsafe { OpenClipboard(None) }.expect("held");
            opened.send(()).unwrap();
            let _ = released.recv();
            unsafe { CloseClipboard() }.expect("let go");
        });
        open.recv().unwrap();
        platform.clear_clipboard_files();
        release.send(()).unwrap();
        holder.join().unwrap();
        assert_eq!(read_clipboard_files(), Some(cut));
        drop(platform);
        assert_eq!(read_clipboard_files(), None);
        let _clip = ClipboardGuard::open().expect("the clipboard");
        unsafe { EmptyClipboard() }.expect("emptied");
    }

    /// A drag's files (`DragEnter`'s `CF_HDROP`) are read at once, whatever
    /// their names: `DragQueryFileW` for each of 50,000 took minutes, and a
    /// name no Unicode was left out.
    #[test]
    fn a_drop_of_many_files_is_read_at_once() {
        let mut odd: Vec<u16> = r"C:\data\odd ".encode_utf16().collect();
        odd.push(0xD800);
        let paths: Vec<PathBuf> = std::iter::once(PathBuf::from(OsString::from_wide(&odd)))
            .chain((0..50_000).map(|n| PathBuf::from(format!(r"C:\data\many\file {n}.txt"))))
            .collect();
        let bytes = drop_files(&paths);
        let global =
            unsafe { Owned::new(GlobalAlloc(GMEM_MOVEABLE, bytes.len()).expect("memory")) };
        unsafe {
            let at = GlobalLock(*global);
            assert!(!at.is_null());
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), at.cast::<u8>(), bytes.len());
            let _ = GlobalUnlock(*global);
        }
        let asked = Instant::now();
        assert_eq!(drop_paths(*global), paths);
        assert!(
            asked.elapsed() < Duration::from_secs(10),
            "read in {:?}",
            asked.elapsed()
        );
    }

    /// SKWIR: files dragged out of a window (0102) are offered as Explorer
    /// offers them: their list, whatever their names, and their paths as
    /// text, one a line.
    #[test]
    fn clipboard_files_dragged_out_are_offered_as_a_list_and_as_text() {
        let mut odd: Vec<u16> = r"C:\data\odd ".encode_utf16().collect();
        odd.push(0xD800);
        let paths = vec![
            PathBuf::from("C:\\l’été"),
            PathBuf::from(OsString::from_wide(&odd)),
        ];
        let object = drag_files_object(&paths, HWND::default());
        let list = data_of(&object, CF_HDROP.0 as u32).expect("a list of files");
        assert_eq!(paths_in(&list), paths);
        let text = data_of(&object, CF_UNICODETEXT.0 as u32).expect("text");
        let units: Vec<u16> = text
            .chunks_exact(2)
            .map(|pair| u16::from_ne_bytes([pair[0], pair[1]]))
            .collect();
        let mut said: Vec<u16> = "C:\\l’été\r\n".encode_utf16().collect();
        said.extend(&odd);
        said.push(0);
        assert_eq!(units, said);
        assert!(data_of(&object, *PREFERRED_DROP_EFFECT).is_none());
    }

    /// A `DROPFILES` block in UTF-16 or in the system's code page, each name
    /// whole, nothing read past where the block ends.
    #[test]
    fn a_list_of_files_is_read_whatever_its_form() {
        let wide = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        // Latin-1 for the system's code page, as a test can say it.
        let latin =
            |name: &[u8]| -> Vec<u16> { name.iter().map(|byte| u16::from(*byte)).collect() };
        let paths = [PathBuf::from(r"C:\a b.txt"), PathBuf::from("C:\\l’été")];
        let block = drop_files(&paths);
        assert_eq!(
            drop_file_names(&block, latin),
            vec![wide(r"C:\a b.txt"), wide("C:\\l’été")]
        );
        // An old program's list, in the system's code page (fWide false).
        let mut ansi = Vec::new();
        for value in [20u32, 0, 0, 0, 0] {
            ansi.extend_from_slice(&value.to_ne_bytes());
        }
        ansi.extend_from_slice(b"C:\\caf\xe9\0D:\\x\0\0");
        assert_eq!(
            drop_file_names(&ansi, latin),
            vec![wide("C:\\café"), wide(r"D:\x")]
        );
        // A name the block ends within is left out; what follows the list's
        // end is no name.
        assert_eq!(
            drop_file_names(&block[..block.len() - 4], latin),
            vec![wide(r"C:\a b.txt")]
        );
        let mut padded = block.clone();
        padded.extend_from_slice(&[0x41, 0, 0, 0]);
        assert_eq!(drop_file_names(&padded, latin).len(), 2);
        // A header cut short, a list said to start past the block, a list
        // with no name: none.
        assert!(drop_file_names(&block[..12], latin).is_empty());
        let mut far = block;
        far[..4].copy_from_slice(&1000u32.to_ne_bytes());
        assert!(drop_file_names(&far, latin).is_empty());
        assert!(drop_file_names(&drop_files(&[]), latin).is_empty());
    }
}
