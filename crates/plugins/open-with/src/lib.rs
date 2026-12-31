//! skwir plugin: open-with. Opens entries with the default application,
//! enters directories, opens a terminal in the current directory, and opens
//! files or folders with an application the user chooses.
//!
//! The default application is the catalog's (`Catalog::default_for_lineage`,
//! the desktop's rule), for Open as for the menu that names it: not
//! `xdg-open`'s, which some desktops reduce to a simpler rule that ignores
//! the applications the user added for a type. `xdg-open` opens only what
//! the catalog has no application for.
//!
//! Choosing is the shell's `ui.choose` picker: `open_with.choices` lists
//! the applications for the selection, each choice an `open_with` that
//! names its application, pane and entries. The desktop's catalog of
//! applications is read on a worker and kept until an install or a changed
//! default makes it stale (`skwir_platform::apps::Stamp`).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
#[cfg(unix)]
use skwir_core::app::NotifyAction;
use skwir_core::app::{App, NotifyLevel, PaneArg};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, Outcome, Topic};
use skwir_core::entry::{EntryId, EntryKind};
use skwir_core::fs::reach;
use skwir_core::location::Location;
use skwir_core::os_path::PathArg;
use skwir_core::plugin::Plugin;
use skwir_core::registry::{
    KeyBinding, MenuItem, MenuSource, Property, PropertyAction, property_groups,
};
use skwir_core::scheduler::{Priority, on_window_thread};
use skwir_core::words;
use skwir_core::words::{Arg, Kind, Name, Words};
use skwir_core::workspace::PaneId;
use skwir_platform::apps::{Application, AssociationEdit, Catalog, FileType, Stamp};
use skwir_platform::mime::{self, Mime};

mod file_manager;

const ID: &str = "open-with";

/// Where the applications are read from, and the catalog last read with
/// the stamp it was read at.
#[derive(Debug, Default)]
struct CatalogCache {
    /// Explicit applications directories and lists, most important first,
    /// the lists also where defaults are written (tests); the desktop's
    /// when `None`.
    sources: Option<(Vec<PathBuf>, Vec<PathBuf>)>,
    last: Mutex<Option<(Stamp, Arc<Catalog>)>>,
    /// A worker is reading the catalog again for the menu (`refresh`).
    refreshing: AtomicBool,
    /// The revision of Properties' Opens with (`open_with.properties`),
    /// moved when a default changes.
    properties: Arc<std::sync::atomic::AtomicU64>,
    /// The revision of the menus' Open (`open_with.menu`), moved when the
    /// catalog is read anew or the system answered for a type: a menu
    /// open meanwhile fills in (`MenuSource::revision`).
    menu: Arc<std::sync::atomic::AtomicU64>,
    /// What that worker lives for: until the plugin is disabled.
    work: Mutex<Option<CancelToken>>,
    /// The default file manager's line in Settings (ADR-140).
    file_manager: file_manager::Row,
}

type Cached = Arc<CatalogCache>;

impl CatalogCache {
    fn stamp(&self) -> Stamp {
        match &self.sources {
            Some((dirs, lists)) => Stamp::of(dirs, lists),
            None => Stamp::current(),
        }
    }

    fn load(&self) -> Catalog {
        match &self.sources {
            Some((dirs, lists)) => Catalog::from_paths(dirs, lists),
            None => Catalog::load(),
        }
    }

    /// The catalog last read, as it was: no stat, for the menu, which
    /// cannot wait on the disk.
    fn remembered(&self) -> Option<Arc<Catalog>> {
        self.last
            .lock()
            .as_ref()
            .map(|(_, catalog)| Arc::clone(catalog))
    }

    /// The lists a default may be written to.
    fn user_lists(&self) -> Vec<PathBuf> {
        match &self.sources {
            Some((_, lists)) => lists.clone(),
            #[cfg(target_os = "linux")]
            None => skwir_platform::apps::user_lists(),
            // A Mac's and Windows' defaults are the system's, kept in no
            // list of the user's (`system_default`, `windows_default`).
            #[cfg(not(target_os = "linux"))]
            None => Vec::new(),
        }
    }
}

/// The open-with plugin.
#[derive(Debug, Default)]
pub struct OpenWithPlugin {
    catalog: Cached,
}

#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct OpenArgs {
    #[serde(default)]
    pane: Option<PaneId>,
    /// Entries to open; the selection when omitted.
    #[serde(default)]
    ids: Vec<EntryId>,
    /// Files to open, by absolute path, instead of a pane's entries.
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
    /// An application to hand them all to instead of each one's default:
    /// a Mac's `.app`, a package (ADR-158), by its absolute path. What files
    /// dropped on one ask.
    #[serde(default)]
    with: Option<PathArg>,
}

fn open(args: OpenArgs, cache: &Cached, app: &App) -> anyhow::Result<Outcome> {
    let pane = app.pane_or_active(args.pane);
    if let Some(with) = args.with {
        // Given from outside the window, maybe: whole, never read against
        // a working folder (the opener takes a bare word for a name).
        let with = skwir_core::os_path::absolute(&with)?.to_path_buf();
        return open_in(with, pane, args.ids, args.entries, app);
    }
    // Where opening an entry is not showing where it leads (an application
    // starts), as its location says.
    if args.entries.is_empty()
        && let Some(opens) = app.opens_with(pane)
    {
        let ids: Vec<EntryId> = if args.ids.is_empty() {
            let ws = app.workspace.read();
            let p = ws.pane(pane).ok_or_else(no_such_pane)?;
            p.selection.iter().collect()
        } else {
            args.ids
        };
        anyhow::ensure!(!ids.is_empty(), nothing_to_open());
        return app.dispatch(&opens.with("pane", pane).with("ids", ids));
    }
    if on_window_thread() && !args.entries.is_empty() {
        let lifetime = pane_lifetime(app, pane)?;
        let cache = Arc::clone(cache);
        let cancel = lifetime.clone();
        resolve_named(app, args.entries, &lifetime, move |app, targets| {
            open_targets(pane, targets, &[], cancel, &cache, app).map(|_| ())
        })?;
        return Ok(Outcome::Done);
    }
    // Resolve the targets while holding the read lock, then release it;
    // files named by path are read without it.
    let (targets, places, lifetime): (Vec<Target>, Vec<Location>, _) = if args.entries.is_empty() {
        let ws = app.workspace.read();
        let p = ws.pane(pane).ok_or_else(no_such_pane)?;
        anyhow::ensure!(p.open.is_some(), no_location());
        let ids: Vec<EntryId> = if args.ids.is_empty() {
            p.selection.iter().collect()
        } else {
            args.ids
        };
        // A place (a tag's, in a tag location) opens where it leads, as a
        // folder that does not open at its path does (a trashed one).
        let places = ids.iter().filter_map(|id| p.location_of(*id)).collect();
        let targets = ids
            .into_iter()
            .filter(|id| p.location_of(*id).is_none())
            .filter_map(|id| {
                let entry = p.entry(id)?;
                let path = p.path_of(id)?;
                Some(Target {
                    path,
                    kind: entry.kind,
                    entry: Some(entry.clone()),
                    typed: None,
                })
            })
            .collect();
        (targets, places, p.location_lifetime())
    } else {
        (
            named_targets(args.entries)?,
            Vec::new(),
            app.lifetime().child(),
        )
    };
    open_targets(pane, targets, &places, lifetime, cache, app)
}

/// The entries named, or `pane`'s (its selection when `ids` is empty),
/// handed to the application `with` (a package, ADR-158: what files
/// dropped on one ask), the application itself left out. Nothing is typed:
/// it takes what it is given; `with` must be an application on disk
/// (`open::open_with_package`). From the window, started on a worker in
/// the lane of the first (the system's opener may wait), a failure said;
/// elsewhere (an agent's call, a script's) here, its failure answered.
fn open_in(
    with: PathBuf,
    pane: PaneId,
    ids: Vec<EntryId>,
    entries: Vec<skwir_core::op::EntryArg>,
    app: &App,
) -> anyhow::Result<Outcome> {
    let paths: Vec<PathBuf> = if entries.is_empty() {
        let ws = app.workspace.read();
        let p = ws.pane(pane).ok_or_else(no_such_pane)?;
        let ids: Vec<EntryId> = if ids.is_empty() {
            p.selection.iter().collect()
        } else {
            ids
        };
        ids.into_iter().filter_map(|id| p.path_of(id)).collect()
    } else {
        skwir_core::op::EntryArg::refs(entries)?
            .into_iter()
            .map(|r| r.path)
            .collect()
    };
    let paths: Vec<PathBuf> = paths.into_iter().filter(|path| *path != with).collect();
    anyhow::ensure!(!paths.is_empty(), nothing_to_open());
    let reads = reach::Reads::path(&paths[0]);
    // The system's opener may fail once started (an application that
    // cannot start): said as it ends.
    let ended = {
        let weak = app.weak();
        move |why: Words| {
            if let Some(app) = weak.upgrade() {
                app.notify(NotifyLevel::Error, why);
            }
        }
    };
    // Whether `with` is an application is read on disk.
    let open = move || skwir_platform::open::open_with_package(&with, &paths, ended);
    if !on_window_thread() {
        open()?;
        return Ok(Outcome::Done);
    }
    let weak = app.weak();
    app.scheduler.spawn_reading(
        reads,
        Priority::Normal,
        "open-with.in-application",
        app.lifetime().child(),
        move || {
            if let Err(e) = open()
                && let Some(app) = weak.upgrade()
            {
                app.notify(NotifyLevel::Error, Words::of_error(e));
            }
        },
    );
    Ok(Outcome::Done)
}

fn pane_lifetime(app: &App, pane: PaneId) -> anyhow::Result<CancelToken> {
    app.workspace
        .read()
        .pane(pane)
        .map(skwir_core::workspace::Pane::location_lifetime)
        .ok_or_else(no_such_pane)
}

/// The error of a pane asked that is not there (closed meanwhile).
fn no_such_pane() -> anyhow::Error {
    words!(
        open_with_no_such_pane = "no such pane",
        note = "An error an agent or a script reads: the pane it named is not there."
    )
    .into()
}

/// The error of a pane that shows nothing yet.
fn no_location() -> Words {
    words!(
        open_with_no_location = "pane has no location",
        note = "An error an agent or a script reads: the pane shows no folder yet."
    )
}

/// The error of nothing to open: nothing selected, or what was named is gone.
fn nothing_to_open() -> Words {
    words!(open_with_nothing_to_open = "nothing to open")
}

fn open_targets(
    pane: PaneId,
    targets: Vec<Target>,
    places: &[Location],
    lifetime: CancelToken,
    cache: &Cached,
    app: &App,
) -> anyhow::Result<Outcome> {
    if lifetime.is_cancelled() {
        return Ok(Outcome::Done);
    }
    if targets.is_empty() {
        let [place] = places else {
            anyhow::bail!(nothing_to_open());
        };
        app.navigate(pane, place)?;
        return Ok(Outcome::Done);
    }
    match targets.as_slice() {
        // A package (ADR-158) opens as a file does.
        [
            one @ Target {
                kind: EntryKind::Directory,
                path,
                ..
            },
        ] if !one.is_package() => {
            app.navigate(pane, &Location::from_path(path))?;
            return Ok(Outcome::Done);
        }
        // A link may lead to a folder, which opens here like one; asking
        // follows the link, which can wait on a sleeping disk, so a worker
        // asks. Navigating away first cancels it.
        [
            Target {
                kind: EntryKind::Symlink | EntryKind::Unknown,
                path,
                ..
            },
        ] => {
            let reads = targets[0].reads();
            let path = path.clone();
            let weak = app.weak();
            let cancel = lifetime.clone();
            let cache = Arc::clone(cache);
            app.scheduler.spawn_reading(
                reads,
                Priority::Normal,
                "open-with.resolve",
                lifetime,
                move || {
                    let Some(app) = weak.upgrade() else { return };
                    // What it is, read here: a folder it leads to opens
                    // here, a package as a file does.
                    let read = skwir_core::fs::stat_path(&path);
                    if read.as_ref().is_some_and(skwir_core::Entry::is_dir) {
                        if cancel.is_cancelled() {
                            return;
                        }
                        match app.navigate(pane, &Location::from_path(&path)) {
                            Ok(()) => app.wake(),
                            Err(e) => app.notify(NotifyLevel::Error, Words::of_error(e)),
                        }
                    } else {
                        let targets = match read {
                            Some(entry) => targets
                                .into_iter()
                                .map(|target| Target {
                                    entry: Some(entry.clone()),
                                    ..target
                                })
                                .collect(),
                            None => targets,
                        };
                        launch_defaults(&app, &cache, targets, true, &cancel);
                    }
                },
            );
            return Ok(Outcome::Done);
        }
        _ => {}
    }
    // Typing a file can read its head, and starting a program touches the
    // disk. Whether one file is opened is known here, before the files go
    // to their lanes.
    let alone = targets.len() == 1;
    let cache = Arc::clone(cache);
    let weak = app.weak();
    let lifetime = lifetime.clone();
    app.scheduler.split_reading(
        targets,
        Target::at,
        lifetime.child(),
        move |lane, targets| {
            let Some(app) = weak.upgrade() else { return };
            let cache = Arc::clone(&cache);
            let cancel = lifetime.clone();
            spawn_reading(&app, lane, "open-with.open", cancel.clone(), move |app| {
                launch_defaults(app, &cache, targets, alone, &cancel);
            });
        },
    );
    Ok(Outcome::Done)
}

/// Open each target with the application the catalog chooses for its type
/// (what the menu names), the files of one application in one run, as
/// its command line takes them; what no application opens, with the
/// desktop's opener. A program opens as the user chose where it is
/// `alone`, the one file opened (ADR-159, amended 2026-12-04): Enter on
/// many opens each as its type, never runs them all nor asks of each. On a
/// worker: reads the files' heads.
fn launch_defaults(
    app: &App,
    cache: &Cached,
    targets: Vec<Target>,
    alone: bool,
    cancel: &CancelToken,
) {
    let catalog = catalog(cache);
    #[cfg(unix)]
    let choice = if alone {
        program_choice(app)
    } else {
        ProgramChoice::Open
    };
    // Windows has no Run (ADR-159, 5): its Open runs a program.
    #[cfg(not(unix))]
    let _ = alone;
    let mut runs: Vec<(&Application, Vec<PathBuf>)> = Vec::new();
    let mut rest: Vec<PathBuf> = Vec::new();
    for target in targets {
        if cancel.is_cancelled() {
            return;
        }
        // A pipe, a socket or a device is never opened: a pipe would wait
        // for a writer, a device may act.
        if target
            .entry
            .as_ref()
            .is_some_and(|e| e.opens().is_special())
        {
            app.notify(
                NotifyLevel::Info,
                words!(
                    open_with_not_a_file = "{ $name } is not a file: Skwir does not open it",
                    name = Name::of(&target.path),
                    note = "Said when a pipe, a socket or a device is opened: what would wait or act is never opened."
                ),
            );
            continue;
        }
        // A package (ADR-158) opens as the system opens it: an
        // application starts, a document opens in its own. Typed, it
        // would be a file no application here claims.
        if target.is_package() {
            rest.push(target.path);
            continue;
        }
        // A Mac and Windows open a file as Finder and Explorer do, by the
        // system's opener, nothing asked of the system's catalog: on a Mac,
        // a file's own application (Get Info's Open with) is no type's
        // default; on Windows, ShellExecute's default verb is what a
        // double click runs, the shell speaking DDE or starting a
        // `DelegateExecute` handler itself where the type's verb asks.
        let by_system = cfg!(any(target_os = "macos", windows)) && cache.sources.is_none();
        let opener = (!by_system)
            .then(|| catalog.default_for_file(&target.file_type(&target.mime())))
            .flatten();
        // A program by its name and its bytes, opened as the user chose
        // (ADR-159, amended: issue #29). Its head is read only where what
        // is done hangs on it.
        #[cfg(unix)]
        if let Some(may_run) = asks_program(choice, opener.is_none())
            .then(|| as_program(&target))
            .flatten()
        {
            if may_run {
                match choice {
                    ProgramChoice::Run => {
                        if let Err(e) = start_program(app.weak(), target.path, false) {
                            app.notify(NotifyLevel::Error, Words::of_error(e));
                        }
                        continue;
                    }
                    ProgramChoice::Ask => {
                        ask_program(app, &target.path, opener);
                        continue;
                    }
                    ProgramChoice::Open => {}
                }
            }
            // Nothing here opens it, and the desktop's opener would refuse
            // it, or show it where nothing is to be seen: what may be
            // done with it is said. A Mac's opener runs it in Terminal,
            // as Finder does.
            #[cfg(target_os = "linux")]
            if opener.is_none() {
                say_program(app, &target.path, may_run);
                continue;
            }
        }
        match opener {
            Some(application) => match runs.iter_mut().find(|(a, _)| a.id == application.id) {
                Some((_, paths)) => paths.push(target.path),
                None => runs.push((application, vec![target.path])),
            },
            None => rest.push(target.path),
        }
    }
    if cancel.is_cancelled() {
        return;
    }
    let ended = told_ended(app);
    let started = runs
        .iter()
        .map(|(application, paths)| catalog.launch(application, paths, &ended))
        .chain(
            rest.iter()
                .map(|path| skwir_platform::open::open_path(path)),
        );
    for e in started.filter_map(Result::err) {
        app.notify(NotifyLevel::Error, Words::of_error(e));
    }
}

/// What says, as this plugin's notice, that an application started to
/// open files ended badly (`Application::launch`): queued from the thread
/// that saw it end, nothing waited for.
fn told_ended(app: &App) -> skwir_platform::apps::Ended {
    let app = app.weak();
    std::sync::Arc::new(move |why| {
        if let Some(app) = app.upgrade() {
            app.notify_from(ID, NotifyLevel::Error, why, Vec::new());
        }
    })
}

/// The setting that says what opening a program does (ADR-159, amended).
#[cfg(unix)]
const PROGRAMS_KEY: &str = "open-with.programs";

/// What opening a program does, as the user chose ([`PROGRAMS_KEY`]).
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProgramChoice {
    /// As any file of its type opens: a script in its editor; a program
    /// nothing opens says what may be done with it.
    Open,
    /// Ask: Run, Run in Terminal, or open it where something does.
    Ask,
    /// Run it, in the background, as Run does.
    Run,
}

/// Whether opening a file under `choice` hangs on its being a program,
/// which only reading its head tells: where the user chose to be asked or
/// to run it, or, on Linux, where `nothing_opens` it (it is said a
/// program, issue #29). Elsewhere it opens as its type, its head unread.
#[cfg(unix)]
fn asks_program(choice: ProgramChoice, nothing_opens: bool) -> bool {
    choice != ProgramChoice::Open || (cfg!(target_os = "linux") && nothing_opens)
}

#[cfg(unix)]
fn program_choice(app: &App) -> ProgramChoice {
    match app.settings.get::<String>(PROGRAMS_KEY).as_deref() {
        Some("ask") => ProgramChoice::Ask,
        Some("run") => ProgramChoice::Run,
        _ => ProgramChoice::Open,
    }
}

