//! Windows' applications: which open the files named with an extension,
//! and which is their default, as the shell answers
//! (`SHAssocEnumHandlers`), asked on a worker once an extension of a
//! catalog ([`Catalog::from_system_by_names`]), as Explorer asks: a
//! file's own extension (`.jpeg`, not JPEG images' `.jpg`), a type by
//! the extension its files are named by. Windows lists no applications
//! ahead: each is named with what it opens, and the catalog keeps it from
//! then on. Those it recommends come first, then every other it registers
//! (what Other Application… lists). A file opens with one through its
//! handler, given the files as Explorer gives them (`IAssocHandler::Invoke`,
//! their data object): the handler for the files' own extension, else for
//! one it was named for (an application listed for a parent type), else
//! its program, started with the files. A program cannot choose a default
//! since Windows 8: Always use for… hands the file to Windows' own Open
//! with dialog (`SHOpenWithDialog`), where the user chooses it.
//!
//! Every call to the shell is made on its thread, `skwir-shell`, and the
//! dialog on a thread of its own, so the shell's serves on while it is
//! open (`crate::windows::shell`): a handler that goes on after `Invoke`
//! returns (a DDE conversation, a `DelegateExecute` object) finds its
//! apartment there. One dialog at a time: a second is refused while one
//! is open.
//!
//! Wine's shell lists no handlers: the full checks' Windows job asks a
//! runner's system (`windows_applications_open_its_types`); the threads
//! are tried under Wine; opening and the dialog are compiled only.
//!
//! The shell's calls take raw pointers and hand texts over: each
//! `unsafe` block says why its call is sound, and nothing unsafe leaves
//! the module.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use ::windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use ::windows::Win32::System::Com::{CoTaskMemFree, IBindCtx, IDataObject};
use ::windows::Win32::UI::Shell::Common::ITEMIDLIST;
use ::windows::Win32::UI::Shell::{
    ASSOC_FILTER, ASSOC_FILTER_NONE, ASSOC_FILTER_RECOMMENDED, BHID_DataObject, IAssocHandler,
    OAIF_ALLOW_REGISTRATION, OAIF_EXEC, OAIF_FORCE_REGISTRATION, OAIF_REGISTER_EXT,
    OPEN_AS_INFO_FLAGS, OPENASINFO, SHAssocEnumHandlers, SHCreateShellItemArrayFromIDLists,
    SHOpenWithDialog, SHParseDisplayName,
};
use ::windows::core::{HRESULT, HSTRING, PCWSTR, PWSTR};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, IsWindow,
};

use super::{Application, Catalog, Handler, Handlers, Stamp};
use crate::mime::Mime;
use crate::windows::shell::{no_shell, on_dialogs, on_shell, plain};

/// The most handlers read for one extension: more than a machine has.
const MOST: usize = 256;

/// The catalog of what the shell answers, extension by extension: none
/// listed ahead.
pub(super) fn load() -> Catalog {
    Catalog::from_system_by_names(Vec::new(), ask, extension_of)
}

/// What the catalog is read from: nothing but the languages the names are
/// said in. The shell is asked again once a default changes
/// (`Catalog::forget_answers`).
pub(super) fn stamp() -> Stamp {
    Stamp(Vec::new(), skwir_core::locale::revision())
}

// ------------------------------------------------------ what opens what

/// The extension files of type `mime` are named by, with its dot: the
/// registry's, else the database's.
fn extension_of(mime: &str) -> Option<String> {
    crate::mime::extensions(&Mime(mime.to_owned()))
        .into_iter()
        .next()
        .map(|extension| format!(".{extension}"))
}

/// What opens files named `*.extension` (with its dot): those Windows
/// recommends first, then every other it registers for it, each once; and
/// the default.
fn ask(extension: &str) -> Handlers {
    let extension = extension.to_owned();
    on_shell(move || {
        let mut apps: Vec<Handler> = Vec::new();
        let mut seen = HashSet::new();
        for filter in [ASSOC_FILTER_RECOMMENDED, ASSOC_FILTER_NONE] {
            for handler in handlers(&extension, filter) {
                if let Some(named) = named(&handler)
                    && seen.insert(named.id.clone())
                {
                    apps.push(named);
                }
            }
        }
        let default = default_of(&extension, &apps);
        Handlers { apps, default }
    })
    .unwrap_or_default()
}

