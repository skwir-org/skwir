//! SKWIR: Windows' virtual files dropped on a window (0093).
//!
//! A drag may offer files that exist nowhere yet: their descriptions, a
//! file group descriptor (`CFSTR_FILEDESCRIPTORW`), and, asked for one by
//! one, their contents (`CFSTR_FILECONTENTS`: a stream, a block of memory or
//! a compound file). Outlook's attachments, the files of a zip folder
//! Explorer shows, an archive manager's and a browser's are dragged so.
//!
//! The descriptions are read as the drag enters ([`Offer::read`]). The files
//! are written where the drop is taken, by a thread of its own that the
//! data object is marshaled to ([`Transfer::begin`]), so the window's thread
//! never waits for them. Where the source extracts asynchronously
//! (`IDataObjectAsyncCapability`), it is told the transfer started before
//! the drop returns and ended once it has, and does not wait either; where
//! it does not, its drag ends with the drop and it answers the thread while
//! the files are written.
//!
//! A descriptor's name is the source's word: one that would leave the folder
//! dropped on (absolute, a drive's, a server's, `..`, a device) is refused,
//! and nothing is written in place of anything: the names at the top are
//! the application's (`NameFor`), and below them everything is new.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io::{self, Write as _},
    os::windows::{
        ffi::{OsStrExt as _, OsStringExt as _},
        fs::OpenOptionsExt as _,
    },
    path::{Path, PathBuf},
    rc::Rc,
    sync::LazyLock,
    time::{Duration, SystemTime},
};

use anyhow::{Context as _, Result, anyhow, bail};
use futures::channel::oneshot;
use gpui::{ForegroundExecutor, NameFor, PlatformPromise, PromiseWritten, SharedString, Task};
use gpui_util::ResultExt as _;
use windows::{
    Win32::{
        Foundation::{E_FAIL, FILETIME, HGLOBAL, S_OK, STG_E_FILEALREADYEXISTS},
        Storage::FileSystem::{
            FILE_ATTRIBUTE_DIRECTORY, FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_ATTRIBUTES,
        },
        System::{
            Com::{
                COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, DATADIR_GET,
                DVASPECT_CONTENT, FORMATETC, IDataObject, STGC_DEFAULT, STGM, STGM_FAILIFTHERE,
                STGM_READWRITE, STGM_SHARE_EXCLUSIVE, STGMEDIUM, StructuredStorage::*, TYMED,
                TYMED_HGLOBAL, TYMED_ISTORAGE, TYMED_ISTREAM,
            },
            DataExchange::RegisterClipboardFormatW,
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::{DROPEFFECT_COPY, DROPEFFECT_NONE, ReleaseStgMedium},
        },
        UI::Shell::{
            CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORW, FD_ATTRIBUTES, FD_FILESIZE, FD_FLAGS,
            FD_WRITESTIME, FILEDESCRIPTORW, IDataObjectAsyncCapability,
        },
    },
    core::{AgileReference, Interface as _, PCWSTR},
};

/// What is read or written at a time.
const CHUNK: usize = 256 * 1024;

static DESCRIPTORS: LazyLock<u16> = LazyLock::new(|| registered(CFSTR_FILEDESCRIPTORW));
static CONTENTS: LazyLock<u16> = LazyLock::new(|| registered(CFSTR_FILECONTENTS));

fn registered(name: PCWSTR) -> u16 {
    // A registered format is between 0xC000 and 0xFFFF; 0 where it could not
    // be registered, which no source offers.
    unsafe { RegisterClipboardFormatW(name) as u16 }
}

/// Every medium the contents of a file may come in.
fn every_medium() -> TYMED {
    TYMED(TYMED_ISTREAM.0 | TYMED_HGLOBAL.0 | TYMED_ISTORAGE.0)
}

/// The files a drag offers to write, as its descriptors say them.
pub(crate) struct Offer {
    items: Vec<Item>,
}

/// A file or a folder a drag offers.
struct Item {
    /// Its name as the descriptor gives it, for what is said of it.
    name: String,
    /// The names it goes under below the folder it is dropped in, each
    /// checked, or why it may go nowhere.
    place: std::result::Result<Vec<OsString>, &'static str>,
    folder: bool,
    size: Option<u64>,
    written: Option<SystemTime>,
}

impl Offer {
    /// What `data` offers to write: none where it offers no descriptors, no
    /// contents for its files, or nothing that may be written in a folder.
    pub(crate) fn read(data: &IDataObject) -> Option<Self> {
        let medium = get(data, *DESCRIPTORS, -1, TYMED_HGLOBAL).ok()?;
        if medium.tymed() != TYMED_HGLOBAL {
            return None;
        }
        let items = descriptors(
            Locked::new(unsafe { medium.0.u.hGlobal })
                .log_err()?
                .bytes(),
        );
        if !items.iter().any(|item| item.place.is_ok()) {
            return None;
        }
        // A drag of folders alone has no contents to give.
        if !items.iter().all(|item| item.folder) && !offers(data, *CONTENTS) {
            return None;
        }
        Some(Self { items })
    }

    /// The names at the top of what is offered, once each.
    fn names(&self) -> Vec<SharedString> {
        let mut seen = HashSet::new();
        self.items
            .iter()
            .filter_map(|item| item.place.as_ref().ok())
            .map(|place| &place[0])
            .filter(|top| seen.insert(folded(top)))
            .map(|top| SharedString::from(top.to_string_lossy().into_owned()))
            .collect()
    }
}

/// A name as Windows compares names, near enough: case folded.
fn folded(name: &OsStr) -> String {
    name.to_string_lossy().to_lowercase()
}

/// The items a file group descriptor lists.
fn descriptors(bytes: &[u8]) -> Vec<Item> {
    let Some(count) = bytes
        .first_chunk::<4>()
        .map(|count| u32::from_ne_bytes(*count))
    else {
        return Vec::new();
    };
    bytes[4..]
        .chunks_exact(size_of::<FILEDESCRIPTORW>())
        .take(count as usize)
        .map(|raw| {
            // SAFETY: the chunk is as long as a descriptor, which is plain
            // data, packed, and read unaligned.
            let descriptor = unsafe { raw.as_ptr().cast::<FILEDESCRIPTORW>().read_unaligned() };
            Item::of(&descriptor)
        })
        .collect()
}