/// Declare [`PROGRAMS_KEY`]: where Run is (Linux and macOS, ADR-159, 5).
#[cfg(unix)]
fn declare_programs(app: &App) {
    use skwir_core::settings::SettingSpec;
    app.settings.declare(
        SettingSpec::choice_words(
            PROGRAMS_KEY,
            words!(
                open_with_programs = "Opening a program",
                note = "A setting's title on the General page: what a double-click or Enter does with a program (a compiled program, a script, an AppImage)."
            ),
            (
                words!(
                    open_with_programs_description = "What a double-click or Enter does with a program you may run: a compiled program, a script, an AppImage."
                ),
                words!(
                    open_with_programs_description_more = "Only a file opened alone counts, which is a program by its name and by its contents: a photo marked as executable, or a program named as a document, never runs. Opened, a script shows in the application that opens its kind of file, and a program that nothing opens offers to run it.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            "open",
            vec![
                (
                    "open",
                    words!(
                        open_with_programs_open = "Open it",
                        note = "A choice of the setting Opening a program: as any file of its kind opens (a script in its editor)."
                    ),
                ),
                (
                    "ask",
                    words!(
                        open_with_programs_ask = "Ask each time",
                        note = "A choice of the setting Opening a program: ask whether to run it, run it in a terminal or open it."
                    ),
                ),
                (
                    "run",
                    words!(
                        open_with_programs_run = "Run it",
                        note = "A choice of the setting Opening a program: run it in the background."
                    ),
                ),
            ],
        )
        .page(skwir_core::settings::page::GENERAL)
        .section_of(
            "opening",
            words!(
                open_with_section_opening = "Opening files",
                note = "A heading of a section of the settings."
            ),
        ),
    );
}

/// Whether `target` is a program by its names and its bytes, and if so
/// whether the user may run it, by its mode as stat-ed now. Its names
/// first, as the menu's Run asks them ([`named_as_a_program`]): a file,
/// or a link, whose name says it is a picture or a document opens as one
/// whatever its bytes (ADR-159, amended 2026-12-04: an `invoice.pdf` that
/// is a program, or a link to one, never runs on a double-click); then its
/// bytes (`skwir_platform::program`). A folder, a package or what is no
/// file is none. On a worker: reads its head.
#[cfg(unix)]
fn as_program(target: &Target) -> Option<bool> {
    let entry = target.entry.as_ref()?;
    if entry.opens() != EntryKind::File || entry.is_package() || !named_as_a_program(entry) {
        return None;
    }
    skwir_platform::program::of_path(target.read_path())?;
    Some(skwir_core::fs::stat_path(&target.path).is_some_and(|entry| entry.may_run()))
}

/// Whether `entry`'s names say it may be a program, as the menu's `runs`
/// asks them (`mime::named_as_a_program`): its type name, a link's
/// target's, and a link's own, the name the user sees.
#[cfg(unix)]
fn named_as_a_program(entry: &skwir_core::Entry) -> bool {
    let link_name = (entry.kind == EntryKind::Symlink).then_some(entry.name.as_os_str());
    mime::named_as_a_program(&entry.typed(), link_name)
}

/// A button that runs the program at `path`, in the background or in a
/// terminal.
#[cfg(unix)]
fn run_button(path: &std::path::Path, terminal: bool) -> NotifyAction {
    let (label, command) = if terminal {
        (
            words!(
                open_with_run_in_terminal_button = "Run in Terminal",
                note = "A button of what is said of a program opened: run it in a terminal, which stays open once it ends."
            ),
            "open_with.run_in_terminal",
        )
    } else {
        (
            words!(
                open_with_run_button = "Run",
                note = "A button of what is said of a program opened: run it in the background."
            ),
            "open_with.run",
        )
    };
    NotifyAction {
        label,
        command: Invocation::new(command).with("path", PathArg::from(path)),
        answers: true,
    }
}

/// Say that the program at `path`, which nothing opens, is one, with what
/// runs it where the user may (issue #29: the desktop's opener refuses a
/// program, or showed it in Skwir's viewer, which has nothing to show).
#[cfg(target_os = "linux")]
fn say_program(app: &App, path: &std::path::Path, may_run: bool) {
    if may_run {
        app.notify_from(
            ID,
            NotifyLevel::Info,
            words!(
                open_with_is_a_program = "{ $name } is a program",
                name = Name::of(path),
                note = "Said when a program that no application opens is opened (double-click, Enter), with buttons that run it. name: the file's name."
            ),
            vec![run_button(path, false), run_button(path, true)],
        );
    } else {
        app.notify_from(
            ID,
            NotifyLevel::Info,
            words!(
                open_with_is_a_program_not_runnable = "{ $name } is a program, but its file is not marked as one you may run",
                name = Name::of(path),
                note = "Said when a program that no application opens is opened, while its file's permissions do not let the user run it. name: the file's name."
            ),
            Vec::new(),
        );
    }
}

/// Ask what to do with the program at `path` (ADR-159, amended): run it,
/// in the background or a terminal, or open it with `opener` where an
/// application opens its kind of file (a script's editor). Closed, nothing
/// is done.
#[cfg(unix)]
fn ask_program(app: &App, path: &std::path::Path, opener: Option<&Application>) {
    let mut buttons = vec![run_button(path, false), run_button(path, true)];
    if let Some(opener) = opener {
        buttons.push(NotifyAction {
            label: words!(
                open_with_open_in_button = "Open in { $app }",
                app = opener.name.clone(),
                note = "A button of the question asked when a program is opened: open the file in the application that opens its kind of file (a script in its editor). app: the application's name."
            ),
            command: Invocation::new("open_with")
                .with("app", opener.id.as_str())
                .with("entries", [PathArg::from(path)]),
            answers: true,
        });
    }
    app.ask_quietly(
        ID,
        words!(
            open_with_run_program = "Run { $name }?",
            name = Name::of(path),
            note = "Asked when a program is opened (double-click, Enter) and the user chose to be asked, with buttons Run, Run in Terminal and, where an application opens it, Open in that application. name: the file's name."
        ),
        buttons,
    );
}

/// The directory a "here" action refers to: the single selected directory if
/// there is exactly one, otherwise the pane's current directory.
fn target_dir(pane: PaneId, app: &App) -> anyhow::Result<std::path::PathBuf> {
    let ws = app.workspace.read();
    let p = ws.pane(pane).ok_or_else(no_such_pane)?;
    if p.selection.len() == 1
        && let Some(id) = p.selection.iter().next()
        && let Some(e) = p.entry(id)
        && e.is_dir()
        && let Some(path) = p.path_of(id)
    {
        return Ok(path);
    }
    drop(ws);
    // The folder shown (the Folders pane's under its cursor, ADR-154, 7),
    // or the one holding the selection in a search.
    app.works_in(pane).or_else(|_| app.work_dir(pane))
}

fn open_terminal(pane: Option<PaneId>, app: &App) -> anyhow::Result<Outcome> {
    let dir = target_dir(app.pane_or_active(pane), app)?;
    // A program started in a folder waits on its disk (the spawn returns
    // once the child is in it), a server's for a remote folder: from the
    // window, on a worker in the folder's lane, a failure said.
    if skwir_core::scheduler::on_window_thread() {
        spawn_reading(
            app,
            reach::Reads::path(&dir),
            "open-with.terminal",
            app.lifetime().child(),
            move |app| {
                if let Err(e) = skwir_platform::open::open_terminal(&dir) {
                    app.notify(NotifyLevel::Error, Words::of_error(e));
                }
            },
        );
    } else {
        skwir_platform::open::open_terminal(&dir)?;
    }
    Ok(Outcome::Done)
}

/// Run the one program selected (ADR-159), in its folder: in the
/// background, what it writes nowhere, or in a terminal kept open on the
/// user's shell once it ends, for what it wrote. What it applies to is
/// what the menu's `runs` says: one file the user may run, whose name
/// types it as what may be a program; a key, the palette or an agent
/// asked for another is told why not. Never a plan, never undone: what a
/// program does is its own, as Open's application's is. From the window,
/// it starts on a worker in the folder's lane, a failure said.
#[cfg(unix)]
fn run(args: RunArgs, terminal: bool, app: &App) -> anyhow::Result<Outcome> {
    // Named by its path (a notice's button, issue #29): read where it is,
    // on a worker from the window.
    if let Some(path) = args.path {
        // Given from outside the window: whole, never read against a
        // working folder that is not the window's.
        let path = skwir_core::os_path::absolute(&path)?.to_path_buf();
        let reads = reach::Reads::path(&path);
        let ran_by = app.weak();
        return start_off_window(app, reads, move || {
            // As the menu's Run asks it (`runs`): one the user may run whose
            // names say it may be a program (ADR-159, amended 2026-12-04).
            let runs = skwir_core::fs::stat_path(&path)
                .is_some_and(|entry| entry.may_run() && named_as_a_program(&entry));
            if !runs {
                anyhow::bail!(no_program_to_run(&path));
            }
            start_program(ran_by, path, terminal)
        });
    }
    let pane = app.pane_or_active(args.pane);
    let (path, typed, link_name, may_run) = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).ok_or_else(no_such_pane)?;
        let mut selected = p.selection.iter();
        let (Some(id), None) = (selected.next(), selected.next()) else {
            anyhow::bail!(one_program());
        };
        let entry = p.entry(id).ok_or_else(|| anyhow::anyhow!(one_program()))?;
        let path = p
            .path_of(id)
            .ok_or_else(|| anyhow::anyhow!(no_location()))?;
        let link_name = (entry.kind == EntryKind::Symlink).then(|| entry.name.clone());
        (path, entry.typed(), link_name, entry.may_run())
    };
    // Typed once the workspace is let go, as the menu types it.
    if !may_run || !mime::named_as_a_program(&typed, link_name.as_deref()) {
        anyhow::bail!(no_program_to_run(&path));
    }
    let reads = reach::Reads::path(path.parent().unwrap_or(&path));
    let ran_by = app.weak();
    start_off_window(app, reads, move || start_program(ran_by, path, terminal))
}

/// Why Run did nothing with the file named: the user may not run it (its
/// mode), or it is no program (a picture, a document).
#[cfg(unix)]
fn no_program_to_run(path: &std::path::Path) -> Words {
    words!(
        open_with_not_a_program = "{ $name } is no program you may run",
        name = Name::of(path),
        note = "Why Run did nothing: the file is not one the user may run (its mode), or its name says it is no program (a picture, a document). name: the file's name."
    )
}

/// `start` on a worker in `lane` from the window, a failure said there;
/// elsewhere (an agent's call, a script's) here, its failure answered.
#[cfg(unix)]
fn start_off_window(
    app: &App,
    reads: reach::Reads,
    start: impl FnOnce() -> anyhow::Result<()> + Send + 'static,
) -> anyhow::Result<Outcome> {
    if on_window_thread() {
        spawn_reading(
            app,
            reads,
            "open-with.run",
            app.lifetime().child(),
            move |app| {
                if let Err(e) = start() {
                    app.notify(NotifyLevel::Error, Words::of_error(e));
                }
            },
        );
    } else {
        start()?;
    }
    Ok(Outcome::Done)
}

/// Start the program at `path` alone, in its folder: in the background,
/// what it writes going nowhere, a failure said once it ends (with Run in
/// Terminal, which shows why), or in the user's terminal, kept open on
/// their shell once it ends, for what it wrote (ADR-159). Touches the
/// disk: call from a worker in its lane.
#[cfg(unix)]
fn start_program(app: std::sync::Weak<App>, path: PathBuf, terminal: bool) -> anyhow::Result<()> {
    let dir = path
        .parent()
        .map(std::path::Path::to_path_buf)
        .ok_or_else(|| anyhow::anyhow!(no_location()))?;
    if terminal {
        let argv = skwir_platform::open::then_your_shell([path.into_os_string()]);
        skwir_platform::open::open_terminal_watched(&dir, &argv, |_| {})
    } else {
        let mut command = skwir_platform::process::command(&path);
        command
            .current_dir(&dir)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let ran = path.clone();
        let ended = move |status: std::io::Result<std::process::ExitStatus>| {
            // Told on the thread that waits for every program skwir
            // started: a notice queued, nothing waited for.
            if let Some(why) = status
                .ok()
                .and_then(skwir_platform::process::ended_in_background)
                && let Some(app) = app.upgrade()
            {
                app.notify_from(
                    ID,
                    NotifyLevel::Error,
                    words!(
                        open_with_run_ended = "{ $name } failed: { $why }",
                        name = Name::of(&ran),
                        why = why,
                        note = "A program the user ran in the background (Run) ended badly, said with a button that runs it again in a terminal, which shows what it wrote. name: the file's name; why: how it ended (it ended with status 127, it crashed)."
                    ),
                    vec![run_button(&ran, true)],
                );
            }
        };
        skwir_platform::process::spawn_watched(&mut command, ended).map_err(|error| {
            words!(
                open_with_run_failed = "run { $name }: { $error }",
                name = Name::of(&path),
                error = anyhow::Error::from(error),
                note = "A program the user ran from its menu did not start. name: the file's name; error: why (not a program the system can start, no permission)."
            )
            .into()
        })
    }
}

/// Why Run did nothing with what is selected: one file, which it runs.
#[cfg(unix)]
fn one_program() -> Words {
    words!(
        open_with_one_program = "Select one program to run",
        note = "Why Run did nothing: nothing, or more than one file, is selected."
    )
}

/// Show what the package selected holds, as a folder, instead of opening
/// it (ADR-158): where its location keeps it (the Trash's), else at its
/// path. Read under the workspace's lock, dropped before navigating, which
/// takes it again.
fn show_package_contents(pane: Option<PaneId>, app: &App) -> anyhow::Result<Outcome> {
    let pane = app.pane_or_active(pane);
    let location = {
        let ws = app.workspace.read();
        let p = ws.pane(pane).ok_or_else(no_such_pane)?;
        let mut selected = p.selection.iter();
        let (Some(id), None) = (selected.next(), selected.next()) else {
            anyhow::bail!(one_package());
        };
        anyhow::ensure!(
            p.entry(id).is_some_and(skwir_core::Entry::is_package),
            one_package()
        );
        p.location_of(id)
            .or_else(|| p.path_of(id).map(|path| Location::from_path(&path)))
    };
    let location = location.ok_or_else(|| anyhow::Error::from(no_location()))?;
    app.navigate(pane, &location)?;
    Ok(Outcome::Done)
}

fn one_package() -> Words {
    words!(
        open_with_one_package = "select one package to show what it holds",
        note = "An error an agent or a script reads: Show Package Contents was asked with no package, or several things, selected. A package is a folder macOS shows as one file (an application)."
    )
}

/// The applications, read again only when the stamp moved. Stats the
/// applications directories and lists, and reads them when they changed:
/// call from a worker.
fn catalog(cache: &Cached) -> Arc<Catalog> {
    let stamp = cache.stamp();
    if let Some((at, catalog)) = &*cache.last.lock()
        && *at == stamp
    {
        return Arc::clone(catalog);
    }
    let catalog = Arc::new(cache.load());
    *cache.last.lock() = Some((stamp, Arc::clone(&catalog)));
    catalog
}

/// Read the catalog again on a worker if it changed, once at a time: an
/// install or a default chosen elsewhere fills in the menu that noticed
/// it (`CatalogCache::menu`).
fn refresh(cache: &Cached, app: &App) {
    if cache.refreshing.swap(true, Ordering::AcqRel) {
        return;
    }
    let token = cache
        .work
        .lock()
        .get_or_insert_with(|| app.lifetime().child())
        .clone();
    let (cache, wake) = (Arc::clone(cache), app.waker_handle());
    let job = token.clone();
    app.scheduler.spawn(
        Priority::Background,
        "open-with.catalog",
        token,
        move || {
            let before = cache.remembered();
            let now = catalog(&cache);
            if job.is_cancelled() {
                // Disabled while it read: keep nothing.
                cache.last.lock().take();
            }
            cache.refreshing.store(false, Ordering::Release);
            // Read anew: what Settings lists of it is listed again, and a
            // menu open meanwhile names what it read.
            if !job.is_cancelled() && !before.is_some_and(|before| Arc::ptr_eq(&before, &now)) {
                cache.file_manager.source.changed();
                cache.menu.fetch_add(1, Ordering::AcqRel);
                wake();
            }
        },
    );
}

/// The most selected files the Open menu types, on the window's thread
/// under the workspace's lock: a menu is no walk of a huge selection.
const MENU_TYPES: usize = 1000;

/// `open_with.menu`'s arguments: the context menu's (its pane), or the
/// preview's (the file it shows, `entries`, as `ui.preview_invoke` gives
/// it).
#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct MenuArgs {
    /// The pane to act on; the active pane when omitted.
    #[serde(default)]
    pane: Option<PaneId>,
    /// The files the menu is about, by identity and path, as the pane
    /// lists them; the pane's selection when omitted.
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
    /// The chooser alone (Other Application…, in Open With) for files
    /// that open, whatever is known of their types: a source of the
    /// preview's More of its own, so that its Open With stands from the
    /// start and the applications learned later fill it in place.
    #[serde(default)]
    chooser: bool,
}

/// `open_with.menu`: the Open of a menu, for the pane's selection (the
/// context menu) or the file the preview shows (its More), from the
/// catalog in memory. Files whose names say their types, sharing one
/// default application: "Open With" it, the application `open` starts
/// (which types a file by its bytes where the name is ambiguous, `.ogg`);
/// the picker stays Open With….
/// Anything else (a folder, a type the name does not say, types with no
/// common default, the catalog not read yet, more than `MENU_TYPES`
/// selected, a file the pane does not list) answers no items, and the
/// menu keeps its plain Open (the preview's Open externally). What is
/// read or asked of the system meanwhile fills the open menu in
/// (`CatalogCache::menu`). With `chooser`, Other Application… alone, for
/// files that open.
fn menu(args: &MenuArgs, cache: &Cached, app: &App) -> anyhow::Result<Outcome> {
    let nothing = || Ok(Outcome::Value(serde_json::json!({ "items": [] })));
    let pane = app.pane_or_active(args.pane);
    // A link opens what it leads to, typed by its name; a pipe or a device
    // is no file an application opens.
    let opened =
        |e: &skwir_core::Entry| (e.opens() == EntryKind::File).then(|| e.type_name().to_owned());
    let names: Option<Vec<std::ffi::OsString>> = {
        let ws = app.workspace.read();
        let Some(p) = ws.pane(pane) else {
            return nothing();
        };
        if args.entries.is_empty() {
            if p.selection.len() > MENU_TYPES {
                return nothing();
            }
            p.selection
                .iter()
                .map(|id| p.entry(id).and_then(opened))
                .collect()
        } else {
            if args.entries.len() > MENU_TYPES {
                return nothing();
            }
            // As the pane lists it, from memory: a menu reads no file.
            args.entries
                .iter()
                .map(|entry| match entry {
                    skwir_core::op::EntryArg::Named { id: Some(id), path } => {
                        p.entry_at(*id, path.as_ref()).and_then(opened)
                    }
                    _ => None,
                })
                .collect()
        }
    };
    let Some(names) = names else {
        return nothing();
    };
    // The context menu's items act on the pane's selection, the
    // preview's on the files it named, each run as answered.
    let (owner, target) = if args.entries.is_empty() {
        ("context", serde_json::json!({ "pane": pane }))
    } else {
        (
            "preview",
            serde_json::json!({ "pane": pane, "entries": args.entries }),
        )
    };
    // The chooser lists every application: it needs nothing known.
    if args.chooser {
        let chooser = MenuItem::new(owner, other_application(), "open", 8, choose(&target))
            .submenu(open_with_submenu());
        return Ok(Outcome::Value(skwir_core::registry::menu_answer(&[
            chooser,
        ])));
    }
    let catalog = cache.remembered();
    refresh(cache, app);
    let Some(catalog) = catalog else {
        return nothing();
    };
    // Each file by its type and the name it is typed by (Windows goes by
    // its extension).
    let mut files: Vec<FileType> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (m, name) in mime::by_names(names.iter().map(std::ffi::OsString::as_os_str))
        .into_iter()
        .zip(&names)
    {
        let Some(m) = m else { return nothing() };
        let file = FileType::named(&m, name);
        if seen.insert(file.clone()) {
            files.push(file);
        }
    }
    let open_with = |application: &Application| {
        let mut args = target.clone();
        args["app"] = serde_json::json!(application.id);
        Invocation::with_args("open_with", &args)
    };
    // What the system answers (a Mac's, Windows') is asked on a worker:
    // this menu answers from what is known, and fills in once it is
    // answered (`MenuSource::revision`). What it does not know yet is read
    // before the menu is ranked, and asked once it is: asked before, a
    // worker answering at once would make this answer the next one's;
    // read after, another reader (Properties, an Open) answering between
    // would leave this menu ranked without it and nothing asked to move
    // its revision. Off the window's thread, ranking asks the system
    // itself. The files' own types (Windows': their extensions), then
    // the types they are kinds of.
    let unknown_files: Vec<FileType> = files
        .iter()
        .filter(|file| !catalog.knows_file(file))
        .cloned()
        .collect();
    let unknown: Vec<Mime> = files
        .iter()
        .flat_map(|file| mime::lineage(&file.mime).into_iter().skip(1))
        .filter(|m| !catalog.knows(m.as_str()))
        .collect();
    // The default the files share opens them first; without one, Open
    // stays, said again since this answer takes its place.
    let ranked = rank(&catalog, &files);
    if on_window_thread() && (!unknown_files.is_empty() || !unknown.is_empty()) {
        let catalog = Arc::clone(&catalog);
        let revision = Arc::clone(&cache.menu);
        spawn(app, "open-with.ask", move |app| {
            for file in &unknown_files {
                let _ = catalog.for_file(file);
            }
            for m in &unknown {
                let _ = catalog.for_type(m.as_str());
            }
            revision.fetch_add(1, Ordering::AcqRel);
            app.wake();
        });
    }
    let default = ranked
        .iter()
        .find(|(_, _, is_default)| *is_default)
        .map(|(application, _, _)| *application);
    // A menu's answer carries its words as data (`menu_answer`): the
    // window says them in its language.
    let mut items = match default {
        Some(default) => vec![MenuItem::new(
            owner,
            words!(
                open_with_open_with_app = "Open With { $app }",
                app = default.name.clone(),
                note = "A menu item opening the selection with its default application, named as its desktop entry names it."
            ),
            "open",
            0,
            open_with(default),
        )],
        None if owner == "context" => vec![MenuItem::new(
            owner,
            open_title(),
            "open",
            0,
            Invocation::new("open"),
        )],
        // The preview's Open externally is the window's own: it stays
        // when no item answers in its place.
        None => return nothing(),
    };
    // The other applications for their types, best fit first, in the
    // Open With submenu before the chooser.
    items.extend(
        ranked
            .iter()
            .filter(|(_, fit, is_default)| fit.is_some() && !is_default)
            .take(OPEN_WITH_APPS)
            .map(|(application, _, _)| {
                MenuItem::new(
                    owner,
                    Words::as_written(application.name.clone()),
                    "",
                    5,
                    open_with(application),
                )
                .submenu(open_with_submenu())
            }),
    );
    // The chooser is the context menu's own item (`register`), and the
    // preview's source of its own (`chooser`).
    Ok(Outcome::Value(skwir_core::registry::menu_answer(&items)))
}