/// The handlers of `*.extension`, as `filter` asks. On the shell's
/// thread.
#[allow(unsafe_code)]
fn handlers(extension: &str, filter: ASSOC_FILTER) -> Vec<IAssocHandler> {
    let wide = HSTRING::from(extension);
    // SAFETY: a NUL-terminated extension that outlives the call.
    let Ok(all) = (unsafe { SHAssocEnumHandlers(&wide, filter) }) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    while out.len() < MOST {
        let mut one = [None];
        let mut fetched = 0u32;
        // SAFETY: room for one handler, and the count of those written.
        if unsafe { all.Next(&mut one, Some(&raw mut fetched)) }.is_err() || fetched == 0 {
            break;
        }
        out.extend(one[0].take());
    }
    out
}

/// A text the shell allocated, read and freed; `None` where it is empty.
#[allow(unsafe_code)]
fn taken(text: PWSTR) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated text the shell allocated with
    // `CoTaskMemAlloc`, read once, then freed here, ours to free.
    let read = unsafe { text.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(text.0.cast_const().cast())) };
    read.filter(|text| !text.is_empty())
}

/// What the handler's application is called: its name the shell's
/// (the program's path, or a Store application's identity), which finds
/// it again to open files with.
#[allow(unsafe_code)]
fn name_of(handler: &IAssocHandler) -> Option<String> {
    // SAFETY: the handler's own text, handed over (`taken`).
    taken(unsafe { handler.GetName() }.ok()?)
}

/// The handler as the catalog keeps its application: named as Explorer
/// names it, drawn with its own icon.
#[allow(unsafe_code)]
fn named(handler: &IAssocHandler) -> Option<Handler> {
    let id = name_of(handler)?;
    let source = PathBuf::from(&id);
    // SAFETY: the handler's own text, handed over (`taken`).
    let name = unsafe { handler.GetUIName() }
        .ok()
        .and_then(taken)
        .or_else(|| Some(source.file_stem()?.to_string_lossy().into_owned()))?;
    let mut at = PWSTR::null();
    let mut index = 0;
    // SAFETY: where the shell writes the icon's file (handed over) and its
    // index in it.
    let icon = unsafe { handler.GetIconLocation(&raw mut at, &raw mut index) }
        .ok()
        .and_then(|()| taken(at))
        .filter(|file| Path::new(file).is_absolute())
        .or_else(|| source.is_absolute().then(|| id.clone()));
    Some(Handler {
        path: source.clone(),
        id: Some(id.clone()),
        app: Some(Application {
            id,
            name,
            generic_name: None,
            // Drawn as the shell draws the program (`system_icons`).
            icon,
            exec: String::new(),
            terminal: false,
            working_dir: None,
            mime_types: Vec::new(),
            shown: true,
            source,
            package: false,
            addresses: false,
        }),
    })
}

/// The default among `apps`: the program the shell opens `*.extension`
/// with, or the Store application it names.
fn default_of(extension: &str, apps: &[Handler]) -> Option<Handler> {
    let program = crate::windows::classes::executable(extension);
    let store = crate::windows::classes::app_id(extension);
    let is =
        |id: &str, said: Option<&String>| said.is_some_and(|said| said.eq_ignore_ascii_case(id));
    apps.iter()
        .find(|app| {
            let id = app.id.as_deref().unwrap_or_default();
            is(id, program.as_ref()) || is(id, store.as_ref())
        })
        .cloned()
}

// ------------------------------------------------------ opening

/// Open `files` with `app` as Explorer's Open with does, through its
/// handler (the shell starts it with them): the handler for the first
/// file's own extension, else for one of those it was named for
/// (`reached`, [`Catalog::launch`]); where none names it any more, its
/// program, started with the files.
///
/// # Errors
/// When the shell refused, the program could not start, or nothing
/// reaches the application any more (a Store application removed).
pub(super) fn launch(
    app: &Application,
    files: &[PathBuf],
    reached: &[String],
) -> anyhow::Result<()> {
    let own = files
        .first()
        .and_then(|file| file.file_name())
        .and_then(super::extension_of_name);
    let ways = super::ways_in(own.as_deref(), reached);
    let (id, handed) = (app.id.clone(), files.to_vec());
    let invoked = on_shell(move || invoke(&id, &ways, &handed)).ok_or_else(no_shell)??;
    if invoked {
        return Ok(());
    }
    let Some(program) = super::program_of(app) else {
        anyhow::bail!(skwir_core::words!(
            apps_windows_gone = "{ $app } could not be started: Windows no longer lists it",
            app = app.name.clone(),
            note = "Why files did not open with the application chosen, on Windows: listed when the menu or the chooser was shown, it is no longer among the applications Windows names for these files nor for those it was listed for (removed meanwhile), and it is no program Skwir can start itself (a Store application). app: the application's name."
        ));
    };
    let dir = files
        .first()
        .and_then(|file| file.parent())
        .map(Path::to_path_buf)
        .or_else(skwir_core::os_path::home);
    let mut command = crate::process::command(program);
    command
        .args(files)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    crate::process::spawn_detached(&mut command).map_err(|e| super::launch_failed(&app.name, e))
}

