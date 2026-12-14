//! The folders above a folder shown, watched on Windows for the names of
//! the folders they hold alone (`watch::watch_above`): what renames or
//! moves away a folder on the way to the one shown. Each folder is read
//! with `ReadDirectoryChangesW` for its folders' names
//! (`FILE_NOTIFY_CHANGE_DIR_NAME`), so a folder above that holds many
//! files changing (a home) tells nothing of them; notify's watcher reads
//! every kind of change, with a thread a watcher. One completion port, and
//! one thread, read them all. Each holds its folder open, as the folder's
//! own watch does: it is kept by its volume (`kept`), let go of as a drive
//! is to be removed (ADR-149, 16), and a folder held so can still be
//! renamed (its handle shares deleting). A folder the system refuses to
//! read (being deleted, its access taken away) is let go of at once, its
//! handle closed: held, a folder deleted stays where it was, deleted once
//! let go of (on FAT, by its name), and a read asked again would be
//! refused again. What is below it then asks where it is.

// The system's calls, on handles and on a buffer the kernel writes while a
// read is pending: each `unsafe` block says why it is sound, and nothing
// unsafe leaves the module.
#![allow(unsafe_code)]

use std::cell::UnsafeCell;
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use parking_lot::Mutex;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_NOTIFY_ENUM_DIR, ERROR_OPERATION_ABORTED, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem as fs;
use windows_sys::Win32::System::IO::{
    CancelIoEx, CreateIoCompletionPort, GetQueuedCompletionStatus, OVERLAPPED,
};
use windows_sys::Win32::System::Threading::INFINITE;

use super::kept::Live;
use super::{Changes, Deliver};
use crate::cancel::CancelToken;

/// What the kernel writes of a read, aligned as its records are.
#[repr(C, align(4))]
struct Records([u8; 4096]);

/// A folder watched, where the kernel writes what changed while a read is
/// pending. Its read's `OVERLAPPED` first (`repr(C)`): the pointer the
/// port hands back with a read is the watch's.
#[repr(C)]
struct Watch {
    overlapped: UnsafeCell<OVERLAPPED>,
    records: UnsafeCell<Records>,
    /// The folder, held open while it is read: closed by the port's thread
    /// where the system refuses to read it ([`let_go`]), else with the
    /// watch. Locked while a call names its handle, so none names it
    /// closed.
    folder: Mutex<Option<File>>,
    deliver: Deliver,
    cancel: CancelToken,
    /// Let go of: read no more.
    stopped: AtomicBool,
    /// Dropped with the watch, after its folder's handle (fields drop in
    /// order): what says the system let go of the folder (`Live::ended`).
    _ends: crossbeam_channel::Sender<()>,
}

// SAFETY: `overlapped` and `records` are written by the kernel while a read
// is pending alone, and read by the port's thread alone, after the read
// came back and before it asks the next; nothing else touches them. The
// rest is `Send` and `Sync`.
unsafe impl Send for Watch {}
// SAFETY: as above.
unsafe impl Sync for Watch {}

/// The completion port every watch's reads come back to, its thread
/// started with it; kept for the program's life.
struct Port(HANDLE);

// SAFETY: a completion port's handle may be used from any thread.
unsafe impl Send for Port {}
// SAFETY: as above.
unsafe impl Sync for Port {}

fn port() -> io::Result<&'static Port> {
    static PORT: OnceLock<Port> = OnceLock::new();
    static STARTING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if let Some(port) = PORT.get() {
        return Ok(port);
    }
    let _starting = STARTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(port) = PORT.get() {
        return Ok(port);
    }
    // SAFETY: no file given: a port of its own, read by one thread.
    let handle =
        unsafe { CreateIoCompletionPort(INVALID_HANDLE_VALUE, std::ptr::null_mut(), 0, 1) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // A handle is no `Send`: its number is.
    let number = handle as usize;
    let started = std::thread::Builder::new()
        .name("skwir-above".into())
        .spawn(move || run(number as HANDLE));
    if let Err(error) = started {
        // SAFETY: the port opened above, which nothing else knows.
        unsafe { CloseHandle(handle) };
        return Err(error);
    }
    Ok(PORT.get_or_init(|| Port(handle)))
}

