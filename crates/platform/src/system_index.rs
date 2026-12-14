//! The system's own index of files, asked which files below a folder have
//! a name holding a part (`hints::NAME`, ADR-026): Windows Search's
//! catalog (`SystemIndex`, asked in its SQL through its OLE DB provider)
//! and Spotlight's (`mdfind -name`).
//!
//! Neither says how far it covers a folder. Windows Search leaves out the
//! folders, the file types and the encrypted files its Indexing Options
//! leave out, and learns of a change some time after it; Spotlight leaves
//! out what its privacy list holds and the volumes it does not index. So
//! what they name is only considered first, every file checked as any
//! other, and the search goes on walking as it would have: they change
//! how soon files are found, never which (`docs/invariants/indexes.md`).
//! Linux has its own index of names, plocate's database (the query
//! plugin's names index, ADR-150), and none here.

#[cfg(any(windows, target_os = "macos"))]
use skwir_core::CancelToken;
#[cfg(any(windows, target_os = "macos", test))]
use std::path::Path;
#[cfg(any(windows, target_os = "macos"))]
use std::path::PathBuf;

/// The most files an answer names: a broader one is left to the walk,
/// which finds them all the same.
#[cfg(any(windows, target_os = "macos", test))]
const MOST: usize = 100_000;

/// The files below `root` (a real path) whose name holds `part`, case
/// ignored, as the system's index has them: `None` where it does not
/// answer (no index, its service stopped, a root it cannot be asked of,
/// an answer past [`MOST`], `cancel` cancelled). Blocking, for as long as
/// the index's service takes: asked on a thread of its own, beside the
/// walk, which waits for none of it (the query plugin's `Aside`). Given
/// up on with `cancel`: Spotlight's program stopped; Windows Search's
/// command cancelled as it runs, its rows left between two batches, and
/// one question asked of it at a time, those waiting their turn leaving
/// with their token, so a service that hangs holds one thread, never one
/// for every search typed meanwhile.
#[cfg(any(windows, target_os = "macos"))]
pub fn names_holding(root: &Path, part: &str, cancel: &CancelToken) -> Option<Vec<PathBuf>> {
    #[cfg(windows)]
    {
        let sql = sql(root, part)?;
        let _turn = oledb::Turn::take(cancel)?;
        oledb::rows(&sql, cancel)
            .inspect_err(|code| tracing::debug!(?code, "Windows Search did not answer"))
            .ok()
            .filter(|_| !cancel.is_cancelled())
    }
    #[cfg(target_os = "macos")]
    {
        spotlight(root, part, cancel)
    }
}

/// How long Spotlight may take: it answers from its index.
#[cfg(target_os = "macos")]
const SPOTLIGHT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// The most Spotlight's answer may hold: [`MOST`] long paths.
#[cfg(target_os = "macos")]
const SPOTLIGHT_ANSWER: u64 = 64 << 20;

/// `mdfind -name`, which finds a name holding its text, case ignored; its
/// paths one after another, each ended by a NUL (`-0`).
#[cfg(target_os = "macos")]
fn spotlight(root: &Path, part: &str, cancel: &CancelToken) -> Option<Vec<PathBuf>> {
    use std::os::unix::ffi::OsStrExt;
    let program = skwir_core::os_path::find_program("mdfind")?;
    let mut command = crate::process::command(program);
    command
        .arg("-0")
        .arg("-onlyin")
        .arg(root)
        .arg("-name")
        .arg(part);
    let finished = crate::process::run_capped(
        &mut command,
        None,
        cancel,
        SPOTLIGHT_TIMEOUT,
        SPOTLIGHT_ANSWER,
    )
    .inspect_err(|error| tracing::debug!(%error, "Spotlight did not answer"))
    .ok()?;
    if !finished.status.success() {
        return None;
    }
    let paths: Vec<PathBuf> = finished
        .stdout
        .split(|b| *b == 0)
        .filter(|path| !path.is_empty())
        .map(|path| PathBuf::from(std::ffi::OsStr::from_bytes(path)))
        .collect();
    (paths.len() <= MOST).then_some(paths)
}