impl Item {
    fn of(descriptor: &FILEDESCRIPTORW) -> Self {
        let flags = descriptor.dwFlags;
        let has = |flag: FD_FLAGS| flags & flag.0 as u32 != 0;
        let raw = descriptor.cFileName;
        let name = &raw[..raw.iter().position(|&unit| unit == 0).unwrap_or(raw.len())];
        let attributes = descriptor.dwFileAttributes;
        Self {
            name: String::from_utf16_lossy(name),
            place: place(name),
            folder: has(FD_ATTRIBUTES) && attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0,
            size: has(FD_FILESIZE).then(|| {
                (u64::from(descriptor.nFileSizeHigh) << 32) | u64::from(descriptor.nFileSizeLow)
            }),
            written: if has(FD_WRITESTIME) {
                system_time(descriptor.ftLastWriteTime)
            } else {
                None
            },
        }
    }
}

const BACKSLASH: u16 = b'\\' as u16;
const SLASH: u16 = b'/' as u16;
const COLON: u16 = b':' as u16;
const DOT: u16 = b'.' as u16;
const SPACE: u16 = b' ' as u16;

/// The names a descriptor's name goes under, below the folder it is dropped
/// in, or why it may go nowhere: nothing it says may lead out of the folder.
fn place(name: &[u16]) -> std::result::Result<Vec<OsString>, &'static str> {
    if matches!(name.first(), Some(&(BACKSLASH | SLASH))) {
        return Err("it is a path from the root of a drive or from a server");
    }
    if name.get(1) == Some(&COLON) {
        return Err("it names a drive");
    }
    let mut components = Vec::new();
    for raw in name.split(|&unit| unit == BACKSLASH || unit == SLASH) {
        if raw.is_empty() {
            continue;
        }
        // Windows takes the dots and spaces that end a name off it, so
        // `.. ` and `...` are `..` to it.
        let end = raw
            .iter()
            .rposition(|&unit| unit != DOT && unit != SPACE)
            .map_or(0, |last| last + 1);
        let component = &raw[..end];
        if component.is_empty() {
            return Err("a part of it is dots or spaces alone");
        }
        if component
            .iter()
            .any(|&unit| unit < 0x20 || br#"<>:"|?*"#.iter().any(|&c| unit == u16::from(c)))
        {
            return Err("it holds a character Windows allows in no name");
        }
        if is_device(component) {
            return Err("it is the name of a device");
        }
        components.push(OsString::from_wide(component));
    }
    if components.is_empty() {
        return Err("it is empty");
    }
    Ok(components)
}

/// Whether Windows takes a name for a device (`NUL`, `CON.txt`, `COM1`),
/// whatever folder it is in.
fn is_device(component: &[u16]) -> bool {
    let stem = component
        .split(|&unit| unit == DOT)
        .next()
        .unwrap_or_default();
    let stem = String::from_utf16_lossy(stem)
        .trim_end_matches(' ')
        .to_uppercase();
    match stem.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" => true,
        _ => {
            let mut chars = stem.chars();
            let port = chars.by_ref().take(3).collect::<String>();
            (port == "COM" || port == "LPT")
                && matches!(
                    (chars.next(), chars.next()),
                    (Some('0'..='9' | '¹' | '²' | '³'), None)
                )
        }
    }
}

/// A `FILETIME` as a time, none where it is unset.
fn system_time(time: FILETIME) -> Option<SystemTime> {
    // A FILETIME counts tenths of microseconds from 1601; the Unix epoch is
    // 11,644,473,600 seconds later.
    const UNIX_EPOCH: u64 = 116_444_736_000_000_000;
    let ticks = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    let span = |ticks: u64| Duration::new(ticks / 10_000_000, (ticks % 10_000_000) as u32 * 100);
    match ticks {
        0 => None,
        ticks if ticks >= UNIX_EPOCH => {
            SystemTime::UNIX_EPOCH.checked_add(span(ticks - UNIX_EPOCH))
        }
        ticks => SystemTime::UNIX_EPOCH.checked_sub(span(UNIX_EPOCH - ticks)),
    }
}

/// Whether `data` offers `format` at all.
fn offers(data: &IDataObject, format: u16) -> bool {
    for index in [0, -1] {
        if unsafe { data.QueryGetData(&format_etc(format, index, every_medium())) } == S_OK {
            return true;
        }
    }
    // Some sources answer no question of the contents but list them.
    let Ok(formats) = (unsafe { data.EnumFormatEtc(DATADIR_GET.0 as u32) }) else {
        return false;
    };
    for _ in 0..256 {
        let mut each = [FORMATETC::default()];
        let mut fetched = 0;
        if unsafe { formats.Next(&mut each, Some(&raw mut fetched)) } != S_OK || fetched == 0 {
            return false;
        }
        if !each[0].ptd.is_null() {
            unsafe { CoTaskMemFree(Some(each[0].ptd as *const _)) };
        }
        if each[0].cfFormat == format {
            return true;
        }
    }
    false
}

fn format_etc(format: u16, index: i32, tymed: TYMED) -> FORMATETC {
    FORMATETC {
        cfFormat: format,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: index,
        tymed: tymed.0 as u32,
    }
}

fn get(data: &IDataObject, format: u16, index: i32, tymed: TYMED) -> windows::core::Result<Medium> {
    unsafe { data.GetData(&format_etc(format, index, tymed)) }.map(Medium)
}

/// A medium the source handed over, released when dropped.
struct Medium(STGMEDIUM);

impl Medium {
    fn tymed(&self) -> TYMED {
        TYMED(self.0.tymed as i32)
    }
}

impl Drop for Medium {
    fn drop(&mut self) {
        unsafe { ReleaseStgMedium(&mut self.0) };
    }
}

/// A block of global memory, locked while this lives.
struct Locked {
    global: HGLOBAL,
    bytes: *const u8,
    len: usize,
}

impl Locked {
    fn new(global: HGLOBAL) -> Result<Self> {
        let len = unsafe { GlobalSize(global) };
        let bytes = unsafe { GlobalLock(global) }.cast::<u8>().cast_const();
        anyhow::ensure!(!bytes.is_null(), "the memory given could not be read");
        Ok(Self { global, bytes, len })
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: the block is locked, `len` bytes long, while `self` lives.
        unsafe { std::slice::from_raw_parts(self.bytes, self.len) }
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        // It fails, saying nothing, once the block is unlocked: as it is.
        let _ = unsafe { GlobalUnlock(self.global) };
    }
}

/// The files a drag offers, the platform's side of [`gpui::PromisedFiles`].
pub(crate) struct WindowsPromise {
    transfer: Transfer,
    executor: ForegroundExecutor,
}

impl WindowsPromise {
    pub(crate) fn new(data: IDataObject, offer: Offer, executor: ForegroundExecutor) -> Rc<Self> {
        Rc::new(Self {
            transfer: Transfer::new(data, offer),
            executor,
        })
    }

    pub(crate) fn transfer(&self) -> &Transfer {
        &self.transfer
    }
}