/// The menu item that opens the selection: enters a folder, or opens the
/// files with their default applications.
fn open_title() -> Words {
    words!(
        open_with_open = "Open",
        note = "A menu item and the action's name: enters the folder, or opens the files with their default applications."
    )
}

/// The last item of the Open With submenu, which opens the chooser.
fn other_application() -> Words {
    words!(
        open_with_other_application = "Other Application…",
        note = "The last item of the Open With submenu: chooses among every application."
    )
}

/// The context menu's submenu of what opens the selection (ADR-099), which
/// the shell's Run Command joins.
fn open_with_submenu() -> skwir_core::registry::Submenu {
    skwir_core::registry::submenus::open_with()
}

/// The same, on the folder's background, for the folder.
fn open_folder_with_submenu() -> skwir_core::registry::Submenu {
    skwir_core::registry::submenus::open_folder_with()
}

/// The most applications the Open With submenu names; the chooser has
/// them all.
const OPEN_WITH_APPS: usize = 8;

#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct TargetArgs {
    #[serde(default)]
    pane: Option<PaneId>,
    /// Entries to open; the selection when omitted.
    #[serde(default)]
    ids: Vec<EntryId>,
    /// Files to open, by absolute path, instead of a pane's entries.
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
    /// The pane's folder itself, not entries in it.
    #[serde(default)]
    here: bool,
    /// The entry's type as the window settled it (`open_with.properties`,
    /// for one entry): taken as it is, the file not read again to type it.
    #[serde(default)]
    mime: Option<String>,
}

/// What Run runs: the one program selected in a pane, or the one named.
#[cfg(unix)]
#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct RunArgs {
    /// The pane whose selection is run; the active pane when omitted.
    #[serde(default)]
    pane: Option<PaneId>,
    /// The program to run instead, by absolute path (what a notice's Run
    /// names).
    #[serde(default)]
    path: Option<PathArg>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct OpenWithArgs {
    /// The application's desktop file ID (`org.gnome.Loupe.desktop`), as
    /// `open_with.choices` lists them.
    app: String,
    /// Also make it the default for the entries' type (they must share one).
    #[serde(default)]
    set_default: bool,
    #[serde(flatten)]
    target: TargetArgs,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct SetDefaultArgs {
    /// The type, as `image/png`, or `inode/directory` for folders.
    mime: String,
    /// The application's desktop file ID (a Mac's bundle identifier).
    app: String,
    /// Whether this takes a default back: what is said then offers Redo
    /// (a Mac's Undo, whose defaults are the system's, runs this).
    #[serde(default)]
    undo: bool,
    /// Windows': the file of the type its own Open with dialog is shown
    /// for, where the user chooses the default (a program cannot choose
    /// one there; `app` is not read).
    // Taken on every system, as the command's schema is one; read on
    // Windows alone.
    #[cfg_attr(not(windows), allow(dead_code))]
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
}

/// An [`AssociationEdit`] as a command argument: the lines one type has in
/// one `mimeapps.list`, each `None` for no line.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct EditArgs {
    file: PathArg,
    mime: String,
    #[serde(default)]
    default: Option<String>,
    #[serde(default)]
    added: Option<String>,
    #[serde(default)]
    removed: Option<String>,
    /// This takes back an earlier edit: the notification offers Redo.
    #[serde(default)]
    undo: bool,
}

/// What is opened: a path, what is known of it, and the entry it is
/// (none for the folder a pane shows, which is opened as a folder).
struct Target {
    path: PathBuf,
    kind: EntryKind,
    entry: Option<skwir_core::Entry>,
    /// A type read in the target's lane, for a choice spanning mounts.
    typed: Option<Mime>,
}

/// The pane the targets are in, the entries named (for the command a
/// choice runs), and the targets themselves. Holds the workspace lock only
/// to read them.
fn targets(args: TargetArgs, app: &App) -> anyhow::Result<(PaneId, Vec<EntryId>, Vec<Target>)> {
    let pane = app.pane_or_active(args.pane);
    if args.here {
        let path = app.pane_dir(pane)?;
        let target = Target {
            path,
            kind: EntryKind::Directory,
            entry: None,
            typed: None,
        };
        return Ok((pane, Vec::new(), vec![target]));
    }
    if !args.entries.is_empty() {
        return Ok((pane, Vec::new(), named_targets(args.entries)?));
    }
    let ws = app.workspace.read();
    let p = ws.pane(pane).ok_or_else(no_such_pane)?;
    anyhow::ensure!(p.open.is_some(), no_location());
    let ids: Vec<EntryId> = if args.ids.is_empty() {
        p.selection.iter().collect()
    } else {
        args.ids
    };
    let mut named = Vec::new();
    let mut targets = Vec::new();
    for id in ids {
        let (Some(entry), Some(path)) = (p.entry(id), p.path_of(id)) else {
            continue;
        };
        named.push(id);
        targets.push(Target {
            path,
            kind: entry.kind,
            entry: Some(entry.clone()),
            typed: None,
        });
    }
    drop(ws);
    anyhow::ensure!(!targets.is_empty(), nothing_to_open());
    Ok((pane, named, targets))
}

/// Files named by path as a listing would show them. Blocking: commands
/// from the window hand these to `resolve_named` before calling this.
fn named_targets(entries: Vec<skwir_core::op::EntryArg>) -> anyhow::Result<Vec<Target>> {
    debug_assert!(
        !on_window_thread(),
        "explicit targets must be read on a worker"
    );
    skwir_core::op::EntryArg::refs(entries)?
        .into_iter()
        .map(|r| {
            let entry = skwir_core::fs::stat_path(&r.path).ok_or_else(|| {
                anyhow::Error::from(words!(
                    open_with_does_not_exist = "{ $path } does not exist",
                    path = r.path.display().to_string(),
                    note = "An error: the path named is not there."
                ))
            })?;
            Ok(Target {
                path: r.path,
                kind: entry.kind,
                entry: Some(entry),
                typed: None,
            })
        })
        .collect()
}

/// Explicit targets are still only names on the window thread. Resolve
/// each mount's names in its own lane, without blocking another lane to
/// wait for them. Finish only once all succeeded, in the caller's order.
fn resolve_named(
    app: &App,
    entries: Vec<skwir_core::op::EntryArg>,
    cancel: &CancelToken,
    done: impl FnOnce(&App, Vec<Target>) -> anyhow::Result<()> + Send + 'static,
) -> anyhow::Result<()> {
    fn path_of(entry: &skwir_core::op::EntryArg) -> &std::path::Path {
        match entry {
            skwir_core::op::EntryArg::Path(path) | skwir_core::op::EntryArg::Named { path, .. } => {
                path.as_ref()
            }
        }
    }
    prepare_targets(
        app,
        entries,
        path_of,
        |entry| Ok(named_targets(vec![entry])?.pop().unwrap()),
        cancel,
        done,
    )
}

fn prepare_targets<T: Send + 'static>(
    app: &App,
    entries: Vec<T>,
    path_of: impl Fn(&T) -> &std::path::Path + Send + 'static,
    prepare: impl Fn(T) -> anyhow::Result<Target> + Send + Sync + 'static,
    cancel: &CancelToken,
    done: impl FnOnce(&App, Vec<Target>) -> anyhow::Result<()> + Send + 'static,
) -> anyhow::Result<()> {
    struct Pending<F> {
        left: usize,
        targets: Vec<(usize, Target)>,
        error: Option<anyhow::Error>,
        done: Option<F>,
    }
    // Invalid arguments remain immediate errors; validation does no I/O.
    for entry in &entries {
        skwir_core::os_path::absolute(path_of(entry))?;
    }
    // Counted by entries: each lane's share, named on a worker where
    // memory cannot tell (a link on the way), takes its own off.
    let pending = Arc::new(Mutex::new(Pending {
        left: entries.len(),
        targets: Vec::new(),
        error: None,
        done: Some(done),
    }));
    let prepare = Arc::new(prepare);
    let (weak, lanes) = (app.weak(), cancel.clone());
    app.scheduler.split_reading(
        entries.into_iter().enumerate(),
        move |(_, entry)| (path_of(entry), None),
        lanes.child(),
        move |lane, entries| {
            let Some(app) = weak.upgrade() else { return };
            let pending = Arc::clone(&pending);
            let prepare = Arc::clone(&prepare);
            let cancel = lanes.clone();
            spawn_reading(
                &app,
                lane,
                "open-with.targets",
                cancel.clone(),
                move |app| {
                    let (positions, entries): (Vec<_>, Vec<_>) = entries.into_iter().unzip();
                    let taken = positions.len();
                    let resolved: anyhow::Result<Vec<_>> = entries
                        .into_iter()
                        .map(|entry| {
                            anyhow::ensure!(
                                !cancel.is_cancelled(),
                                words!(open_with_cancelled = "opening cancelled")
                            );
                            prepare(entry)
                        })
                        .collect();
                    if cancel.is_cancelled() {
                        return;
                    }
                    let completed = {
                        let mut pending = pending.lock();
                        match resolved {
                            Ok(targets) => {
                                pending.targets.extend(positions.into_iter().zip(targets));
                            }
                            Err(error) => {
                                pending.error.get_or_insert(error);
                            }
                        }
                        pending.left -= taken;
                        if pending.left == 0 {
                            Some((
                                pending.done.take().unwrap(),
                                pending.error.take(),
                                std::mem::take(&mut pending.targets),
                            ))
                        } else {
                            None
                        }
                    };
                    if let Some((done, error, mut targets)) = completed {
                        let result = if let Some(error) = error {
                            Err(error)
                        } else {
                            targets.sort_by_key(|(position, _)| *position);
                            done(app, targets.into_iter().map(|(_, target)| target).collect())
                        };
                        if let Err(error) = result {
                            app.notify(NotifyLevel::Error, Words::of_error(error));
                        }
                        app.wake();
                    }
                },
            );
        },
    );
    Ok(())
}

impl Target {
    /// Whether it is a package (ADR-158): opened by the system's opener.
    fn is_package(&self) -> bool {
        self.entry
            .as_ref()
            .is_some_and(skwir_core::Entry::is_package)
    }

    fn read_path(&self) -> &std::path::Path {
        self.entry
            .as_ref()
            .and_then(|entry| entry.target.as_ref())
            .and_then(|target| target.path.as_deref())
            .unwrap_or(&self.path)
    }

    /// What is read of it, and the identity of what is read where a stat
    /// gave it (`Entry::content_file`: a link's target's, none for a link
    /// not followed yet, named on a worker): what tells the lane it is
    /// read in (`fs::reach::Reads`).
    fn at(&self) -> (&std::path::Path, Option<skwir_core::FileId>) {
        let id = self
            .entry
            .as_ref()
            .and_then(skwir_core::Entry::content_file);
        (self.read_path(), id)
    }

    /// What reading it reads ([`Target::at`]).
    fn reads(&self) -> reach::Reads {
        match self.at() {
            (path, Some(id)) => reach::Reads::file(path, id),
            (path, None) => reach::Reads::path(path),
        }
    }

    fn read_type(mut self, read: bool) -> Self {
        if read {
            self.typed = Some(self.mime());
        }
        self
    }
    /// What it is opened as, of type `mime` ([`Target::mime`]): a file by
    /// the name it is typed by too (a link's, what it leads to), which
    /// Windows goes by; anything else by its type alone.
    fn file_type(&self, mime: &Mime) -> FileType {
        match &self.entry {
            Some(entry) if entry.opens() == EntryKind::File => {
                FileType::named(mime, entry.type_name())
            }
            _ => FileType::of(mime),
        }
    }

    /// What the entry is (a pipe is `inode/fifo`, never read), else what
    /// it opens says; reads the head of a file: call from a worker.
    fn mime(&self) -> Mime {
        if let Some(mime) = &self.typed {
            return mime.clone();
        }
        match &self.entry {
            Some(entry) => skwir_platform::apps::type_of(entry, &self.path),
            None => Mime("inode/directory".into()),
        }
    }
}

/// How closely an application fits the targets: every one of their types
/// declared as such, or some only through a parent type (plain text for a
/// C source).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    Exact,
    Related,
}

/// One entry of the picker, as `ui.choose` reads it: its words as their
/// data, said in the window's language.
#[derive(Debug, serde::Serialize)]
struct Choice {
    #[serde(with = "skwir_core::words::data")]
    title: Words,
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "skwir_core::words::data::optional"
    )]
    detail: Option<Words>,
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
    #[serde(with = "skwir_core::words::data")]
    section: Words,
    command: Invocation,
}

/// The applications for `files`, best first: the default of every type,
/// then those that open each type as such (where the system goes by
/// names, Windows', those its extension names), then those that open them
/// as a parent type, then everything else the desktop lists.
fn rank<'a>(catalog: &'a Catalog, files: &[FileType]) -> Vec<(&'a Application, Option<Fit>, bool)> {
    // Per file type: each associated application's fit and first position.
    let fits: Vec<Vec<(&Application, Fit)>> = files
        .iter()
        .map(|file| {
            let mut out: Vec<(&Application, Fit)> = Vec::new();
            let exact = catalog
                .for_file(file)
                .into_iter()
                .map(|app| (app, Fit::Exact));
            let related = mime::lineage(&file.mime)
                .into_iter()
                .skip(1)
                .flat_map(|m| catalog.for_type(m.as_str()))
                .map(|app| (app, Fit::Related));
            for (app, fit) in exact.chain(related) {
                if !out.iter().any(|(a, _)| a.id == app.id) {
                    out.push((app, fit));
                }
            }
            out
        })
        .collect();
    let defaults: Vec<Option<&Application>> = files
        .iter()
        .map(|file| catalog.default_for_file(file))
        .collect();
    let default = match defaults.split_first() {
        Some((Some(first), rest)) if rest.iter().all(|d| d.is_some_and(|d| d.id == first.id)) => {
            Some(first.id.as_str())
        }
        _ => None,
    };
    let mut ranked: Vec<(&Application, Option<Fit>, bool)> = Vec::new();
    if let Some(first) = fits.first() {
        for &(app, _) in first {
            // The worst fit over every type; absent from one, not associated.
            let fit = fits.iter().try_fold(Fit::Exact, |worst, per_type| {
                per_type
                    .iter()
                    .find(|(a, _)| a.id == app.id)
                    .map(|&(_, fit)| worst.max(fit))
            });
            if let Some(fit) = fit {
                ranked.push((app, Some(fit), default == Some(app.id.as_str())));
            }
        }
    }
    // Stable: the default first, then by fit, each in the lists' order.
    ranked.sort_by_key(|&(_, fit, is_default)| (!is_default, fit));
    let mut others: Vec<&Application> = catalog
        .all()
        .iter()
        .filter(|app| app.shown && !ranked.iter().any(|(a, _, _)| a.id == app.id))
        .collect();
    others.sort_by_cached_key(|app| {
        (
            skwir_core::collate::sort_key(std::ffi::OsStr::new(&app.name)),
            app.id.clone(),
        )
    });
    ranked.extend(others.into_iter().map(|app| (app, None, false)));
    // A package may install one program under two IDs (`brave-browser` and
    // `com.brave.Browser`): the same name running the same command is one
    // choice, the best placed.
    let mut seen = std::collections::HashSet::new();
    ranked.retain(|(app, _, _)| seen.insert((app.name.as_str(), app.exec.as_str())));
    ranked
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct ChoicesArgs {
    #[serde(flatten)]
    target: TargetArgs,
    /// Choices that make the application the default for the entries'
    /// type (they must share one) instead of opening them.
    #[serde(default)]
    defaults: bool,
}

/// `open_with.properties`: Properties' Opens with (ADR-058) for one file:
/// the application its type opens with, and the way to change it. Reads
/// the catalog where it changed and the head of a file whose name does
/// not say its type: on Properties' worker.
fn properties(args: TargetArgs, cache: &Cached, app: &App) -> anyhow::Result<Outcome> {
    let named = args.entries.clone();
    let settled = args.mime.clone();
    let (_, _, mut targets) = targets(args, app)?;
    if let (Some(mime), [one]) = (settled, targets.as_mut_slice()) {
        one.typed = Some(Mime(mime));
    }
    let rows = match targets.as_slice() {
        [one]
            if one
                .entry
                .as_ref()
                .is_some_and(|e| e.opens() == EntryKind::File) =>
        {
            let m = one.mime();
            let catalog = catalog(cache);
            let value = catalog.default_for_file(&one.file_type(&m)).map_or_else(
                || {
                    words!(
                        open_with_no_application = "No application",
                        note = "Properties' Opens with, for a file no application opens."
                    )
                },
                |a| Words::as_written(a.name.clone()),
            );
            // As data: the window says the chooser's words.
            let change = Invocation::with_args(
                "ui.choose",
                &serde_json::json!({
                    "title": open_files_with(m.as_str()).to_data(),
                    "placeholder": search_applications().to_data(),
                    "source": {
                        "name": "open_with.choices",
                        "args": { "entries": named, "defaults": true },
                    },
                }),
            );
            // Windows' own dialog chooses it there, for this file.
            #[cfg(windows)]
            let change = if cache.sources.is_none() {
                Invocation::with_args(
                    "open_with.set_default",
                    &serde_json::json!({ "mime": m.as_str(), "app": "", "entries": named }),
                )
            } else {
                change
            };
            let change_words = words!(
                open_with_change = "Change…",
                note = "A link after Properties' Opens with: chooses another application for the file's type."
            );
            vec![Property {
                actions: vec![PropertyAction {
                    words: change_words,
                    command: change,
                }],
                // The window's own group, met by its key.
                ..Property::new(property_groups::GENERAL, opens_with(), value)
            }]
        }
        _ => Vec::new(),
    };
    Ok(Property::answer(&rows))
}

fn choices(args: ChoicesArgs, cache: &Cached, app: &App) -> anyhow::Result<Outcome> {
    let ChoicesArgs {
        target: args,
        defaults,
    } = args;
    let here = args.here;
    // A choice opens what was asked about, as it was named.
    let named = args.entries.clone();
    let (pane, ids, targets) = targets(args, app)?;
    // The targets' types, and each file by its type and name (Windows
    // goes by its extension), each once.
    let mut types: Vec<Mime> = Vec::new();
    let mut files: Vec<FileType> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for t in &targets {
        let file = t.file_type(&t.mime());
        if seen.insert(file.clone()) {
            if !types.contains(&file.mime) {
                types.push(file.mime.clone());
            }
            files.push(file);
        }
    }
    let catalog = catalog(cache);
    if defaults {
        let [only] = types.as_slice() else {
            anyhow::bail!(one_type_at_a_time());
        };
        return Ok(Outcome::Value(default_choices(&catalog, only, &files)));
    }
    let title = words!(
        open_with_chooser_title = "{ $count ->
            [1] Open { $name } with
           *[other] Open { $count } items with
        }",
        count = targets.len(),
        name = targets
            .first()
            .map_or_else(|| Name(String::new()), |one| Name::of(&one.path)),
        note = "The title of the chooser of applications: the file it opens, or how many."
    );
    let choices: Vec<Choice> = rank(&catalog, &files)
        .into_iter()
        .map(|(application, fit, is_default)| {
            let mut args = serde_json::json!({ "app": application.id, "pane": pane });
            if here {
                args["here"] = true.into();
            } else if !named.is_empty() {
                args["entries"] = serde_json::to_value(&named).unwrap_or_default();
            } else {
                args["ids"] = serde_json::to_value(&ids).unwrap_or_default();
            }
            let detail = match (is_default, &application.generic_name) {
                (true, Some(generic)) => Some(words!(
                    open_with_default_generic = "Default · { $generic }",
                    generic = generic.clone(),
                    note = "Under an application's name in the chooser: it is the default, and what it is, as its desktop entry says (Image Viewer)."
                )),
                (true, None) => Some(words!(
                    open_with_default = "Default",
                    note = "Under an application's name in the chooser: it is the default."
                )),
                (false, generic) => generic.clone().map(Words::as_written),
            };
            Choice {
                title: Words::as_written(application.name.clone()),
                detail,
                icon: application.icon.clone(),
                section: section(fit),
                command: Invocation::with_args("open_with", &args),
            }
        })
        .collect();
    // As data: the chooser says its words in the window's language.
    let mut answer = serde_json::json!({
        "title": title.to_data(),
        "empty": no_applications().to_data(),
        "choices": choices,
    });
    // One type: the chosen application can become its default.
    if let [only] = types.as_slice() {
        let (kind, of) = files_of(only.as_str());
        answer["option"] = serde_json::json!({
            "title": words!(
                open_with_always_use = "Always use for { $kind ->
                    [folder] folders
                    [unnamed] files of this type
                   *[file] { $description } files
                }",
                kind = kind,
                description = of,
                note = "A check in the chooser: makes the application chosen the default for the type. The type is as the system describes it (PNG image, plain text document), else as the extension its files are named by, in capitals (PNG); unnamed: a type said neither way."
            )
            .to_data(),
            "field": "set_default",
        });
    }
    Ok(Outcome::Value(answer))
}