/// Watch the folder `dir` for the names of the folders it holds: told as
/// `Changes::names`, those renamed from or removed; what the system lost
/// (its records overflowed) as `Changes::rescan`; the folder read no more
/// (gone, its drive removed) as `Changes::deleted`. Told at once, on the
/// port's thread; nothing once `cancel` fires. A `kept::Start`.
pub(super) fn start(
    dir: &Path,
    _window: Duration,
    cancel: &CancelToken,
    deliver: &Deliver,
) -> io::Result<Live> {
    let port = port()?;
    let folder = OpenOptions::new()
        .access_mode(fs::FILE_LIST_DIRECTORY)
        .share_mode(fs::FILE_SHARE_READ | fs::FILE_SHARE_WRITE | fs::FILE_SHARE_DELETE)
        .custom_flags(fs::FILE_FLAG_BACKUP_SEMANTICS | fs::FILE_FLAG_OVERLAPPED)
        .open(dir)?;
    // SAFETY: both handles are open; the folder's reads come back to the
    // port for as long as it is open, each found by its `OVERLAPPED`.
    if unsafe { CreateIoCompletionPort(folder.as_raw_handle(), port.0, 0, 0) }.is_null() {
        return Err(io::Error::last_os_error());
    }
    let (ends, ended) = crossbeam_channel::bounded(0);
    let watch = Arc::new(Watch {
        overlapped: UnsafeCell::new(OVERLAPPED::default()),
        records: UnsafeCell::new(Records([0; 4096])),
        folder: Mutex::new(Some(folder)),
        deliver: Arc::clone(deliver),
        cancel: cancel.clone(),
        stopped: AtomicBool::new(false),
        _ends: ends,
    });
    read(&watch)?;
    Ok(Live {
        watch: Box::new(Stop(watch)),
        ended,
    })
}

/// Keeps a watch: dropped, its read is cancelled, and the watch goes, its
/// folder closed, once the port's thread is handed the read back.
struct Stop(Arc<Watch>);

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.stopped.store(true, Ordering::SeqCst);
        let folder = self.0.folder.lock();
        if let Some(folder) = folder.as_ref() {
            // SAFETY: the folder's handle is open while it is locked here;
            // a read that came back already, or none, is nothing to cancel.
            unsafe { CancelIoEx(folder.as_raw_handle(), self.0.overlapped.get()) };
        }
    }
}

/// Ask the system what changes next in the folder, the watch lent to the
/// read until the port hands it back. Its folder closed ([`let_go`]),
/// nothing is asked.
fn read(watch: &Arc<Watch>) -> io::Result<()> {
    let folder = watch.folder.lock();
    let Some(handle) = folder.as_ref().map(File::as_raw_handle) else {
        return Err(io::ErrorKind::NotFound.into());
    };
    let lent = Arc::into_raw(Arc::clone(watch));
    let length = u32::try_from(size_of::<Records>()).expect("a small buffer");
    // SAFETY: no read is pending (the first, or the last came back), so
    // nothing else writes the `OVERLAPPED` or the records; the folder's
    // handle is open while it is locked, and closed only with no read
    // pending (the watch dropped, which the read holds until it comes
    // back, or `let_go`, as a read came back); the length is the records'.
    // The read is given the pointer `Arc::into_raw` gave (`lent`), which
    // the watch's `OVERLAPPED` begins (`repr(C)`, first): the port hands
    // that pointer back, taken back as the watch lent (`run`).
    let asked = unsafe {
        *watch.overlapped.get() = OVERLAPPED::default();
        fs::ReadDirectoryChangesW(
            handle,
            watch.records.get().cast(),
            length,
            0,
            fs::FILE_NOTIFY_CHANGE_DIR_NAME,
            std::ptr::null_mut(),
            lent.cast_mut().cast::<OVERLAPPED>(),
            None,
        )
    };
    if asked == 0 {
        let error = io::Error::last_os_error();
        // SAFETY: no read was asked: what was lent to it comes back here.
        drop(unsafe { Arc::from_raw(lent) });
        return Err(error);
    }
    // Let go of as it was asked: cancelled here, as what let go of it may
    // have cancelled before.
    if watch.stopped.load(Ordering::SeqCst) {
        // SAFETY: the folder's handle is open while it is locked here.
        unsafe { CancelIoEx(handle, watch.overlapped.get()) };
    }
    Ok(())
}