impl PlatformPromise for WindowsPromise {
    fn write_into(&self, folder: PathBuf, name_for: NameFor) -> Task<PromiseWritten> {
        match self.transfer.begin(folder, name_for) {
            Ok(written) => self.executor.spawn(async move {
                written.await.unwrap_or_else(|_| {
                    PromiseWritten::failed(anyhow!("the thread writing the dropped files ended"))
                })
            }),
            Err(error) => Task::ready(PromiseWritten::failed(error)),
        }
    }
}

/// The data object of a drag that offers files, and what it offers, until
/// they are asked for once or the drag ends.
pub(crate) struct Transfer {
    names: Vec<SharedString>,
    held: RefCell<Option<(IDataObject, Offer)>>,
    began: Cell<bool>,
}

impl Transfer {
    pub(crate) fn new(data: IDataObject, offer: Offer) -> Self {
        Self {
            names: offer.names(),
            held: RefCell::new(Some((data, offer))),
            began: Cell::new(false),
        }
    }

    /// The names at the top of what is offered.
    pub(crate) fn names(&self) -> Vec<SharedString> {
        self.names.clone()
    }

    /// The data object the drop hands over, in place of the one the drag
    /// entered with.
    pub(crate) fn dropped(&self, data: &IDataObject) {
        if let Some((held, _)) = self.held.borrow_mut().as_mut() {
            *held = data.clone();
        }
    }

    /// Whether the files are being written.
    pub(crate) fn began(&self) -> bool {
        self.began.get()
    }

    /// Lets go of the data object where the files were not asked for: the
    /// drag left, or the drop was not taken.
    pub(crate) fn end(&self) {
        self.held.take();
    }

    /// Has the files written into `folder` on a thread of their own: what
    /// it wrote at the top, and why the rest was not, once done. Once only,
    /// and only while the drag is held: why not, otherwise.
    pub(crate) fn begin(
        &self,
        folder: PathBuf,
        name_for: NameFor,
    ) -> Result<oneshot::Receiver<PromiseWritten>> {
        let Some((data, offer)) = self.held.take() else {
            bail!("the dropped files are asked for once, while the drop is under way");
        };
        // A source that extracts asynchronously is told so before the drop
        // returns, and does not wait for the files.
        let capability = data
            .cast::<IDataObjectAsyncCapability>()
            .ok()
            .filter(|capability| {
                unsafe { capability.GetAsyncMode() }.is_ok_and(|mode| mode.as_bool())
            });
        let asynchronous = capability.as_ref().is_some_and(|capability| {
            unsafe { capability.StartOperation(None) }
                .context("the source of the dropped files did not start an asynchronous transfer")
                .log_err()
                .is_some()
        });
        let failed = |error: anyhow::Error| {
            if let Some(capability) = capability.as_ref().filter(|_| asynchronous) {
                unsafe { capability.EndOperation(E_FAIL, None, DROPEFFECT_NONE.0) }.log_err();
            }
            Err(error)
        };
        let reference = match AgileReference::new(&data) {
            Ok(reference) => reference,
            Err(error) => {
                return failed(anyhow!(error).context(
                    "the source of the dropped files cannot be reached from another thread",
                ));
            }
        };
        let (sender, receiver) = oneshot::channel();
        let spawned = std::thread::Builder::new()
            .name("gpui dropped files".into())
            .spawn(move || {
                let written =
                    write_on_this_thread(reference, offer, folder, name_for, asynchronous);
                sender.send(written).ok();
            });
        if let Err(error) = spawned {
            return failed(anyhow!(error).context("no thread could write the dropped files"));
        }
        self.began.set(true);
        Ok(receiver)
    }
}

/// This thread in COM's multithreaded apartment while it lives.
struct Apartment;

impl Apartment {
    fn multithreaded() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .context("the thread writing the dropped files could not use COM")?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn write_on_this_thread(
    data: AgileReference<IDataObject>,
    offer: Offer,
    folder: PathBuf,
    name_for: NameFor,
    asynchronous: bool,
) -> PromiseWritten {
    let _apartment = match Apartment::multithreaded() {
        Ok(apartment) => apartment,
        Err(error) => return PromiseWritten::failed(error),
    };
    // Everything of COM's is let go of before the apartment.
    write_in_apartment(data, offer, &folder, &name_for, asynchronous)
}

fn write_in_apartment(
    data: AgileReference<IDataObject>,
    offer: Offer,
    folder: &Path,
    name_for: &NameFor,
    asynchronous: bool,
) -> PromiseWritten {
    let data =
        match data.resolve() {
            Ok(data) => data,
            Err(error) => {
                return PromiseWritten::failed(anyhow!(error).context(
                    "the source of the dropped files cannot be reached from another thread",
                ));
            }
        };
    let written = Writer::new(&data, folder, name_for).write(&offer.items);
    if asynchronous {
        // What the source is told is no failure of the files: logged.
        let (result, effect) = if written.written.is_empty() {
            (E_FAIL, DROPEFFECT_NONE)
        } else {
            (S_OK, DROPEFFECT_COPY)
        };
        data.cast::<IDataObjectAsyncCapability>()
            .and_then(|capability| unsafe { capability.EndOperation(result, None, effect.0) })
            .context("the source of the dropped files was not told the transfer ended")
            .log_err();
    }
    written
}

/// What the files are written into, and what was written.
struct Writer<'a> {
    data: &'a IDataObject,
    folder: &'a Path,
    name_for: &'a NameFor,
    /// The folders made at the top, by their names folded.
    tops: HashMap<String, PathBuf>,
    /// What was made at the top, in the order of the descriptors.
    written: Vec<PathBuf>,
    /// Why what was not written was not, and what else failed.
    failed: Vec<anyhow::Error>,
    /// The folders whose time is set once what they hold is written.
    times: Vec<(PathBuf, SystemTime)>,
}

/// A file being written.
enum Target {
    File(File),
    Storage(IStorage),
}

impl<'a> Writer<'a> {
    fn new(data: &'a IDataObject, folder: &'a Path, name_for: &'a NameFor) -> Self {
        Self {
            data,
            folder,
            name_for,
            tops: HashMap::new(),
            written: Vec::new(),
            failed: Vec::new(),
            times: Vec::new(),
        }
    }

    /// What was written at the top, and why the rest was not.
    fn write(mut self, items: &[Item]) -> PromiseWritten {
        for (index, item) in items.iter().enumerate() {
            if let Err(error) = self.write_item(index, item) {
                self.failed.push(error);
            }
        }
        for (folder, time) in std::mem::take(&mut self.times).into_iter().rev() {
            if let Err(error) = set_written(&folder, time) {
                self.failed.push(anyhow!(error).context(format!(
                    "{} was written, but not the time its source gives it",
                    folder.display()
                )));
            }
        }
        PromiseWritten {
            written: self.written,
            failed: self.failed,
        }
    }

