//! Windows' applications: which open a type and which is its default, as
//! the shell answers (`SHAssocEnumHandlers`), asked on a worker once a
//! type of a catalog ([`Catalog::from_system`]). Windows lists no
//! applications ahead: each is named with the types it opens, and the
//! catalog keeps it from then on. Those it recommends for a type come
//! first, then every other it registers for it (what Other Application…
//! lists). A file opens with one through its handler, given the files as
//! Explorer gives them (`IAssocHandler::Invoke`, their data object). A
//! program cannot choose a default since Windows 8: Always use for… hands
//! the file to Windows' own Open with dialog (`SHOpenWithDialog`), where
//! the user chooses it.
//!
//! Wine's shell lists no handlers: the full checks' Windows job asks a
//! runner's system (`windows_applications_open_its_types`); the rest is
//! compiled only.
//!
//! The shell's calls take raw pointers and hand texts over: each
//! `unsafe` block says why its call is sound, and nothing unsafe leaves
//! the module.

use std::path::{Path, PathBuf};

use ::windows::Win32::Foundation::ERROR_CANCELLED;
use ::windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx, IDataObject,
};
use ::windows::Win32::UI::Shell::Common::ITEMIDLIST;
use ::windows::Win32::UI::Shell::{
    ASSOC_FILTER, ASSOC_FILTER_NONE, ASSOC_FILTER_RECOMMENDED, BHID_DataObject, IAssocHandler,
    OAIF_ALLOW_REGISTRATION, OAIF_EXEC, OAIF_FORCE_REGISTRATION, OAIF_REGISTER_EXT, OPENASINFO,
    SHAssocEnumHandlers, SHCreateShellItemArrayFromIDLists, SHOpenWithDialog, SHParseDisplayName,
};
use ::windows::core::{HRESULT, HSTRING, PCWSTR, PWSTR};

use super::{Application, Catalog, Handler, Handlers, Stamp};
use crate::mime::Mime;

/// The most handlers read for one extension: more than a machine has.
const MOST: usize = 256;

/// The catalog of what the shell answers, type by type: none listed
/// ahead.
pub(super) fn load() -> Catalog {
    Catalog::from_system(Vec::new(), ask)
}

/// What the catalog is read from: nothing but the languages the names are
/// said in. The shell is asked again for a type once a default changes
/// (`Catalog::forget_answers`).
pub(super) fn stamp() -> Stamp {
    Stamp(Vec::new(), skwir_core::locale::revision())
}

/// `work` on a thread of its own, in a single-threaded apartment, as the
/// shell's objects and dialogs ask; the worker's apartment left as it
/// was. `None` where COM could not start there.
#[allow(unsafe_code)]
fn in_apartment<T: Send>(work: impl FnOnce() -> T + Send) -> Option<T> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("skwir-shell".into())
            .spawn_scoped(scope, || {
                // SAFETY: COM started on this thread, and ended on it
                // after `work`, whose objects are all let go of by then.
                unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()? };
                let done = work();
                // SAFETY: as above.
                unsafe { CoUninitialize() };
                Some(done)
            })
            .ok()?
            .join()
            .ok()
            .flatten()
    })
}

/// The extension files of type `mime` are named by, with its dot: the
/// registry's, else the database's.
fn extension_of(mime: &str) -> Option<String> {
    crate::mime::extensions(&Mime(mime.to_owned()))
        .into_iter()
        .next()
        .map(|extension| format!(".{extension}"))
}