/// The choices that make an application the default for `only`, the type
/// of `files`, the one that is now first: what Properties' Opens with
/// changes.
fn default_choices(catalog: &Catalog, only: &Mime, files: &[FileType]) -> serde_json::Value {
    let choices: Vec<Choice> = rank(catalog, files)
        .into_iter()
        .map(|(application, fit, is_default)| Choice {
            title: Words::as_written(application.name.clone()),
            detail: is_default
                .then(|| {
                    words!(
                        open_with_now = "Now",
                        note = "Under an application's name in the chooser of a default: the one that opens the type now."
                    )
                })
                .or_else(|| application.generic_name.clone().map(Words::as_written)),
            icon: application.icon.clone(),
            section: section(fit),
            command: Invocation::with_args(
                "open_with.set_default",
                &serde_json::json!({ "mime": only.as_str(), "app": application.id }),
            ),
        })
        .collect();
    serde_json::json!({
        "title": open_files_with(only.as_str()).to_data(),
        "empty": no_applications().to_data(),
        "choices": choices,
    })
}

/// The section of the chooser an application of this fit is listed in.
fn section(fit: Option<Fit>) -> Words {
    match fit {
        Some(Fit::Exact) => words!(
            open_with_recommended = "Recommended",
            note = "A heading in the chooser of applications: those that open the type itself."
        ),
        Some(Fit::Related) => words!(
            open_with_related = "Related",
            note = "A heading in the chooser of applications: those that open a type it is a kind of (plain text, for a C source)."
        ),
        None => words!(
            open_with_other_applications = "Other applications",
            note = "A heading in the chooser of applications: every other application."
        ),
    }
}

/// What the chooser says when no application matches what is typed.
fn no_applications() -> Words {
    words!(open_with_no_applications = "No applications found")
}

/// The chooser's field, before anything is typed.
fn search_applications() -> Words {
    words!(
        open_with_search_applications = "Search applications",
        note = "The chooser's field, before anything is typed in it."
    )
}

/// Properties' row naming the application a file's type opens with.
fn opens_with() -> Words {
    words!(
        open_with_opens_with = "Opens with",
        note = "A row of Properties: the application the file's type opens with."
    )
}

/// The chooser's title for the files of `mime`.
fn open_files_with(mime: &str) -> Words {
    open_files_said(files_of(mime))
}

/// The chooser's title for files said so ([`files_of`]).
fn open_files_said((kind, of): (Arg, String)) -> Words {
    words!(
        open_with_open_files_with = "Open { $kind ->
            [folder] folders
            [unnamed] files of this type
           *[file] { $description } files
        } with",
        kind = kind,
        description = of,
        note = "The title of the chooser of a default application for a type, as the system describes it (PNG image, plain text document), else as the extension its files are named by, in capitals (PNG); unnamed: a type said neither way."
    )
}

/// The error of a default asked for files of several types.
fn one_type_at_a_time() -> Words {
    words!(
        open_with_one_type_at_a_time =
            "A default application is chosen for one type of file at a time"
    )
}

fn open_with(args: OpenWithArgs, cache: &Cached, app: &App) -> anyhow::Result<Outcome> {
    let pane = app.pane_or_active(args.target.pane);
    let lifetime = if on_window_thread() {
        pane_lifetime(app, pane)?
    } else {
        app.lifetime().child()
    };
    let id = args.app;
    let set_default = args.set_default;
    // Windows' dialog is shown over the window the command came from.
    #[cfg(windows)]
    let owner = skwir_platform::apps::Owner::in_front();
    // Reading the catalog, the types and the lists, and starting the
    // program, touch the disk.
    let cache = Arc::clone(cache);
    let cancel = lifetime.clone();
    let launch = move |app: &App, targets: Vec<Target>| {
        if cancel.is_cancelled() {
            return Ok(());
        }
        if set_default {
            let mut types = targets.iter().map(Target::mime);
            let first = types.next().expect("targets are never empty");
            if types.any(|m| m != first) {
                app.notify(NotifyLevel::Error, one_type_at_a_time());
            } else {
                // Windows' own dialog chooses, and opens the first file
                // with what was chosen; the others open with it only where
                // the default changed to it (`rest_open_with`).
                #[cfg(windows)]
                if cache.sources.is_none() {
                    let paths: Vec<PathBuf> = targets.into_iter().map(|t| t.path).collect();
                    if let Some((before, now)) =
                        windows_default(app, &cache, first.as_str(), &paths[0], true, owner)
                        && let [_, rest @ ..] = paths.as_slice()
                        && !rest.is_empty()
                    {
                        let catalog = catalog(&cache);
                        let chosen = rest_open_with(before.as_deref(), now.as_deref())
                            .and_then(|chosen| catalog.get(chosen));
                        match chosen {
                            Some(chosen) => {
                                if let Err(e) = catalog.launch(chosen, rest, &told_ended(app)) {
                                    app.notify(NotifyLevel::Error, Words::of_error(e));
                                }
                            }
                            None => app.notify(NotifyLevel::Info, others_left(rest.len())),
                        }
                    }
                    return Ok(());
                }
                make_default(app, &cache, first.as_str(), &id, false);
            }
        }
        let paths: Vec<PathBuf> = targets.into_iter().map(|t| t.path).collect();
        let catalog = catalog(&cache);
        if cancel.is_cancelled() {
            return Ok(());
        }
        let result = match catalog.get(&id) {
            Some(application) => catalog.launch(application, &paths, &told_ended(app)),
            None => Err(not_installed(&id).into()),
        };
        if let Err(e) = result {
            app.notify(NotifyLevel::Error, Words::of_error(e));
        }
        Ok(())
    };
    let cancel = lifetime.clone();
    let prepare = move |app: &App, targets| {
        prepare_targets(
            app,
            targets,
            Target::read_path,
            move |target| Ok(target.read_type(set_default)),
            &cancel,
            launch,
        )
    };
    if on_window_thread() && !args.target.here && !args.target.entries.is_empty() {
        resolve_named(app, args.target.entries, &lifetime, prepare)?;
    } else {
        let (_, _, targets) = targets(args.target, app)?;
        prepare(app, targets)?;
    }
    Ok(Outcome::Done)
}

/// Run `work` on a worker for as long as the app lives.
fn spawn(app: &App, label: &'static str, work: impl FnOnce(&App) + Send + 'static) {
    spawn_reading(
        app,
        reach::Reads::Nothing,
        label,
        app.lifetime().child(),
        work,
    );
}

fn spawn_reading(
    app: &App,
    reads: impl Into<reach::Reads>,
    label: &'static str,
    cancel: CancelToken,
    work: impl FnOnce(&App) + Send + 'static,
) {
    let weak = app.weak();
    app.scheduler
        .spawn_reading(reads.into(), Priority::Visible, label, cancel, move || {
            if let Some(app) = weak.upgrade() {
                work(&app);
            }
        });
}

/// How a sentence names the files of `mime`, for its selector: folders
/// (`Kind::Folder`), files of a type (`Kind::File`) and how the type is
/// said, or files of a type said no way (`unnamed`): never by its id.
fn files_of(mime: &str) -> (Arg, String) {
    if mime == "inode/directory" {
        return (Kind::Folder.into(), String::new());
    }
    let mime = Mime(mime.to_owned());
    files_said(mime.description(), &mime::extensions(&mime))
}

/// Files of a type, said for [`files_of`]: as the system describes the
/// type (`PNG image`, `plain text document`), else, where it names it not
/// (a type it does not know, a package carrying no names of the
/// database's beside the system's), by the first of the `extensions` its
/// files are named by, in capitals (`PNG`), as a file of a type unnamed is
/// (`mime::unnamed`); with none, as files of this type.
fn files_said(description: Option<String>, extensions: &[String]) -> (Arg, String) {
    let Some(description) = description else {
        return match extensions.first() {
            Some(extension) => (Kind::File.into(), extension.to_uppercase()),
            None => (Arg::from("unnamed"), String::new()),
        };
    };
    // Lower the first letter of a word, not of an acronym ("PNG"): the
    // system's description, said inside a sentence.
    let mut chars = description.chars();
    let lowered = match (chars.next(), chars.next()) {
        (Some(first), Some(second)) if !second.is_uppercase() => first
            .to_lowercase()
            .chain(description.chars().skip(1))
            .collect(),
        _ => description,
    };
    (Kind::File.into(), lowered)
}

/// The error of an application asked by an ID no desktop entry has.
fn not_installed(id: &str) -> Words {
    words!(
        open_with_not_installed = "no application { $id } is installed",
        id = skwir_core::words::Name(id.to_owned()),
        note = "An error: the application's desktop file ID (org.gnome.Loupe.desktop) is as it was given."
    )
}

/// Why a default application was not changed: `error`, said after.
fn not_changed(error: anyhow::Error) -> Words {
    words!(
        open_with_not_changed = "The default application was not changed: { $error }",
        error = error
    )
}

/// Make `id` the default for `mime` in the user's lists (a Mac's, the
/// system's), and say so with Undo, or Redo where this is an `undo`. On
/// a worker.
fn make_default(app: &App, cache: &Cached, mime: &str, id: &str, undo: bool) {
    let catalog = catalog(cache);
    let Some(chosen) = catalog.get(id) else {
        answered(app, cache);
        app.notify(NotifyLevel::Error, not_installed(id));
        return;
    };
    #[cfg(target_os = "macos")]
    if cache.sources.is_none() {
        system_default(app, cache, &catalog, mime, chosen, undo);
        return;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = chosen;
    match AssociationEdit::make_default_in(&cache.user_lists(), mime, id) {
        Ok(edit) => apply_edit(app, cache, &edit, undo),
        Err(e) => {
            answered(app, cache);
            app.notify(NotifyLevel::Error, not_changed(e));
        }
    }
}

/// Make `chosen` the default for `mime` as a Mac keeps defaults (Launch
/// Services, issue #39), and say so with the way back: the application
/// that was the default made it again. None was (a type the system
/// opens with nothing of its own choosing): no way back, the system
/// keeping no default that is none. On a worker.
#[cfg(target_os = "macos")]
fn system_default(
    app: &App,
    cache: &Cached,
    catalog: &Catalog,
    mime: &str,
    chosen: &Application,
    undo: bool,
) {
    let before = catalog.default_for(mime).map(|a| a.id.clone());
    let changed = before.as_deref() != Some(chosen.id.as_str());
    if changed {
        if let Err(e) = skwir_platform::apps::set_system_default(mime, &chosen.source) {
            answered(app, cache);
            app.notify(NotifyLevel::Error, not_changed(e));
            return;
        }
        catalog.forget_answers();
    }
    cache.properties.fetch_add(1, Ordering::Release);
    cache.file_manager.source.changed();
    app.wake();
    let text = default_said(catalog.default_for(mime), changed, mime);
    match before.filter(|_| changed) {
        Some(before) => app.notify_undoable(
            text,
            undo,
            Invocation::with_args(
                "open_with.set_default",
                &serde_json::json!({ "mime": mime, "app": before, "undo": !undo }),
            ),
        ),
        None => app.notify(NotifyLevel::Info, text),
    }
}

/// Hand `file` to Windows' own Open with dialog for the default of the
/// files named with its extension, of type `mime` (a program cannot
/// choose one there), over `owner`, opening it where `open`; then say
/// what opens them now, the system asked again. No way back: the choice
/// was Windows'. Where one was chosen, the default before and now, by
/// their IDs. On a worker.
#[cfg(windows)]
fn windows_default(
    app: &App,
    cache: &Cached,
    mime: &str,
    file: &std::path::Path,
    open: bool,
    owner: Option<skwir_platform::apps::Owner>,
) -> Option<(Option<String>, Option<String>)> {
    let catalog = catalog(cache);
    let named = FileType::named(&Mime(mime.to_owned()), file.file_name().unwrap_or_default());
    let before = catalog.default_for_file(&named).map(|a| a.id.clone());
    match skwir_platform::apps::choose_system_default(file, open, owner) {
        Ok(true) => {}
        Ok(false) => {
            answered(app, cache);
            return None;
        }
        Err(e) => {
            answered(app, cache);
            app.notify(NotifyLevel::Error, not_changed(e));
            return None;
        }
    }
    catalog.forget_answers();
    cache.properties.fetch_add(1, Ordering::Release);
    cache.menu.fetch_add(1, Ordering::AcqRel);
    answered(app, cache);
    let now = catalog.default_for_file(&named);
    let changed = now.map(|a| a.id.as_str()) != before.as_deref();
    app.notify(NotifyLevel::Info, default_said(now, changed, mime));
    Some((before, now.map(|a| a.id.clone())))
}

/// What the other files open with once Windows' Open with dialog chose
/// for the first and opened it, which it does not say: the default it
/// leaves (`now`), where the dialog changed it from `before` (the user
/// ticked Always there); else nothing, the default being no choice the
/// user made there.
#[cfg(any(windows, test))]
fn rest_open_with<'a>(before: Option<&str>, now: Option<&'a str>) -> Option<&'a str> {
    now.filter(|&now| before != Some(now))
}

/// Said where the other files were left unopened ([`rest_open_with`]).
#[cfg(windows)]
fn others_left(count: usize) -> Words {
    words!(
        open_with_windows_others_left = "{ $count ->
            [one] The other file was not opened: Windows does not say which application was chosen
           *[other] The { $count } other files were not opened: Windows does not say which application was chosen
        }",
        count = count,
        note = "Said on Windows once its own Open with dialog opened the first of the files selected with the application chosen there: the dialog does not say which it was, and the default it left is not one Skwir can take for it, so the others were not opened."
    )
}

/// Why a default was not chosen on Windows from a command naming no file:
/// its dialog is shown for one.
#[cfg(windows)]
fn windows_names_a_file() -> Words {
    words!(
        open_with_windows_names_a_file = "On Windows, the default application is chosen in its Open with dialog, for a file: name one (entries)",
        note = "An error an agent or a script reads, on Windows: a default application can only be chosen in Windows' own dialog, which is shown for a file of the type."
    )
}

/// A default asked and refused: Settings' default file manager is listed
/// again all the same, as the dialog waits for that before asking anything
/// more of it (`ChoiceSource`).
fn answered(app: &App, cache: &Cached) {
    cache.file_manager.source.changed();
    app.wake();
}

/// Write `edit` and say what opens its type now, with the way back: Undo,
/// or Redo when this was an undo. On a worker.
fn apply_edit(app: &App, cache: &Cached, edit: &AssociationEdit, undo: bool) {
    match skwir_platform::apps::edit_associations(edit) {
        Ok(changed) => {
            let catalog = catalog(cache);
            // Properties says the application again, and Settings its
            // default file manager.
            cache.properties.fetch_add(1, Ordering::Release);
            cache.file_manager.source.changed();
            app.wake();
            // What opens the type now, named or not: an undo may leave
            // the desktop's own choice.
            let now = catalog.default_for_lineage(&mime::lineage(&Mime(edit.mime.clone())));
            let text = default_said(now, changed.is_some(), &edit.mime);
            match changed {
                Some(inverse) => app.notify_undoable(text, undo, edit_invocation(&inverse, !undo)),
                None => app.notify(NotifyLevel::Info, text),
            }
        }
        Err(e) => {
            answered(app, cache);
            app.notify(NotifyLevel::Error, not_changed(e));
        }
    }
}

/// What is said once a default for `mime` is chosen: what opens it `now`,
/// newly where it `changed`, already where not; else that nothing does
/// (an undo may leave none).
fn default_said(now: Option<&Application>, changed: bool, mime: &str) -> Words {
    let (kind, of) = files_of(mime);
    match (now, changed) {
        (Some(application), true) => words!(
            open_with_now_opens = "{ $app } now opens { $kind ->
                    [folder] folders
                    [unnamed] files of this type
                   *[file] { $description } files
                }",
            app = application.name.clone(),
            kind = kind,
            description = of,
            note = "Said once a default application is chosen, with Undo. The application is named as its desktop entry names it; the type as the system describes it (PNG image), else as the extension its files are named by, in capitals (PNG); unnamed: a type said neither way."
        ),
        (Some(application), false) => words!(
            open_with_already_opens = "{ $app } already opens { $kind ->
                    [folder] folders
                    [unnamed] files of this type
                   *[file] { $description } files
                }",
            app = application.name.clone(),
            kind = kind,
            description = of,
            note = "Said when the application chosen as the default was it already. The type as the system describes it (PNG image), else as the extension its files are named by, in capitals (PNG); unnamed: a type said neither way."
        ),
        (None, _) => words!(
            open_with_none_opens = "No application opens { $kind ->
                    [folder] folders
                    [unnamed] files of this type
                   *[file] { $description } files
                }",
            kind = kind,
            description = of,
            note = "Said once a default is taken back and nothing opens the type. The type as the system describes it (PNG image), else as the extension its files are named by, in capitals (PNG); unnamed: a type said neither way."
        ),
    }
}