    fn write_item(&mut self, index: usize, item: &Item) -> Result<()> {
        let place = item
            .place
            .as_ref()
            .map_err(|why| anyhow!("{:?} was not written: {why}", item.name))?;
        let (top, below) = place.split_first().context("a place has a name")?;
        if item.folder {
            let mut path = self.top(top)?;
            if !below.is_empty() {
                path.extend(below);
                fs::create_dir_all(&path)
                    .with_context(|| format!("{} could not be made", path.display()))?;
            }
            if let Some(time) = item.written {
                self.times.push((path, time));
            }
            return Ok(());
        }
        // Asked for first, so nothing is made where the source gives nothing.
        let medium = contents(self.data, index).with_context(|| {
            format!(
                "{:?} could not be read from the program it was dragged from",
                item.name
            )
        })?;
        let path = match below.split_last() {
            None => {
                let (path, target) = self.claim(top, |path| create(path, &medium))?;
                fill(target, &path, &medium, item, &mut self.failed)?;
                self.written.push(path.clone());
                path
            }
            Some((name, middle)) => {
                let mut folder = self.top(top)?;
                folder.extend(middle);
                fs::create_dir_all(&folder)
                    .with_context(|| format!("{} could not be made", folder.display()))?;
                let path = folder.join(name);
                let target = create(&path, &medium)
                    .with_context(|| format!("{} could not be made", path.display()))?;
                fill(target, &path, &medium, item, &mut self.failed)?;
                path
            }
        };
        if let Some(time) = item.written {
            set_written(&path, time).with_context(|| {
                format!(
                    "{} was written, but not the time its source gives it",
                    path.display()
                )
            })?;
        }
        Ok(())
    }

    /// The folder made at the top under `name`, made at the first ask.
    fn top(&mut self, name: &OsStr) -> Result<PathBuf> {
        let key = folded(name);
        if let Some(path) = self.tops.get(&key) {
            return Ok(path.clone());
        }
        let (path, ()) = self.claim(name, |path| fs::create_dir(path))?;
        self.tops.insert(key, path.clone());
        self.written.push(path.clone());
        Ok(path)
    }

    /// Makes what goes at the top under `name`, where the application says:
    /// asked again where another took the name since.
    fn claim<T>(
        &self,
        name: &OsStr,
        mut make: impl FnMut(&Path) -> io::Result<T>,
    ) -> Result<(PathBuf, T)> {
        for _ in 0..8 {
            let path = (self.name_for)(self.folder, name);
            match make(&path) {
                Ok(made) => return Ok((path, made)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => {
                    return Err(error)
                        .with_context(|| format!("{} could not be made", path.display()));
                }
            }
        }
        bail!(
            "no free name was found for {:?} in {}",
            name,
            self.folder.display()
        )
    }
}

/// The contents of the `index`th file, in the medium the source chooses.
fn contents(data: &IDataObject, index: usize) -> Result<Medium> {
    let index = i32::try_from(index)?;
    let mut last = None;
    // Some sources give one medium only when it alone is asked for.
    for tymed in [every_medium(), TYMED_ISTREAM, TYMED_HGLOBAL, TYMED_ISTORAGE] {
        match get(data, *CONTENTS, index, tymed) {
            Ok(medium)
                if [TYMED_ISTREAM, TYMED_HGLOBAL, TYMED_ISTORAGE].contains(&medium.tymed()) =>
            {
                return Ok(medium);
            }
            Ok(medium) => last = Some(anyhow!("its contents came as medium {}", medium.0.tymed)),
            Err(error) => last = Some(anyhow!(error)),
        }
    }
    Err(last.unwrap_or_else(|| anyhow!("its contents are not given")))
}

/// Makes a new file at `path` for what comes in `medium`, never in place of
/// another.
fn create(path: &Path, medium: &Medium) -> io::Result<Target> {
    if medium.tymed() != TYMED_ISTORAGE {
        return OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map(Target::File);
    }
    let wide = path
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect::<Vec<_>>();
    let mode = STGM(STGM_FAILIFTHERE.0 | STGM_READWRITE.0 | STGM_SHARE_EXCLUSIVE.0);
    match unsafe { StgCreateDocfile(PCWSTR(wide.as_ptr()), mode, None) } {
        Ok(storage) => Ok(Target::Storage(storage)),
        Err(error) if error.code() == STG_E_FILEALREADYEXISTS => {
            Err(io::ErrorKind::AlreadyExists.into())
        }
        Err(error) => Err(io::Error::other(error)),
    }
}

/// Writes what comes in `medium` into the file made at `path`, which is
/// removed where it fails (a failure of its own where it cannot be).
fn fill(
    target: Target,
    path: &Path,
    medium: &Medium,
    item: &Item,
    failed: &mut Vec<anyhow::Error>,
) -> Result<()> {
    let filled = match target {
        Target::File(mut file) => copy(&mut file, medium, item.size),
        Target::Storage(storage) => copy_storage(&storage, medium),
    };
    // The file is closed: whatever its target, it went with the match.
    filled.map_err(|error| {
        if let Err(left) = fs::remove_file(path) {
            failed.push(anyhow!(left).context(format!("{} was left half written", path.display())));
        }
        error.context(format!("{:?} was not written", item.name))
    })
}

fn copy(file: &mut File, medium: &Medium, size: Option<u64>) -> Result<()> {
    match medium.tymed() {
        TYMED_ISTREAM => {
            let stream = unsafe { (*medium.0.u.pstm).as_ref() }.context("no stream was given")?;
            let mut chunk = vec![0u8; CHUNK];
            loop {
                let mut read = 0u32;
                unsafe {
                    stream.Read(chunk.as_mut_ptr().cast(), CHUNK as u32, Some(&raw mut read))
                }
                .ok()
                .context("the stream given could not be read")?;
                if read == 0 {
                    break;
                }
                file.write_all(&chunk[..(read as usize).min(CHUNK)])?;
            }
        }
        TYMED_HGLOBAL => {
            let locked = Locked::new(unsafe { medium.0.u.hGlobal })?;
            let bytes = locked.bytes();
            // The block may be larger than the file it holds.
            let len = size.map_or(bytes.len(), |size| {
                bytes.len().min(usize::try_from(size).unwrap_or(usize::MAX))
            });
            for piece in bytes[..len].chunks(CHUNK) {
                file.write_all(piece)?;
            }
        }
        tymed => bail!("contents given as medium {} cannot be written", tymed.0),
    }
    Ok(())
}

fn copy_storage(target: &IStorage, medium: &Medium) -> Result<()> {
    let storage = unsafe { (*medium.0.u.pstg).as_ref() }.context("no storage was given")?;
    unsafe { storage.CopyTo(None, None, target) }.context("the storage given could not be read")?;
    unsafe { target.Commit(STGC_DEFAULT.0 as u32) }.context("the storage could not be written")?;
    Ok(())
}

/// Sets when a file or a folder was last written.
fn set_written(path: &Path, time: SystemTime) -> io::Result<()> {
    OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES.0)
        // What opens a folder.
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)?
        .set_modified(time)
}