/// What opens files of type `mime`: those Windows recommends first, then
/// every other it registers for it, each once; and the default.
fn ask(mime: &str) -> Handlers {
    let Some(extension) = extension_of(mime) else {
        return Handlers::default();
    };
    in_apartment(|| {
        let mut apps: Vec<Handler> = Vec::new();
        for filter in [ASSOC_FILTER_RECOMMENDED, ASSOC_FILTER_NONE] {
            for handler in handlers(Some(&extension), filter) {
                if let Some(named) = named(&handler)
                    && !apps.iter().any(|app| app.id == named.id)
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

/// The handlers of `*.extension` (every extension's where none), as
/// `filter` asks. On an apartment's thread.
#[allow(unsafe_code)]
fn handlers(extension: Option<&str>, filter: ASSOC_FILTER) -> Vec<IAssocHandler> {
    let wide = extension.map(HSTRING::from);
    let named = wide
        .as_ref()
        .map_or(PCWSTR::null(), |wide| PCWSTR(wide.as_ptr()));
    // SAFETY: a NUL-terminated extension that outlives the call, or none.
    let Ok(all) = (unsafe { SHAssocEnumHandlers(named, filter) }) else {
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

/// Open `files` with `app`, through its handler for the first file's
/// extension (every extension's for a file named with none): the shell
/// starts it with them, as Explorer's Open with does.
///
/// # Errors
/// When the handler is not registered any more, or the shell refused.
#[allow(unsafe_code)]
pub(super) fn launch(app: &Application, files: &[PathBuf]) -> anyhow::Result<()> {
    let extension = files
        .first()
        .and_then(|file| file.extension())
        .map(|extension| format!(".{}", extension.to_string_lossy()));
    in_apartment(|| {
        let handler = handlers(extension.as_deref(), ASSOC_FILTER_NONE)
            .into_iter()
            .find(|handler| name_of(handler).as_deref() == Some(app.id.as_str()))
            .ok_or_else(|| {
                anyhow::Error::from(skwir_core::words!(
                    apps_windows_not_registered = "Windows no longer opens these files with { $app }",
                    app = app.name.clone(),
                    note = "Why a file did not open with the application chosen, on Windows: the application no longer registers itself for the file's type (removed or changed meanwhile). app: the application's name."
                ))
            })?;
        let files = data_object(files)?;
        // SAFETY: the files' data object, held for the call.
        unsafe { handler.Invoke(&files) }?;
        Ok(())
    })
    .unwrap_or_else(|| Err(no_shell()))
}

/// Why nothing was asked of the shell: COM did not start for it.
fn no_shell() -> anyhow::Error {
    skwir_core::words!(
        apps_windows_no_shell = "Windows' shell did not answer",
        note = "Why an application could not be asked to open a file, or Windows' Open with dialog could not be shown: the system's shell (COM) did not start."
    )
    .into()
}

/// The files as the shell hands them to a program: their data object,
/// made of their items.
#[allow(unsafe_code)]
fn data_object(files: &[PathBuf]) -> anyhow::Result<IDataObject> {
    let mut lists: Vec<*mut ITEMIDLIST> = Vec::with_capacity(files.len());
    let parsed: anyhow::Result<()> = files.iter().try_for_each(|file| {
        let name = HSTRING::from(file.as_os_str());
        let mut list = std::ptr::null_mut();
        // SAFETY: a NUL-terminated path that outlives the call, no bind
        // context, and where the shell writes the item's list, ours to
        // free.
        unsafe { SHParseDisplayName(&name, None::<&IBindCtx>, &raw mut list, 0, None) }?;
        lists.push(list);
        Ok(())
    });
    let made = parsed.and_then(|()| {
        let lists: Vec<*const ITEMIDLIST> = lists.iter().map(|list| list.cast_const()).collect();
        // SAFETY: the lists parsed above, alive until freed below.
        let items = unsafe { SHCreateShellItemArrayFromIDLists(&lists) }?;
        // SAFETY: no bind context; the data object's interface.
        Ok(unsafe { items.BindToHandler::<_, IDataObject>(None::<&IBindCtx>, &BHID_DataObject) }?)
    });
    for list in lists {
        // SAFETY: each list the shell allocated for us, freed once.
        unsafe { CoTaskMemFree(Some(list.cast_const().cast())) };
    }
    made
}

/// Hand `file` to Windows' own Open with dialog, where the user chooses
/// the application: with `open`, Always use this app making it the
/// default and the file opening with it; else the choice made the default
/// and nothing opened (Properties' Change…). False where the dialog was
/// closed with no choice. Waits for the dialog: call from a worker.
///
/// # Errors
/// When the shell could not show it.
#[allow(unsafe_code)]
pub(super) fn choose_default(file: &Path, open: bool) -> anyhow::Result<bool> {
    in_apartment(|| {
        let name = HSTRING::from(file.as_os_str());
        let info = OPENASINFO {
            pcszFile: PCWSTR(name.as_ptr()),
            pcszClass: PCWSTR::null(),
            oaifInFlags: OAIF_ALLOW_REGISTRATION
                | OAIF_REGISTER_EXT
                | if open {
                    OAIF_EXEC
                } else {
                    OAIF_FORCE_REGISTRATION
                },
        };
        // SAFETY: a structure naming a NUL-terminated path that outlives
        // the dialog, no owner window.
        match unsafe { SHOpenWithDialog(None, &raw const info) } {
            Ok(()) => Ok(true),
            Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Ok(false),
            Err(e) => Err(e.into()),
        }
    })
    .unwrap_or_else(|| Err(no_shell()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Windows answers (the full checks' Windows job, on GitHub's
    /// runner): Notepad opens plain text, by its program's path, named,
    /// and plain text has a default. Wine's shell lists no handlers.
    #[test]
    fn windows_applications_open_its_types() {
        if skwir_core::system::under_wine("the shell's handlers (SHAssocEnumHandlers)") {
            return;
        }
        let catalog = load();
        let opens: Vec<&Application> = catalog.for_type("text/plain");
        assert!(
            opens
                .iter()
                .any(|app| app.id.to_ascii_lowercase().ends_with("notepad.exe")),
            "{:?}",
            opens.iter().map(|app| &app.id).collect::<Vec<_>>()
        );
        assert!(opens.iter().all(|app| !app.name.is_empty()));
        let default = catalog.default_for("text/plain");
        assert!(default.is_some(), "plain text opens with something");
        let notepad = opens
            .iter()
            .find(|app| app.id.to_ascii_lowercase().ends_with("notepad.exe"))
            .unwrap();
        assert!(catalog.get(&notepad.id).is_some(), "kept once named");
    }
}