/// Windows Search's SQL for at most [`MOST`] files below `root` whose
/// name holds `part` (its `LIKE` ignores case), each by its path: `None`
/// for a root it cannot be asked of (a name not in Unicode, no drive or
/// share). Its scope is a `file:` address, a share's as `file://`; a quote
/// is doubled, and what `LIKE` reads as a wildcard (`%`, `_`, `[`) is put
/// in brackets.
#[cfg(any(windows, test))]
fn sql(root: &Path, part: &str) -> Option<String> {
    let root = root.to_str()?;
    let root = root
        .strip_prefix(r"\\?\UNC\")
        .map(|share| format!(r"\\{share}"))
        .or_else(|| root.strip_prefix(r"\\?\").map(str::to_owned))
        .unwrap_or_else(|| root.to_owned());
    let scope = if let Some(share) = root.strip_prefix(r"\\") {
        format!("file://{}", share.replace('\\', "/"))
    } else if root.as_bytes().get(1) == Some(&b':') {
        format!("file:{}", root.replace('\\', "/"))
    } else {
        return None;
    };
    let mut like = String::with_capacity(part.len() + 2);
    for c in part.chars() {
        match c {
            '%' | '_' | '[' => {
                like.push('[');
                like.push(c);
                like.push(']');
            }
            c => like.push(c),
        }
    }
    let quoted = |text: &str| text.replace('\'', "''");
    Some(format!(
        "SELECT TOP {MOST} System.ItemPathDisplay FROM SystemIndex \
         WHERE SCOPE='{}' AND System.FileName LIKE '%{}%'",
        quoted(&scope),
        quoted(&like),
    ))
}

/// Windows Search's OLE DB provider (`Search.CollatorDSO`): a command of
/// its SQL, its rows read a batch at a time.
#[cfg(windows)]
#[allow(unsafe_code)] // OLE DB, through COM.
mod oledb {
    use super::{CancelToken, MOST, PathBuf};
    use ::windows::Win32::Foundation::{E_ABORT, E_FAIL};
    use ::windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use ::windows::Win32::System::Search::{
        DB_S_ENDOFROWSET, DBACCESSOR_ROWDATA, DBBINDING, DBMEMOWNER_CLIENTOWNED,
        DBPARAMIO_NOTPARAM, DBPART_LENGTH, DBPART_STATUS, DBPART_VALUE, DBSTATUS_S_OK, DBTYPE_WSTR,
        HACCESSOR, IAccessor, ICommand, ICommandText, IDBCreateCommand, IDBCreateSession,
        IDBInitialize, IDataInitialize, IRowset, MSDAINITIALIZE,
    };
    use ::windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface};
    use crossbeam_channel::{Receiver, Sender};
    use std::os::windows::ffi::OsStringExt;

    /// What opens Windows Search's catalog, as Windows documents it.
    const CONNECTION: &str =
        "Provider=Search.CollatorDSO;Extended Properties='Application=Windows';";

    /// OLE DB's dialect of a command's text that its provider reads by
    /// default (`DBGUID_DEFAULT`), which the `windows` crate does not name.
    const DBGUID_DEFAULT: GUID = GUID::from_u128(0xc8b521fb_5cf3_11ce_ade5_00aa0044773d);

    /// How many rows are asked at once.
    const BATCH: usize = 256;

    /// The longest path Windows has, in UTF-16 units.
    const LONGEST: usize = 32_767;

    /// A row as its accessor binds it: its one column's status, length in
    /// bytes and text.
    #[repr(C)]
    struct Row {
        status: u32,
        length: usize,
        value: [u16; LONGEST + 1],
    }

    /// One question asked of Windows Search at a time in the process,
    /// held while it is asked.
    pub(super) struct Turn(());

    /// The one turn, in a channel of one: taken out while held.
    static TURN: std::sync::LazyLock<(Sender<()>, Receiver<()>)> = std::sync::LazyLock::new(|| {
        let (give, take) = crossbeam_channel::bounded(1);
        let _ = give.send(());
        (give, take)
    });

    impl Turn {
        /// The turn, once the question before ended; `None` once `cancel`
        /// is cancelled first.
        pub(super) fn take(cancel: &CancelToken) -> Option<Turn> {
            if cancel.is_cancelled() {
                return None;
            }
            let cancelled = cancel.subscribe();
            crossbeam_channel::select! {
                recv(TURN.1) -> taken => taken.ok().map(|()| Turn(())),
                recv(cancelled.receiver()) -> _ => None,
            }
        }
    }

    impl Drop for Turn {
        fn drop(&mut self) {
            let _ = TURN.0.send(());
        }
    }

    /// COM joined by this thread, in the multithreaded apartment OLE DB
    /// needs, left as this is dropped where it was joined (a thread already
    /// in it is joined again, `S_FALSE`): a question is asked on a thread of
    /// its own, which ends after it.
    struct Apartment(bool);

    impl Apartment {
        fn join() -> Apartment {
            // SAFETY: COM for this thread, left on drop.
            Apartment(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
        }
    }

    impl Drop for Apartment {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: the apartment joined above, left once, every
                // object of it let go of before (declared after it).
                unsafe { CoUninitialize() };
            }
        }
    }

    /// A command, carried to the thread that cancels it.
    struct Cancelled(ICommand);

    // SAFETY: the command was made in the multithreaded apartment, whose
    // objects any of its threads may call, and is carried to a thread that
    // joins it before calling it (`Canceller`); OLE DB's `ICommand::Cancel`
    // is meant to be called from another thread while `Execute` runs.
    unsafe impl Send for Cancelled {}

    /// A thread of the apartment holding the command from when it is made,
    /// which cancels it once the question's token is cancelled, and lets
    /// it go where it joined the apartment: nothing of COM is touched on
    /// the thread that cancels the token (the window's, which is in an
    /// apartment of its own). It ends with the question (dropped).
    struct Canceller {
        _asked: Sender<()>,
    }

    impl Canceller {
        fn start(command: Cancelled, cancel: &CancelToken) -> Canceller {
            let (asked, done) = crossbeam_channel::bounded::<()>(0);
            let cancelled = cancel.subscribe();
            let _ = std::thread::Builder::new()
                .name("windows-search-cancel".to_owned())
                .spawn(move || {
                    let _apartment = Apartment::join();
                    let command = command;
                    crossbeam_channel::select! {
                        recv(cancelled.receiver()) -> _ => {
                            // SAFETY: a command of the apartment, cancelled
                            // once.
                            let _ = unsafe { command.0.Cancel() };
                        }
                        recv(done) -> _ => {}
                    }
                    // Let go of before the apartment is left.
                    drop(command);
                });
            Canceller { _asked: asked }
        }
    }

    /// The paths `sql` names, at most [`MOST`], read until `cancel`; where
    /// it fails, the failure's code, the error it was let go of in the
    /// apartment (it holds the thread's error information, a COM object).
    pub(super) fn rows(sql: &str, cancel: &CancelToken) -> Result<Vec<PathBuf>, HRESULT> {
        let _apartment = Apartment::join();
        asked(sql, cancel).map_err(|error| error.code())
    }

    /// [`rows`], in the apartment.
    fn asked(sql: &str, cancel: &CancelToken) -> ::windows::core::Result<Vec<PathBuf>> {
        // SAFETY: the system's class, asked for the interface it serves.
        let init: IDataInitialize =
            unsafe { CoCreateInstance(&MSDAINITIALIZE, None, CLSCTX_INPROC_SERVER) }?;
        let mut source: Option<IUnknown> = None;
        // SAFETY: the source written where asked, of the interface asked.
        unsafe {
            init.GetDataSource(
                None::<&IUnknown>,
                CLSCTX_INPROC_SERVER.0,
                &HSTRING::from(CONNECTION),
                &IDBInitialize::IID,
                &raw mut source,
            )
        }?;
        let source: IDBInitialize = source.ok_or(E_FAIL)?.cast()?;
        // SAFETY: a source made above, initialized once.
        unsafe { source.Initialize() }?;
        let sessions: IDBCreateSession = source.cast()?;
        // SAFETY: a session of the interface asked.
        let session: IDBCreateCommand =
            unsafe { sessions.CreateSession(None::<&IUnknown>, &IDBCreateCommand::IID) }?.cast()?;
        // SAFETY: a command of the interface asked.
        let command: ICommandText =
            unsafe { session.CreateCommand(None::<&IUnknown>, &ICommandText::IID) }?.cast()?;
        // SAFETY: the text copied by the provider.
        unsafe { command.SetCommandText(&DBGUID_DEFAULT, &HSTRING::from(sql)) }?;
        // Cancelled as it runs, and as its rows are read: an index that
        // takes long, a service starting or busy.
        let _canceller = Canceller::start(Cancelled(command.cast()?), cancel);
        if cancel.is_cancelled() {
            return Err(E_ABORT.into());
        }
        let mut rowset: Option<IUnknown> = None;
        // SAFETY: the rows written where asked, of the interface asked.
        unsafe {
            command.Execute(
                None::<&IUnknown>,
                &IRowset::IID,
                None,
                None,
                Some(&raw mut rowset),
            )
        }?;
        let rowset: IRowset = rowset.ok_or(E_FAIL)?.cast()?;
        read(&rowset, cancel)
    }

    /// The rows' paths, through an accessor of their one column.
    fn read(rowset: &IRowset, cancel: &CancelToken) -> ::windows::core::Result<Vec<PathBuf>> {
        let accessor: IAccessor = rowset.cast()?;
        let binding = DBBINDING {
            iOrdinal: 1,
            obValue: std::mem::offset_of!(Row, value),
            obLength: std::mem::offset_of!(Row, length),
            obStatus: std::mem::offset_of!(Row, status),
            pTypeInfo: std::mem::ManuallyDrop::new(None),
            pObject: std::ptr::null_mut(),
            pBindExt: std::ptr::null_mut(),
            dwPart: (DBPART_VALUE.0 | DBPART_LENGTH.0 | DBPART_STATUS.0).cast_unsigned(),
            dwMemOwner: DBMEMOWNER_CLIENTOWNED.0.cast_unsigned(),
            eParamIO: DBPARAMIO_NOTPARAM.0.cast_unsigned(),
            cbMaxLen: std::mem::size_of::<[u16; LONGEST + 1]>(),
            dwFlags: 0,
            wType: u16::try_from(DBTYPE_WSTR.0).unwrap_or_default(),
            bPrecision: 0,
            bScale: 0,
        };
        let mut handle = HACCESSOR::default();
        // SAFETY: one binding, of a row the size of `Row`.
        unsafe {
            accessor.CreateAccessor(
                DBACCESSOR_ROWDATA.0.cast_unsigned(),
                1,
                &raw const binding,
                std::mem::size_of::<Row>(),
                &raw mut handle,
                None,
            )
        }?;
        // SAFETY: zeroes are a `Row`: integers alone.
        let mut row: Box<Row> = unsafe { Box::new_zeroed().assume_init() };
        let mut paths = Vec::new();
        let mut rows = [0usize; BATCH];
        let read = loop {
            if cancel.is_cancelled() {
                break Ok(());
            }
            let mut obtained = 0usize;
            let mut at = rows.as_mut_ptr();
            // SAFETY: the handles of at most `BATCH` rows written into
            // `rows`, the array `at` points to (a provider given an array
            // fills it). Called through the table: the crate's binding
            // passes a slice where OLE DB takes a pointer to the array.
            let got = unsafe {
                (rowset.vtable().GetNextRows)(
                    rowset.as_raw(),
                    0,
                    0,
                    isize::try_from(BATCH).unwrap_or(1),
                    &raw mut obtained,
                    &raw mut at,
                )
            };
            if let Err(error) = got.ok() {
                break Err(error);
            }
            let obtained = obtained.min(BATCH);
            for &hrow in &rows[..obtained] {
                // SAFETY: the row read into `row` as the accessor binds it.
                let fetched =
                    unsafe { rowset.GetData(hrow, handle, (&raw mut *row).cast()) }.is_ok();
                if fetched && row.status == DBSTATUS_S_OK.0.cast_unsigned() {
                    let units = (row.length / 2).min(LONGEST);
                    paths.push(PathBuf::from(std::ffi::OsString::from_wide(
                        &row.value[..units],
                    )));
                }
            }
            // SAFETY: the handles obtained above, let go of once read.
            let _ = unsafe {
                rowset.ReleaseRows(
                    obtained,
                    rows.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if got == DB_S_ENDOFROWSET || obtained < BATCH || paths.len() >= MOST {
                break Ok(());
            }
        };
        // SAFETY: the accessor made above, let go of once.
        let _ = unsafe { accessor.ReleaseAccessor(handle, None) };
        read.map(|()| paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its SQL asks below a drive's folder or a share's, a quote doubled
    /// and `LIKE`'s wildcards in brackets; nothing of a root of no drive.
    #[test]
    fn windows_search_is_asked_below_the_root_for_a_part_of_the_name() {
        let asked = sql(Path::new(r"C:\Users\it's me\Été"), "50%_off [draft]").unwrap();
        assert_eq!(
            asked,
            format!(
                "SELECT TOP {MOST} System.ItemPathDisplay FROM SystemIndex \
                 WHERE SCOPE='file:C:/Users/it''s me/Été' \
                 AND System.FileName LIKE '%50[%][_]off [[]draft]%'"
            )
        );
        let share = sql(Path::new(r"\\?\UNC\server\share\a"), "x").unwrap();
        assert!(share.contains("SCOPE='file://server/share/a'"), "{share}");
        let verbatim = sql(Path::new(r"\\?\D:\b"), "x").unwrap();
        assert!(verbatim.contains("SCOPE='file:D:/b'"), "{verbatim}");
        assert_eq!(sql(Path::new("relative"), "x"), None);
    }

    /// Asked through OLE DB, Windows Search names only files below the
    /// root holding the part, or nothing where it does not run (Wine has
    /// no Windows Search, nor a CI runner whose service is off), at once.
    #[cfg(windows)]
    #[test]
    fn windows_search_answers_below_the_root_or_not_at_all() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("l'été invoice.txt"), "x").unwrap();
        let started = std::time::Instant::now();
        let named = names_holding(tmp.path(), "invoice", &CancelToken::new());
        assert!(started.elapsed() < std::time::Duration::from_secs(30));
        for path in named.unwrap_or_default() {
            assert!(path.starts_with(tmp.path()), "{path:?}");
            let name = path.file_name().unwrap().to_string_lossy().to_lowercase();
            assert!(name.contains("invoice"), "{path:?}");
        }
    }

    /// One question at a time: one asked while another holds the turn
    /// waits for it, and leaves with its token, answering nothing.
    #[cfg(windows)]
    #[test]
    fn a_question_waiting_its_turn_leaves_with_its_token() {
        let tmp = tempfile::tempdir().unwrap();
        let held = oledb::Turn::take(&CancelToken::new()).unwrap();
        let cancel = CancelToken::new();
        let asked = {
            let (root, cancel) = (tmp.path().to_path_buf(), cancel.clone());
            std::thread::spawn(move || names_holding(&root, "invoice", &cancel))
        };
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!asked.is_finished(), "it waits its turn");
        cancel.cancel();
        assert_eq!(asked.join().unwrap(), None);
        drop(held);
        assert!(
            oledb::Turn::take(&CancelToken::new()).is_some(),
            "given back"
        );
    }
}