#[cfg(test)]
mod tests {
    //! A source in this process stands for the program files are dragged
    //! from: in the test's apartment (as another program's data object is
    //! reached through a proxy) or callable from any thread.

    use super::*;
    use std::{
        ffi::c_void,
        mem::ManuallyDrop,
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, Ordering},
        },
        thread::ThreadId,
        time::Instant,
    };
    use windows::{
        Win32::{
            Foundation::{
                DV_E_FORMATETC, DV_E_LINDEX, DV_E_TYMED, E_NOTIMPL, OLE_E_ADVISENOTSUPPORTED,
            },
            System::{
                Com::{
                    IAdviseSink, IBindCtx, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA,
                    ISequentialStream_Impl, IStream, IStream_Impl, LOCKTYPE, STATFLAG, STATSTG,
                    STGC, STGM_CREATE, STGM_READ, STGMEDIUM_0, STREAM_SEEK,
                },
                Memory::{GMEM_MOVEABLE, GlobalAlloc},
                Ole::{OleInitialize, OleUninitialize},
            },
            UI::{
                Shell::{IDataObjectAsyncCapability_Impl, SHCreateMemStream},
                WindowsAndMessaging::{
                    DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
                    QS_ALLINPUT, TranslateMessage,
                },
            },
        },
        core::{BOOL, HRESULT, Ref, implement, w},
    };

    /// How a source gives an entry.
    enum Given {
        Folder,
        Stream(&'static [u8]),
        /// Only where a block of memory alone is asked for.
        Global(&'static [u8]),
        /// A compound file holding a stream named `contents`.
        Storage(&'static [u8]),
        /// A stream that fails after its first bytes.
        Breaks,
        /// Nothing: the source fails to give it.
        Nothing,
    }

    struct Entry {
        name: &'static str,
        given: Given,
        size: Option<u64>,
        /// A FILETIME's ticks.
        written: Option<u64>,
    }

    fn entry(name: &'static str, given: Given) -> Entry {
        Entry {
            name,
            given,
            size: None,
            written: None,
        }
    }

    struct Offered {
        entries: Vec<Entry>,
        /// Whether it offers the files' contents at all.
        contents: bool,
        asynchronous: bool,
        events: Mutex<Vec<String>>,
        /// The threads the contents were asked for on.
        threads: Mutex<Vec<ThreadId>>,
    }

    fn offered(entries: Vec<Entry>) -> Offered {
        Offered {
            entries,
            contents: true,
            asynchronous: false,
            events: Mutex::default(),
            threads: Mutex::default(),
        }
    }

    impl Offered {
        fn note(&self, event: String) {
            self.events.lock().unwrap().push(event);
        }

        fn events(&self) -> Vec<String> {
            self.events.lock().unwrap().clone()
        }

        fn threads(&self) -> Vec<ThreadId> {
            self.threads.lock().unwrap().clone()
        }

        fn descriptors(&self) -> Vec<u8> {
            let mut bytes = (self.entries.len() as u32).to_ne_bytes().to_vec();
            for entry in &self.entries {
                let mut descriptor = FILEDESCRIPTORW::default();
                let mut flags = 0;
                if matches!(entry.given, Given::Folder) {
                    flags |= FD_ATTRIBUTES.0;
                    descriptor.dwFileAttributes = FILE_ATTRIBUTE_DIRECTORY.0;
                }
                if let Some(size) = entry.size {
                    flags |= FD_FILESIZE.0;
                    descriptor.nFileSizeHigh = (size >> 32) as u32;
                    descriptor.nFileSizeLow = size as u32;
                }
                if let Some(ticks) = entry.written {
                    flags |= FD_WRITESTIME.0;
                    descriptor.ftLastWriteTime = FILETIME {
                        dwLowDateTime: ticks as u32,
                        dwHighDateTime: (ticks >> 32) as u32,
                    };
                }
                descriptor.dwFlags = flags as u32;
                let mut name = [0u16; 260];
                for (unit, given) in name.iter_mut().zip(entry.name.encode_utf16()) {
                    *unit = given;
                }
                descriptor.cFileName = name;
                // SAFETY: the descriptor is plain data, read as its bytes.
                bytes.extend_from_slice(unsafe {
                    std::slice::from_raw_parts(
                        (&raw const descriptor).cast::<u8>(),
                        size_of::<FILEDESCRIPTORW>(),
                    )
                });
            }
            bytes
        }

        fn get_data(&self, format: &FORMATETC) -> windows::core::Result<STGMEDIUM> {
            let asks = |tymed: TYMED| format.tymed & tymed.0 as u32 != 0;
            if format.cfFormat == *DESCRIPTORS {
                return if asks(TYMED_HGLOBAL) {
                    Ok(global(&self.descriptors()))
                } else {
                    Err(DV_E_TYMED.into())
                };
            }
            if format.cfFormat != *CONTENTS || !self.contents {
                return Err(DV_E_FORMATETC.into());
            }
            let entry = usize::try_from(format.lindex)
                .ok()
                .and_then(|index| self.entries.get(index))
                .ok_or(windows::core::Error::from(DV_E_LINDEX))?;
            self.note(format!("contents of {}", entry.name));
            self.threads
                .lock()
                .unwrap()
                .push(std::thread::current().id());
            match entry.given {
                Given::Stream(bytes) if asks(TYMED_ISTREAM) => {
                    Ok(stream(unsafe { SHCreateMemStream(Some(bytes)) }.unwrap()))
                }
                Given::Global(bytes) if format.tymed == TYMED_HGLOBAL.0 as u32 => Ok(global(bytes)),
                Given::Storage(bytes) if asks(TYMED_ISTORAGE) => storage(bytes),
                Given::Breaks if asks(TYMED_ISTREAM) => Ok(stream(Breaking::default().into())),
                _ => Err(DV_E_TYMED.into()),
            }
        }

        fn query(&self, format: &FORMATETC) -> HRESULT {
            if format.cfFormat == *DESCRIPTORS || (format.cfFormat == *CONTENTS && self.contents) {
                S_OK
            } else {
                DV_E_FORMATETC
            }
        }
    }

    fn global(bytes: &[u8]) -> STGMEDIUM {
        unsafe {
            let global = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)).unwrap();
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(global).cast(), bytes.len());
            let _ = GlobalUnlock(global);
            STGMEDIUM {
                tymed: TYMED_HGLOBAL.0 as u32,
                u: STGMEDIUM_0 { hGlobal: global },
                pUnkForRelease: ManuallyDrop::new(None),
            }
        }
    }

    fn stream(stream: IStream) -> STGMEDIUM {
        STGMEDIUM {
            tymed: TYMED_ISTREAM.0 as u32,
            u: STGMEDIUM_0 {
                pstm: ManuallyDrop::new(Some(stream)),
            },
            pUnkForRelease: ManuallyDrop::new(None),
        }
    }

    fn storage(bytes: &[u8]) -> windows::core::Result<STGMEDIUM> {
        let mode = STGM(STGM_CREATE.0 | STGM_READWRITE.0 | STGM_SHARE_EXCLUSIVE.0);
        unsafe {
            let memory = CreateILockBytesOnHGlobal(None, true)?;
            let storage = StgCreateDocfileOnILockBytes(&memory, mode, 0)?;
            let stream = storage.CreateStream(w!("contents"), mode, 0, 0)?;
            stream
                .Write(bytes.as_ptr().cast(), bytes.len() as u32, None)
                .ok()?;
            drop(stream);
            storage.Commit(STGC_DEFAULT.0 as u32)?;
            Ok(STGMEDIUM {
                tymed: TYMED_ISTORAGE.0 as u32,
                u: STGMEDIUM_0 {
                    pstg: ManuallyDrop::new(Some(storage)),
                },
                pUnkForRelease: ManuallyDrop::new(None),
            })
        }
    }

    /// The stream `contents` of the compound file at `path`.
    fn stored(path: &Path) -> Vec<u8> {
        let wide = path
            .as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>();
        let mode = STGM(STGM_READ.0 | STGM_SHARE_EXCLUSIVE.0);
        unsafe {
            let storage = StgOpenStorage(PCWSTR(wide.as_ptr()), None, mode, None, 0).unwrap();
            let stream = storage.OpenStream(w!("contents"), None, mode, 0).unwrap();
            let mut bytes = vec![0u8; 4096];
            let mut read = 0u32;
            stream
                .Read(bytes.as_mut_ptr().cast(), 4096, Some(&raw mut read))
                .ok()
                .unwrap();
            bytes.truncate(read as usize);
            bytes
        }
    }

    macro_rules! source {
        ($name:ident, $implementation:ident, $agile:tt) => {
            #[implement(IDataObject, IDataObjectAsyncCapability, Agile = $agile)]
            struct $name(Arc<Offered>);

            impl IDataObject_Impl for $implementation {
                fn GetData(&self, format: *const FORMATETC) -> windows::core::Result<STGMEDIUM> {
                    self.0.get_data(unsafe { &*format })
                }

                fn GetDataHere(
                    &self,
                    _: *const FORMATETC,
                    _: *mut STGMEDIUM,
                ) -> windows::core::Result<()> {
                    Err(E_NOTIMPL.into())
                }

                fn QueryGetData(&self, format: *const FORMATETC) -> HRESULT {
                    self.0.query(unsafe { &*format })
                }

                fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, _: *mut FORMATETC) -> HRESULT {
                    E_NOTIMPL
                }

                fn SetData(
                    &self,
                    _: *const FORMATETC,
                    _: *const STGMEDIUM,
                    _: BOOL,
                ) -> windows::core::Result<()> {
                    Err(E_NOTIMPL.into())
                }

                fn EnumFormatEtc(&self, _: u32) -> windows::core::Result<IEnumFORMATETC> {
                    Err(E_NOTIMPL.into())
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

            impl IDataObjectAsyncCapability_Impl for $implementation {
                fn SetAsyncMode(&self, _: BOOL) -> windows::core::Result<()> {
                    Ok(())
                }

                fn GetAsyncMode(&self) -> windows::core::Result<BOOL> {
                    Ok(self.0.asynchronous.into())
                }

                fn StartOperation(&self, _: Ref<IBindCtx>) -> windows::core::Result<()> {
                    self.0.note("started".into());
                    Ok(())
                }

                fn InOperation(&self) -> windows::core::Result<BOOL> {
                    Ok(true.into())
                }

                fn EndOperation(
                    &self,
                    result: HRESULT,
                    _: Ref<IBindCtx>,
                    effects: u32,
                ) -> windows::core::Result<()> {
                    self.0.note(format!("ended {:#x} {effects}", result.0));
                    Ok(())
                }
            }
        };
    }

    // Called from any thread, as a free-threaded source is.
    source!(Anywhere, Anywhere_Impl, true);
    // Reached from another thread through a proxy into the test's
    // apartment, as another program's data object is.
    source!(InApartment, InApartment_Impl, false);

    /// A stream that gives its first bytes, then fails.
    #[implement(IStream)]
    #[derive(Default)]
    struct Breaking(AtomicBool);

    impl ISequentialStream_Impl for Breaking_Impl {
        fn Read(&self, into: *mut c_void, size: u32, read: *mut u32) -> HRESULT {
            if self.0.swap(true, Ordering::SeqCst) {
                return E_FAIL;
            }
            let given = b"half ";
            let len = given.len().min(size as usize);
            unsafe {
                std::ptr::copy_nonoverlapping(given.as_ptr(), into.cast(), len);
                if !read.is_null() {
                    *read = len as u32;
                }
            }
            S_OK
        }

        fn Write(&self, _: *const c_void, _: u32, _: *mut u32) -> HRESULT {
            E_NOTIMPL
        }
    }

    impl IStream_Impl for Breaking_Impl {
        fn Seek(&self, _: i64, _: STREAM_SEEK, _: *mut u64) -> windows::core::Result<()> {
            Err(E_NOTIMPL.into())
        }

        fn SetSize(&self, _: u64) -> windows::core::Result<()> {
            Err(E_NOTIMPL.into())
        }

        fn CopyTo(
            &self,
            _: Ref<IStream>,
            _: u64,
            _: *mut u64,
            _: *mut u64,
        ) -> windows::core::Result<()> {
            Err(E_NOTIMPL.into())
        }

        fn Commit(&self, _: &STGC) -> windows::core::Result<()> {
            Err(E_NOTIMPL.into())
        }

        fn Revert(&self) -> windows::core::Result<()> {
            Err(E_NOTIMPL.into())
        }

        fn LockRegion(&self, _: u64, _: u64, _: &LOCKTYPE) -> windows::core::Result<()> {
            Err(E_NOTIMPL.into())
        }

        fn UnlockRegion(&self, _: u64, _: u64, _: u32) -> windows::core::Result<()> {
            Err(E_NOTIMPL.into())
        }

        fn Stat(&self, _: *mut STATSTG, _: &STATFLAG) -> windows::core::Result<()> {
            Err(E_NOTIMPL.into())
        }

        fn Clone(&self) -> windows::core::Result<IStream> {
            Err(E_NOTIMPL.into())
        }
    }

    /// OLE on the test's thread, a single-threaded apartment as a window's.
    struct Ole;

    impl Ole {
        fn start() -> Self {
            unsafe { OleInitialize(None) }.expect("OLE starts");
            Self
        }
    }

    impl Drop for Ole {
        fn drop(&mut self) {
            unsafe { OleUninitialize() };
        }
    }

    /// What the thread writing the files answers, waited for as a window's
    /// thread waits: taking the messages that bring the thread's calls into
    /// this apartment.
    fn wait(mut written: oneshot::Receiver<PromiseWritten>) -> PromiseWritten {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            if let Some(result) = written.try_recv().expect("the writing thread answers") {
                return result;
            }
            assert!(
                Instant::now() < deadline,
                "the files are written within a minute"
            );
            unsafe {
                MsgWaitForMultipleObjects(None, false, 20, QS_ALLINPUT);
                let mut message = MSG::default();
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
    }

    /// A folder of the test's own, holding the folder dropped on, `drop`.
    fn scratch(test: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("gpui-promised-files-{}-{test}", std::process::id()));
        fs::remove_dir_all(&root).ok();
        fs::create_dir_all(root.join("drop")).unwrap();
        root
    }

    /// A copy's rule for a name taken (`taken (2).txt`), noting each name
    /// it is asked.
    fn name_for(asked: Arc<Mutex<Vec<String>>>) -> NameFor {
        Arc::new(move |folder: &Path, name: &OsStr| {
            asked
                .lock()
                .unwrap()
                .push(name.to_string_lossy().into_owned());
            let path = folder.join(name);
            if !path.exists() {
                return path;
            }
            let name = Path::new(name);
            let stem = name.file_stem().unwrap_or_default().to_string_lossy();
            let extension = name
                .extension()
                .map(|extension| format!(".{}", extension.to_string_lossy()))
                .unwrap_or_default();
            (2..)
                .map(|n| folder.join(format!("{stem} ({n}){extension}")))
                .find(|path| !path.exists())
                .unwrap()
        })
    }

    fn listed(folder: &Path) -> Vec<String> {
        let mut names = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        names.sort();
        names
    }

    #[test]
    fn promised_files_never_leave_the_folder_dropped_on() {
        let place = |name: &str| {
            place(&name.encode_utf16().collect::<Vec<_>>()).map(|components| {
                components
                    .iter()
                    .map(|component| component.to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
            })
        };
        for (name, components) in [
            ("a.txt", &["a.txt"][..]),
            ("top\\inner/file.txt", &["top", "inner", "file.txt"]),
            ("top\\\\file.txt\\", &["top", "file.txt"]),
            // Windows takes them off: written so, the name is the same.
            ("notes. .", &["notes"]),
            ("...x", &["...x"]),
            ("COM10", &["COM10"]),
            ("console.txt", &["console.txt"]),
            ("ünïcödé ✓", &["ünïcödé ✓"]),
        ] {
            let components = components.iter().map(|c| c.to_string()).collect::<Vec<_>>();
            assert_eq!(place(name), Ok(components), "{name:?}");
        }
        for name in [
            "",
            "\\",
            ".",
            "..",
            "..\\x",
            "a\\..\\..\\x",
            ".. \\x",
            "a\\...\\x",
            "\\x",
            "/x",
            "C:\\x",
            "C:x",
            "\\\\server\\share\\x",
            "//server/share/x",
            "\\\\?\\C:\\x",
            "a:stream",
            "CON",
            "nul.txt",
            "Com1",
            "lpt¹",
            "CONIN$",
            "a\\aux .txt",
            "tab\there",
            "pipe|x",
            "a*",
        ] {
            assert!(place(name).is_err(), "{name:?} is refused");
        }
    }

    #[test]
    fn promised_files_are_read_from_their_descriptors() {
        let _ole = Ole::start();
        let read = |offered: Offered| Offer::read(&Anywhere(Arc::new(offered)).into());

        let offer = read(offered(vec![
            entry("Top", Given::Folder),
            entry("top\\a.txt", Given::Stream(b"a")),
            Entry {
                size: Some(1),
                written: Some(133_000_000_000_000_000),
                ..entry("b.txt", Given::Global(b"b"))
            },
            entry("..\\x", Given::Stream(b"x")),
            entry("TOP\\c.txt", Given::Stream(b"c")),
        ]))
        .expect("files are offered");
        assert_eq!(
            offer.names(),
            [SharedString::from("Top"), SharedString::from("b.txt")],
            "each name at the top once, as first given, none that is refused"
        );
        let items = &offer.items;
        assert_eq!(items.len(), 5);
        assert!(items[0].folder && !items[1].folder);
        assert_eq!((items[1].size, items[2].size), (None, Some(1)));
        assert_eq!(
            items[2].written,
            Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_655_526_400))
        );
        assert!(items[3].place.is_err());

        assert!(
            read(Offered {
                contents: false,
                ..offered(vec![entry("a.txt", Given::Stream(b"a"))])
            })
            .is_none(),
            "files whose contents are not offered are not"
        );
        assert!(
            read(Offered {
                contents: false,
                ..offered(vec![
                    entry("empty", Given::Folder),
                    entry("empty\\inner", Given::Folder)
                ])
            })
            .is_some(),
            "folders alone need no contents"
        );
        assert!(
            read(offered(vec![entry("..\\x", Given::Stream(b"x"))])).is_none(),
            "nothing that may be written in a folder is not offered"
        );
    }

    #[test]
    fn promised_files_are_written_in_the_folder_dropped_on() {
        let _ole = Ole::start();
        let root = scratch("written");
        let folder = root.join("drop");
        fs::write(folder.join("taken.txt"), b"kept").unwrap();
        // 2022-06-18, as a FILETIME.
        const WRITTEN: u64 = 133_000_000_000_000_000;
        let offered = Arc::new(offered(vec![
            Entry {
                written: Some(WRITTEN),
                ..entry("top", Given::Folder)
            },
            entry("top\\inner", Given::Folder),
            entry("top\\inner\\streamed.txt", Given::Stream(b"streamed")),
            Entry {
                size: Some(6),
                ..entry("top\\global.bin", Given::Global(b"global and what follows"))
            },
            entry("taken.txt", Given::Global(b"new")),
            entry("..\\outside.txt", Given::Stream(b"outside")),
            entry("C:\\outside.txt", Given::Stream(b"outside")),
            entry("\\\\server\\share\\outside.txt", Given::Stream(b"outside")),
            entry("top\\..\\..\\outside.txt", Given::Stream(b"outside")),
            entry("NUL", Given::Stream(b"outside")),
            entry("letter.msg", Given::Storage(b"stored")),
            Entry {
                written: Some(WRITTEN),
                ..entry("stamped.txt", Given::Stream(b"stamped"))
            },
            entry("missing.txt", Given::Nothing),
            entry("broken.txt", Given::Breaks),
            entry("loose\\deep\\file.txt", Given::Stream(b"deep")),
        ]));
        let data: IDataObject = InApartment(offered.clone()).into();
        let offer = Offer::read(&data).expect("files are offered");
        let transfer = Transfer::new(data, offer);
        let asked = Arc::default();
        let written = transfer
            .begin(folder.clone(), name_for(Arc::clone(&asked)))
            .expect("the files are being written");
        assert!(transfer.began());
        let PromiseWritten { written, failed } = wait(written);

        assert_eq!(
            written,
            ["top", "taken (2).txt", "letter.msg", "stamped.txt", "loose"]
                .map(|name| folder.join(name)),
            "what was made at the top, in the order of the descriptors"
        );
        let failed = failed
            .iter()
            .map(|error| format!("{error:#}"))
            .collect::<Vec<_>>();
        let not_written = [
            "..\\outside.txt",
            "C:\\outside.txt",
            "\\\\server\\share\\outside.txt",
            "top\\..\\..\\outside.txt",
            "NUL",
            "missing.txt",
            "broken.txt",
        ];
        assert_eq!(
            failed.len(),
            not_written.len(),
            "each failure its own: {failed:#?}"
        );
        for (error, name) in failed.iter().zip(not_written) {
            assert!(
                error.contains(&format!("{name:?}")),
                "{error:?} says what {name:?} is"
            );
        }
        assert_eq!(
            *asked.lock().unwrap(),
            [
                "top",
                "taken.txt",
                "letter.msg",
                "stamped.txt",
                "broken.txt",
                "loose"
            ],
            "the application names what goes at the top, nothing refused"
        );
        assert_eq!(
            listed(&folder),
            [
                "letter.msg",
                "loose",
                "stamped.txt",
                "taken (2).txt",
                "taken.txt",
                "top"
            ],
            "neither what the source failed to give nor what failed midway is left"
        );
        assert_eq!(
            fs::read(folder.join("top/inner/streamed.txt")).unwrap(),
            b"streamed"
        );
        assert_eq!(
            fs::read(folder.join("top/global.bin")).unwrap(),
            b"global",
            "a block of memory is written as long as its file says"
        );
        assert_eq!(fs::read(folder.join("taken.txt")).unwrap(), b"kept");
        assert_eq!(fs::read(folder.join("taken (2).txt")).unwrap(), b"new");
        assert_eq!(stored(&folder.join("letter.msg")), b"stored");
        assert_eq!(
            fs::read(folder.join("loose/deep/file.txt")).unwrap(),
            b"deep"
        );
        let time = system_time(FILETIME {
            dwLowDateTime: WRITTEN as u32,
            dwHighDateTime: (WRITTEN >> 32) as u32,
        });
        for path in ["stamped.txt", "top"] {
            let modified = fs::metadata(folder.join(path)).unwrap().modified().ok();
            assert_eq!(modified, time, "{path} keeps the time its descriptor gives");
        }

        assert!(
            offered
                .threads()
                .iter()
                .all(|&thread| thread == std::thread::current().id()),
            "a source in an apartment is called in it, through a proxy"
        );
        assert_eq!(
            listed(&root),
            ["drop"],
            "nothing is written beside the folder"
        );
        assert!(!Path::new("C:\\outside.txt").exists());
        assert!(
            !offered
                .events()
                .iter()
                .any(|event| event.contains("outside")),
            "what may not be written is not asked for"
        );
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn promised_files_tell_a_source_that_extracts_asynchronously() {
        let _ole = Ole::start();
        let root = scratch("asynchronous");
        let folder = root.join("drop");
        let transfer_of = |offered: &Arc<Offered>| {
            let data: IDataObject = Anywhere(offered.clone()).into();
            let offer = Offer::read(&data).expect("files are offered");
            Transfer::new(data, offer)
        };
        let begin = |transfer: &Transfer| {
            transfer
                .begin(folder.clone(), name_for(Arc::default()))
                .expect("the files are being written")
        };

        let asynchronous = Arc::new(Offered {
            asynchronous: true,
            ..offered(vec![entry("a.txt", Given::Stream(b"a"))])
        });
        let transfer = transfer_of(&asynchronous);
        let written = begin(&transfer);
        assert_eq!(
            asynchronous.events().first().map(String::as_str),
            Some("started"),
            "told before the drop returns"
        );
        let written = wait(written);
        assert_eq!(written.written, [folder.join("a.txt")]);
        assert!(written.failed.is_empty());
        assert_eq!(
            asynchronous.events().last().map(String::as_str),
            Some("ended 0x0 1"),
            "told the files were copied once they are"
        );
        assert!(
            !asynchronous.threads().is_empty()
                && asynchronous
                    .threads()
                    .iter()
                    .all(|&thread| thread != std::thread::current().id()),
            "a free-threaded source is called on the thread that writes"
        );
        assert!(
            transfer
                .begin(folder.clone(), name_for(Arc::default()))
                .is_err(),
            "the files are asked for once"
        );

        let failing = Arc::new(Offered {
            asynchronous: true,
            ..offered(vec![entry("missing.txt", Given::Nothing)])
        });
        let written = wait(begin(&transfer_of(&failing)));
        assert!(written.written.is_empty());
        assert_eq!(written.failed.len(), 1);
        assert!(format!("{:#}", written.failed[0]).contains("\"missing.txt\""));
        assert_eq!(
            failing.events().last().map(String::as_str),
            Some("ended 0x80004005 0"),
            "told nothing was copied"
        );

        let synchronous = Arc::new(offered(vec![entry("b.txt", Given::Stream(b"b"))]));
        let written = wait(begin(&transfer_of(&synchronous)));
        assert_eq!(written.written, [folder.join("b.txt")]);
        assert!(written.failed.is_empty());
        assert_eq!(synchronous.events(), ["contents of b.txt"]);

        let left = transfer_of(&synchronous);
        left.end();
        assert!(
            left.begin(folder.clone(), name_for(Arc::default()))
                .is_err()
                && !left.began(),
            "nothing is written once the drag has left"
        );
        fs::remove_dir_all(&root).ok();
    }
}
