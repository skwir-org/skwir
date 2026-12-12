use std::{borrow::Cow, sync::LazyLock};

use anyhow::Result;
use collections::FxHashMap;
use itertools::Itertools;
use windows::Win32::{
    Foundation::{HANDLE, HGLOBAL, HWND},
    System::{
        DataExchange::{
            CloseClipboard, CountClipboardFormats, EmptyClipboard, EnumClipboardFormats,
            GetClipboardData, GetClipboardFormatNameW, GetClipboardOwner, OpenClipboard,
            RegisterClipboardFormatW, SetClipboardData,
        },
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT},
    },
};
use windows::core::{Owned, PCWSTR};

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
const DROPEFFECT_COPY: u32 = 1;
const DROPEFFECT_MOVE: u32 = 2;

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

pub(crate) fn read_from_clipboard() -> Option<ClipboardItem> {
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
        } else if !have_files && format == CF_HDROP.0 as u32 {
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

/// Puts `files` on the clipboard as Explorer does: their paths (`CF_HDROP`),
/// what a paste does to them ("Preferred DropEffect", a move for a cut),
/// and `text` for the applications that take text. The clipboard is opened
/// for `owner`, which owns it once emptied: it holds them while `owner` does
/// ([`clipboard_owned_by`]). Returns whether they were put there.
pub(crate) fn write_clipboard_files(files: &ClipboardFiles, text: String, owner: HWND) -> bool {
    let Some(_clip) = ClipboardGuard::open_for(Some(owner)) else {
        return false;
    };
    let result: Result<()> = (|| {
        unsafe { EmptyClipboard()? };
        set_clipboard_bytes(&drop_files(&files.paths), CF_HDROP.0 as u32)?;
        let effect = if files.cut {
            DROPEFFECT_MOVE
        } else {
            DROPEFFECT_COPY
        };
        set_clipboard_bytes(&effect.to_ne_bytes(), *PREFERRED_DROP_EFFECT)?;
        write_string(&ClipboardString::new(text))
    })();
    if let Err(e) = result {
        log::error!("Failed to write files to clipboard: {e}");
        return false;
    }
    true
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
        let _clip = ClipboardGuard::open()?;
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

/// Whether `owner` owns the clipboard: what it put there is there still.
/// Whoever empties the clipboard owns it from then on (`EmptyClipboard`),
/// the window it was opened for or none, so another application's write,
/// or this one's without a window (gpui's text), takes it from `owner`.
/// The owner is set while the clipboard is held, where its sequence number
/// is not: read once it is closed, the number could be another
/// application's already, and whether it moves as each change is made or
/// as the clipboard is closed (as Wine moves it) is not said.
pub(crate) fn clipboard_owned_by(owner: HWND) -> bool {
    unsafe { GetClipboardOwner() }.is_ok_and(|now| now == owner)
}

/// Empties the clipboard while `owner` owns it: what another application
/// put there since stays. False where the clipboard could not be opened
/// (another program, or this one's reading on another thread, holding it),
/// to be tried again: said by the answer, not logged at each try.
pub(crate) fn empty_clipboard_files_of(owner: HWND) -> bool {
    if unsafe { OpenClipboard(Some(owner)) }.is_err() {
        return false;
    }
    let _clip = ClipboardGuard;
    if clipboard_owned_by(owner)
        && let Err(e) = unsafe { EmptyClipboard() }
    {
        log::error!("Failed to empty clipboard: {e}");
    }
    true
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
    use std::cell::Cell;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt as _;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::sync::{Mutex, MutexGuard, PoisonError};
    use std::time::{Duration, Instant};

    use gpui::Platform as _;

    use super::*;

    /// The clipboard is the system's: the tests that use it take turns, or
    /// they would take it from each other.
    static CLIPBOARD: Mutex<()> = Mutex::new(());

    fn clipboard() -> MutexGuard<'static, ()> {
        CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// This thread's messages handed on (the platform window's among them)
    /// until `done`, for five seconds at most; whether it was.
    fn messages_until(done: impl Fn() -> bool) -> bool {
        use windows::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done() {
            if Instant::now() >= deadline {
                return false;
            }
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }

    /// A window of the test's own to own the clipboard, as the platform's
    /// does: a message-only one.
    fn owner() -> HWND {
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

    #[test]
    fn clipboard_files_come_back_as_they_were_put_there() {
        let _clipboard = clipboard();
        let owner = owner();
        // A name Windows keeps that is no Unicode: an unpaired surrogate.
        let mut odd: Vec<u16> = r"C:\data\odd ".encode_utf16().collect();
        odd.push(0xD800);
        let paths = vec![
            PathBuf::from(r"C:\data\a b.txt"),
            PathBuf::from("C:\\data\\l’été ✓"),
            PathBuf::from(OsString::from_wide(&odd)),
        ];
        for cut in [false, true] {
            let files = ClipboardFiles {
                paths: paths.clone(),
                cut,
                ..ClipboardFiles::default()
            };
            assert!(write_clipboard_files(&files, "the paths".into(), owner));
            assert!(clipboard_owned_by(owner));
            assert_eq!(read_clipboard_files(), Some(files));
            let item = read_from_clipboard().expect("the clipboard holds them");
            assert_eq!(item.text().as_deref(), Some("the paths"));
            // Read, it is still the owner's, and emptied as its.
            assert!(clipboard_owned_by(owner));
            empty_clipboard_files_of(owner);
            assert_eq!(read_clipboard_files(), None);
        }

        // Another application's write (here gpui's text, put there with no
        // window) takes the clipboard from the owner: what it put there
        // stays.
        let files = ClipboardFiles {
            paths,
            ..ClipboardFiles::default()
        };
        assert!(write_clipboard_files(&files, "the paths".into(), owner));
        write_to_clipboard(ClipboardItem::new_string("another's".into()));
        assert!(!clipboard_owned_by(owner));
        empty_clipboard_files_of(owner);
        let item = read_from_clipboard().expect("another's text stays");
        assert_eq!(item.text().as_deref(), Some("another's"));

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
        assert!(write_clipboard_files(&files, String::new(), owner));
        let asked = Instant::now();
        assert_eq!(read_clipboard_files(), Some(files.clone()));
        assert!(
            asked.elapsed() < Duration::from_secs(10),
            "read in {:?}",
            asked.elapsed()
        );
        // And by a text paste, which reads every format the clipboard
        // holds, on the window's thread.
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
        assert!(empty_clipboard_files_of(owner));
        assert_eq!(read_clipboard_files(), None);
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

    /// The platform's own: its files are said gone once another window
    /// writes the clipboard (the listener's message handled); and emptied
    /// once the clipboard, held open by another when asked, is let go.
    #[test]
    fn clipboard_files_are_said_gone_and_emptied_as_the_platform_hears() {
        let _clipboard = clipboard();
        let platform = crate::WindowsPlatform::new(true).expect("a platform");
        let gone = Rc::new(Cell::new(false));
        platform.on_clipboard_files_gone(Box::new({
            let gone = gone.clone();
            move || gone.set(true)
        }));
        let files = ClipboardFiles {
            paths: vec![PathBuf::from(r"C:\data\l’été ☂.txt")],
            cut: true,
            ..ClipboardFiles::default()
        };

        // Another window writes the clipboard: said gone.
        platform.write_files_to_clipboard(files.clone(), "the paths".into());
        assert!(messages_until(|| read_clipboard_files().is_some()));
        let other = owner();
        {
            let _clip = ClipboardGuard::open_for(Some(other)).expect("the clipboard");
            unsafe { EmptyClipboard() }.expect("emptied");
            write_string(&ClipboardString::new("another's".into())).expect("written");
        }
        assert!(messages_until(|| gone.get()), "never said gone");
        let item = read_from_clipboard().expect("another's text stays");
        assert_eq!(item.text().as_deref(), Some("another's"));

        // Cleared while another thread holds the clipboard open: tried
        // again once it lets go.
        gone.set(false);
        platform.write_files_to_clipboard(files.clone(), "the paths".into());
        assert_eq!(read_clipboard_files(), Some(files));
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