/// The port's thread: each read handed back is told, and asked again.
fn run(port: HANDLE) {
    loop {
        let mut bytes = 0u32;
        let mut key = 0usize;
        let mut overlapped: *mut OVERLAPPED = std::ptr::null_mut();
        // SAFETY: the port is open for the program's life, and what the
        // call fills is this frame's.
        let ok = unsafe {
            GetQueuedCompletionStatus(
                port,
                &raw mut bytes,
                &raw mut key,
                &raw mut overlapped,
                INFINITE,
            )
        };
        if overlapped.is_null() {
            // No read came back: the port failed, which it does not while
            // open.
            continue;
        }
        // SAFETY: as `ok` says.
        let error = if ok == 0 {
            unsafe { GetLastError() }
        } else {
            0
        };
        // SAFETY: each read is given, as its `OVERLAPPED`, the pointer
        // `Arc::into_raw` gave for the watch lent to it (`read`): the read
        // handed back gives it back, once.
        let watch = unsafe { Arc::from_raw(overlapped.cast_const().cast::<Watch>()) };
        came_back(&watch, error, bytes);
    }
}

/// What a read handed back says of its folder.
#[derive(Debug, PartialEq, Eq)]
enum Came {
    /// Cancelled: the watch was let go of.
    Cancelled,
    /// What changed, in its records.
    Records,
    /// What changed was lost: the records overflowed (the read says so,
    /// `ERROR_NOTIFY_ENUM_DIR`, or wrote none). Read again.
    Lost,
    /// The system refuses to read the folder (being deleted, its access
    /// taken away, its drive gone): a read asked again would be refused
    /// again.
    Refused,
}

fn came(error: u32, bytes: u32) -> Came {
    match error {
        ERROR_OPERATION_ABORTED => Came::Cancelled,
        0 if bytes > 0 => Came::Records,
        0 | ERROR_NOTIFY_ENUM_DIR => Came::Lost,
        _ => Came::Refused,
    }
}

/// What a read handed back says, and the next asked, unless the watch was
/// let go of, or its folder refused ([`let_go`]).
fn came_back(watch: &Arc<Watch>, error: u32, bytes: u32) {
    if watch.stopped.load(Ordering::SeqCst) {
        return;
    }
    let changes = match came(error, bytes) {
        Came::Cancelled => return,
        Came::Refused => return let_go(watch),
        // What may have moved is asked.
        Came::Lost => Changes {
            rescan: true,
            ..Changes::default()
        },
        Came::Records => {
            // SAFETY: the read came back: the kernel wrote `bytes` of
            // records, and writes none until the next read, asked below.
            let records = unsafe { &(*watch.records.get()).0 };
            let told =
                usize::try_from(bytes).map_or(records.len(), |bytes| bytes.min(records.len()));
            gone_from(records.get(..told).unwrap_or_default())
        }
    };
    if (changes.rescan || !changes.names.is_empty()) && !watch.cancel.is_cancelled() {
        (watch.deliver)(changes);
    }
    if read(watch).is_err() {
        let_go(watch);
    }
}

/// The folder read no more (the system refused to read it, or a read of
/// it): its handle closed at once, as no read is pending, and what is
/// below it told so (`Changes::deleted`), to ask where it is, which says
/// it gone if it is. Held, a folder being deleted would stay so (on FAT,
/// by its name) until the folder below was let go of. Read again only
/// once watched again (`kept`).
fn let_go(watch: &Watch) {
    let folder = watch.folder.lock().take();
    drop(folder);
    if !watch.cancel.is_cancelled() {
        (watch.deliver)(Changes {
            deleted: true,
            ..Changes::default()
        });
    }
}