/// Hand `files` to the handler named `id` of the first of `extensions`
/// whose handlers name it. False where none does. On the shell's thread.
#[allow(unsafe_code)]
fn invoke(id: &str, extensions: &[String], files: &[PathBuf]) -> anyhow::Result<bool> {
    let Some(handler) = extensions.iter().find_map(|extension| {
        handlers(extension, ASSOC_FILTER_NONE)
            .into_iter()
            .find(|handler| name_of(handler).as_deref() == Some(id))
    }) else {
        return Ok(false);
    };
    let files = data_object(files)?;
    // SAFETY: the files' data object, held for the call.
    unsafe { handler.Invoke(&files) }.map_err(|e| plain(&e))?;
    Ok(true)
}

/// The files as the shell hands them to a program: their data object,
/// made of their items. On the shell's thread.
#[allow(unsafe_code)]
fn data_object(files: &[PathBuf]) -> anyhow::Result<IDataObject> {
    let mut lists: Vec<*mut ITEMIDLIST> = Vec::with_capacity(files.len());
    let parsed: anyhow::Result<()> = files.iter().try_for_each(|file| {
        let name = HSTRING::from(file.as_os_str());
        let mut list = std::ptr::null_mut();
        // SAFETY: a NUL-terminated path that outlives the call, no bind
        // context, and where the shell writes the item's list, ours to
        // free.
        unsafe { SHParseDisplayName(&name, None::<&IBindCtx>, &raw mut list, 0, None) }
            .map_err(|e| plain(&e))?;
        lists.push(list);
        Ok(())
    });
    let made = parsed.and_then(|()| {
        let lists: Vec<*const ITEMIDLIST> = lists.iter().map(|list| list.cast_const()).collect();
        // SAFETY: the lists parsed above, alive until freed below.
        let items = unsafe { SHCreateShellItemArrayFromIDLists(&lists) }.map_err(|e| plain(&e))?;
        // SAFETY: no bind context; the data object's interface.
        unsafe { items.BindToHandler::<_, IDataObject>(None::<&IBindCtx>, &BHID_DataObject) }
            .map_err(|e| plain(&e))
    });
    for list in lists {
        // SAFETY: each list the shell allocated for us, freed once.
        unsafe { CoTaskMemFree(Some(list.cast_const().cast())) };
    }
    made
}

// ------------------------------------------------------ the dialog

/// A window of Skwir's that a dialog of the system's is shown over: the
/// one in front when the user asked, kept by its handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner(isize);

impl Owner {
    /// The window in front, where it is one of Skwir's: the one a command
    /// was given from, asked as it is given (by a key, a menu or a
    /// click); none where another program's is (a script's call).
    #[allow(unsafe_code)]
    #[must_use]
    pub fn in_front() -> Option<Self> {
        // SAFETY: no arguments: the window in front, or none.
        let window = unsafe { GetForegroundWindow() };
        if window.is_null() {
            return None;
        }
        let mut process = 0u32;
        // SAFETY: a window's handle, maybe gone since (no process then),
        // and where its process is written.
        unsafe { GetWindowThreadProcessId(window, &raw mut process) };
        (process == std::process::id()).then_some(Owner(window as isize))
    }

    /// Its handle, where the window is still there. On the thread that
    /// shows the dialog over it.
    #[allow(unsafe_code)]
    fn window(self) -> Option<HWND> {
        let window = self.0 as *mut core::ffi::c_void;
        // SAFETY: a handle that named a window: true while it still does.
        (unsafe { IsWindow(window) } != 0).then_some(HWND(window))
    }
}

/// What the Open with dialog is asked to do. With `open` (Open With's
/// Always use for…), open the file with what is chosen, its Always box
/// as Windows offers it: opening with an application never changes the
/// default unless the user ticks it there. Else (Properties' Change…,
/// asked for the default alone) make what is chosen the default, the box
/// ticked and fixed, as Explorer's own Change… does.
fn dialog_flags(open: bool) -> OPEN_AS_INFO_FLAGS {
    if open {
        OAIF_ALLOW_REGISTRATION | OAIF_REGISTER_EXT | OAIF_EXEC
    } else {
        OAIF_FORCE_REGISTRATION | OAIF_REGISTER_EXT
    }
}

/// Whether Windows' Open with dialog is open ([`Showing`]).
static SHOWING: AtomicBool = AtomicBool::new(false);

/// Windows' Open with dialog while it is open: one at a time.
struct Showing;