/// The command that writes `edit`, from a notification's button.
fn edit_invocation(edit: &AssociationEdit, undo: bool) -> Invocation {
    Invocation::with_args(
        "open_with.edit_associations",
        &serde_json::json!({
            "file": PathArg(edit.file.clone()),
            "mime": edit.mime,
            "default": edit.default,
            "added": edit.added,
            "removed": edit.removed,
            "undo": undo,
        }),
    )
}

/// `ui.choose` over `open_with.choices` with these arguments.
fn choose(args: &serde_json::Value) -> Invocation {
    Invocation::with_args(
        "ui.choose",
        &serde_json::json!({
            "title": words!(
                open_with_chooser = "Open with",
                note = "The title of the chooser of applications for the selection."
            )
            .to_data(),
            "placeholder": search_applications().to_data(),
            "source": { "name": "open_with.choices", "args": args },
        }),
    )
}

impl Plugin for OpenWithPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(open_with_plugin_title = "Open with")
    }

    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            open_with_plugin_description = "Open files with their default application or one you choose, and open a terminal here"
        )
    }

    fn for_viewer(&self) -> bool {
        true
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Essentials)
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Programs])
    }
    fn register(&self, app: &App) {
        // The default file manager in Settings, beside the shell's
        // "Open folders from other programs in" (ADR-140).
        file_manager::register(app, &self.catalog);
        // What opening a program does, where Run is (ADR-159, amended).
        #[cfg(unix)]
        declare_programs(app);
        let cache = Arc::clone(&self.catalog);
        app.commands.register::<OpenArgs, _>(
            ID, Topic::Go,
            "open",
            open_title(),
            words!(
                open_with_open_description = "Enter the selected directory, or open the selected files with the default application of their type, as the desktop's lists choose it (the one the context menu names)",
                note = "Read by agents and in F1's list of actions."
            ),
            move |a, app| open(a, &cache, app),
        )
        // It opens a file in its application; in a window answering
        // another program's dialog it answers with the file (ADR-141, 5;
        // ADR-144, 1); a viewer's opens the file shown (ADR-151, 5).
        .in_dialogs()
        .in_viewer()
        .opens_elsewhere();
        app.commands.register::<PaneArg, _>(
            ID, Topic::Terminal,
            "open_terminal",
            words!(open_with_open_terminal = "Open terminal here"),
            words!(
                open_with_open_terminal_description = "Open a terminal in the selected folder, else the folder shown, else (in a search) the folder holding the selection"
            ),
            |a, app| open_terminal(a.pane, app),
        );
        app.registry.menus.add(
            ID,
            MenuItem::new("context", open_title(), "open", 0, Invocation::new("open"))
                .when("selection !opens"),
        );
        // Where the system has packages (ADR-158): what one holds, shown
        // as a folder's.
        if skwir_core::package::known() {
            let title = || {
                words!(
                    open_with_show_package_contents = "Show Package Contents",
                    note = "A context menu item and a command: show what a package holds, as a folder, instead of opening it. A package is a folder macOS shows as one file (an application, an .rtfd document); the words are Finder's."
                )
            };
            app.commands
                .register::<PaneArg, _>(
                    ID, Topic::Go,
                    "open_with.show_package_contents",
                    title(),
                    words!(
                        open_with_show_package_contents_description = "Show what the selected package holds (a folder macOS shows as one file: an application, an .rtfd document), as a folder, instead of opening it"
                    ),
                    |a, app| show_package_contents(a.pane, app),
                )
                .shows();
            app.registry.menus.add(
                ID,
                MenuItem::new(
                    "context",
                    title(),
                    "folder",
                    5,
                    Invocation::new("open_with.show_package_contents"),
                )
                .when("package single"),
            );
        }
        // A program the user may run, from its menu (ADR-159): in the
        // background or in a terminal, its folder theirs. Not on Windows,
        // where Open runs it.
        #[cfg(unix)]
        {
            app.commands
                .register::<RunArgs, _>(
                    ID, Topic::Files,
                    "open_with.run",
                    words!(
                        open_with_run = "Run",
                        note = "A context menu item and a command: run the program selected (a program, a script, an AppImage), in its folder, in the background."
                    ),
                    words!(
                        open_with_run_description = "Run the one program selected (a file the user may run whose name says it is a program, a script, an AppImage, or says nothing of it), or the one `path` names (alike), in its folder, in the background: what it writes goes nowhere"
                    ),
                    |a, app| run(a, false, app),
                )
                .opens_elsewhere();
            app.commands
                .register::<RunArgs, _>(
                    ID, Topic::Files,
                    "open_with.run_in_terminal",
                    words!(
                        open_with_run_in_terminal = "Run in Terminal",
                        note = "A context menu item and a command: run the program selected in a terminal, which stays open once it ends."
                    ),
                    words!(
                        open_with_run_in_terminal_description = "Run the one program selected or the one `path` names, as Run does, in a terminal in its folder, which stays open on the user's shell once it ends"
                    ),
                    |a, app| run(a, true, app),
                )
                .opens_elsewhere();
            app.registry.menus.add(
                ID,
                MenuItem::new(
                    "context",
                    words!(open_with_run_menu = "Run"),
                    "play",
                    1,
                    Invocation::new("open_with.run"),
                )
                .when("runs"),
            );
            app.registry.menus.add(
                ID,
                MenuItem::new(
                    "context",
                    words!(open_with_run_in_terminal_menu = "Run in Terminal"),
                    "terminal",
                    2,
                    Invocation::new("open_with.run_in_terminal"),
                )
                .when("runs"),
            );
        }
        app.registry.menus.add(
            ID,
            MenuItem::new(
                "context",
                words!(
                    open_with_open_terminal_menu = "Open Terminal Here",
                    note = "A context menu item: opens a terminal in the folder."
                ),
                "command",
                10,
                Invocation::new("open_terminal"),
            )
            .when("selection|folder !place"),
        );
        let cache = Arc::clone(&self.catalog);
        app.commands.register::<ChoicesArgs, _>(
            ID, Topic::Files,
            "open_with.choices",
            words!(open_with_choices = "List applications for the selection"),
            words!(
                open_with_choices_description = "List the applications that open the selected entries (or the pane's folder with `here`), recommended first, each with the `open_with` invocation that opens them; with `defaults`, each with the `open_with.set_default` that makes it the default for their type",
                note = "Read by agents: the words in backticks are the command's arguments and commands, as written."
            ),
            move |a, app| choices(a, &cache, app),
        )
        // Open With's picker in a viewer's window, for the file shown.
        .in_viewer()
        .data();
        let cache = Arc::clone(&self.catalog);
        app.commands.register::<TargetArgs, _>(
            ID, Topic::Files,
            "open_with.properties",
            words!(open_with_properties = "Name the default application in Properties"),
            words!(
                open_with_properties_description = "Properties' Opens with row for one file: the application its type opens with, and the way to change it"
            ),
            move |a, app| properties(a, &cache, app),
        )
        .data();
        app.registry.property_sources.add(
            ID,
            skwir_core::registry::PropertySource {
                command: Invocation::new("open_with.properties"),
                revision: Arc::clone(&self.catalog.properties),
                // The type the preview settled: a name several types claim
                // is not read again to type it (ADR-101).
                typed: true,
                // Every file has one, "No application" where none opens it.
                places: vec![skwir_core::registry::PropertyPlace {
                    // The window's own group, met by its key.
                    group: property_groups::GENERAL.into(),
                    heading: None,
                    label: opens_with(),
                    folded: false,
                    of: skwir_core::registry::PlaceOf::Files,
                }],
            },
        );
        let cache = Arc::clone(&self.catalog);
        app.commands.register::<OpenWithArgs, _>(
            ID, Topic::Files,
            "open_with",
            words!(open_with_open_with = "Open with an application by desktop ID"),
            words!(
                open_with_open_with_description = "Open the selected entries (or the pane's folder with `here`) with the application whose desktop file ID is `app`"
            ),
            move |a, app| open_with(a, &cache, app),
        )
        // A viewer's window opens the file shown so (ADR-151, 5).
        .in_viewer()
        .opens_elsewhere();
        let cache = Arc::clone(&self.catalog);
        app.commands.register::<SetDefaultArgs, _>(
            ID, Topic::Files,
            "open_with.set_default",
            words!(open_with_set_default = "Set the default application for a type"),
            words!(
                open_with_set_default_description = "Make the application whose desktop file ID is `app` the default for the MIME type `mime`, in the user's mimeapps.list; the notification offers Undo. On Windows, which lets no program choose one, its own Open with dialog is shown for the file named in `entries`, where the user chooses"
            ),
            move |a, app| {
                let cache = Arc::clone(&cache);
                #[cfg(windows)]
                if cache.sources.is_none() {
                    // Shown over the window the command came from.
                    let owner = skwir_platform::apps::Owner::in_front();
                    let file = match a.entries.into_iter().next() {
                        Some(
                            skwir_core::op::EntryArg::Path(path)
                            | skwir_core::op::EntryArg::Named { path, .. },
                        ) => skwir_core::os_path::absolute(&path)?.to_path_buf(),
                        None => anyhow::bail!(windows_names_a_file()),
                    };
                    spawn(app, "open-with.default", move |app| {
                        windows_default(app, &cache, &a.mime, &file, false, owner);
                    });
                    return Ok(Outcome::Done);
                }
                spawn(app, "open-with.default", move |app| {
                    make_default(app, &cache, &a.mime, &a.app, a.undo);
                });
                Ok(Outcome::Done)
            },
        );
        let cache = Arc::clone(&self.catalog);
        app.commands.register::<EditArgs, _>(
            ID, Topic::Files,
            "open_with.edit_associations",
            words!(open_with_edit_associations = "Rewrite a type's default application lines"),
            words!(
                open_with_edit_associations_description = "Set the lines a MIME type has in one mimeapps.list (default, added and removed associations); what Undo and Redo of a default run"
            ),
            move |a, app| {
                // Only the user's own lists: the arguments name a file.
                anyhow::ensure!(
                    cache.user_lists().contains(&a.file.0),
                    words!(
                        open_with_not_your_list = "{ $path } is not one of your lists of default applications",
                        path = a.file.display().to_string(),
                        note = "An error: the file named is not one of the user's mimeapps.list files."
                    )
                );
                let edit = AssociationEdit {
                    file: a.file.into_inner(),
                    mime: a.mime,
                    default: a.default,
                    added: a.added,
                    removed: a.removed,
                };
                let cache = Arc::clone(&cache);
                spawn(app, "open-with.default", move |app| {
                    apply_edit(app, &cache, &edit, a.undo);
                });
                Ok(Outcome::Done)
            },
        );
        // The chooser, last of the Open With submenu, after the
        // applications `open_with.menu` names (ADR-099); on the folder's
        // background, for the folder.
        app.registry.menus.add(
            ID,
            MenuItem::new(
                "context",
                other_application(),
                "open",
                8,
                choose(&serde_json::json!({})),
            )
            .when("selection !place")
            .submenu(open_with_submenu()),
        );
        app.registry.menus.add(
            ID,
            MenuItem::new(
                "context",
                other_application(),
                "open",
                8,
                choose(&serde_json::json!({ "here": true })),
            )
            .when("empty folder")
            .submenu(open_folder_with_submenu()),
        );

        let cache = Arc::clone(&self.catalog);
        app.commands.register::<MenuArgs, _>(
            ID, Topic::Files,
            "open_with.menu",
            words!(open_with_menu = "Name the default application in a menu"),
            words!(
                open_with_menu_description = "A menu's Open for the selection, or for the files named (the preview's: `entries`, as the pane lists them), naming the default application they share, and the other applications for their types in its Open With submenu; no items when their types or the applications are not known yet. Answers from memory"
            ),
            move |a, app| menu(&a, &cache, app),
        )
        // The rows of a viewer's More that open the file shown.
        .in_viewer()
        .data();
        app.registry.menu_sources.add(
            ID,
            MenuSource::new(
                "context",
                Some("selection !place"),
                Invocation::new("open_with.menu"),
                vec![Invocation::new("open")],
            )
            .moved_by(&self.catalog.menu),
        );
        // The preview's More: Open externally, for the file it shows.
        app.registry.menu_sources.add(
            ID,
            MenuSource::new(
                "preview",
                None,
                Invocation::new("open_with.menu"),
                vec![Invocation::new("ui.preview_open_external")],
            )
            .moved_by(&self.catalog.menu),
        );
        // Its chooser, answered whatever is known, so that More's Open
        // With stands from the start: what the system answers later fills
        // it in, and moves no row of More's (`docs/invariants/shell.md`).
        app.registry.menu_sources.add(
            ID,
            MenuSource::new(
                "preview",
                None,
                Invocation::with_args("open_with.menu", &serde_json::json!({ "chooser": true })),
                Vec::new(),
            )
            .moved_by(&self.catalog.menu),
        );
        // Read before the first menu asks.
        refresh(&self.catalog, app);
        app.registry.keymap.add(
            ID,
            KeyBinding {
                keys: "shift-enter".into(),
                command: choose(&serde_json::json!({})),
                when: Some("pane selection".into()),
            },
        );
    }

    /// A window came to the front: a default chosen elsewhere meanwhile
    /// (the desktop's settings) is read again, which the next menu names
    /// and Settings' default file manager says (`file_manager::looked_at`).
    fn on_looked_at(&self, app: &App) {
        file_manager::looked_at(app, &self.catalog);
    }

    fn on_disable(&self, _app: &App) {
        if let Some(work) = self.catalog.work.lock().take() {
            work.cancel();
        }
        // A job cancelled before it started never says it ended.
        self.catalog.refreshing.store(false, Ordering::Release);
        self.catalog.last.lock().take();
        self.catalog.file_manager.forget();
    }
}