/// The names of the folders the records say renamed from, or removed
/// (`FILE_NOTIFY_INFORMATION`, one after another).
fn gone_from(records: &[u8]) -> Changes {
    let mut changes = Changes::default();
    let mut at = 0usize;
    while let Some(head) = records.get(at..at + 12) {
        let word = |i: usize| {
            u32::from_ne_bytes(
                head.get(i..i + 4)
                    .and_then(|w| w.try_into().ok())
                    .unwrap_or_default(),
            )
        };
        let (next, action, length) = (word(0), word(4), word(8));
        let name = usize::try_from(length)
            .ok()
            .and_then(|length| records.get(at + 12..at + 12 + length));
        if let Some(name) = name
            && matches!(
                action,
                fs::FILE_ACTION_REMOVED | fs::FILE_ACTION_RENAMED_OLD_NAME
            )
        {
            let (units, _) = name.as_chunks::<2>();
            let wide: Vec<u16> = units.iter().map(|&unit| u16::from_ne_bytes(unit)).collect();
            changes.names.insert(OsString::from_wide(&wide));
        }
        match usize::try_from(next) {
            Ok(next) if next > 0 => at += next,
            _ => break,
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SUCCESS};

    use super::*;

    /// A read handed back is read again only where it told what changed,
    /// or that it lost it: what the system refuses it refuses again.
    #[test]
    fn a_folder_is_read_again_only_where_its_read_told_or_overflowed() {
        assert_eq!(came(ERROR_SUCCESS, 24), Came::Records);
        assert_eq!(came(ERROR_SUCCESS, 0), Came::Lost, "overflowed");
        assert_eq!(came(ERROR_NOTIFY_ENUM_DIR, 0), Came::Lost);
        assert_eq!(came(ERROR_OPERATION_ABORTED, 0), Came::Cancelled);
        assert_eq!(came(ERROR_ACCESS_DENIED, 0), Came::Refused, "deleted");
    }

    /// A folder the system refuses to read is let go of at once: its
    /// handle closed, so the folder, deleted, goes (held, it would stay,
    /// as Wine keeps it too), and what is below it told to ask where it is.
    #[test]
    fn a_folder_refused_is_let_go_of_at_once() {
        let base = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("above-")
            .tempdir_in(base)
            .unwrap();
        let dir = tmp.path().join("it's above, été");
        std::fs::create_dir(&dir).unwrap();
        let folder = OpenOptions::new()
            .access_mode(fs::FILE_LIST_DIRECTORY)
            .share_mode(fs::FILE_SHARE_READ | fs::FILE_SHARE_WRITE | fs::FILE_SHARE_DELETE)
            .custom_flags(fs::FILE_FLAG_BACKUP_SEMANTICS | fs::FILE_FLAG_OVERLAPPED)
            .open(&dir)
            .unwrap();
        let told = Arc::new(Mutex::new(Vec::new()));
        let (ends, ended) = crossbeam_channel::bounded(0);
        let watch = Arc::new(Watch {
            overlapped: UnsafeCell::new(OVERLAPPED::default()),
            records: UnsafeCell::new(Records([0; 4096])),
            folder: Mutex::new(Some(folder)),
            deliver: {
                let told = Arc::clone(&told);
                Arc::new(move |c: Changes| told.lock().push(c))
            },
            cancel: CancelToken::new(),
            stopped: AtomicBool::new(false),
            _ends: ends,
        });
        came_back(&watch, ERROR_ACCESS_DENIED, 0);
        assert!(watch.folder.lock().is_none(), "its handle closed");
        {
            let told = told.lock();
            assert!(
                told.len() == 1 && told[0].deleted && !told[0].rescan,
                "told once, to ask where it is"
            );
        }
        std::fs::remove_dir(&dir).unwrap();
        assert!(!dir.exists(), "deleted, as nothing holds it");
        drop(Stop(watch));
        assert!(ended.recv().is_err(), "ended with the watch");
    }

    /// The records a read gives: what went, by its name, renamed from or
    /// removed; what came, not.
    #[test]
    fn the_names_gone_are_read_from_the_records() {
        let record = |action: u32, name: &str, last: bool| {
            let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_ne_bytes).collect();
            let mut size = 12 + wide.len();
            size += (4 - size % 4) % 4;
            let mut bytes = Vec::new();
            let next = if last {
                0
            } else {
                u32::try_from(size).unwrap()
            };
            bytes.extend(next.to_ne_bytes());
            bytes.extend(action.to_ne_bytes());
            bytes.extend(u32::try_from(wide.len()).unwrap().to_ne_bytes());
            bytes.extend(&wide);
            bytes.resize(size, 0);
            bytes
        };
        let mut records = record(fs::FILE_ACTION_RENAMED_OLD_NAME, "it's above, été", false);
        records.extend(record(fs::FILE_ACTION_RENAMED_NEW_NAME, "renamed", false));
        records.extend(record(fs::FILE_ACTION_ADDED, "new", false));
        records.extend(record(fs::FILE_ACTION_REMOVED, "gone", true));
        let gone = gone_from(&records);
        let mut names: Vec<_> = gone.names.into_iter().collect();
        names.sort();
        assert_eq!(names, ["gone", "it's above, été"]);
        assert!(gone_from(&records[..20]).names.is_empty(), "cut short");
    }
}