impl Showing {
    /// The dialog's turn, where none is open. Made only then: a guard
    /// made and dropped would mark the open one closed.
    fn take() -> Option<Self> {
        if SHOWING.swap(true, Ordering::AcqRel) {
            None
        } else {
            Some(Showing)
        }
    }
}

impl Drop for Showing {
    fn drop(&mut self) {
        SHOWING.store(false, Ordering::Release);
    }
}

/// Windows' Open with dialog taken as if it were open, until dropped,
/// and what is said of another asked meanwhile: for tests of what is
/// refused, which show none.
#[cfg(test)]
pub(crate) fn dialog_held() -> Option<(impl Drop, anyhow::Error)> {
    Showing::take().map(|showing| (showing, one_dialog()))
}

/// Why Windows' Open with dialog was not shown.
fn one_dialog() -> anyhow::Error {
    skwir_core::words!(
        apps_windows_dialog_open = "Windows' Open with dialog is already open, waiting for a choice",
        note = "Why Windows' Open with dialog was not shown (Always use for, Properties' Change…): one is open already, waiting for the user's choice."
    )
    .into()
}

/// Hand `file` to Windows' own Open with dialog, over `owner`, where the
/// user chooses what opens the files named with its extension
/// ([`dialog_flags`]). Shown on the dialogs' thread, modal there, so the
/// shell's serves on while it is open; refused while another is open.
/// False where the dialog was closed with no choice. Waits for the
/// dialog: call from a worker.
///
/// # Errors
/// When another is open, or the shell could not show it.
#[allow(unsafe_code)]
pub(super) fn choose_default(
    file: &Path,
    open: bool,
    owner: Option<Owner>,
) -> anyhow::Result<bool> {
    let Some(_showing) = Showing::take() else {
        return Err(one_dialog());
    };
    let file = file.to_path_buf();
    on_dialogs(move || {
        let name = HSTRING::from(file.as_os_str());
        let info = OPENASINFO {
            pcszFile: PCWSTR(name.as_ptr()),
            pcszClass: PCWSTR::null(),
            oaifInFlags: dialog_flags(open),
        };
        let parent = owner.and_then(Owner::window);
        // SAFETY: a structure naming a NUL-terminated path that outlives
        // the dialog, over a window that was there just now (gone since,
        // the dialog has none).
        match unsafe { SHOpenWithDialog(parent, &raw const info) } {
            Ok(()) => Ok(true),
            Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Ok(false),
            Err(e) => Err(plain(&e)),
        }
    })
    .unwrap_or_else(|| Err(no_shell()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::FileType;

    /// What Windows answers (the full checks' Windows job, on GitHub's
    /// runner): Notepad opens plain text, by its program's path, named,
    /// and plain text has a default; asked by a file's own extension, in
    /// any case, alike; and what named it reaches it again. Wine's shell
    /// lists no handlers.
    #[test]
    fn windows_applications_open_its_types() {
        if skwir_core::system::under_wine("the shell's handlers (SHAssocEnumHandlers)") {
            return;
        }
        let catalog = load();
        let is_notepad = |app: &&Application| app.id.to_ascii_lowercase().ends_with("notepad.exe");
        let opens: Vec<&Application> = catalog.for_type("text/plain");
        assert!(
            opens.iter().any(is_notepad),
            "{:?}",
            opens.iter().map(|app| &app.id).collect::<Vec<_>>()
        );
        assert!(opens.iter().all(|app| !app.name.is_empty()));
        let default = catalog.default_for("text/plain");
        assert!(default.is_some(), "plain text opens with something");
        let notepad = opens.iter().copied().find(is_notepad).unwrap();
        assert!(catalog.get(&notepad.id).is_some(), "kept once named");
        assert_eq!(
            catalog.reached_by(notepad),
            [extension_of("text/plain").unwrap()],
            "reached by what named it"
        );
        let named = FileType::named(&Mime("text/plain".into()), "Notes.TXT".as_ref());
        assert!(catalog.for_file(&named).iter().any(is_notepad));
        assert_eq!(
            catalog.default_for_file(&named).map(|app| &app.id),
            default.map(|app| &app.id)
        );
    }

    /// A second Open with dialog is refused while one is open, before
    /// anything is shown, and may be shown once it closed. Wine runs it:
    /// no dialog is shown.
    #[test]
    fn one_open_with_dialog_at_a_time() {
        let showing = Showing::take().expect("none open");
        let refused = choose_default(Path::new("C:\\a.txt"), true, None).expect_err("one is open");
        assert_eq!(refused.to_string(), one_dialog().to_string());
        assert!(Showing::take().is_none(), "still the first's");
        drop(showing);
        assert!(Showing::take().is_some(), "closed: the next may show");
    }
}