#[cfg(test)]
// Helpers of the tests that run on Linux alone (ADR-035).
#[cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;
    use std::time::Duration;

    /// Words carried as data (or text) in JSON, read back in English.
    fn english(value: &serde_json::Value) -> String {
        serde_json::from_value::<Words>(value.clone())
            .map(|words| words.english())
            .unwrap_or_default()
    }

    /// A link not followed yet is read where it leads, which its own
    /// identity does not say: it is named by its path, on a worker; a file
    /// by its own identity; a link followed by its target's.
    #[test]
    fn a_link_not_followed_is_named_by_its_path() {
        let (own, leads) = (skwir_core::FileId::new(7, 1), skwir_core::FileId::new(9, 2));
        let path = PathBuf::from("/far/it's a link");
        let target = |kind, entry: skwir_core::Entry| Target {
            path: path.clone(),
            kind,
            entry: Some(entry),
            typed: None,
        };
        let id = EntryId::at_path(own, &path);
        let link = skwir_core::Entry::new(id, "it's a link", EntryKind::Symlink);
        assert_eq!(target(EntryKind::Symlink, link.clone()).at().1, None);
        let file = skwir_core::Entry::new(id, "it's a link", EntryKind::File);
        assert_eq!(target(EntryKind::File, file).at().1, Some(own));
        let mut followed = link;
        followed.target = Some(skwir_core::entry::LinkTarget {
            kind: EntryKind::File,
            id: leads,
            path: Some(PathBuf::from("/near/a.txt")),
        });
        assert_eq!(target(EntryKind::Symlink, followed).at().1, Some(leads));
    }

    struct BlockedWorkers(Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>);

    impl Drop for BlockedWorkers {
        fn drop(&mut self) {
            *self.0.0.lock().unwrap() = true;
            self.0.1.notify_all();
        }
    }

    /// Occupy the pool and every bounded replacement worker before
    /// returning. Later jobs cannot begin until the guard is released.
    fn block_workers(app: &App) -> BlockedWorkers {
        assert!(app.scheduler.wait_idle(Duration::from_secs(10)));
        let guard = BlockedWorkers(Arc::new((
            std::sync::Mutex::new(false),
            std::sync::Condvar::new(),
        )));
        let (started, waiting) = std::sync::mpsc::channel();
        for _ in 0..2 * app.scheduler.workers() {
            let gate = Arc::clone(&guard.0);
            let started = started.clone();
            app.scheduler.spawn(
                Priority::Visible,
                "test.block",
                CancelToken::new(),
                move || {
                    let _ = started.send(());
                    let mut released = gate.0.lock().unwrap();
                    while !*released {
                        released = gate.1.wait(released).unwrap();
                    }
                },
            );
            // Submit the next blocker only once this one runs. After the
            // normal pool fills, each submission requests the next bounded
            // replacement; a single early burst can leave idle workers
            // counted at submission time and schedule no replacement look.
            waiting.recv_timeout(Duration::from_secs(10)).unwrap();
        }
        guard
    }

    fn window_app(root: &std::path::Path) -> (Arc<App>, PaneId) {
        let mut config = AppConfig::ephemeral(root);
        config.workers = 2;
        let app = App::new(config).unwrap();
        app.plugins.add(Arc::new(OpenWithPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        (app, pane)
    }

    /// Where a location says what opening an entry does (`Verbs::open`), it
    /// runs with the pane and the entries, never showing where one leads.
    #[test]
    fn an_entry_opens_as_its_location_says() {
        use skwir_core::location::{
            EventSink, ListingEvent, LocationProvider, OpenContext, OpenLocation, Verbs,
        };
        struct Things;
        struct Listed(
            Location,
            crossbeam_channel::Receiver<ListingEvent>,
            #[expect(dead_code, reason = "held: its channel ends with it")] EventSink,
        );
        impl OpenLocation for Listed {
            fn location(&self) -> &Location {
                &self.0
            }
            fn events(&self) -> &crossbeam_channel::Receiver<ListingEvent> {
                &self.1
            }
            fn hydrate(&self, _: &[EntryId], _: Priority) {}
            fn path_of(&self, _: EntryId) -> Option<PathBuf> {
                None
            }
            fn location_of(&self, _: EntryId) -> Option<Location> {
                Some(Location::from_path("/"))
            }
            fn refresh(&self) {}
            fn close(&self) {}
        }
        impl LocationProvider for Things {
            fn scheme(&self) -> &'static str {
                "things"
            }
            fn open(
                &self,
                at: &Location,
                ctx: OpenContext,
            ) -> anyhow::Result<Arc<dyn OpenLocation>> {
                let (sink, events) = ctx.channel();
                sink.send(ListingEvent::Added(vec![skwir_core::Entry::new(
                    EntryId::place(5),
                    "thing",
                    skwir_core::entry::EntryKind::File,
                )]));
                sink.send(ListingEvent::Complete);
                Ok(Arc::new(Listed(at.clone(), events, sink)))
            }
            fn verbs(&self, _: &Location) -> Verbs {
                Verbs {
                    open: Some(Invocation::new("things.start")),
                    ..Verbs::default()
                }
            }
        }
        #[derive(serde::Deserialize, schemars::JsonSchema)]
        struct Started {
            pane: PaneId,
            ids: Vec<EntryId>,
        }
        let tmp = tempfile::tempdir().unwrap();
        let (app, pane) = window_app(tmp.path());
        app.register_provider("test", Arc::new(Things));
        let started: Arc<Mutex<Vec<(PaneId, Vec<EntryId>)>>> = Arc::default();
        let said = Arc::clone(&started);
        app.commands.register::<Started, _>(
            "test",
            skwir_core::command::Topic::Files,
            "things.start",
            Words::as_written("Start"),
            Words::as_written("Start things"),
            move |asked, _| {
                said.lock().push((asked.pane, asked.ids));
                Ok(Outcome::Done)
            },
        );
        app.navigate(pane, &Location::new("things", "/")).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        let none = app.dispatch(&Invocation::new("open")).unwrap_err();
        assert!(started.lock().is_empty(), "{none}");
        app.workspace
            .write()
            .pane_mut(pane)
            .unwrap()
            .selection
            .set([EntryId::place(5)]);
        let named = serde_json::json!({ "pane": pane, "ids": [EntryId::place(5)] });
        for args in [named, serde_json::json!({})] {
            app.dispatch(&Invocation::with_args("open", &args)).unwrap();
            let ran = std::mem::take(&mut *started.lock());
            assert_eq!(ran, [(pane, vec![EntryId::place(5)])]);
        }
    }

    #[test]
    fn explicit_open_reads_after_dispatch_and_keeps_the_original_pane() {
        let tmp = tempfile::tempdir().unwrap();
        let (app, original) = window_app(tmp.path());
        let other = app.workspace.write().add_pane();
        app.navigate(other, &Location::from_path(tmp.path()))
            .unwrap();
        app.workspace.write().set_active(original);
        let blocked = block_workers(&app);
        skwir_core::scheduler::mark_window_thread(&app.scheduler);
        let target = tmp.path().join("created after dispatch");
        app.dispatch(&Invocation::with_args(
            "open",
            &serde_json::json!({"entries": [target]}),
        ))
        .unwrap();
        // A synchronous stat would have failed: the target does not exist
        // until the command has returned to the window.
        std::fs::create_dir(&target).unwrap();
        app.workspace.write().set_active(other);
        drop(blocked);
        assert!(app.scheduler.wait_idle(Duration::from_secs(10)));
        assert_eq!(app.pane_dir(original).unwrap(), target);
        assert_eq!(app.pane_dir(other).unwrap(), tmp.path());
        assert_eq!(app.workspace.read().active_id(), other);
    }

    #[test]
    fn navigating_away_cancels_explicit_open_before_it_resolves() {
        let tmp = tempfile::tempdir().unwrap();
        let (app, pane) = window_app(tmp.path());
        let blocked = block_workers(&app);
        skwir_core::scheduler::mark_window_thread(&app.scheduler);
        let target = tmp.path().join("target");
        let elsewhere = tmp.path().join("elsewhere");
        std::fs::create_dir(&target).unwrap();
        std::fs::create_dir(&elsewhere).unwrap();
        app.dispatch(&Invocation::with_args(
            "open",
            &serde_json::json!({"entries": [target]}),
        ))
        .unwrap();
        app.navigate(pane, &Location::from_path(&elsewhere))
            .unwrap();
        drop(blocked);
        assert!(app.scheduler.wait_idle(Duration::from_secs(10)));
        assert_eq!(app.pane_dir(pane).unwrap(), elsewhere);
        assert!(app.take_notifications().is_empty());
    }

    #[test]
    fn explicit_open_reports_worker_errors_and_keeps_script_errors_synchronous() {
        let tmp = tempfile::tempdir().unwrap();
        let (app, _) = window_app(tmp.path());
        let invocation = Invocation::with_args(
            "open",
            &serde_json::json!({"entries": [tmp.path().join("missing")]}),
        );
        assert!(
            app.dispatch(&invocation).is_err(),
            "a script still gets its error"
        );
        let blocked = block_workers(&app);
        skwir_core::scheduler::mark_window_thread(&app.scheduler);
        app.dispatch(&invocation).unwrap();
        assert!(app.take_notifications().is_empty());
        drop(blocked);
        assert!(app.scheduler.wait_idle(Duration::from_secs(10)));
        let messages = app.take_notifications();
        assert_eq!(messages.len(), 1);
        assert!(messages[0].text.english().contains("does not exist"));
    }

    #[test]
    fn terminal_targets_the_selected_folder_else_the_pane() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("f"), b"").unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        assert_eq!(target_dir(pane, &app).unwrap(), root);
        let select = |name: &str| {
            let mut ws = app.workspace.write();
            let p = ws.pane_mut(pane).unwrap();
            let id = p.listing.find_by_name(name.as_ref()).unwrap().id;
            p.selection.set([id]);
        };
        select("sub");
        assert_eq!(target_dir(pane, &app).unwrap(), root.join("sub"));
        select("f");
        assert_eq!(
            target_dir(pane, &app).unwrap(),
            root,
            "a selected file does not change the target"
        );
    }

    /// Run (ADR-159) starts the one program selected, in its folder, and
    /// refuses what is no program the user may run: a script without its
    /// run bit, a text file with one, two files at once.
    #[cfg(unix)]
    #[test]
    fn run_starts_the_one_program_selected_in_its_folder() {
        use std::os::unix::fs::PermissionsExt;
        use std::time::Instant;
        // A folder whose files may be run: `/tmp` may not let them.
        let base = std::env::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("run-")
            .tempdir_in(&base)
            .unwrap();
        let write = |name: &str, text: &str, mode: u32| {
            let path = tmp.path().join(name);
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        write("it's a script.sh", "#!/bin/sh\necho ran > ran.txt\n", 0o755);
        write("plain.sh", "#!/bin/sh\necho ran > plain.txt\n", 0o644);
        write("notes.txt", "words\n", 0o755);
        let (app, pane) = window_app(tmp.path());
        // What the run bit is read from: each entry stat-ed.
        let ids: Vec<EntryId> = app
            .workspace
            .read()
            .pane(pane)
            .unwrap()
            .listing
            .ids()
            .collect();
        app.dispatch(&Invocation::with_args(
            "hydrate",
            &serde_json::json!({ "pane": pane, "ids": ids }),
        ))
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            app.pump();
            let hydrated = {
                let ws = app.workspace.read();
                let listing = &ws.pane(pane).unwrap().listing;
                ids.iter()
                    .all(|id| listing.get(*id).is_some_and(|e| e.metadata.is_hydrated()))
            };
            if hydrated {
                break;
            }
            assert!(Instant::now() < deadline, "the entries were stat-ed");
            std::thread::sleep(Duration::from_millis(10));
        }
        let select = |names: &[&str]| {
            let mut ws = app.workspace.write();
            let p = ws.pane_mut(pane).unwrap();
            let ids: Vec<EntryId> = names
                .iter()
                .map(|name| p.listing.find_by_name(name.as_ref()).unwrap().id)
                .collect();
            p.selection.set(ids);
        };
        for refused in [
            &["plain.sh"][..],
            &["notes.txt"],
            &["it's a script.sh", "notes.txt"],
        ] {
            select(refused);
            assert!(
                app.dispatch(&Invocation::new("open_with.run")).is_err(),
                "{refused:?}"
            );
        }
        select(&["it's a script.sh"]);
        app.dispatch(&Invocation::new("open_with.run")).unwrap();
        let ran = tmp.path().join("ran.txt");
        let deadline = Instant::now() + Duration::from_secs(10);
        while std::fs::read_to_string(&ran).ok().as_deref() != Some("ran\n") {
            assert!(Instant::now() < deadline, "the script ran in its folder");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!tmp.path().join("plain.txt").exists());
        // A script whose interpreter is not there says that, never that
        // the script went away.
        write(
            "broken.sh",
            "#!/skwir-no-such-folder/zsh\necho ran\n",
            0o755,
        );
        let error = app
            .dispatch(&Invocation::new("open_with.run").with(
                "path",
                PathArg::from(tmp.path().join("broken.sh").as_path()),
            ))
            .unwrap_err();
        assert_eq!(
            Words::of_error(error).english(),
            "run “broken.sh”: its first line names /skwir-no-such-folder/zsh to run it, which is not there"
        );
    }

    /// A program Run started in the background that fails says so once it
    /// ends, with Run in Terminal to see why; one someone stopped says
    /// nothing.
    #[cfg(unix)]
    #[test]
    fn a_program_run_in_the_background_that_fails_says_so() {
        use std::os::unix::fs::PermissionsExt;
        use std::time::Instant;
        // A folder whose files may be run: `/tmp` may not let them.
        let base = std::env::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("run-ends-")
            .tempdir_in(&base)
            .unwrap();
        let write = |name: &str, text: &str| {
            let path = tmp.path().join(name);
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        // Stopped as a task manager's End does, its pid left behind.
        let stopped = write(
            "stopped.sh",
            "#!/bin/sh\necho $$ > stopped.pid\nkill -TERM $$\n",
        );
        let failing = write("it's failing.sh", "#!/bin/sh\necho nope >&2\nexit 3\n");
        let (app, _pane) = window_app(tmp.path());
        let run = |path: &std::path::Path| {
            app.dispatch(&Invocation::new("open_with.run").with("path", PathArg::from(path)))
                .unwrap();
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        run(&stopped);
        // Gone, not only ended: on Linux the one thread that waits for
        // every program has told its end before it tells the next one's.
        let pid = tmp.path().join("stopped.pid");
        loop {
            let gone = std::fs::read_to_string(&pid)
                .is_ok_and(|pid| !std::path::Path::new("/proc").join(pid.trim()).exists());
            if gone || !cfg!(target_os = "linux") {
                break;
            }
            assert!(Instant::now() < deadline, "the stopped script never ended");
            std::thread::sleep(Duration::from_millis(10));
        }
        run(&failing);
        let notices = loop {
            let notices = app.take_notifications();
            if !notices.is_empty() {
                break notices;
            }
            assert!(Instant::now() < deadline, "the failure was never said");
            std::thread::sleep(Duration::from_millis(10));
        };
        if cfg!(target_os = "linux") {
            assert_eq!(notices.len(), 1, "the stopped one says nothing");
        }
        let failed = notices.last().unwrap();
        assert_eq!(failed.level, NotifyLevel::Error);
        assert_eq!(
            failed.text.english(),
            "“it's failing.sh” failed: it ended with status 3"
        );
        let [again] = failed.actions.as_slice() else {
            panic!("one button: {:?}", failed.actions);
        };
        assert_eq!(again.label.english(), "Run in Terminal");
        assert_eq!(
            again.command,
            Invocation::new("open_with.run_in_terminal")
                .with("path", PathArg::from(failing.as_path()))
        );
    }

    /// A socket (as a pipe or a device) is what it is whatever its name
    /// says: typed by its kind, never read, so no image viewer is offered.
    #[cfg(unix)]
    #[test]
    fn a_socket_named_like_a_picture_is_typed_by_its_kind() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let _socket = std::os::unix::net::UnixListener::bind(root.join("x.png")).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        let id = {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            p.listing.find_by_name("x.png".as_ref()).unwrap().id
        };
        let args = TargetArgs {
            pane: Some(pane),
            ids: vec![id],
            entries: Vec::new(),
            here: false,
            mime: None,
        };
        let (_, _, listed) = targets(args, &app).unwrap();
        assert_eq!(listed[0].mime(), Mime("inode/socket".into()));
        // Named by its path, as a script names it: the same.
        let args = TargetArgs {
            pane: None,
            ids: Vec::new(),
            entries: vec![skwir_core::op::EntryArg::Path(root.join("x.png").into())],
            here: false,
            mime: None,
        };
        let (_, _, named) = targets(args, &app).unwrap();
        assert_eq!(named[0].mime(), Mime("inode/socket".into()));
    }

    #[test]
    fn open_enters_a_single_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpenWithPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["sub"] }),
        ))
        .unwrap();
        app.dispatch(&Invocation::new("open")).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        assert_eq!(
            app.workspace
                .read()
                .pane(pane)
                .unwrap()
                .location()
                .unwrap()
                .path()
                .unwrap(),
            root.join("sub")
        );
        assert!(
            app.dispatch(&Invocation::new("open")).is_err(),
            "empty selection is an error"
        );
    }

    #[cfg(unix)]
    #[test]
    fn open_enters_a_link_to_a_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::os::unix::fs::symlink(root.join("sub"), root.join("link")).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpenWithPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["link"] }),
        ))
        .unwrap();
        app.dispatch(&Invocation::new("open")).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let location = || {
            app.workspace
                .read()
                .pane(pane)
                .unwrap()
                .location()
                .unwrap()
                .path()
                .unwrap()
        };
        while location() != root.join("link") {
            assert!(
                std::time::Instant::now() < deadline,
                "never entered the link"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Where the system has packages (ADR-158), Show Package Contents
    /// shows what the one selected holds, as a folder, and refuses what is
    /// no package; it goes with the plugin.
    #[test]
    fn show_package_contents_shows_what_a_package_holds() {
        skwir_core::package::stand_in();
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        let package = root.join("Ünïcode Mail.app");
        std::fs::create_dir_all(package.join("Contents")).unwrap();
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpenWithPlugin::default()), &app);
        assert_eq!(app.registry.menus.all().len(), 5 + RUN_ITEMS);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        let show = Invocation::new("open_with.show_package_contents");
        let select = |name: &str| {
            app.dispatch(&Invocation::with_args(
                "select",
                &serde_json::json!({ "names": [name] }),
            ))
            .unwrap();
        };
        select("sub");
        assert!(app.dispatch(&show).is_err(), "a folder is no package");
        select("Ünïcode Mail.app");
        app.dispatch(&show).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert_eq!(p.location().unwrap().path().unwrap(), package);
        let names: Vec<String> = p.listing.iter().map(|e| e.name_str().into()).collect();
        assert_eq!(names, ["Contents"]);
        drop(ws);
        app.plugins.set_enabled(ID, false, &app);
        assert!(
            app.commands
                .get("open_with.show_package_contents")
                .is_none()
        );
        assert!(app.registry.menus.all().is_empty());
    }

    /// Run and Run in Terminal, in the menu where a program may be run
    /// (ADR-159, 5).
    const RUN_ITEMS: usize = if cfg!(unix) { 2 } else { 0 };

    /// `open` hands files to an application named by its whole path alone
    /// (the review before 0.9.0, MC-3): a bare word, which the Mac's
    /// opener would take for an application's name, or a relative path is
    /// refused before anything starts, and so is a whole path to what is
    /// no application; a script's call is answered why.
    #[test]
    fn open_with_takes_an_application_by_its_whole_path() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("it's notes.txt");
        std::fs::write(&file, "x").unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        app.plugins.add(Arc::new(OpenWithPlugin::default()), &app);
        let open = |with: &std::path::Path| {
            app.dispatch(
                &Invocation::new("open")
                    .with("with", PathArg::from(with))
                    .with("entries", [PathArg::from(file.as_path())]),
            )
        };
        for word in ["TextEdit", "Applications/TextEdit.app"] {
            let refused = open(std::path::Path::new(word)).unwrap_err();
            assert_eq!(
                Words::of_error(refused).english(),
                format!("{word} is not an absolute path")
            );
        }
        // A file named as an application is none: said on a Mac, whose
        // opener would take it; elsewhere nothing is opened with an
        // application at all (platform's `is_application_at` test).
        #[cfg(target_os = "macos")]
        {
            let not_an_application = tmp.path().join("TextEdit.app");
            std::fs::write(&not_an_application, "").unwrap();
            assert_eq!(
                Words::of_error(open(&not_an_application).unwrap_err()).english(),
                "“TextEdit.app” is no application"
            );
        }
    }

    /// Run by `path` takes a whole path alone (OW-6): a relative one would
    /// be read against Skwir's working folder, and started from the
    /// program's own.
    #[cfg(unix)]
    #[test]
    fn run_by_path_takes_a_whole_path() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpenWithPlugin::default()), &app);
        for command in ["open_with.run", "open_with.run_in_terminal"] {
            let refused = app
                .dispatch(&Invocation::new(command).with("path", PathArg::from("tools/build.sh")))
                .unwrap_err();
            assert_eq!(
                Words::of_error(refused).english(),
                "tools/build.sh is not an absolute path"
            );
        }
    }

    #[test]
    fn withdraws_on_disable() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpenWithPlugin::default()), &app);
        assert!(app.commands.get("open").is_some());
        assert_eq!(app.registry.menus.all().len(), 4 + RUN_ITEMS);
        assert_eq!(app.registry.menu_sources.all().len(), 3);
        app.plugins.set_enabled(ID, false, &app);
        assert!(app.commands.get("open").is_none());
        assert!(app.registry.menus.all().is_empty());
        assert!(app.registry.menu_sources.all().is_empty());
    }

    /// Desktop entries under `dir/applications`, and a list making
    /// `viewer` the default for PNG pictures.
    fn fake_catalog(dir: &std::path::Path, record: &std::path::Path) -> Catalog {
        let apps = dir.join("applications");
        std::fs::create_dir_all(&apps).unwrap();
        let entry = |id: &str, name: &str, exec: &str, extra: &str| {
            std::fs::write(
                apps.join(id),
                format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\n{extra}\n"),
            )
            .unwrap();
        };
        let record = record.display();
        entry(
            "viewer.desktop",
            "Viewer",
            &format!("{record} %F"),
            "GenericName=Image Viewer\nMimeType=image/png;",
        );
        entry(
            "editor.desktop",
            "Editor",
            "editor %U",
            "MimeType=image/png;text/plain;",
        );
        entry(
            "hex.desktop",
            "Hex",
            "hex %f",
            "MimeType=application/octet-stream;",
        );
        entry(
            "browser.desktop",
            "Browser",
            "browser %f",
            "MimeType=inode/directory;",
        );
        entry("zed.desktop", "archiver", "archiver", "");
        entry("helper.desktop", "Helper", "helper", "NoDisplay=true");
        // The same program under a second ID, as some packages install it.
        entry(
            "org.editor.desktop",
            "Editor",
            "editor %U",
            "MimeType=image/png;",
        );
        let list = dir.join("mimeapps.list");
        std::fs::write(&list, "[Default Applications]\nimage/png=viewer.desktop\n").unwrap();
        Catalog::from_paths(&[apps], &[list])
    }

    /// The catalog [`fake_catalog`] wrote in `dir`, read from there.
    fn cached(dir: &std::path::Path) -> Cached {
        Arc::new(CatalogCache {
            sources: Some((
                vec![dir.join("applications")],
                vec![dir.join("mimeapps.list")],
            )),
            last: Mutex::default(),
            refreshing: AtomicBool::default(),
            properties: Arc::default(),
            menu: Arc::default(),
            work: Mutex::default(),
            file_manager: file_manager::Row::default(),
        })
    }

    fn ranked(catalog: &Catalog, types: &[&str]) -> Vec<(String, Option<Fit>, bool)> {
        let files: Vec<FileType> = types
            .iter()
            .map(|t| FileType::of(&Mime((*t).into())))
            .collect();
        rank(catalog, &files)
            .into_iter()
            .map(|(app, fit, default)| (app.id.clone(), fit, default))
            .collect()
    }

    /// Windows' dialog opens the first file with what is chosen there and
    /// says not what: the others open with the default it leaves only
    /// where the dialog changed it, never with a default it left as it was.
    #[test]
    fn the_other_files_open_only_with_what_windows_dialog_chose() {
        assert_eq!(rest_open_with(Some("a"), Some("b")), Some("b"));
        assert_eq!(rest_open_with(None, Some("b")), Some("b"));
        assert_eq!(rest_open_with(Some("a"), Some("a")), None);
        assert_eq!(rest_open_with(Some("a"), None), None);
        assert_eq!(rest_open_with(None, None), None);
    }

    /// Where the system goes by names (Windows'), the files' own
    /// extension names what opens them as such and their default (`.jpeg`
    /// files, not JPEG images' `.jpg`), and parent types the related.
    #[test]
    fn applications_rank_by_the_files_own_extension_where_the_system_goes_by_names() {
        use skwir_platform::apps::{Handler, Handlers};
        fn at(id: &str) -> Handler {
            Handler {
                path: id.into(),
                id: Some(id.into()),
                app: Some(Application {
                    id: id.into(),
                    name: id.into(),
                    generic_name: None,
                    icon: None,
                    exec: String::new(),
                    terminal: false,
                    working_dir: None,
                    mime_types: Vec::new(),
                    shown: true,
                    source: id.into(),
                    package: false,
                    addresses: false,
                }),
            }
        }
        fn ask(extension: &str) -> Handlers {
            match extension {
                ".jpeg" => Handlers {
                    apps: vec![at("paint"), at("photos")],
                    default: Some(at("paint")),
                },
                ".jpg" => Handlers {
                    apps: vec![at("photos")],
                    default: Some(at("photos")),
                },
                ".bin" => Handlers {
                    apps: vec![at("hex")],
                    default: None,
                },
                _ => Handlers::default(),
            }
        }
        fn extension_of(mime: &str) -> Option<String> {
            match mime {
                "image/jpeg" => Some(".jpg".into()),
                "application/octet-stream" => Some(".bin".into()),
                _ => None,
            }
        }
        let catalog = Catalog::from_system_by_names(Vec::new(), ask, extension_of);
        let jpeg = FileType::named(&Mime("image/jpeg".into()), "Holiday.jpeg".as_ref());
        let ranked: Vec<(String, Option<Fit>, bool)> = rank(&catalog, &[jpeg])
            .into_iter()
            .map(|(app, fit, default)| (app.id.clone(), fit, default))
            .collect();
        assert_eq!(
            ranked,
            [
                ("paint".to_owned(), Some(Fit::Exact), true),
                ("photos".to_owned(), Some(Fit::Exact), false),
                ("hex".to_owned(), Some(Fit::Related), false),
            ]
        );
    }

    #[test]
    fn applications_rank_default_then_exact_then_related_then_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let catalog = fake_catalog(tmp.path(), std::path::Path::new("record"));
        let own = |id: &str, fit, default| (id.to_owned(), fit, default);
        assert_eq!(
            ranked(&catalog, &["image/png"]),
            [
                own("viewer.desktop", Some(Fit::Exact), true),
                own("editor.desktop", Some(Fit::Exact), false),
                own("hex.desktop", Some(Fit::Related), false),
                own("zed.desktop", None, false),
                own("browser.desktop", None, false),
            ],
            "the rest by name, whatever the case; one not shown is left out; \
             a second ID for the same program is not a second choice"
        );
        assert_eq!(
            ranked(&catalog, &["image/png", "text/plain"])[..2],
            [
                own("editor.desktop", Some(Fit::Exact), false),
                own("hex.desktop", Some(Fit::Related), false),
            ],
            "several types: what opens them all, no default unless shared"
        );
        assert_eq!(
            ranked(&catalog, &["inode/directory"])[0],
            own("browser.desktop", Some(Fit::Exact), true),
            "a folder is not a stream of bytes"
        );
    }

    fn select(app: &App, pane: PaneId, names: &[&str]) {
        let mut ws = app.workspace.write();
        let p = ws.pane_mut(pane).unwrap();
        let ids: Vec<EntryId> = names
            .iter()
            .map(|n| p.listing.find_by_name(n.as_ref()).unwrap().id)
            .collect();
        p.selection.set(ids);
    }

    // The free desktops' files (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn choices_name_the_application_pane_and_entries_to_open() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let photo = "it's a “photo” .png";
        std::fs::write(root.join(photo), b"").unwrap();
        std::fs::write(root.join("notes.txt"), b"text").unwrap();
        let plugin = OpenWithPlugin {
            catalog: {
                fake_catalog(tmp.path(), std::path::Path::new("record"));
                cached(tmp.path())
            },
        };
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(plugin), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        select(&app, pane, &[photo]);
        let id = app
            .workspace
            .read()
            .pane(pane)
            .unwrap()
            .selection
            .iter()
            .next()
            .unwrap();
        let Outcome::Value(answer) = app.dispatch(&Invocation::new("open_with.choices")).unwrap()
        else {
            panic!("choices are a value")
        };
        assert_eq!(english(&answer["title"]), format!("Open “{photo}” with"));
        let first = &answer["choices"][0];
        assert_eq!(english(&first["title"]), "Viewer");
        assert_eq!(english(&first["detail"]), "Default · Image Viewer");
        assert_eq!(english(&first["section"]), "Recommended");
        assert_eq!(first["command"]["name"], "open_with");
        let args = &first["command"]["args"];
        assert_eq!(args["app"], "viewer.desktop");
        assert_eq!(args["pane"], serde_json::to_value(pane).unwrap());
        assert_eq!(args["ids"], serde_json::json!([id]));
        assert_eq!(
            (
                english(&answer["option"]["title"]),
                &answer["option"]["field"]
            ),
            (
                "Always use for PNG image files".to_owned(),
                &serde_json::json!("set_default")
            ),
            "one type: the choice can become its default"
        );

        select(&app, pane, &[photo, "notes.txt"]);
        let Outcome::Value(answer) = app.dispatch(&Invocation::new("open_with.choices")).unwrap()
        else {
            panic!("choices are a value")
        };
        assert_eq!(english(&answer["title"]), "Open 2 items with");
        assert!(
            answer.get("option").is_none(),
            "no one default for two types"
        );

        select(&app, pane, &[]);
        let Outcome::Value(answer) = app
            .dispatch(&Invocation::with_args(
                "open_with.choices",
                &serde_json::json!({ "here": true }),
            ))
            .unwrap()
        else {
            panic!("choices are a value")
        };
        assert_eq!(english(&answer["title"]), "Open “root” with");
        assert_eq!(
            answer["choices"][0]["command"]["args"]["app"],
            "browser.desktop"
        );
        assert_eq!(answer["choices"][0]["command"]["args"]["here"], true);
        assert!(
            app.dispatch(&Invocation::new("open_with.choices")).is_err(),
            "nothing selected is nothing to open"
        );
    }

    /// A menu asked before the system said what opens its file (a Mac's
    /// Launch Services, Windows' shell: never asked on the window's
    /// thread) answers what is known, and fills in once it has: the
    /// system asked on a worker moves the menus' revision, which an open
    /// menu asks again on (`MenuSource::revision`). That the first answer
    /// is ranked before the system is asked rests on the order of
    /// `menu`'s lines: the scheduler runs no job on the thread that sets
    /// it going, so this shows the order broken only where a worker
    /// happens to answer first (on Windows, two runs of three).
    #[test]
    fn the_menu_fills_in_once_the_system_answered() {
        use skwir_platform::apps::{Handler, Handlers};
        fn ask(mime: &str) -> Handlers {
            let viewer = Handler {
                path: "/apps/viewer".into(),
                ..Handler::default()
            };
            match mime {
                "image/png" => Handlers {
                    apps: vec![viewer.clone()],
                    default: Some(viewer),
                },
                _ => Handlers::default(),
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.png"), b"").unwrap();
        let cache = cached(tmp.path());
        // The system's catalog, read as it stands: registering keeps it.
        let viewer = Application {
            id: "viewer".into(),
            name: "Viewer".into(),
            generic_name: None,
            icon: None,
            exec: String::new(),
            terminal: false,
            working_dir: None,
            mime_types: Vec::new(),
            shown: true,
            source: "/apps/viewer".into(),
            package: false,
            addresses: false,
        };
        *cache.last.lock() = Some((
            cache.stamp(),
            Arc::new(Catalog::from_system(vec![viewer], ask)),
        ));
        let plugin = OpenWithPlugin {
            catalog: Arc::clone(&cache),
        };
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(plugin), &app);
        let sources = app.registry.menu_sources.all();
        assert!(
            sources
                .iter()
                .all(|source| Arc::ptr_eq(&source.revision, &cache.menu)),
            "both menus' sources move with the catalog"
        );
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        assert!(app.scheduler.wait_idle(Duration::from_secs(10)));
        select(&app, pane, &["a.png"]);
        skwir_core::scheduler::mark_window_thread(&app.scheduler);
        let titles = || -> Vec<String> {
            let Outcome::Value(answer) = app.dispatch(&Invocation::new("open_with.menu")).unwrap()
            else {
                panic!("the items are a value")
            };
            answer["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| english(&item["title"]))
                .collect()
        };
        let seen = cache.menu.load(Ordering::Acquire);
        assert_eq!(titles(), ["Open"], "nothing known yet: Open stays");
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while cache.menu.load(Ordering::Acquire) == seen {
            assert!(
                std::time::Instant::now() < deadline,
                "the system never asked"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(titles(), ["Open With Viewer"], "filled in from memory");
    }

    /// The preview's More keeps its shape as the system answers: its Open
    /// With stands from the start, the chooser answered by a source of its
    /// own whatever is known, and what the system answers later retitles
    /// Open externally in place and adds rows inside Open With, never a
    /// row of More's own level, which would move the rows under the
    /// pointer (`docs/invariants/shell.md`).
    #[test]
    fn mores_rows_stay_where_they_are_as_the_system_answers() {
        use skwir_platform::apps::{Handler, Handlers};
        fn ask(mime: &str) -> Handlers {
            let handler = |path: &str| Handler {
                path: path.into(),
                ..Handler::default()
            };
            match mime {
                "image/png" => Handlers {
                    apps: vec![handler("/apps/viewer"), handler("/apps/editor")],
                    default: Some(handler("/apps/viewer")),
                },
                _ => Handlers::default(),
            }
        }
        let application = |id: &str, name: &str| Application {
            id: id.into(),
            name: name.into(),
            generic_name: None,
            icon: None,
            exec: String::new(),
            terminal: false,
            working_dir: None,
            mime_types: Vec::new(),
            shown: true,
            source: format!("/apps/{id}").into(),
            package: false,
            addresses: false,
        };
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.png"), b"").unwrap();
        let cache = cached(tmp.path());
        *cache.last.lock() = Some((
            cache.stamp(),
            Arc::new(Catalog::from_system(
                vec![
                    application("viewer", "Viewer"),
                    application("editor", "Editor"),
                ],
                ask,
            )),
        ));
        let plugin = OpenWithPlugin {
            catalog: Arc::clone(&cache),
        };
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(plugin), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        select(&app, pane, &["a.png"]);
        let shown = {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            let id = p.selection.iter().next().unwrap();
            let file = p.entry(id).unwrap().file();
            serde_json::json!([{ "id": file, "path": p.path_of(id).unwrap() }])
        };
        skwir_core::scheduler::mark_window_thread(&app.scheduler);
        // More as the window makes it (`Shell::preview_entry_items`): its
        // own rows, and each preview source asked with the file shown, its
        // answer in place of what it replaces; a submenu's row stands at
        // its first item's order. Its rows, and Open With's.
        let more = || -> (Vec<String>, Vec<String>) {
            let own = |title: &'static str, order, name: &str| {
                MenuItem::new(
                    "preview",
                    Words::as_written(title),
                    "",
                    order,
                    Invocation::new(name),
                )
            };
            let mut items = vec![
                own("Open externally", 0, "ui.preview_open_external"),
                own("Copy path", 100, "ui.preview_copy_path"),
            ];
            let sources = app.registry.menu_sources.all();
            for source in sources.iter().filter(|source| source.menu == "preview") {
                let command = source
                    .command
                    .clone()
                    .with("entries", &shown)
                    .with("pane", pane);
                let Outcome::Value(answer) = app.dispatch(&command).unwrap() else {
                    panic!("the items are a value")
                };
                let answer: Vec<MenuItem> =
                    serde_json::from_value(answer["items"].clone()).unwrap();
                if !answer.is_empty() {
                    items.retain(|item| !source.replaces.contains(&item.command));
                    items.extend(answer);
                }
            }
            items.sort_by_key(|item| item.order);
            let mut rows = Vec::new();
            let mut open_with = Vec::new();
            for item in &items {
                match &item.submenu {
                    Some(submenu) => {
                        let row = format!("{} ›", submenu.title.english());
                        if !rows.contains(&row) {
                            rows.push(row);
                        }
                        open_with.push(item.title.english());
                    }
                    None => rows.push(item.title.english()),
                }
            }
            (rows, open_with)
        };
        // Nothing asked of the system yet: what More shows meanwhile.
        let blocked = block_workers(&app);
        let seen = cache.menu.load(Ordering::Acquire);
        let (rows, open_with) = more();
        assert_eq!(rows, ["Open externally", "Open With ›", "Copy path"]);
        assert_eq!(open_with, ["Other Application…"]);
        drop(blocked);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while cache.menu.load(Ordering::Acquire) == seen {
            assert!(
                std::time::Instant::now() < deadline,
                "the system never asked"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let (rows, open_with) = more();
        assert_eq!(
            rows,
            ["Open With Viewer", "Open With ›", "Copy path"],
            "Open externally retitled in place, no row moved"
        );
        assert_eq!(open_with, ["Editor", "Other Application…"]);
    }

    // The free desktops' files (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn the_menu_names_the_default_application_of_the_selection() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let photo = "it's a “photo” .png";
        for name in [photo, "b.png", "notes.txt", "no-type-9q"] {
            std::fs::write(root.join(name), b"").unwrap();
        }
        fake_catalog(tmp.path(), std::path::Path::new("record"));
        let cache = cached(tmp.path());
        let plugin = OpenWithPlugin {
            catalog: Arc::clone(&cache),
        };
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(plugin), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        // Registering read the catalog on a worker.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while cache.remembered().is_none() {
            assert!(std::time::Instant::now() < deadline, "never read");
            std::thread::sleep(Duration::from_millis(5));
        }
        let items = |names: &[&str]| {
            select(&app, pane, names);
            let Outcome::Value(answer) = app.dispatch(&Invocation::new("open_with.menu")).unwrap()
            else {
                panic!("the items are a value")
            };
            answer["items"].as_array().unwrap().clone()
        };
        let photos = items(&[photo, "b.png"]);
        let titles: Vec<String> = photos.iter().map(|item| english(&item["title"])).collect();
        assert_eq!(
            titles,
            ["Open With Viewer", "Editor", "Hex"],
            "the default first, the others in Open With"
        );
        for other in &photos[1..] {
            assert_eq!(other["submenu"]["id"], &*open_with_submenu().id);
            assert_eq!(other["command"]["name"], "open_with");
        }
        let args = &photos[0]["command"]["args"];
        assert_eq!(photos[0]["command"]["name"], "open_with");
        assert_eq!(args["app"], "viewer.desktop");
        assert_eq!(args["pane"], serde_json::to_value(pane).unwrap());
        let text = items(&["notes.txt"]);
        assert_eq!(
            english(&text[0]["title"]),
            "Open With Editor",
            "no default named: the first application that declares the type"
        );
        let mixed = items(&[photo, "notes.txt"]);
        assert_eq!(
            english(&mixed[0]["title"]),
            "Open",
            "no default shared: Open stays, said again"
        );
        assert!(
            mixed[1..]
                .iter()
                .all(|item| item["submenu"]["id"] == *open_with_submenu().id),
            "what opens both, in Open With"
        );
        assert!(items(&[photo, "no-type-9q"]).is_empty(), "a type not known");
        assert!(items(&["sub"]).is_empty(), "a folder opens here");
        // The preview's: the file it shows, as the pane lists it, whatever
        // is selected; each item names it, its chooser asked apart.
        let shown = |name: &str| {
            select(&app, pane, &[name]);
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            let id = p.selection.iter().next().unwrap();
            let file = p.entry(id).unwrap().file();
            let path = p.path_of(id).unwrap();
            serde_json::json!([{ "id": file, "path": path }])
        };
        let photo_shown = shown(photo);
        select(&app, pane, &["notes.txt"]);
        let asking = |entries: &serde_json::Value, chooser: bool| {
            let Outcome::Value(answer) = app
                .dispatch(&Invocation::with_args(
                    "open_with.menu",
                    &serde_json::json!({ "pane": pane, "entries": entries, "chooser": chooser }),
                ))
                .unwrap()
            else {
                panic!("the items are a value")
            };
            answer["items"].as_array().unwrap().clone()
        };
        let preview = |entries: &serde_json::Value| asking(entries, false);
        let chooser = |entries: &serde_json::Value| asking(entries, true);
        let answer = preview(&photo_shown);
        let titles: Vec<String> = answer.iter().map(|item| english(&item["title"])).collect();
        assert_eq!(
            titles,
            ["Open With Viewer", "Editor", "Hex"],
            "the photo's, not the text selected"
        );
        assert!(answer.iter().all(|item| item["menu"] == "preview"));
        assert_eq!(answer[0]["command"]["args"]["entries"], photo_shown);
        assert_eq!(answer[1]["command"]["args"]["entries"], photo_shown);
        let [other] = chooser(&photo_shown).try_into().unwrap();
        assert_eq!(english(&other["title"]), "Other Application…");
        assert_eq!(other["menu"], "preview");
        assert_eq!(other["submenu"]["id"], &*open_with_submenu().id);
        assert_eq!(
            other["command"]["args"]["source"]["args"]["entries"],
            photo_shown
        );
        assert_eq!(
            chooser(&shown("no-type-9q")).len(),
            1,
            "the chooser asks nothing of a file's type"
        );
        assert!(
            preview(&shown("sub")).is_empty() && chooser(&shown("sub")).is_empty(),
            "a folder: the window's Open externally stays"
        );
        let unlisted = serde_json::json!([{ "path": root.join("b.png") }]);
        assert!(
            preview(&unlisted).is_empty() && chooser(&unlisted).is_empty(),
            "named by its path alone: nothing read to type it"
        );
    }

    /// A program that writes its arguments, one a line, to `out`.
    // Shell scripts stand in for the programs (ADR-035).
    #[cfg(unix)]
    fn recorder(dir: &std::path::Path, out: &std::path::Path) -> PathBuf {
        let record = dir.join("record");
        std::fs::write(
            &record,
            format!(
                "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}.tmp' && mv '{0}.tmp' '{0}'\n",
                out.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&record, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        record
    }

    /// A catalog of Skwir's own viewer, which takes any stream of bytes,
    /// and an editor of plain text, each recording what it is given in
    /// `out` (issue #29).
    #[cfg(target_os = "linux")]
    fn programs_catalog(dir: &std::path::Path, out: &std::path::Path) -> Cached {
        let record = recorder(dir, out);
        let apps = dir.join("applications");
        std::fs::create_dir_all(&apps).unwrap();
        for (id, name, types) in [
            (
                skwir_platform::apps::own_viewer_id(),
                "skwir view",
                "application/octet-stream;",
            ),
            ("editor.desktop".to_owned(), "Editor", "text/plain;"),
        ] {
            std::fs::write(
                apps.join(id),
                format!(
                    "[Desktop Entry]\nType=Application\nName={name}\nExec={} %F\nMimeType={types}\n",
                    record.display()
                ),
            )
            .unwrap();
        }
        std::fs::write(dir.join("mimeapps.list"), "").unwrap();
        cached(dir)
    }

    /// A file that is a program by its bytes, as far as they are read: an
    /// ELF executable's header, which the system would refuse to start.
    #[cfg(target_os = "linux")]
    fn an_elf(path: &std::path::Path, mode: u32) {
        let mut head = vec![0u8; 64];
        head[..4].copy_from_slice(b"\x7fELF");
        head[4] = 2;
        head[5] = 1;
        head[6] = 1;
        head[16] = 2;
        head[18] = 62;
        std::fs::write(path, head).unwrap();
        std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(mode)).unwrap();
    }

    /// A script that leaves `ran` in its folder once it runs.
    #[cfg(target_os = "linux")]
    fn a_script(path: &std::path::Path) {
        std::fs::write(path, "#!/bin/sh\ntouch ran\n").unwrap();
        std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
    }

    /// Wait until `path` is there.
    #[cfg(target_os = "linux")]
    fn appears(path: &std::path::Path) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !path.exists() {
            assert!(
                std::time::Instant::now() < deadline,
                "{} never came",
                path.display()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// An app with the plugin on [`programs_catalog`], showing `root`.
    #[cfg(target_os = "linux")]
    fn programs_app(
        tmp: &std::path::Path,
        root: &std::path::Path,
        out: &std::path::Path,
    ) -> (Arc<App>, PaneId) {
        let plugin = OpenWithPlugin {
            catalog: programs_catalog(tmp, out),
        };
        let app = App::new(AppConfig::ephemeral(tmp)).unwrap();
        app.plugins.add(Arc::new(plugin), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        (app, pane)
    }

    /// Issue #29: a program nothing opens went to Skwir's own viewer, which
    /// showed nothing. Opened now, it is said a program, with buttons that
    /// run it, or said not runnable where its mode says so; the viewer
    /// starts for neither.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_nothing_opens_is_said_with_what_runs_it() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let program = root.join("just go");
        an_elf(&program, 0o755);
        let out = tmp.path().join("out");
        let (app, pane) = programs_app(tmp.path(), &root, &out);
        select(&app, pane, &["just go"]);
        app.dispatch(&Invocation::new("open")).unwrap();
        let said = next_notification(&app);
        assert_eq!(said.text.english(), "“just go” is a program");
        let buttons: Vec<(String, &str, serde_json::Value)> = said
            .actions
            .iter()
            .map(|a| {
                (
                    a.label.english(),
                    &*a.command.name,
                    a.command.args["path"].clone(),
                )
            })
            .collect();
        let path = serde_json::json!(program.display().to_string());
        assert_eq!(
            buttons,
            [
                ("Run".to_owned(), "open_with.run", path.clone()),
                (
                    "Run in Terminal".to_owned(),
                    "open_with.run_in_terminal",
                    path
                ),
            ]
        );
        std::fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o644),
        )
        .unwrap();
        app.dispatch(&Invocation::new("open")).unwrap();
        let said = next_notification(&app);
        assert_eq!(
            said.text.english(),
            "“just go” is a program, but its file is not marked as one you may run"
        );
        assert!(said.actions.is_empty());
        assert!(!out.exists(), "never shown in Skwir's viewer");
    }

    /// Opening a script opens it where its kind of file opens (Open it, the
    /// default), runs it (Run it), or asks (Ask each time), whose buttons
    /// run it or open it in its editor.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_opened_is_opened_run_or_asked_about_as_chosen() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let script = root.join("it's go.sh");
        a_script(&script);
        let out = tmp.path().join("out");
        let (app, pane) = programs_app(tmp.path(), &root, &out);
        select(&app, pane, &["it's go.sh"]);
        // Open it: in the editor, never run.
        app.dispatch(&Invocation::new("open")).unwrap();
        assert_eq!(recorded(&out), [script.display().to_string()]);
        assert!(!root.join("ran").exists());
        std::fs::remove_file(&out).unwrap();
        // Run it.
        app.settings
            .set(PROGRAMS_KEY, toml::Value::String("run".into()));
        app.dispatch(&Invocation::new("open")).unwrap();
        appears(&root.join("ran"));
        std::fs::remove_file(root.join("ran")).unwrap();
        // Ask each time: a question that stays, with Run, Run in Terminal
        // and the editor.
        app.settings
            .set(PROGRAMS_KEY, toml::Value::String("ask".into()));
        app.dispatch(&Invocation::new("open")).unwrap();
        let asked = next_notification(&app);
        assert!(asked.stays);
        assert_eq!(asked.text.english(), "Run “it's go.sh”?");
        let labels: Vec<String> = asked.actions.iter().map(|a| a.label.english()).collect();
        assert_eq!(labels, ["Run", "Run in Terminal", "Open in Editor"]);
        assert!(!root.join("ran").exists(), "asked, nothing ran");
        app.dispatch(&asked.actions[2].command).unwrap();
        assert_eq!(recorded(&out), [script.display().to_string()]);
        app.dispatch(&asked.actions[0].command).unwrap();
        appears(&root.join("ran"));
        assert!(!tmp.path().join("ran").exists(), "run in its folder");
    }

    /// A link is a program by its own name too (ADR-159, amended
    /// 2026-12-04): `notes.txt`, a link to a script, opens as a text under
    /// Run it, and Run by its path refuses it.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_link_named_as_a_document_opens_as_one() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(root.join(".data")).unwrap();
        a_script(&root.join(".data").join("notes.sh"));
        let link = root.join("notes.txt");
        std::os::unix::fs::symlink(".data/notes.sh", &link).unwrap();
        let out = tmp.path().join("out");
        let (app, pane) = programs_app(tmp.path(), &root, &out);
        app.settings
            .set(PROGRAMS_KEY, toml::Value::String("run".into()));
        select(&app, pane, &["notes.txt"]);
        app.dispatch(&Invocation::new("open")).unwrap();
        assert_eq!(recorded(&out), [link.display().to_string()]);
        let refused = app
            .dispatch(&Invocation::new("open_with.run").with("path", PathArg::from(link.as_path())))
            .unwrap_err();
        assert_eq!(
            Words::of_error(refused).english(),
            "“notes.txt” is no program you may run"
        );
        select(&app, pane, &["notes.txt"]);
        assert!(app.dispatch(&Invocation::new("open_with.run")).is_err());
        assert!(!root.join("ran").exists(), "nothing ran");
        assert!(!root.join(".data").join("ran").exists(), "nothing ran");
    }

    /// The setting counts one program opened alone, whose name says it may
    /// be one (ADR-159, amended 2026-12-04): a script named as a text opens
    /// in the editor, and Enter on two scripts opens both there, whatever
    /// the user chose. None runs, nothing is asked.
    #[cfg(target_os = "linux")]
    #[test]
    fn only_one_program_named_as_one_opens_as_chosen() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        // A program by its bytes and its mode, a text by its name.
        let notes = root.join("notes.txt");
        a_script(&notes);
        let (first, second) = (root.join("first.sh"), root.join("second.sh"));
        a_script(&first);
        a_script(&second);
        let out = tmp.path().join("out");
        let (app, pane) = programs_app(tmp.path(), &root, &out);
        for choice in ["run", "ask"] {
            app.settings
                .set(PROGRAMS_KEY, toml::Value::String(choice.into()));
            select(&app, pane, &["notes.txt"]);
            app.dispatch(&Invocation::new("open")).unwrap();
            assert_eq!(recorded(&out), [notes.display().to_string()], "{choice}");
            std::fs::remove_file(&out).unwrap();
            select(&app, pane, &["first.sh", "second.sh"]);
            app.dispatch(&Invocation::new("open")).unwrap();
            assert_eq!(
                recorded(&out),
                [first.display().to_string(), second.display().to_string()],
                "{choice}"
            );
            std::fs::remove_file(&out).unwrap();
        }
        assert!(app.take_notifications().is_empty(), "nothing was asked");
        assert!(!root.join("ran").exists(), "nothing ran");
    }

    /// Run names a program by its path (a notice's button): one the user
    /// may run whose name says it may be one, as the menu's Run asks it,
    /// never a picture marked executable, nor a script named as a text,
    /// nor one they may not run.
    #[cfg(target_os = "linux")]
    #[test]
    fn run_by_path_runs_only_a_program_the_user_may_run() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let photo = root.join("photo.png");
        std::fs::write(&photo, b"\x89PNG\r\n\x1a\n").unwrap();
        std::fs::set_permissions(&photo, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        // A script whose name says nothing, and one whose name says text.
        let script = root.join("backup");
        a_script(&script);
        let notes = root.join("notes.txt");
        a_script(&notes);
        let out = tmp.path().join("out");
        let (app, _) = programs_app(tmp.path(), &root, &out);
        let run = |path: &std::path::Path| {
            app.dispatch(&Invocation::new("open_with.run").with("path", PathArg::from(path)))
        };
        let refused = run(&photo).unwrap_err();
        assert_eq!(
            Words::of_error(refused).english(),
            "“photo.png” is no program you may run"
        );
        assert_eq!(
            Words::of_error(run(&notes).unwrap_err()).english(),
            "“notes.txt” is no program you may run"
        );
        run(&script).unwrap();
        appears(&root.join("ran"));
        std::fs::remove_file(root.join("ran")).unwrap();
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o644))
            .unwrap();
        assert!(run(&script).is_err());
        assert!(run(&root.join("missing")).is_err());
        assert!(!root.join("ran").exists());
    }

    /// The lines `out` holds once a program wrote it, sorted.
    #[cfg(unix)]
    fn recorded(out: &std::path::Path) -> Vec<String> {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !out.exists() {
            assert!(std::time::Instant::now() < deadline, "never launched");
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut got: Vec<String> = std::fs::read_to_string(out)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        got.sort();
        got
    }

    #[cfg(unix)]
    #[test]
    fn open_starts_the_default_application_the_menu_names() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let names = ["a b.png", "it's.png"];
        for name in names {
            std::fs::write(root.join(name), b"").unwrap();
        }
        let out = tmp.path().join("out");
        let record = recorder(tmp.path(), &out);
        let plugin = OpenWithPlugin {
            catalog: {
                fake_catalog(tmp.path(), &record);
                cached(tmp.path())
            },
        };
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(plugin), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        select(&app, pane, &names);
        app.dispatch(&Invocation::new("open")).unwrap();
        let want: Vec<String> = names
            .iter()
            .map(|n| root.join(n).display().to_string())
            .collect();
        assert_eq!(
            recorded(&out),
            want,
            "the catalog's default, once with every file of its type, not xdg-open"
        );
    }

    #[cfg(unix)]
    #[test]
    fn explicit_open_with_reads_and_types_its_targets_after_window_dispatch() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("out");
        let record = recorder(tmp.path(), &out);
        fake_catalog(tmp.path(), &record);
        let mut config = AppConfig::ephemeral(tmp.path());
        config.workers = 2;
        let app = App::new(config).unwrap();
        app.plugins.add(
            Arc::new(OpenWithPlugin {
                catalog: cached(tmp.path()),
            }),
            &app,
        );
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(tmp.path()))
            .unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        let blocked = block_workers(&app);
        skwir_core::scheduler::mark_window_thread(&app.scheduler);
        let target = tmp.path().join("created after dispatch.png");
        app.dispatch(&Invocation::with_args(
            "open_with",
            &serde_json::json!({
                "app": "viewer.desktop", "set_default": true, "entries": [target],
            }),
        ))
        .unwrap();
        std::fs::write(&target, b"").unwrap();
        drop(blocked);
        assert_eq!(recorded(&out), [target.display().to_string()]);
        assert!(app.scheduler.wait_idle(Duration::from_secs(10)));
        assert_eq!(
            next_notification(&app).text.english(),
            "Viewer now opens PNG image files"
        );
    }

    #[cfg(unix)]
    #[test]
    fn open_with_launches_the_application_on_the_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let names = ["a b.png", "it's.png"];
        for name in names {
            std::fs::write(root.join(name), b"").unwrap();
        }
        let out = tmp.path().join("out");
        let record = recorder(tmp.path(), &out);
        let plugin = OpenWithPlugin {
            catalog: {
                fake_catalog(tmp.path(), &record);
                cached(tmp.path())
            },
        };
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(plugin), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        select(&app, pane, &names);
        app.dispatch(&Invocation::with_args(
            "open_with",
            &serde_json::json!({ "app": "viewer.desktop", "set_default": true }),
        ))
        .unwrap();
        let want: Vec<String> = names
            .iter()
            .map(|n| root.join(n).display().to_string())
            .collect();
        assert_eq!(recorded(&out), want, "one run with every file, as %F says");
        assert_eq!(
            next_notification(&app).text.english(),
            "Viewer now opens PNG image files",
            "and it is their default from now on"
        );
    }

    /// The next notification, waiting for a worker to send it.
    fn next_notification(app: &App) -> skwir_core::app::Notification {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(n) = app.take_notifications().into_iter().next() {
                return n;
            }
            assert!(std::time::Instant::now() < deadline, "nothing was said");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    // The free desktops' files (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_chosen_default_is_written_said_and_undone_then_redone() {
        let tmp = tempfile::tempdir().unwrap();
        fake_catalog(tmp.path(), std::path::Path::new("record"));
        let list = tmp.path().join("mimeapps.list");
        std::fs::write(
            &list,
            "# kept\n[Default Applications]\nimage/png=viewer.desktop\ntext/plain=editor.desktop\n",
        )
        .unwrap();
        let before = std::fs::read_to_string(&list).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let plugin = OpenWithPlugin {
            catalog: cached(tmp.path()),
        };
        app.plugins.add(Arc::new(plugin), &app);
        app.dispatch(&Invocation::with_args(
            "open_with.set_default",
            &serde_json::json!({ "mime": "image/png", "app": "editor.desktop" }),
        ))
        .unwrap();
        let said = next_notification(&app);
        assert_eq!(said.text.english(), "Editor now opens PNG image files");
        let undo = said.actions.into_iter().next().expect("Undo");
        assert_eq!(undo.label.english(), "Undo");
        let written = std::fs::read_to_string(&list).unwrap();
        assert!(written.starts_with(
            "# kept\n[Default Applications]\nimage/png=editor.desktop;\ntext/plain=editor.desktop\n"
        ));
        assert!(written.contains("[Added Associations]\nimage/png=editor.desktop;\n"));

        app.dispatch(&undo.command).unwrap();
        let said = next_notification(&app);
        assert_eq!(said.text.english(), "Viewer now opens PNG image files");
        let redo = said.actions.into_iter().next().expect("Redo");
        assert_eq!(redo.label.english(), "Redo");
        assert_eq!(
            std::fs::read_to_string(&list).unwrap(),
            before.clone() + "\n[Added Associations]\n",
            "the lines as they were; an emptied group stays"
        );

        app.dispatch(&redo.command).unwrap();
        let said = next_notification(&app);
        assert_eq!(said.text.english(), "Editor now opens PNG image files");
        assert_eq!(
            said.actions
                .into_iter()
                .next()
                .expect("Undo again")
                .label
                .english(),
            "Undo"
        );
    }

    /// Properties' Opens with: the application a file's type opens with,
    /// a picker of choices that change it, and a new answer once changed.
    // The free desktops' files (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn properties_take_the_type_the_window_settled() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        // Named as a picture, read as text: the type given is the one used.
        let notes = root.join("l'été.png");
        std::fs::write(&notes, b"plain words, no picture").unwrap();
        fake_catalog(tmp.path(), std::path::Path::new("record"));
        let cache = cached(tmp.path());
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(
            Arc::new(OpenWithPlugin {
                catalog: Arc::clone(&cache),
            }),
            &app,
        );
        let source = app.registry.property_sources.all();
        assert!(source[0].typed, "asked with the type settled");
        let Outcome::Value(answer) = app
            .dispatch(
                &source[0]
                    .command
                    .clone()
                    .with(
                        "entries",
                        serde_json::json!([skwir_core::op::EntryRef::from_path(&notes).unwrap()]),
                    )
                    .with("mime", serde_json::json!("text/plain")),
            )
            .unwrap()
        else {
            panic!("rows are a value")
        };
        assert_eq!(answer["rows"][0]["value"], "Editor");
        assert_eq!(
            english(&answer["rows"][0]["actions"][0]["command"]["args"]["title"]),
            "Open plain text document files with"
        );
    }

    #[test]
    fn properties_say_what_a_file_opens_with_and_change_it() {
        // Wine's registry names few types, `image/png` not, and what runs
        // the tests carries no names of the database's beside it, as a
        // package does not: there the type is said by its extension. A
        // real Windows says it in its registry's words ("PNG File").
        let png = if skwir_core::system::under_wine("a name for image/png") {
            "PNG".to_owned()
        } else if cfg!(windows) {
            mime::Mime("image/png".into())
                .description()
                .unwrap_or_else(|| "PNG".into())
        } else {
            "PNG image".to_owned()
        };
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let photo = root.join("it's a “photo” .png");
        std::fs::write(&photo, b"").unwrap();
        fake_catalog(tmp.path(), std::path::Path::new("record"));
        let cache = cached(tmp.path());
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(
            Arc::new(OpenWithPlugin {
                catalog: Arc::clone(&cache),
            }),
            &app,
        );
        let source = app.registry.property_sources.all();
        assert_eq!(source.len(), 1);
        let ask = |path: &std::path::Path| {
            let Outcome::Value(answer) = app
                .dispatch(&source[0].command.clone().with(
                    "entries",
                    serde_json::json!([skwir_core::op::EntryRef::from_path(path).unwrap()]),
                ))
                .unwrap()
            else {
                panic!("rows are a value")
            };
            answer["rows"].clone()
        };
        let rows = ask(&photo);
        assert_eq!(rows[0]["group"], "General");
        let row: Property = serde_json::from_value(rows[0].clone()).unwrap();
        assert_eq!(row.label.english(), "Opens with", "carried as words");
        assert_eq!(rows[0]["value"], "Viewer");
        let change = &rows[0]["actions"][0]["command"];
        assert_eq!(change["name"], "ui.choose");
        assert_eq!(
            english(&change["args"]["title"]),
            format!("Open {png} files with")
        );
        let source_args = &change["args"]["source"];
        let Outcome::Value(choices) = app
            .dispatch(&Invocation::with_args(
                source_args["name"].as_str().unwrap(),
                &source_args["args"],
            ))
            .unwrap()
        else {
            panic!("choices are a value")
        };
        let editor = choices["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| english(&c["title"]) == "Editor")
            .unwrap();
        assert_eq!(english(&choices["choices"][0]["detail"]), "Now");
        assert_eq!(editor["command"]["name"], "open_with.set_default");
        assert!(choices.get("option").is_none(), "choosing is the change");
        let before = source[0]
            .revision
            .load(std::sync::atomic::Ordering::Acquire);
        app.dispatch(&serde_json::from_value(editor["command"].clone()).unwrap())
            .unwrap();
        assert_eq!(
            next_notification(&app).text.english(),
            format!("Editor now opens {png} files")
        );
        assert!(
            source[0]
                .revision
                .load(std::sync::atomic::Ordering::Acquire)
                > before,
            "Properties asks again"
        );
        assert_eq!(ask(&photo)[0]["value"], "Editor");
        // A folder opens in skwir: nothing to say.
        assert_eq!(ask(&root), serde_json::json!([]));
    }

    #[test]
    fn only_the_users_lists_are_rewritten() {
        let tmp = tempfile::tempdir().unwrap();
        fake_catalog(tmp.path(), std::path::Path::new("record"));
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let plugin = OpenWithPlugin {
            catalog: cached(tmp.path()),
        };
        app.plugins.add(Arc::new(plugin), &app);
        let elsewhere = tmp.path().join("notes");
        std::fs::write(&elsewhere, "mine\n").unwrap();
        assert!(
            app.dispatch(&Invocation::with_args(
                "open_with.edit_associations",
                &serde_json::json!({
                    "file": PathArg(elsewhere.clone()),
                    "mime": "image/png",
                    "default": "viewer.desktop;",
                }),
            ))
            .is_err()
        );
        assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), "mine\n");
    }

    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_type_is_named_as_a_sentence_names_it() {
        let said = |mime: &str| open_files_with(mime).english();
        assert_eq!(said("inode/directory"), "Open folders with");
        assert_eq!(said("image/png"), "Open PNG image files with");
        assert_eq!(said("text/plain"), "Open plain text document files with");
        assert_eq!(
            said("application/x-no-such-type"),
            "Open files of this type with",
            "never by its id"
        );
    }

    /// A type the system names not is said by an extension its files are
    /// named by, as a file of it is, never by its id; with none, as files
    /// of this type.
    #[test]
    fn a_type_named_not_is_said_by_its_extension() {
        let said = |description: Option<&str>, extensions: &[&str]| {
            let extensions: Vec<String> = extensions.iter().map(|e| (*e).to_owned()).collect();
            open_files_said(files_said(description.map(str::to_owned), &extensions)).english()
        };
        assert_eq!(said(None, &["png", "apng"]), "Open PNG files with");
        assert_eq!(said(None, &[]), "Open files of this type with");
        assert_eq!(
            said(Some("PNG image"), &["png"]),
            "Open PNG image files with"
        );
        assert_eq!(
            said(Some("Plain text document"), &["txt"]),
            "Open plain text document files with"
        );
    }
}
