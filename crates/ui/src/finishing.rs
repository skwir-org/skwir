//! What runs outlives the window (ADR-115).
//!
//! Closing the last window stops nothing. The window goes at once, and the
//! program keeps what runs and what was said of it (`Work`): it takes the
//! executor's events in as the window did, tells the desktop, and shows
//! that it is still at work, its presence (an icon in the tray or the
//! notification area, else a notice that stays; on macOS its Dock icon). It
//! ends by itself once nothing keeps it (`keeps`). Meanwhile its panes
//! sleep (`App::suspend_panes`): nothing is listed or watched.
//!
//! The window opens again from the presence, a notice, the Dock, or a
//! later launch, which hands itself over (`skwir_platform::handover`) rather
//! than start a Skwir that knows nothing of what this one finishes. It
//! takes back what runs, `Earlier` and the stopped strip with it.
//!
//! The program takes later launches over for its whole life (ADR-122), not
//! only while it finishes: with windows up, a launch opens a window on what
//! it asks (or a tab, `settings::LAUNCH_OPENS_KEY`), as one program's.
//!
//! Quit asks while something is under way (`Shell::quit`): finish without
//! the window, or stop now. Asked from elsewhere with no window of the
//! user's own up, it is done at once (`quit_as_asked`). Logging out or shutting down is held off
//! meanwhile (`Work::tell`); on macOS the system asks first
//! (`may_quit`); a signal to end (Unix) stops what runs and quits, as Stop
//! and quit does.
//!
//! One loop takes the core's wakes for the program's life (`listen`): the
//! window's sync while one is up, this module's while none is. `Work` is
//! the program's for its life (`Finishing::work`): the window's shell
//! shares it and never moves it, so nothing it took can go with a window
//! that closed, nor with one that failed to open; a shell that has left
//! takes nothing more (`Shell::leave`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use std::collections::{HashMap, HashSet};

use gpui::{App, AppContext, Global, WindowHandle};
use parking_lot::Mutex;
use skwir_core::Location;
use skwir_core::op::{ExecEvent, PlanId};
use skwir_core::workspace::{PaneId, WindowId, WindowKind, WindowTabs};
use skwir_platform::chooser::Answer;
use skwir_platform::desktop::{Asked, Presence, Standing};
use skwir_platform::handover::{NotTaken, Opening, TakingOver, Viewed};

use skwir_core::words::Words;

use crate::activity::{Under, summary, words};
use crate::keymap;
use crate::shell::Shell;
use crate::work::{Told, Watched, Work};

/// How long the program waits, as it ends, for the desktop to be told the
/// last of what it was asked (the last notice).
const TOLD_WITHIN: Duration = Duration::from_secs(2);

/// The program's own state across its windows.
pub(crate) struct Finishing {
    app: Arc<skwir_core::App>,
    keymap: keymap::Keymap,
    started: Instant,
    /// The windows up, each the core's window it draws (ADR-122), in the
    /// order they opened: a window leaves the list the moment it leaves.
    windows: Vec<(WindowId, WindowHandle<Shell>)>,
    /// The core's active window as the program last brought it forward:
    /// one a command made active since is brought forward.
    raised: Option<WindowId>,
    /// The window each plan it ran was asked from: what the plan says
    /// goes there (its toast, what it made), else to the active window.
    plans: HashMap<PlanId, WindowId>,
    /// The program a restart starts again as this one ends (`ui.restart`,
    /// `restart_at_end`).
    restart: Option<std::path::PathBuf>,
    /// The window that started playing last, while it is up: one plays at
    /// a time, what another played paused (`claim_player`).
    pub(crate) player: Option<WindowId>,
    /// What one window carries to another of a pane moved there with its
    /// tab: taken by the window that shows it next (`Shell::sync_tabs`).
    pub(crate) carried: HashMap<PaneId, crate::shell::Carried>,
    /// When the windows were last recorded for the next start, and whether
    /// a record waits for a timer (`record_windows`).
    recording: Recording,
    /// What runs and what was said of it, for the program's life: the
    /// window's shell shares it while one is up.
    work: Rc<RefCell<Work>>,
    /// Asked to stop and quit: the window closing ends the program.
    stopping: bool,
    /// The program ends: the system asking again is told yes.
    quitting: bool,
    /// What takes later launches and other programs' requests over
    /// (`take_over`), for the program's life.
    takers: Takers,
    /// The windows of the core asleep: those that were as a dialog's
    /// window opened with none of the user's own up, and one kept as it
    /// left (`left`, the last of the user's own): they stay asleep until
    /// one is asked (`show`), as while no window is up.
    asleep: HashSet<WindowId>,
    /// What a window that closed held and no other has taken yet: the next
    /// `deliver` hands it on (`hand_on`).
    handed: Inbox,
    /// What scripts and agents asked of the window while none of the
    /// user's own was up (`take_asked_meanwhile`), oldest first: the next
    /// one up takes it before what is asked since.
    waiting: Vec<skwir_core::command::Invocation>,
    /// A signal asked the program to end.
    ending: Arc<AtomicBool>,
    /// The presence shown, while no window is up.
    shown: Option<Presence>,
    /// What windows were opened in this run.
    opened: Opened,
    /// A viewer's own program (ADR-151, 1): it shows its viewer's window
    /// alone, never the user's windows, whatever asks for them (its
    /// presence, a notice, the Dock).
    viewer: bool,
}

/// What windows were opened in a run: one was (one that cannot open
/// after is no reason to end), and whether one of the user's own was:
/// until then nothing is recorded for the next start, which a program
/// started for another program's dialog would otherwise replace with its
/// window asleep (ADR-141).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Opened {
    Never,
    /// Only windows that are not the user's own: answering other
    /// programs' dialogs (ADR-141), viewing files (ADR-151).
    Apart,
    Own,
}

impl Global for Finishing {}

/// What takes later launches and other programs' requests over, shared by
/// the worker that serves them (`take_over`) and the program: made before
/// the window system, where a skwir the bus started waits for what it is
/// asked (`wait_asked`), then kept by the program (`Finishing::takers`).
#[derive(Clone)]
pub(crate) struct Takers {
    /// Later launches taken over, while no window is up: set by a worker
    /// (`take_over` waits for the bus), kept only for the round it was
    /// asked in (`round`).
    taking: Arc<Mutex<Option<TakingOver>>>,
    /// Counts the times taking over started or stopped.
    round: Arc<AtomicU64>,
    /// This launch lost the race to take launches over, and was handed
    /// over to the one that won (`take_over`): set by its worker.
    handed_away: Arc<AtomicBool>,
    /// What follows the user's choice of who shows files for other
    /// programs (ADR-140), while launches are taken over: set by the
    /// worker that took them over, for its round, let go with them.
    following: Arc<Mutex<Option<skwir_platform::file_manager::Following>>>,
    /// Started by the session bus without a window (`--file-manager`,
    /// ADR-140; `--portal`, ADR-141): set, by a worker, once nothing is to
    /// come (asked nothing within `ASKED_WITHIN`, or skwir no longer the
    /// default for folders); the program then ends at the next wake unless
    /// a window opened or something was asked.
    windowless: Option<Arc<AtomicBool>>,
    /// Started without a window, its taking over is under way: still asking
    /// the bus, or passing what it was started for to the Skwir that holds
    /// launches (`answer_*_for_holder`), which lasts until each request it
    /// passed on is answered, the user choosing there. Meanwhile the program
    /// never ends, whatever its wait or a script asks: what it passes on
    /// would go with it (`passing`).
    passing: Arc<AtomicBool>,
    /// The launches handed over, for the next wake.
    openings: Openings,
    /// Other programs' dialogs handed in (ADR-141), for the wake after what
    /// is gone of their programs' folders is read (`Asking::read`): held
    /// here meanwhile, so that the program does not end without them.
    choosings: Arc<Mutex<Vec<crate::chooser::Asking>>>,
    /// The files later launches view (`skw`, ADR-151, 1), for the next
    /// wake.
    viewings: Arc<Mutex<Vec<Viewed>>>,
}

impl Takers {
    fn new(openings: Openings, windowless: bool) -> Self {
        Takers {
            taking: Arc::default(),
            round: Arc::default(),
            handed_away: Arc::default(),
            following: Arc::default(),
            windowless: windowless.then(Arc::default),
            passing: Arc::default(),
            openings,
            choosings: Arc::default(),
            viewings: Arc::default(),
        }
    }

    /// Whether a launch or a request waits, or one is on its way (a dialog
    /// whose program's folders are being read).
    fn asked(&self) -> bool {
        !self.openings.lock().is_empty()
            || !self.choosings.lock().is_empty()
            || !self.viewings.lock().is_empty()
    }

    /// Whether a program started without a window may end now that nothing
    /// is to come (`windowless`): set, and nothing passed on meanwhile
    /// (`passing`).
    fn over(&self) -> bool {
        !self.passing.load(Ordering::Acquire)
            && self
                .windowless
                .as_ref()
                .is_some_and(|over| over.load(Ordering::Acquire))
    }
}

/// A skwir the session bus started without a window (`windowless`, for a
/// dialog or to show files, ADR-140, ADR-141) takes launches and requests
/// over and waits for one before the window system starts: no display is
/// reached and no window's resources are made until it is asked, and one
/// asked nothing (the portal starting its back ends as the session comes
/// up) ends having touched none of them. What woke it waits for the
/// program (`start`, given the `Takers`); `None` where it ends here: asked
/// nothing within `ASKED_WITHIN` (`ended_unasked`), its request handed to
/// the skwir that holds launches and answered there, or Quit asked. It
/// never ends while it passes a request on (`Takers::passing`). On the
/// thread the window system will run on, before it does.
///
/// What scripts and agents ask of the window meanwhile starts nothing: it
/// waits for a window of the user's own, which only a request it takes
/// opens, and goes with the program if none comes (`sort_asked_meanwhile`:
/// Close window has none to close); Quit ends the program here, once
/// nothing is passed on, with the window system never started.
pub(crate) fn wait_asked(
    app: &Arc<skwir_core::App>,
    wakes: &flume::Receiver<()>,
    openings: Openings,
    windowless: Windowless,
) -> Option<Takers> {
    let takers = Takers::new(openings, true);
    // Its wait (`end_unless_asked`) starts once it holds launches; one that
    // finds another Skwir holding them passes its request on, the wait for
    // it the program's (`take_over`).
    take_over(app, &takers, None, Some(windowless));
    let mut held = Vec::new();
    let mut quit = false;
    // The program takes what was asked meanwhile, in its order.
    let goes_on = |held: Vec<skwir_core::command::Invocation>, quit: bool| {
        for request in held {
            app.request_front(request);
        }
        if quit {
            app.request_front(skwir_core::command::Invocation::new("ui.quit"));
        }
        Some(takers.clone())
    };
    loop {
        if wakes.recv().is_err() {
            return goes_on(held, quit);
        }
        while wakes.try_recv().is_ok() {}
        if takers.handed_away.load(Ordering::Acquire) {
            if under_way(app) {
                return goes_on(held, quit);
            }
            tracing::info!("another Skwir took this request over");
            return None;
        }
        let (quit_asked, waiting) = sort_asked_meanwhile(app.take_front_requests());
        held.extend(waiting);
        quit |= quit_asked;
        if takers.asked() {
            return goes_on(held, quit);
        }
        if (quit && !takers.passing.load(Ordering::Acquire)) || takers.over() {
            // Nothing taken from now on, unless one came just now.
            let taken_now = takers
                .taking
                .lock()
                .as_ref()
                .is_some_and(|taking| !taking.close_unless(|| takers.asked()));
            if taken_now {
                return goes_on(held, quit);
            }
            stop_taking_over(&takers);
            if takers.asked() {
                return goes_on(held, quit);
            }
            if quit {
                tracing::info!("started for another program, and asked to quit before anything");
            } else {
                tracing::info!("started for another program, and asked nothing");
            }
            // Ended with no window: not 0, for the bus (`ended_unasked`).
            ENDED_UNASKED.store(true, Ordering::Release);
            return None;
        }
    }
}

/// What this launch opens (`start`): `initial`, what it names, in the
/// active pane (none: the startup choice, `start_choice`), and `asked`,
/// what it was asked to open, should another Skwir of this instance prove
/// to hold later launches (`take_over`).
pub(crate) struct Launch {
    pub(crate) initial: Option<Location>,
    pub(crate) asked: Option<Opening>,
    /// What took launches and requests over while it waited for what it
    /// was asked, started by the session bus without a window
    /// (`wait_asked`): such a start always waited there first.
    pub(crate) takers: Option<Takers>,
    /// What a viewer's program was asked to view (`skwir view`, ADR-151):
    /// its window alone opens, the user's windows neither opened nor
    /// recorded, and nothing is taken over.
    pub(crate) view: Option<crate::viewer::Viewing>,
}

/// Why the session bus started the program without a window: a request
/// opens its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Windowless {
    /// To show files for another program (`--file-manager`, ADR-140, 5).
    FileManager,
    /// To answer another program's dialog (`--portal`, ADR-141, 3).
    Portal,
}

/// Set as a program started without a window ends asked nothing
/// (`ended_unasked`), until a window opens.
static ENDED_UNASKED: AtomicBool = AtomicBool::new(false);

/// Whether this program, started by the session bus without a window
/// (`--file-manager`), ended with none opened: the binary then ends with
/// a status that is not 0, which dbus-daemon would read as a program gone
/// to the background and wait for, the asking program with it (ADR-140,
/// 5). Read once the UI has returned.
pub fn ended_unasked() -> bool {
    ENDED_UNASKED.load(Ordering::Acquire)
}

/// How long a program the session bus started without a window waits for
/// the request it was started for (ADR-140, 5): the bus holds it until
/// the name is taken, so it comes within moments; past this, the program
/// ends.
const ASKED_WITHIN: std::time::Duration = std::time::Duration::from_secs(30);

/// Start the program's life: what it reads once for every window, its
/// state, the loop taking the core's wakes, what ends it, then the
/// windows (`show`): the active pane showing `initial`, else the startup
/// choice.
pub(crate) fn start(
    cx: &mut App,
    app: Arc<skwir_core::App>,
    keymap: keymap::Keymap,
    started: Instant,
    wakes: flume::Receiver<()>,
    openings: Openings,
    launch: Launch,
) {
    let Launch {
        initial,
        asked,
        takers,
        view,
    } = launch;
    // Waited without a window for what woke it (`wait_asked`): taking
    // over already, what it was asked queued for the next wake.
    let waited = takers.is_some();
    let takers = takers.unwrap_or_else(|| Takers::new(openings, false));
    // The program ends when nothing keeps it (`closed`), not with its last
    // window.
    cx.set_quit_mode(gpui::QuitMode::Explicit);
    let ending = Arc::new(AtomicBool::new(false));
    #[cfg(unix)]
    end_on_signals(&app, &ending);
    let work = Rc::new(RefCell::new(Work::new(&app)));
    let prepared = Arc::clone(&app);
    cx.set_global(Finishing {
        app,
        keymap,
        started,
        windows: Vec::new(),
        raised: None,
        plans: HashMap::new(),
        player: None,
        carried: HashMap::new(),
        recording: Recording::default(),
        work,
        stopping: false,
        quitting: false,
        restart: None,
        takers,
        asleep: HashSet::new(),
        handed: Inbox::default(),
        waiting: Vec::new(),
        ending,
        shown: None,
        opened: Opened::Never,
        viewer: view.is_some(),
    });
    // A viewer's program takes nothing over (ADR-151, 1) and reads only
    // what its window needs: its window, else the system's dialog first.
    if let Some(view) = view {
        prepare_viewer(&prepared);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                closed(cx);
            }
        })
        .detach();
        listen(cx, wakes);
        view_files(cx, view, None);
        return;
    }
    // Later launches of this Skwir (ADR-122) come here, for its life. Asked
    // first: a launch that started with this one finds this one's marker
    // sooner, and one that lost to it finds out before it shows anything
    // (`handed_away`).
    // A file the launch named, selected in its folder once shown (ADR-151,
    // 5).
    let select = asked
        .as_ref()
        .map(|asked| asked.select.clone())
        .unwrap_or_default();
    if !waited {
        let state = cx.global::<Finishing>();
        take_over(&state.app, &state.takers, asked, None);
    }
    prepare(&prepared, cx);
    // What the system's clipboard says of Skwir's files (another copy
    // made, Windows' delete-on-paste) is the program's, heard with a window
    // up or none.
    let work = Rc::clone(&cx.global::<Finishing>().work);
    crate::clipboard::follow(cx, &prepared, &work);
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            closed(cx);
        }
    })
    .detach();
    listen(cx, wakes);
    if waited {
        // What it was asked opens its window at once.
        cx.global::<Finishing>().app.wake();
    } else if !handed_away(cx)
        && let Some(pane) = show(cx, initial, None, false)
    {
        prepared.reveal_names(pane, select);
    }
}

/// Started without a window and holding launches: once `within`
/// (`ASKED_WITHIN`) has passed, the program ends at the next wake unless a
/// request came (`wait_asked`, `woken`). Started as `take_over`'s thread
/// ends, however it ends (`PassingOn`), unless the program waited for its
/// request as it passed it on.
fn end_unless_asked(
    over: Arc<AtomicBool>,
    within: std::time::Duration,
    wake: skwir_core::location::Waker,
) {
    let started = std::thread::Builder::new()
        .name("skwir-asked-within".into())
        .spawn(move || {
            std::thread::sleep(within);
            over.store(true, Ordering::Release);
            wake();
        });
    if let Err(error) = started {
        tracing::debug!("a program started without a window waits for good: {error}");
    }
}

/// This launch was handed over to another Skwir of this instance
/// (`take_over`), which opens what it was asked: it ends, as a launch that
/// found that Skwir at once would have, rather than stay a second program
/// (ADR-122). Whether it does.
fn handed_away(cx: &mut App) -> bool {
    let state = cx.global::<Finishing>();
    if !state.takers.handed_away.swap(false, Ordering::AcqRel) {
        return false;
    }
    if under_way(&state.app) {
        tracing::info!("another Skwir took this launch over, and this one is at work: it stays");
        return false;
    }
    tracing::info!("another Skwir took this launch over");
    quit(cx);
    true
}

/// What a viewer's program reads once (ADR-151, 1): the settings the window
/// declares and what it keeps, how code is colored (the tree-sitter
/// grammars installed, each language's as the user chose it, ADR-110), and
/// owner names for Properties of the file shown, those two on a worker.
/// Not what the file manager's own parts read (the themes and fonts
/// Settings lists, its rows of grammars, the members a killed program
/// extracted, which another Skwir may be showing).
fn prepare_viewer(app: &Arc<skwir_core::App>) {
    crate::settings::declare(app);
    skwir_platform::highlight::added::keep_in(app.cache.namespace("grammars"));
    skwir_platform::tree_sitter::keep_compiled_in(
        app.cache.namespace("wasmtime").folder("tree-sitter"),
    );
    crate::session::declare(app);
    let weak = app.weak();
    let wake = app.waker_handle();
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Normal,
        "viewer-reads",
        app.lifetime().child(),
        move || {
            if let Some(app) = weak.upgrade() {
                // The choices as they stand, then the grammars found: what
                // was colored by bat's meanwhile is colored again
                // (`grammars::generation`).
                skwir_platform::grammars::sync(
                    &skwir_platform::highlight::GrammarChoices::chosen(&app).sources(),
                );
                skwir_platform::grammars::find();
            }
            skwir_platform::users::load();
            wake();
        },
    );
}

/// A viewer's window on what `viewing` names (ADR-151): none given, the
/// system's dialog asks which first, several taken. Cancelled, or none it
/// can show, it ends (`not_viewed`). `handed` is the launch that handed it
/// over, waiting for the window; none in a viewer's own program.
fn view_files(cx: &mut App, viewing: crate::viewer::Viewing, handed: Option<Viewed>) {
    if handed.as_ref().is_some_and(Viewed::is_gone) {
        // Its launch went before the window could open.
        return;
    }
    if !viewing.files.is_empty() {
        open_viewer(cx, viewing, handed);
        return;
    }
    let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: None,
    });
    cx.spawn(async move |cx| {
        let files = match chosen.await {
            Ok(Ok(Some(files))) => files,
            Ok(Err(error)) => {
                tracing::warn!("the system's dialog did not open: {error:#}");
                Vec::new()
            }
            // Cancelled, or the dialog gone.
            Ok(Ok(None)) | Err(_) => Vec::new(),
        };
        cx.update(|cx| {
            // Its launch gone while the dialog asked: nothing opens.
            if handed.as_ref().is_some_and(Viewed::is_gone) {
                return;
            }
            if files.is_empty() {
                not_viewed(cx, handed.as_ref());
            } else {
                let viewing = crate::viewer::Viewing { files, ..viewing };
                open_viewer(cx, viewing, handed);
            }
        });
    })
    .detach();
}

/// Nothing to view (the dialog cancelled): a viewer's own program ends; a
/// launch that handed its files over is told its window closed.
fn not_viewed(cx: &mut App, handed: Option<&Viewed>) {
    match handed {
        Some(handed) => handed.close(),
        None => quit(cx),
    }
}

/// A viewer's window that could not open: a viewer's own program ends; a
/// launch that handed its files over is told nothing was shown, and views
/// them itself.
fn not_shown(cx: &mut App, handed: Option<&Viewed>) {
    match handed {
        Some(handed) => handed.not_shown(),
        None => quit(cx),
    }
}

/// Open a viewer's window on `viewing`'s files, the first shown (ADR-151,
/// 2): its pane on that file's folder, the file selected once listed.
fn open_viewer(cx: &mut App, viewing: crate::viewer::Viewing, handed: Option<Viewed>) {
    let app = Arc::clone(&cx.global::<Finishing>().app);
    let crate::viewer::Viewing {
        files,
        piped,
        token,
    } = viewing;
    let Some(first) = files.first() else {
        not_viewed(cx, handed.as_ref());
        return;
    };
    let (folder, name) = crate::viewer::place_of(first);
    // With none of the user's own windows up, the core's others stay
    // asleep (a viewer's own program's first, untouched; the user's, kept
    // as the last of them closed), as a dialog's window leaves them
    // (ADR-151, 1).
    {
        let state = cx.global_mut::<Finishing>();
        let up: HashSet<WindowId> = state.windows.iter().map(|(id, _)| *id).collect();
        let ws = app.workspace.read();
        let own_up = up
            .iter()
            .any(|id| ws.window(*id).is_some_and(WindowTabs::is_own));
        if !own_up {
            state.asleep.extend(
                ws.windows()
                    .iter()
                    .map(|w| w.id)
                    .filter(|id| !up.contains(id)),
            );
        }
    }
    let opened = app.open_viewer_window(Location::from_path(folder));
    let (id, pane) = match opened {
        Ok((id, _, pane)) => (id, pane),
        Err(error) => {
            tracing::error!("a viewer's window has no pane: {error:#}");
            not_shown(cx, handed.as_ref());
            return;
        }
    };
    if !open_window(cx, id, false, token, false, None) {
        not_shown(cx, handed.as_ref());
        return;
    }
    app.reveal_names(pane, name.into_iter().collect());
    let window = cx
        .global::<Finishing>()
        .windows
        .iter()
        .find(|(up, _)| *up == id)
        .map(|(_, handle)| *handle);
    if let Some(window) = window {
        let _ = window.update(cx, |shell, window, cx| {
            shell.view_files(files, piped, handed, cx);
            shell.viewer_focus(window, cx);
        });
    }
}

/// What the program reads once, whatever windows it opens: the settings the
/// window declares, the themes and fonts offered, owner names.
fn prepare(app: &Arc<skwir_core::App>, cx: &mut App) {
    crate::settings::declare(app);
    // A translation Automatic speaks before it is reviewed, said once: what
    // was told is a setting of the state file, declared just above.
    crate::drafted::tell(app);
    // The themes the user added to bat and the fonts installed, on a
    // worker: then a script or an agent can choose one before the
    // settings ever open.
    skwir_platform::highlight::added::keep_in(app.cache.namespace("grammars"));
    // The WebAssembly grammars the tree-sitter helper compiles, kept in the
    // cache rather than compiled at each start (ADR-110).
    skwir_platform::tree_sitter::keep_compiled_in(
        app.cache.namespace("wasmtime").folder("tree-sitter"),
    );
    crate::settings::list_code_themes(app);
    crate::settings::list_fonts(app, cx.text_system().clone());
    crate::session::declare(app);
    // Owner and group names for Properties: two small files, but a read can
    // block, so not here.
    let wake = app.waker_handle();
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Background,
        "user-names",
        app.lifetime().child(),
        {
            let cache = app.cache.root().to_owned();
            move || {
                skwir_platform::users::load();
                // Members a killed process extracted for its previews.
                crate::preview::sweep_members(&cache);
                wake();
            }
        },
    );
}

/// Show the program's windows, none being up: one for each of the core's
/// (those left, restored as they first come up or asleep since the last
/// closed), the active one last so that it has the focus; the active pane
/// showing `initial`; the tabs each shows opened. `token` brings the window
/// forward; `activity` opens Activity in it.
/// The active pane, when it was taken to `initial`.
///
/// None of the user's windows shown yet and nothing named, the startup
/// choice is made now (`start_choice`), whatever brings them up: the
/// program's start, a launch handed to a skwir the bus started for another
/// program, a notice clicked there. A window of the user's own is never
/// shown with nothing in its pane.
fn show(
    cx: &mut App,
    initial: Option<Location>,
    token: Option<String>,
    activity: bool,
) -> Option<PaneId> {
    let state = cx.global_mut::<Finishing>();
    if state.viewer {
        // A viewer's own program never becomes the file manager (ADR-151,
        // 1): the user's windows open in the Skwir a launch starts.
        tracing::debug!("a viewer's program shows no window of the user's");
        return None;
    }
    let app = Arc::clone(&state.app);
    let initial = match initial {
        None if state.opened != Opened::Own => start_choice(&app),
        initial => initial,
    };
    let state = cx.global_mut::<Finishing>();
    // What slept while dialogs' windows alone were up wakes now; those
    // that are up stay as they are.
    state.asleep.clear();
    let up: HashSet<WindowId> = state.windows.iter().map(|(id, _)| *id).collect();
    let (windows, active) = {
        let ws = app.workspace.read();
        let ids: Vec<WindowId> = ws
            .windows()
            .iter()
            .filter(|w| w.is_own() && !up.contains(&w.id))
            .map(|w| w.id)
            .collect();
        let active = ws.active_window_id();
        let active = if ids.contains(&active) {
            active
        } else {
            ids.last().copied().unwrap_or(active)
        };
        (ids, active)
    };
    // A folder asked for is shown alone, as the window last left was split.
    let split = initial.is_some();
    let mut order: Vec<WindowId> = windows.iter().copied().filter(|w| *w != active).collect();
    if windows.contains(&active) {
        order.push(active);
    }
    let mut any = false;
    for id in order {
        let mine = id == active;
        any |= open_window(
            cx,
            id,
            split && mine,
            token.clone().filter(|_| mine),
            activity && mine,
            None,
        );
    }
    if !any {
        // Still without one: the presence kept, the program ended if
        // nothing keeps it.
        if cx.global::<Finishing>().opened != Opened::Never {
            sync(cx);
        }
        return None;
    }
    // The tab left stays drawn until the tab shown is ready (`tabs.rs`),
    // each time windows come back: none being up, the panes slept
    // (`App::suspend_panes`, which lets go of it).
    app.hold_tabs(true);
    let mut shown = None;
    if let Some(location) = initial {
        // The split put back as the window was left (`Shell::open_split`)
        // was made while its first pane showed nothing yet: its pane
        // showing nothing shows the folder asked too.
        let (pane, empty) = {
            let ws = app.workspace.read();
            let tab = ws.window(active).map(WindowTabs::shown);
            let pane = tab.map_or_else(|| ws.active_id(), |tab| tab.active);
            let empty: Vec<PaneId> = tab.map_or_else(Vec::new, |tab| {
                tab.panes
                    .iter()
                    .copied()
                    .filter(|p| *p != pane && ws.pane(*p).is_some_and(|p| p.shown().is_none()))
                    .collect()
            });
            (pane, empty)
        };
        let (asked, failed) = show_asked(&app, pane, &empty, &location);
        shown = asked;
        if let Some(error) = failed {
            say_in_active(cx, Words::of_error(error));
        }
    }
    // Tabs restored, or asleep while no window was up, open the one each
    // window shows, now that the listings have a window to wake.
    if let Err(error) = app.resume_tabs() {
        say_in_active(cx, Words::of_error(error));
    }
    // Scripts and agents reach the windows from now on: what they ask
    // comes after what they start on.
    app.set_window_shown();
    cx.global_mut::<Finishing>().raised = Some(active);
    shown
}

/// Show `location`, the folder asked at start, in `pane` and then in the
/// panes of its split that show nothing (`empty`): the pane it shows in,
/// and what failed, once whatever the panes. The others are not asked
/// once the first could not show it: what it cannot open, none can.
fn show_asked(
    app: &skwir_core::App,
    pane: PaneId,
    empty: &[PaneId],
    location: &Location,
) -> (Option<PaneId>, Option<anyhow::Error>) {
    if let Err(error) = app.navigate(pane, location) {
        return (None, Some(error));
    }
    let mut failed = None;
    for other in empty {
        if let Err(error) = app.navigate(*other, location) {
            failed.get_or_insert(error);
        }
    }
    (Some(pane), failed)
}

/// What the user's windows first show where nothing is named (a launch
/// naming no folder): the windows left, restored in place of the
/// workspace's untouched one, where the startup preference comes back to
/// them, else the startup folder (`startup_location`).
fn start_choice(app: &skwir_core::App) -> Option<Location> {
    // A restart's windows first, whatever the preference (`ui.restart`).
    if let Some(saved) = skwir_core::tabs::restarted_windows(&app.settings)
        .or_else(|| skwir_core::tabs::last_windows(&app.settings))
        && app.restore_windows(&saved)
    {
        return None;
    }
    Some(startup_location(app))
}

/// The folder the startup preference opens (`core.startup`): the one
/// chosen, the last shown, else home.
fn startup_location(app: &skwir_core::App) -> Location {
    let home = skwir_core::os_path::home().unwrap_or_else(|| std::path::PathBuf::from("/"));
    let folder = skwir_core::settings::startup_folder(&app.settings, &home);
    Location::from_path(std::path::absolute(&folder).unwrap_or(folder))
}

/// Say `text` as an error in the status of the front window of the
/// user's own, never another program's dialog (ADR-141, 8).
fn say_in_active(cx: &mut App, text: Words) {
    // What it says may name a path, never traced: unsaid while no window
    // of the user's own is up.
    if let Some(window) = ordinary_handle(cx) {
        let _ = window.update(cx, |shell, _, cx| shell.set_status(text, true, cx));
    }
}

/// The core's windows in the order what names no window looks for one up
/// (`front_of`): the core's active window, then the others as they were
/// used, the one used last first (ADR-122).
fn by_use(app: &skwir_core::App) -> Vec<WindowId> {
    let ws = app.workspace.read();
    std::iter::once(ws.active_window_id())
        .chain(ws.windows_by_use())
        .collect()
}

/// What takes what names no window: of `windows`, the first up in
/// `by_use` (`by_use()`): the core's active window while it is up, else
/// the one used last, so that with another program's dialog in use the
/// user's own front window is the one they used last, not the one opened
/// last. The core's may not be up: it was just made and has yet to open,
/// or could not (`open_window`); none of `by_use` up, the one opened last.
fn front_of<'a, H>(windows: &'a [(WindowId, H)], by_use: &[WindowId]) -> Option<&'a (WindowId, H)> {
    by_use
        .iter()
        .find_map(|used| windows.iter().find(|(id, _)| id == used))
        .or(windows.last())
}

/// The window that takes what names no window (`front_of`).
pub(crate) fn active_handle(cx: &App) -> Option<WindowHandle<Shell>> {
    let state = cx.global::<Finishing>();
    front_of(&state.windows, &by_use(&state.app)).map(|(_, handle)| *handle)
}

/// How many windows are up.
pub(crate) fn window_count(cx: &App) -> usize {
    cx.try_global::<Finishing>()
        .map_or(0, |state| state.windows.len())
}

/// How many windows of the user's own are up: what "the last window"
/// counts (ADR-115, ADR-122), never those answering other programs'
/// dialogs (ADR-141).
pub(crate) fn own_window_count(cx: &App) -> usize {
    cx.try_global::<Finishing>()
        .map_or(0, |state| own_windows(state).len())
}

/// Window `id` of the core, made for the user while no window of theirs
/// is up, sleeps until one is asked, as the others (`show`).
pub(crate) fn sleeps(cx: &mut App, id: WindowId) {
    cx.global_mut::<Finishing>().asleep.insert(id);
}

/// The windows up other than `id`.
pub(crate) fn others(cx: &App, id: WindowId) -> Vec<WindowHandle<Shell>> {
    cx.global::<Finishing>()
        .windows
        .iter()
        .filter(|(other, _)| *other != id)
        .map(|(_, handle)| *handle)
        .collect()
}

/// The windows up other than `id` but viewers' (ADR-151): what Quit closes,
/// their launches waiting on them.
pub(crate) fn others_but_viewers(cx: &App, id: WindowId) -> Vec<WindowHandle<Shell>> {
    let state = cx.global::<Finishing>();
    let ws = state.app.workspace.read();
    state
        .windows
        .iter()
        .filter(|(other, _)| *other != id)
        .filter(|(other, _)| {
            ws.window(*other)
                .is_none_or(|w| w.kind() != WindowKind::Viewer)
        })
        .map(|(_, handle)| *handle)
        .collect()
}

/// Whether a viewer's window is up other than `id`: Quit leaves it, and the
/// program ends with it (ADR-151, 4).
pub(crate) fn viewers_besides(cx: &App, id: WindowId) -> bool {
    let state = cx.global::<Finishing>();
    let ws = state.app.workspace.read();
    state.windows.iter().any(|(other, _)| {
        *other != id
            && ws
                .window(*other)
                .is_some_and(|w| w.kind() == WindowKind::Viewer)
    })
}

/// Wake-up, not polling: the core signals, the window's shell applies what
/// it sent and gpui draws (or, with no window up, this module takes it
/// in). Applying is done here, not left to the draw that `notify` asks
/// for: a window the compositor is not showing (a workspace that is not
/// on screen) is never asked to draw, and what the core sent (a media
/// key's request, a track that ended) must not wait until it is. `render`
/// syncs too, for what the user did since.
fn listen(cx: &mut App, wakes: flume::Receiver<()>) {
    cx.spawn(async move |cx| {
        loop {
            if wakes.recv_async().await.is_err() {
                break;
            }
            loop {
                while wakes.try_recv().is_ok() {}
                let backlog = cx.update(woken);
                if !backlog {
                    break;
                }
                // A listing is still being applied, a slice per sync
                // (`PUMP_BUDGET`): give the event loop a turn, so the
                // window draws what has arrived, then go on. The wait must
                // go through the platform's loop: a zero timer is a ready
                // task in gpui, and yields to nothing.
                cx.background_executor()
                    .timer(Duration::from_millis(1))
                    .await;
            }
        }
    })
    .detach();
}

/// The core woke the program: whether a listing is still being applied.
fn woken(cx: &mut App) -> bool {
    let state = cx.global::<Finishing>();
    if state.quitting {
        return false;
    }
    if state.ending.load(Ordering::Acquire) {
        end(cx);
        return false;
    }
    if handed_away(cx) {
        return false;
    }
    let state = cx.global::<Finishing>();
    // What woke it, taken before anything is applied: a wake that comes
    // while the windows sync is for the next pass.
    let app = Arc::clone(&state.app);
    let woken = app.take_woken();
    let openings = std::mem::take(&mut *state.takers.openings.lock());
    // The dialogs whose programs' folders are read; the others wait for
    // their own wake.
    let choosings: Vec<crate::chooser::Asking> = {
        let mut queued = state.takers.choosings.lock();
        let (read, waiting) = std::mem::take(&mut *queued)
            .into_iter()
            .partition(crate::chooser::Asking::read);
        *queued = waiting;
        read
    };
    let viewings = std::mem::take(&mut *state.takers.viewings.lock());
    for opening in openings {
        reopen(cx, Some(opening), false);
    }
    for asking in choosings {
        open_chooser(cx, asking);
    }
    for viewed in viewings {
        let viewing = viewed.viewing().clone();
        view_files(cx, viewing, Some(viewed));
    }
    let state = cx.global::<Finishing>();
    if state.windows.is_empty() {
        // No window since one was up: the program takes it in.
        if state.opened != Opened::Never {
            sync(cx);
            return false;
        }
        // Started without a window: Quit asked meanwhile is done now.
        if take_asked_meanwhile(cx) && quit_as_asked(cx) {
            return false;
        }
        if cx.global::<Finishing>().takers.over() {
            // Started without a window, and nothing was asked of it.
            tracing::info!("started to show files for another program, and asked nothing");
            ENDED_UNASKED.store(true, Ordering::Release);
            end_unless_handed(cx);
        }
        return false;
    }
    // What a pane moved to another window carries there, given before any
    // window follows the tabs, one opened for it included (`Shell::new`).
    let windows: Vec<(WindowId, WindowHandle<Shell>)> = cx.global::<Finishing>().windows.clone();
    for (_, window) in &windows {
        let _ = window.update(cx, |shell, _, cx| shell.give_away_moved(cx));
    }
    follow_windows(cx);
    if cx.global::<Finishing>().windows.is_empty() {
        // None left and none could open: the program takes it in.
        sync(cx);
        return false;
    }
    deliver(cx);
    let windows: Vec<(WindowId, WindowHandle<Shell>)> = cx.global::<Finishing>().windows.clone();
    // The listings are pumped once, for every window (a slice a wake:
    // `PUMP_BUDGET`, whatever the number of windows). Then the windows the
    // wake concerns take in what the core sent and draw (ADR-122): all of
    // them for a wake that says nothing, the window a wake names, the
    // windows of the panes that woke or whose listings moved, wherever
    // their tabs are now, and any that has something waiting or whose tabs
    // moved. A film playing in one syncs and draws that one alone; another
    // window's own draw syncs it (`render`).
    let report = app.pump_report();
    let mut panes = woken.panes;
    panes.extend(report.panes_changed.iter().copied());
    for (_, window) in &windows {
        let _ = window.update(cx, |shell, _, _| panes.extend(shell.take_pumped()));
    }
    let concerned: std::collections::HashSet<WindowId> = {
        let ws = app.workspace.read();
        panes
            .iter()
            .filter_map(|pane| ws.window_of(*pane))
            .chain(woken.windows.iter().copied())
            .collect()
    };
    for (id, window) in windows {
        let is_concerned = woken.all || concerned.contains(&id);
        let _ = window.update(cx, |shell, window, cx| {
            if is_concerned || shell.has_to_sync() {
                shell.sync_pumped(report.applied, window, cx);
            }
            if is_concerned {
                cx.notify();
            }
        });
    }
    let backlog = report.backlog;
    cx.global_mut::<Finishing>().carried.clear();
    record_windows(cx);
    backlog
}

/// What panes moved to another window carry there (`Shell::give_away_moved`).
pub(crate) fn carry(cx: &mut App, moved: Vec<(PaneId, crate::shell::Carried)>) {
    if !moved.is_empty() && cx.has_global::<Finishing>() {
        cx.global_mut::<Finishing>().carried.extend(moved);
    }
}

/// What of `panes` came from another window carries (`carry`).
pub(crate) fn take_carried(
    cx: &mut App,
    panes: &[PaneId],
) -> HashMap<PaneId, crate::shell::Carried> {
    if !cx.has_global::<Finishing>() {
        return HashMap::new();
    }
    let carried = &mut cx.global_mut::<Finishing>().carried;
    panes
        .iter()
        .filter_map(|id| carried.remove(id).map(|c| (*id, c)))
        .collect()
}

/// The windows follow the core's (ADR-122): one it made (`window.new`, a
/// tab moved out, a window reopened) opens; one it closed (`window.close`,
/// its last tab closed) goes; one a command made active comes forward.
/// A window gpui no longer has is no window up, however it went: taken out
/// as one that left (`left`), so that nothing names it the front window,
/// hands it what the core sent, or counts it as one of the user's own.
fn follow_windows(cx: &mut App) {
    let alive: HashSet<gpui::WindowId> = cx
        .windows()
        .iter()
        .map(gpui::AnyWindowHandle::window_id)
        .collect();
    let dead: Vec<WindowId> = cx
        .global::<Finishing>()
        .windows
        .iter()
        .filter(|(_, handle)| !alive.contains(&handle.window_id()))
        .map(|(id, _)| *id)
        .collect();
    for id in dead {
        tracing::debug!("a window went without leaving");
        left(cx, id);
    }
    let state = cx.global::<Finishing>();
    let (core, active) = {
        let ws = state.app.workspace.read();
        let ids: Vec<WindowId> = ws.windows().iter().map(|w| w.id).collect();
        (ids, ws.active_window_id())
    };
    let gone: Vec<(WindowId, WindowHandle<Shell>)> = state
        .windows
        .iter()
        .filter(|(id, _)| !core.contains(id))
        .copied()
        .collect();
    // What sleeps while dialogs' windows alone are up stays asleep.
    let new: Vec<WindowId> = core
        .iter()
        .copied()
        .filter(|id| !state.windows.iter().any(|(up, _)| up == id) && !state.asleep.contains(id))
        .collect();
    for (id, window) in gone {
        let _ = window.update(cx, |shell, window, cx| {
            shell.leave(window, cx);
            window.remove_window();
        });
        // Out of the windows up whatever the update did: one that left
        // already leaves nothing more (`Shell::leave`).
        left(cx, id);
    }
    for id in new {
        open_window(cx, id, false, None, false, None);
    }
    let state = cx.global_mut::<Finishing>();
    if state.raised == Some(active) {
        return;
    }
    // What the window brought forward last closed: the core's next active
    // window was chosen by that alone, and the compositor gives the focus
    // where it goes (`observe_window_activation` tells which): a command
    // made none active, and none is pulled forward.
    if state.raised.is_some_and(|raised| !core.contains(&raised)) {
        state.raised = Some(active);
        return;
    }
    if let Some((_, window)) = state.windows.iter().find(|(id, _)| *id == active) {
        let window = *window;
        state.raised = Some(active);
        let _ = window.update(cx, |_, window, _| window.activate_window());
    }
}

/// The launches handed over (and, on macOS, what the Finder opens), for
/// the next wake.
pub(crate) type Openings = Arc<Mutex<Vec<Opening>>>;

/// What a window takes in at its next sync, the program having taken it
/// from the core (`deliver`): each window what its own asked, the active
/// one the rest.
#[derive(Default)]
pub(crate) struct Inbox {
    /// What the plans it ran did (`Work::take`).
    pub(crate) taken: Vec<crate::work::Taken>,
    pub(crate) notifications: Vec<skwir_core::app::Notification>,
    /// Its commands asked from elsewhere (an agent, a script).
    pub(crate) front: Vec<skwir_core::command::Invocation>,
    pub(crate) proposals: Vec<skwir_core::op::Plan>,
    pub(crate) questions: Vec<skwir_core::app::Question>,
    pub(crate) clashes: Vec<skwir_core::app::ClashQuestion>,
    pub(crate) secrets: Vec<skwir_core::app::SecretQuestion>,
    pub(crate) forms: Vec<skwir_core::form::Asked>,
}

/// Take in what the core sent and asked, once for the program, and hand
/// each window its part: what a plan did to the window that ran it, else
/// to the one whose pane asked it, else the active one; what a window's
/// action said or asked to that window (`app::asking_in`); a window's
/// command to the window of the pane it names; the rest to the active
/// window. "The active window" is one that is up
/// (`front_of`): what is taken from the core's queues is never left in the
/// inbox of a window that is not. Then tell the desktop, and do what it
/// asked.
fn deliver(cx: &mut App) {
    let state = cx.global_mut::<Finishing>();
    let app = Arc::clone(&state.app);
    let used = by_use(&app);
    // What is asked from elsewhere (an agent's, a script's) and what no
    // window asked go to a window of the user's own, never to one
    // answering another program's dialog (ADR-141, 8): while those alone
    // are up, they wait in the core as with no window at all.
    let own = own_windows(state);
    let dialogs: HashSet<WindowId> = state
        .windows
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| !own.iter().any(|(mine, _)| mine == id))
        .collect();
    let own_front = front_of(&own, &used).map(|(id, _)| *id);
    let Some(front) = own_front.or_else(|| front_of(&state.windows, &used).map(|(id, _)| *id))
    else {
        return;
    };
    // The window up each pane is in: what a window asked goes back to it.
    let in_window: HashMap<PaneId, WindowId> = {
        let ws = app.workspace.read();
        state
            .windows
            .iter()
            .filter_map(|(id, _)| ws.window(*id))
            .flat_map(|w| {
                w.tabs()
                    .iter()
                    .flat_map(move |tab| tab.panes.iter().map(move |pane| (*pane, w.id)))
            })
            .collect()
    };
    let mut inboxes: HashMap<WindowId, Inbox> = HashMap::new();
    let watched = watched(cx);
    let state = cx.global_mut::<Finishing>();
    let shared = Rc::clone(&state.work);
    let (asked, wake) = {
        let mut work = state.work.borrow_mut();
        let events = app.executor.events().clone();
        while let Ok(event) = events.try_recv() {
            // A plan no window said it ran (`ran`: one a window's worker
            // applied, Print…'s Save as PDF in a viewer's window) goes to
            // the window of the pane that asked it, while it is up.
            if let ExecEvent::Started {
                plan,
                asking: Some(pane),
                ..
            } = &event
                && let Some(window) = in_window.get(pane)
            {
                state.plans.entry(*plan).or_insert(*window);
            }
            let taken = work.take(&app, event, watched);
            let told = work.take_telling();
            let plan = match &taken {
                crate::work::Taken::Nothing => continue,
                crate::work::Taken::Step(progress) => progress.plan,
                crate::work::Taken::WaitsForServer(plan)
                | crate::work::Taken::Replays(plan)
                | crate::work::Taken::Ended { plan, .. } => *plan,
            };
            let window = if matches!(taken, crate::work::Taken::Ended { .. }) {
                state.plans.remove(&plan)
            } else {
                state.plans.get(&plan).copied()
            };
            // What the desktop was told of it (`Work::tell_ended`,
            // `tell_waits_for_server`), its notice keyed by the plan: a
            // click on it goes where it was asked.
            if let Some(asker) = window
                && told == Some(plan)
            {
                let dialog = app
                    .workspace
                    .read()
                    .window(asker)
                    .is_some_and(WindowTabs::chooses);
                work.keep_told(Told {
                    plan,
                    window: asker,
                    dialog,
                });
            }
            let window = window
                .filter(|w| state.windows.iter().any(|(up, _)| up == w))
                .unwrap_or(front);
            inboxes.entry(window).or_default().taken.push(taken);
        }
        work.sync_stopped(&app);
        work.settle(&app);
        // What joined is shown and announced as its time comes, and
        // unfolds Activity where it was asked once it lasted, the program
        // woken then (ADR-114, amended 2026-11-03 and 2026-11-07).
        let askers = crate::work::Askers {
            ran: &state.plans,
            front,
            unfold_after: unfold_after(&app),
        };
        let wake = work.watch(&app, Instant::now(), Some(askers));
        let under = work.under_way(&app);
        work.tell(&app, &under, watched);
        (work.take_asked(), wake)
    };
    if let Some(at) = wake {
        crate::work::wake_after(&shared, &app, at, cx);
    }
    // What is said goes to the window whose action said it (`said_in`).
    let said_to = |pane, stays| said_in(pane, stays, &in_window, own_front, front);
    for (window, said) in app.take_notifications_to(said_to) {
        inboxes.entry(window).or_default().notifications.push(said);
    }
    // What asks the user an answer goes to the window whose action asked
    // it while it is up, another program's dialog's too: the user's answer
    // to what the user did there (ADR-144, 1; `app::asking_in`). What no
    // window asked, or one gone since, goes to a window of the user's own,
    // and with none, waits in the core.
    let to = |pane: Option<PaneId>| {
        pane.and_then(|pane| in_window.get(&pane).copied())
            .or(own_front)
    };
    for (window, question) in app.take_questions_to(to) {
        inboxes.entry(window).or_default().questions.push(question);
    }
    for (window, clashes) in app.take_clash_questions_to(to) {
        inboxes.entry(window).or_default().clashes.push(clashes);
    }
    for (window, secret) in app.take_secret_questions_to(to) {
        inboxes.entry(window).or_default().secrets.push(secret);
    }
    for (window, form) in app.take_forms_to(to) {
        inboxes.entry(window).or_default().forms.push(form);
    }
    if let Some(front) = own_front {
        let inbox = inboxes.entry(front).or_default();
        inbox.proposals = app.take_proposals();
        let state = cx.global_mut::<Finishing>();
        inbox.take_in(std::mem::take(&mut state.handed));
        let waited = std::mem::take(&mut state.waiting);
        for request in waited.into_iter().chain(app.take_front_requests()) {
            // Asked for a pane: the window that shows it, never one
            // answering another program's dialog.
            let named = request
                .args
                .get("pane")
                .and_then(|pane| serde_json::from_value::<PaneId>(pane.clone()).ok())
                .and_then(|pane| app.workspace.read().window_of(pane));
            let mine = |w: &WindowId| own.iter().any(|(up, _)| up == w);
            if named.is_some_and(|w| dialogs.contains(&w)) {
                tracing::debug!(name = %request.name, "not run: asked of another program's dialog");
                continue;
            }
            let window = named.filter(mine).unwrap_or(front);
            inboxes.entry(window).or_default().front.push(request);
        }
    }
    let quit_asked = own_front.is_none() && take_asked_meanwhile(cx);
    let windows = cx.global::<Finishing>().windows.clone();
    for (id, window) in windows {
        if let Some(inbox) = inboxes.remove(&id) {
            let _ = window.update(cx, |shell, _, _| shell.inbox.take_in(inbox));
        }
    }
    answer_desktop(cx, asked);
    if quit_asked {
        quit_as_asked(cx);
    }
}

/// The window a message goes to (`deliver`), said by the action of `pane`'s
/// window (`app::asking_in`), `None` for no window's: that window while it
/// is up (`in_window`), another program's dialog's too, where what the user
/// did there is said and its Undo runs (ADR-144, 2); else the front window,
/// whichever it is. A question that stays (`stays`) goes only to the front
/// window of the user's own (`own_front`), and waits in the core while none
/// is up (ADR-141, 8).
fn said_in(
    pane: Option<PaneId>,
    stays: bool,
    in_window: &HashMap<PaneId, WindowId>,
    own_front: Option<WindowId>,
    front: WindowId,
) -> Option<WindowId> {
    if stays {
        return own_front;
    }
    pane.and_then(|pane| in_window.get(&pane).copied())
        .or(Some(front))
}

/// What scripts and agents asked of the window (`App::take_front_requests`)
/// while no window of the user's own is up to take it (ADR-141, 8): what
/// ends a window never waits for one opened later, which it would then
/// quit or close. Close window finds none of the user's to close, and is
/// let go; the rest waits for one (`Finishing::waiting`). Whether Quit was
/// asked.
fn take_asked_meanwhile(cx: &mut App) -> bool {
    let state = cx.global_mut::<Finishing>();
    let asked = state.app.take_front_requests();
    let (quit, waiting) = sort_asked_meanwhile(asked);
    state.waiting.extend(waiting);
    quit
}

/// `take_asked_meanwhile`'s answer for what was asked: whether Quit was
/// among it, and what waits, in the order it was asked.
fn sort_asked_meanwhile(
    asked: Vec<skwir_core::command::Invocation>,
) -> (bool, Vec<skwir_core::command::Invocation>) {
    let mut quit = false;
    let mut waiting = Vec::new();
    for request in asked {
        match &*request.name {
            "ui.quit" => quit = true,
            "ui.close_window" => {
                tracing::debug!("not run: no window of the user's own to close");
            }
            _ => waiting.push(request),
        }
    }
    (quit, waiting)
}

/// Quit asked from elsewhere (a script, an agent) with no window of the
/// user's own up to carry it out (`take_asked_meanwhile`): done now
/// (ADR-115, 2; ADR-141, 8). With nothing under way the program quits,
/// every dialog's window answered cancelled. With something under way no
/// one is there to ask, and it is what Quit's first answer does: every
/// window goes, a dialog's answered cancelled, and what runs finishes
/// without them, the program ending after. Whether it quit at once.
fn quit_as_asked(cx: &mut App) -> bool {
    let state = cx.global::<Finishing>();
    if state.quitting || state.stopping {
        return true;
    }
    // Nobody is asked: what is being edited in other applications ends as
    // tasks, under way from now on (`shell::leaving`). With no window it was
    // ended as the last one closed: what could not be is not tried again,
    // its copy kept for the next start.
    if !state.windows.is_empty() {
        state.app.plugins.end_edits(&state.app);
    }
    let busy = under_way(&state.app);
    match state.windows.first().map(|(_, handle)| *handle) {
        Some(window) => {
            let _ = window.update(cx, |shell, window, cx| {
                if busy {
                    shell.close_every_window(window, cx);
                } else {
                    shell.stop_and_quit(window, cx);
                }
            });
            false
        }
        None if busy => {
            tracing::info!(
                "Quit asked without a window: what runs finishes, then the program ends"
            );
            false
        }
        None => {
            quit(cx);
            true
        }
    }
}

impl Inbox {
    /// Whether it holds nothing.
    pub(crate) fn is_empty(&self) -> bool {
        self.taken.is_empty()
            && self.notifications.is_empty()
            && self.front.is_empty()
            && self.proposals.is_empty()
            && self.questions.is_empty()
            && self.clashes.is_empty()
            && self.secrets.is_empty()
            && self.forms.is_empty()
    }

    /// Answer Cancel to all it asks: no window is left to ask it.
    fn decline(self, app: &skwir_core::App) {
        for plan in self.proposals {
            app.dismissed(plan.id);
        }
        for question in self.questions {
            app.answer(question.id, false);
        }
        for clashes in self.clashes {
            app.answer_clashes(clashes.id, None);
        }
        for secret in self.secrets {
            app.answer_secret(secret.id, None);
        }
        for form in self.forms {
            app.answer_form(form.id, None);
        }
    }

    /// Add what `more` holds after what this holds.
    pub(crate) fn take_in(&mut self, more: Inbox) {
        self.taken.extend(more.taken);
        self.notifications.extend(more.notifications);
        self.front.extend(more.front);
        self.proposals.extend(more.proposals);
        self.questions.extend(more.questions);
        self.clashes.extend(more.clashes);
        self.secrets.extend(more.secrets);
        self.forms.extend(more.forms);
    }
}

/// After how long an action a window asked opens Activity there
/// (`ui.activity_unfold_ms`).
fn unfold_after(app: &skwir_core::App) -> std::time::Duration {
    let ms = app
        .settings
        .get::<i64>(crate::settings::ACTIVITY_UNFOLD_KEY)
        .unwrap_or(crate::settings::ACTIVITY_UNFOLD_DEFAULT);
    std::time::Duration::from_millis(u64::try_from(ms).unwrap_or(0))
}

/// How the desktop is told while windows are up: looked at while one of
/// them has the focus.
fn watched(cx: &App) -> Watched {
    let state = cx.global::<Finishing>();
    let looked_at = state.windows.iter().any(|(_, handle)| {
        handle
            .read(cx)
            .is_ok_and(crate::shell::Shell::is_window_active)
    });
    let switch = |key: &str| state.app.settings.get::<bool>(key).unwrap_or(true);
    Watched {
        seen: if looked_at {
            crate::work::Seen::LookedAt
        } else {
            crate::work::Seen::Away
        },
        notify: switch(crate::settings::NOTIFY_DESKTOP_KEY),
        keep_awake: switch(crate::settings::KEEP_AWAKE_KEY),
    }
}

/// Where a notice clicked, or the presence, takes the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoticeGoes {
    /// That window comes forward, Activity open there or not (a dialog's
    /// window shows none, ADR-144, 2).
    To(WindowId, bool),
    /// The user's windows come back, Activity open (`reopen`).
    Back,
}

/// Where a notice clicked takes the user: to the window whose work it told
/// of (`told`), while it is up (`up`), Activity open there unless it is a
/// dialog's; else to the front window of the user's own (`own_front`),
/// Activity open. With only dialogs up, a dialog's work brings the front
/// one forward (`front`), the user's windows asleep staying so; what is
/// the user's (their windows' work, or what names no window: an agent's or
/// a script's plan, a question waiting, the presence) brings their windows
/// back, as with none up.
fn notice_goes(
    told: Option<Told>,
    up: &[WindowId],
    own_front: Option<WindowId>,
    front: Option<WindowId>,
) -> NoticeGoes {
    if let Some(told) = told
        && up.contains(&told.window)
    {
        return NoticeGoes::To(told.window, !told.dialog);
    }
    match (own_front, front) {
        (Some(own), _) => NoticeGoes::To(own, true),
        (None, Some(front)) if told.is_some_and(|told| told.dialog) => NoticeGoes::To(front, false),
        _ => NoticeGoes::Back,
    }
}

/// What the desktop asked: a notice clicked brings the window whose work it
/// told of forward, or the user's (`notice_goes`), with the token the
/// desktop gave where it gave one, Activity open in a window of the user's
/// own, never in another program's dialog, which has none (ADR-144, 2);
/// the presence clicked, the user's. Its menu pauses, lets go on or stops
/// what runs.
fn answer_desktop(cx: &mut App, asked: Vec<Asked>) {
    let mut token = None;
    let mut shown = false;
    // The notice clicked last: whose work it told of.
    let mut about = None;
    for asked in asked {
        match asked {
            Asked::Notice(clicked) => {
                shown = true;
                token = clicked.token.or(token);
                about = Some(clicked.key);
            }
            Asked::Open { token: given } => {
                shown = true;
                token = given.or(token);
                about = None;
            }
            Asked::PauseAll | Asked::GoOn => {
                let state = cx.global::<Finishing>();
                act(&state.app, &state.work.borrow(), &asked);
            }
            Asked::StopAll => {
                if let Some(window) = ordinary_handle(cx).or_else(|| active_handle(cx)) {
                    let _ = window.update(cx, Shell::stop_and_quit);
                }
                return;
            }
        }
    }
    if !shown {
        return;
    }
    let state = cx.global::<Finishing>();
    let told = about.and_then(|key| state.work.borrow().told_of(key));
    let used = by_use(&state.app);
    let up: Vec<WindowId> = state.windows.iter().map(|(id, _)| *id).collect();
    let goes = notice_goes(
        told,
        &up,
        front_of(&own_windows(state), &used).map(|(id, _)| *id),
        front_of(&state.windows, &used).map(|(id, _)| *id),
    );
    let to = match goes {
        NoticeGoes::To(id, activity) => state
            .windows
            .iter()
            .find(|(up, _)| *up == id)
            .map(|(_, handle)| (*handle, activity)),
        NoticeGoes::Back => None,
    };
    let Some((window, activity)) = to else {
        let opening = Opening {
            token,
            ..Opening::default()
        };
        reopen(cx, Some(opening), true);
        return;
    };
    let _ = window.update(cx, |shell, window, cx| {
        window.activate_window_with_token(token.as_deref());
        if activity && !shell.activity_open() {
            shell.toggle_activity(&serde_json::json!({}), window, cx);
        }
    });
}

/// When the windows were recorded last (`record_windows`).
#[derive(Default)]
struct Recording {
    at: Option<Instant>,
    /// A timer records them again once `RECORD_EVERY` passed.
    timer: bool,
}

/// How long the windows wait to be recorded again for the next start: as
/// they change, never more often.
const RECORD_EVERY: Duration = Duration::from_secs(2);

/// Record every window's tabs and shape for the next start, as they
/// change (ADR-122): Quit keeps every window, a window closed alone is
/// forgotten, a crash loses none. At most every `RECORD_EVERY`: a change
/// within it is recorded when it ends, by a timer. Each wake asks, and
/// what changes with no wake (a window moved) asks too.
pub(crate) fn record_windows(cx: &mut App) {
    let state = cx.global_mut::<Finishing>();
    if state.opened != Opened::Own {
        return;
    }
    let now = Instant::now();
    if let Some(at) = state.recording.at
        && now.duration_since(at) < RECORD_EVERY
    {
        if !state.recording.timer {
            state.recording.timer = true;
            let wait = RECORD_EVERY.saturating_sub(now.duration_since(at));
            cx.spawn(async move |cx| {
                cx.background_executor().timer(wait).await;
                cx.update(|cx| {
                    cx.global_mut::<Finishing>().recording.timer = false;
                    record_windows(cx);
                });
            })
            .detach();
        }
        return;
    }
    state.recording.at = Some(now);
    let app = Arc::clone(&state.app);
    if skwir_core::tabs::record(&app) {
        let weak = app.weak();
        app.scheduler.spawn(
            skwir_core::scheduler::Priority::Background,
            "ui-windows-save",
            app.lifetime().child(),
            move || {
                if let Some(app) = weak.upgrade()
                    && let Err(error) = app.settings.save()
                {
                    tracing::warn!("cannot remember the windows: {error:#}");
                }
            },
        );
    }
}

/// Window `id` started playing: the player is its own, and what another
/// window plays pauses where it is (one plays in the program, ADR-122).
pub(crate) fn claim_player(cx: &mut App, id: WindowId) {
    if !cx.has_global::<Finishing>() {
        return;
    }
    let state = cx.global_mut::<Finishing>();
    let before = state.player.replace(id);
    let Some(before) = before.filter(|before| *before != id) else {
        return;
    };
    let Some(window) = state
        .windows
        .iter()
        .find(|(up, _)| *up == before)
        .map(|(_, handle)| *handle)
    else {
        return;
    };
    // Not within the window that claims: the other is updated after.
    cx.defer(move |cx| {
        let _ = window.update(cx, |shell, _, cx| shell.pause_playing(cx));
    });
}

/// Whether window `id` takes the desktop's requests to the player and
/// tells it what plays: the window that played last, else the one in use.
pub(crate) fn steers_player(cx: &App, id: WindowId) -> bool {
    let Some(state) = cx.try_global::<Finishing>() else {
        return true;
    };
    match state.player {
        Some(playing) if state.windows.iter().any(|(up, _)| *up == playing) => playing == id,
        _ => state.app.workspace.read().active_window_id() == id,
    }
}

/// The window other than `id` whose Settings dialog is open, if one is:
/// there is one dialog in the program.
pub(crate) fn settings_elsewhere(cx: &App, id: WindowId) -> Option<WindowHandle<Shell>> {
    let state = cx.try_global::<Finishing>()?;
    state
        .windows
        .iter()
        .filter(|(up, _)| *up != id)
        .map(|(_, handle)| *handle)
        .find(|handle| handle.read(cx).is_ok_and(Shell::settings_open))
}

/// A window came to the front: what follows the default for folders asks
/// it again on a worker, for the system's lists, which no watch tells
/// (ADR-140). A reading under way is that one. So are the users' names
/// where a Mac's directory did not answer (`users::asks_again`): the
/// window woken once they are there, which what shows them keys on
/// (`users::generation`).
pub(crate) fn looked_at(cx: &mut App) {
    if !cx.has_global::<Finishing>() {
        return;
    }
    let state = cx.global::<Finishing>();
    if skwir_platform::users::asks_again() {
        let wake = state.app.waker_handle();
        state.app.scheduler.spawn(
            skwir_core::scheduler::Priority::Background,
            "user-names.again",
            state.app.lifetime().child(),
            move || {
                let before = skwir_platform::users::generation();
                skwir_platform::users::load();
                if skwir_platform::users::generation() != before {
                    wake();
                }
            },
        );
    }
    let again = state
        .takers
        .following
        .lock()
        .as_ref()
        .map(skwir_platform::file_manager::Following::again);
    let Some(again) = again else {
        return;
    };
    state.app.scheduler.spawn(
        skwir_core::scheduler::Priority::Background,
        "file-manager.again",
        state.app.lifetime().child(),
        move || again.check(),
    );
}

/// Window `id` came forward by the user's hand: the program has nothing
/// more to bring forward.
pub(crate) fn raised(cx: &mut App, id: WindowId) {
    if cx.has_global::<Finishing>() {
        cx.global_mut::<Finishing>().raised = Some(id);
    }
}

/// A plan the window `window` asked for: what it does goes there.
pub(crate) fn ran(cx: &mut App, plan: PlanId, window: WindowId) {
    if cx.has_global::<Finishing>() {
        cx.global_mut::<Finishing>().plans.insert(plan, window);
    }
}

/// A signal asked the program to end: what runs stops, as Stop and quit
/// does, the windows (if up) closing first, as they do then: none is left
/// frozen on screen while plans take back what they were in the middle
/// of, and their tabs are remembered (`closed`).
fn end(cx: &mut App) {
    let closed =
        active_handle(cx).is_some_and(|window| window.update(cx, Shell::stop_and_end).is_ok());
    if !closed {
        quit(cx);
    }
}

/// Window `id` is about to close (`Shell::leave`): from now on its shell
/// takes nothing more. The last one left, the program takes in what the
/// core sends, an action stopped before let go: the window showed it.
pub(crate) fn left(cx: &mut App, id: WindowId) {
    let state = cx.global_mut::<Finishing>();
    state.windows.retain(|(up, _)| *up != id);
    // Kept in the core (the last of the user's own, ADR-115): asleep until
    // one is asked (`show`), never opened again by the next wake while
    // dialogs' windows are up.
    if state.app.workspace.read().window(id).is_some() {
        state.asleep.insert(id);
    }
    if state.player == Some(id) {
        state.player = None;
    }
    if state.windows.is_empty() {
        state.work.borrow_mut().stopped = None;
    }
}

/// What a window that left held (`Shell::take_held`) goes to the next
/// window up, at the next wake (ADR-122): a copy's question is not answered
/// Cancel because the window it was shown in closed. With none left, it is
/// declined.
pub(crate) fn hand_on(cx: &mut App, held: Inbox) {
    let state = cx.global_mut::<Finishing>();
    state.handed.take_in(held);
    // The windows answering other programs' dialogs ask nothing of the
    // user's (ADR-141, 8): with none of the user's own left, it is
    // declined as when the last window closes.
    if own_windows(state).is_empty() {
        let held = std::mem::take(&mut state.handed);
        held.decline(&state.app);
    } else {
        state.app.wake();
    }
}

/// Stop and quit was asked: the window closing ends the program, the
/// plans stopping as it does (`lib.rs`, `wind_down`).
pub(crate) fn stopping(cx: &mut App) {
    cx.global_mut::<Finishing>().stopping = true;
}

/// How many writes that must land before the program ends are under way
/// (`Writing`), and what tells the end they all did.
static WRITING: (Mutex<usize>, parking_lot::Condvar) = (Mutex::new(0), parking_lot::Condvar::new());

/// How long the program's end waits for what must be written (`Writing`):
/// a drive asleep wakes within it.
pub(crate) const WRITTEN_WITHIN: Duration = Duration::from_secs(5);

/// A write that must land before the program ends, held while it is under
/// way, on whatever thread: the files a dialog answered with added to the
/// desktop's recently used (ADR-144, 7), on a worker in their lane, which a
/// skwir the bus started for that one dialog would otherwise end before
/// running, as it ends with the dialog's window. The program's end waits
/// for every one held (`wait_written`), `WRITTEN_WITHIN` at most; nothing
/// keeps the program for it before.
// Its one writer, the recent list a dialog adds to, is Linux's.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) struct Writing(());

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
impl Writing {
    pub(crate) fn new() -> Self {
        *WRITING.0.lock() += 1;
        Writing(())
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        let mut under_way = WRITING.0.lock();
        *under_way -= 1;
        if *under_way == 0 {
            WRITING.1.notify_all();
        }
    }
}

/// As the program ends (`lib.rs`, `wind_down`): wait until every write that
/// must land has (`Writing`), `within` at most. Whether they all did.
pub(crate) fn wait_written(within: Duration) -> bool {
    let deadline = Instant::now() + within;
    let mut under_way = WRITING.0.lock();
    while *under_way > 0 {
        if WRITING.1.wait_until(&mut under_way, deadline).timed_out() {
            return *under_way == 0;
        }
    }
    true
}

/// Whether something runs, waits its turn, or waits for its server to go
/// on by itself: what Quit asks about. Asked of the executor at once: a
/// plan handed from waiting for its server to its turn is never missed
/// between two questions.
pub(crate) fn under_way(app: &skwir_core::App) -> bool {
    app.executor.busy_or_waiting() || !app.tasks.running().is_empty()
}

/// Whether the program stays without a window: something under way, an
/// action an error stopped since the window closed (its Retry), a
/// question waiting for the window to ask it, an edit that could not end.
fn keeps(app: &skwir_core::App, work: &Work) -> bool {
    under_way(app) || work.stopped.is_some() || asks(app)
}

/// Whether the user is wanted while no window is up: a question waits, or
/// an edit the last window's close ended (`closed`) could not be, its last
/// changes not encrypted, which its notice says, waiting for a window with
/// its Try Again.
fn asks(app: &skwir_core::App) -> bool {
    app.waits_for_answer() || (!under_way(app) && !app.plugins.being_edited().is_empty())
}

/// The last window closed: the program ends, unless something keeps it,
/// which it then finishes without a window.
fn closed(cx: &mut App) {
    let state = cx.global_mut::<Finishing>();
    // Gone without leaving (`left`): what they showed is let go all the same.
    if !state.windows.is_empty() {
        state.windows.clear();
        state.work.borrow_mut().stopped = None;
    }
    let held = std::mem::take(&mut state.handed);
    held.decline(&state.app);
    if state.quitting {
        return;
    }
    let app = Arc::clone(&state.app);
    if state.opened == Opened::Own {
        crate::remember_location(&app);
    } else if let Err(error) = app.settings.save() {
        // What dialogs' windows keep (where each program chose,
        // `ui.chooser_folders`) is saved now, as the windows' places are: a
        // skwir the bus started for one ends at once, and a save left to a
        // worker may never run (ADR-141, 7).
        tracing::warn!("what other programs' dialogs keep is not saved: {error:#}");
    }
    if state.stopping {
        quit(cx);
        return;
    }
    // No window tells of them any more, nor offers Done: ended as tasks,
    // which keep the program until they are (`shell::leaving`).
    app.plugins.end_edits(&app);
    if !keeps(&app, &state.work.borrow()) {
        end_unless_handed(cx);
        return;
    }
    tracing::info!("the window closed: finishing what runs without it");
    app.suspend_panes();
    sync(cx);
}

/// Take later launches over, on a worker: on Linux it waits for the bus.
/// What it gets is kept only if taking over was not stopped meanwhile.
/// `launch` is what this program was started to open, at start: if another
/// Skwir of this instance holds later launches (two launches at once, both
/// finding no one there), it is handed over there, and this one ends
/// (`handed_away`).
///
/// Taking them over, it shows files for other programs too while skwir
/// is the default for folders (`file_manager::follow`, ADR-140). Started by
/// the session bus without a window (`windowless`), it takes the request
/// that started it to the Skwir that holds launches, if one does; else,
/// skwir proving no longer the default, nothing is to come
/// (`Finishing::windowless`). Other programs' dialogs come with launches
/// (ADR-141, 2); started by the bus for one, that request is taken to the
/// Skwir that holds launches the same way.
fn take_over(
    app: &Arc<skwir_core::App>,
    state: &Takers,
    launch: Option<Opening>,
    windowless: Option<Windowless>,
) {
    take_over_by(app, state, launch, windowless, Bus);
}

/// The bus's side of taking launches and requests over (`take_over_by`):
/// the system's (`Bus`), or a test's stand-in.
trait Handing: Send + 'static {
    /// Take later launches, other programs' dialogs and the files later
    /// launches view over (`handover::take_over_all`).
    fn take(
        &self,
        taken: impl Fn(Opening) + Send + Sync + 'static,
        chose: impl Fn(skwir_platform::chooser::Choosing) + Send + Sync + 'static,
        viewed: impl Fn(Viewed) + Send + Sync + 'static,
    ) -> Result<TakingOver, NotTaken>;

    /// Pass what this program was started for on to the Skwir that holds
    /// launches (`launch`, or the request the bus started it for, which it
    /// waits `within` for), until it is answered there: whether it was
    /// taken.
    fn pass_on(
        &self,
        launch: Option<Opening>,
        windowless: Option<Windowless>,
        within: std::time::Duration,
    ) -> bool;

    /// How long a program started without a window waits to be asked.
    fn asked_within(&self) -> std::time::Duration {
        ASKED_WITHIN
    }
}

/// The system's bus (`skwir_platform::handover`).
struct Bus;

impl Handing for Bus {
    fn take(
        &self,
        taken: impl Fn(Opening) + Send + Sync + 'static,
        chose: impl Fn(skwir_platform::chooser::Choosing) + Send + Sync + 'static,
        viewed: impl Fn(Viewed) + Send + Sync + 'static,
    ) -> Result<TakingOver, NotTaken> {
        skwir_platform::handover::take_over_all(taken, chose, viewed)
    }

    fn pass_on(
        &self,
        launch: Option<Opening>,
        windowless: Option<Windowless>,
        within: std::time::Duration,
    ) -> bool {
        match (launch, windowless) {
            (Some(launch), _) => skwir_platform::handover::hand_over_to_holder(&launch),
            (None, Some(Windowless::FileManager)) => {
                skwir_platform::handover::answer_for_holder(within)
            }
            (None, Some(Windowless::Portal)) => {
                skwir_platform::handover::answer_chooser_for_holder(within)
            }
            (None, None) => false,
        }
    }
}

/// A program started without a window, its taking over under way
/// (`Takers::passing`): held by the thread that takes launches over and
/// let go as that thread ends, however it ends, a panic included. Then the
/// program may end: at once where it passed its request on (or found none
/// to pass on, `waited`), else once `within` passed with nothing asked
/// (`end_unless_asked`). Never a program that waits for good.
struct PassingOn {
    passing: Arc<AtomicBool>,
    over: Arc<AtomicBool>,
    within: std::time::Duration,
    /// The program waited for its request as it passed it on: that wait
    /// was its own.
    waited: bool,
    wake: skwir_core::location::Waker,
}

impl Drop for PassingOn {
    fn drop(&mut self) {
        if !self.waited {
            end_unless_asked(Arc::clone(&self.over), self.within, self.wake.clone());
        }
        self.passing.store(false, Ordering::Release);
        (self.wake)();
    }
}

/// `take_over`, through `bus`.
fn take_over_by(
    app: &Arc<skwir_core::App>,
    state: &Takers,
    launch: Option<Opening>,
    windowless: Option<Windowless>,
    bus: impl Handing,
) {
    let round = state.round.fetch_add(1, Ordering::AcqRel) + 1;
    let (openings, wake) = (Arc::clone(&state.openings), app.waker_handle());
    let (choosings, wake_chose) = (Arc::clone(&state.choosings), wake.clone());
    let (viewings, wake_viewed) = (Arc::clone(&state.viewings), wake.clone());
    let reads = Arc::clone(app);
    let (taking, rounds) = (Arc::clone(&state.taking), Arc::clone(&state.round));
    let (handed_away, wake_handed) = (Arc::clone(&state.handed_away), wake.clone());
    let following = Arc::clone(&state.following);
    let over = state.windowless.clone().filter(|_| windowless.is_some());
    // Started without a window, the program waits for this: whatever it
    // finds, until it has passed on what it was started for (`PassingOn`).
    let passing = Arc::clone(&state.passing);
    let wake_passed = wake.clone();
    if over.is_some() {
        passing.store(true, Ordering::Release);
    }
    let started = std::thread::Builder::new()
        .name("skwir-take-over".into())
        .spawn(move || {
            // Let go last, as the thread ends, however it does.
            let mut passed = over.clone().map(|over| PassingOn {
                passing,
                over,
                within: bus.asked_within(),
                waited: false,
                wake: wake_passed,
            });
            let taken = bus.take(
                move |opening| {
                    openings.lock().push(opening);
                    wake();
                },
                move |choosing| {
                    // Held at once, so that nothing ends without it; opened
                    // once what is gone of its program's folders is read.
                    let asking = crate::chooser::Asking::new(choosing);
                    choosings.lock().push(asking.clone());
                    let wake = wake_chose.clone();
                    asking.read_then(Arc::clone(&reads), move || wake());
                },
                move |viewed| {
                    viewings.lock().push(viewed);
                    wake_viewed();
                },
            );
            if matches!(taken, Err(NotTaken::Elsewhere)) {
                // Started without a window, what is passed on waits here for
                // its request, `asked_within` at most, then until each one
                // passed on is answered: that is the program's wait.
                let handed = bus.pass_on(launch, windowless, bus.asked_within());
                if handed {
                    handed_away.store(true, Ordering::Release);
                    wake_handed();
                } else if let Some(over) = &over {
                    // Nothing came to pass on: asked nothing.
                    over.store(true, Ordering::Release);
                }
                if let Some(passed) = &mut passed {
                    passed.waited = true;
                }
            }
            // Followed while launches are taken over, by the program that
            // takes them: none, nothing to answer for.
            let followed = taken
                .as_ref()
                .ok()
                .map(|taking| skwir_platform::file_manager::follow(&taking.answering()));
            // Started for a dialog, only its wait ends it (`end_unless_asked`).
            if let Some(over) = &over
                && windowless == Some(Windowless::FileManager)
                && !followed.as_ref().is_some_and(|(chosen, _)| *chosen)
            {
                over.store(true, Ordering::Release);
                wake_handed();
            }
            {
                let mut taking = taking.lock();
                if rounds.load(Ordering::Acquire) == round {
                    *taking = taken.ok();
                    *following.lock() = followed.map(|(_, following)| following);
                }
            }
            // Holding launches (or unable to), it waits for what it is
            // asked; one that passed its request on has waited for it.
            drop(passed);
        });
    if let Err(error) = started {
        tracing::debug!("later launches start a Skwir of their own: {error}");
        // Started without a window, nothing can come.
        if let Some(over) = state.windowless.as_ref().filter(|_| windowless.is_some()) {
            over.store(true, Ordering::Release);
            state.passing.store(false, Ordering::Release);
            app.wake();
        }
    }
}

/// Nothing keeps the program, which ends, unless a launch was handed over
/// just before. Asked with no launch being taken meanwhile
/// (`TakingOver::close_unless`): a launch answered "taken" is never lost
/// with the program. One waits: the window opens for it, and the program
/// goes on, taking later launches over as it did (ADR-122, 5).
fn end_unless_handed(cx: &mut App) {
    let state = cx.global::<Finishing>();
    let takers = state.takers.clone();
    let goes_on = state
        .takers
        .taking
        .lock()
        .as_ref()
        .is_some_and(|taking| !taking.close_unless(|| takers.asked()));
    if !goes_on {
        stop_taking_over(&state.takers);
    }
    let handed = takers.openings.lock().pop();
    let chose = std::mem::take(&mut *takers.choosings.lock());
    let viewings = std::mem::take(&mut *takers.viewings.lock());
    if handed.is_none() && chose.is_empty() && viewings.is_empty() {
        quit(cx);
        return;
    }
    if let Some(opening) = handed {
        reopen(cx, Some(opening), false);
    }
    // Ending, a dialog not read yet opens as it is: its folders shown,
    // the program goes on.
    for asking in chose {
        open_chooser(cx, asking);
    }
    for viewed in viewings {
        let viewing = viewed.viewing().clone();
        view_files(cx, viewing, Some(viewed));
    }
    if !goes_on {
        // Stopped before this one was seen (no gate to ask yet, or a
        // launch the last moment before): taken over anew.
        let state = cx.global::<Finishing>();
        take_over(&state.app, &state.takers, None, None);
    }
}

/// Stop taking later launches over: once this returns, none is handed
/// here; one handed just before waits in `openings`. What served them is
/// taken down on a thread of its own: the bus or the pipe is not waited
/// for here.
fn stop_taking_over(state: &Takers) -> Option<skwir_platform::handover::LetGo> {
    state.round.fetch_add(1, Ordering::AcqRel);
    // What follows the choice first: it answers no more once taking over
    // stops, and asks nothing of what is let go.
    *state.following.lock() = None;
    let taking = state.taking.lock().take();
    taking.map(skwir_platform::handover::TakingOver::stop_aside)
}

/// No window is up: take in what the core sent, tell the desktop, show
/// the presence, do what it was asked (Quit from elsewhere too,
/// `take_asked_meanwhile`); end once nothing keeps the program.
fn sync(cx: &mut App) {
    if take_asked_meanwhile(cx) && quit_as_asked(cx) {
        return;
    }
    let state = cx.global_mut::<Finishing>();
    let app = Arc::clone(&state.app);
    let shared = Rc::clone(&state.work);
    let (keeps, asked, wake) = {
        let mut work = state.work.borrow_mut();
        let watched = Watched::windowless(&app);
        let events = app.executor.events().clone();
        while let Ok(event) = events.try_recv() {
            work.take(&app, event, watched);
        }
        work.settle(&app);
        // What joined counts as its time comes, the program woken then
        // (`work::wake_after`); nothing is tinted nor unfolds here.
        let wake = work.watch(&app, std::time::Instant::now(), None);
        let under = work.under_way(&app);
        work.card(&under);
        work.sync_stopped(&app);
        work.tell(&app, &under, watched);
        let asks = asks(&app);
        work.tell_asks(asks, watched);
        let asked = work.take_asked();
        for asked in &asked {
            if matches!(asked, Asked::PauseAll | Asked::GoOn) {
                act(&app, &work, asked);
            }
        }
        let keeps = keeps(&app, &work);
        let presence = keeps.then(|| presence(&work, &under, asks));
        if state.shown != presence {
            work.present(presence.clone());
            state.shown = presence;
        }
        (keeps, asked, wake)
    };
    if let Some(at) = wake.filter(|_| keeps) {
        crate::work::wake_after(&shared, &app, at, cx);
    }
    if asked.iter().any(|asked| matches!(asked, Asked::StopAll)) {
        quit(cx);
        return;
    }
    // The window wanted again: the last token given brings it forward.
    let token = asked.iter().rev().find_map(|asked| match asked {
        Asked::Notice(clicked) => Some(clicked.token.clone()),
        Asked::Open { token } => Some(token.clone()),
        _ => None,
    });
    if let Some(token) = token {
        let opening = Opening {
            token,
            ..Opening::default()
        };
        reopen(cx, Some(opening), true);
    } else if !keeps {
        end_unless_handed(cx);
    }
}

/// The presence's menu: pause what runs, or let it go on.
pub(crate) fn act(app: &skwir_core::App, work: &Work, asked: &Asked) {
    let pause = matches!(asked, Asked::PauseAll);
    for running in &work.running {
        if pause {
            app.executor.pause(running.plan);
        } else {
            app.executor.resume(running.plan);
        }
    }
}

/// What shows that the program is still at work: what runs, as the strip
/// says it, or what keeps it otherwise.
fn presence(work: &Work, under: &Under, asks: bool) -> Presence {
    let summary = summary(under);
    let what = match (under.plans.as_slice(), under.tasks.as_slice()) {
        ([(running, _)], []) => running.title.heading(),
        // A task's title begins a sentence already (`task::Running`).
        ([], [task]) => task.title.clone(),
        ([], []) => Words::default(),
        _ => skwir_core::words!(
            finishing_actions = "{ $count ->
                [one] { $count } operation
               *[other] { $count } operations
            }",
            count = under.count(),
            note = "What the desktop shows of what runs while no window is up: how many \
                    operations."
        ),
    };
    let stopped = work.stopped.as_ref().map(|s| s.title.heading());
    let (standing, about) = if asks {
        (
            Standing::Asks,
            skwir_core::words!(
                finishing_about_asks = "Open Skwir to answer",
                note = "What the desktop shows while a question waits and no window is up."
            ),
        )
    } else if let Some(summary) = &summary {
        if summary.shares.is_empty() {
            // Nothing runs yet: what is asked waits its turn.
            (
                Standing::Running,
                skwir_core::words!(
                    finishing_about_waiting = "Waiting its turn",
                    note = "What the desktop shows while an operation waits its turn and no \
                            window is up."
                ),
            )
        } else if summary.paused {
            (
                Standing::Paused,
                skwir_core::words!(
                    finishing_about_paused = "{ $what }: paused",
                    what = what,
                    note = "What the desktop shows while what runs is paused and no window \
                            is up: the operation by its title, capitalised (Copy 3 items to \
                            Docs), or how many (2 operations)."
                ),
            )
        } else {
            (Standing::Running, what)
        }
    } else if work.waits_for_server() {
        (
            Standing::Waiting,
            skwir_core::words!(
                finishing_about_waits_for_server = "Waiting for its server",
                note = "What the desktop shows while an operation waits for its server to answer \
                        again and no window is up."
            ),
        )
    } else if let Some(stopped) = stopped {
        (
            Standing::Stopped,
            skwir_core::words!(
                finishing_about_stopped = "{ $title }: stopped",
                title = stopped,
                note = "What the desktop shows of an operation an error stopped while no window \
                        is up: its title, capitalised (Copy 3 items to Docs)."
            ),
        )
    } else {
        (
            Standing::Running,
            skwir_core::words!(
                finishing_about = "Finishing",
                note = "What the desktop shows while Skwir finishes without its window."
            ),
        )
    };
    let title = match (&summary, standing) {
        // What is left of the spell to finish: what runs and what waits.
        (Some(summary), _) => skwir_core::words!(
            finishing_title_count = "Finishing { $count ->
                [one] { $count } operation
               *[other] { $count } operations
            }",
            count = summary.of - summary.ended,
            note = "The title of what the desktop shows while Skwir finishes without its \
                    window: how many operations it has left, running or waiting."
        ),
        (None, Standing::Asks) => skwir_core::words!(
            finishing_title_asks = "An operation needs an answer",
            note = "The title of what the desktop shows while a question waits and no window \
                    is up."
        ),
        (None, Standing::Waiting) => skwir_core::words!(
            finishing_title_waits_for_server = "Waiting for the server",
            note = "The title of what the desktop shows while an operation waits for its server \
                    and no window is up."
        ),
        (None, Standing::Stopped) => skwir_core::words!(
            finishing_title_stopped = "An operation stopped",
            note = "The title of what the desktop shows of an operation an error stopped while no \
                    window is up."
        ),
        _ => skwir_core::words!(
            finishing_title = "Finishing",
            note = "The title of what the desktop shows while Skwir finishes without its \
                    window."
        ),
    }
    .say();
    let said = summary.as_ref().map_or_else(
        || about.say(),
        |summary| {
            let [said, _, _] = words(under, summary);
            said.say()
        },
    );
    let about = about.say();
    Presence {
        title,
        said,
        about,
        fraction: summary
            .as_ref()
            .filter(|summary| summary.has_share())
            .map(|summary| summary.fraction),
        standing,
        // Pause and Go on reach plans: offered while one runs, not stopping.
        pause: summary
            .filter(|summary| !summary.stopping && !under.plans.is_empty())
            .map(|summary| !summary.paused),
    }
}

/// Open the windows again, or one more: asked by the presence or a notice
/// (`activity`: Activity opens with it), the Dock clicked, or a later
/// launch handed over. With no window up, the windows come back, the
/// active pane showing the launch's folder. With windows up, a launch
/// opens a window on its folder (the startup folder when it gave none),
/// or, as `LAUNCH_OPENS_KEY` says, a tab of the window in use, a bare
/// launch then bringing that window forward (ADR-122); anything else
/// brings the window in use forward.
pub(crate) fn reopen(cx: &mut App, opening: Option<Opening>, activity: bool) {
    let state = cx.global::<Finishing>();
    if state.viewer {
        // A viewer's own program, its presence or a notice clicked: its
        // viewer comes forward, if it is still up; the user's windows are
        // never opened here (ADR-151, 1).
        let token = opening.and_then(|opening| opening.token);
        if let Some(window) = active_handle(cx) {
            let _ = window.update(cx, |_, window, _| {
                window.activate_window_with_token(token.as_deref());
            });
        }
        return;
    }
    let app = Arc::clone(&state.app);
    let (initial, token, launched, to_select) = match opening {
        Some(opening) => (
            opening
                .location
                .map(|arg| crate::location_of(&app, &arg, &opening.cwd)),
            opening.token,
            // A notice clicked, the presence asked: no launch.
            !activity,
            ToSelect {
                select: opening.select,
                properties: opening.properties,
            },
        ),
        None => (None, None, false, ToSelect::default()),
    };
    // A launch goes to a window of the user's own, never to another
    // program's dialog (ADR-141); with none up, those asleep wake, else
    // one opens.
    let window = ordinary_handle(cx);
    if window.is_none() && asleep_windows(cx) {
        if let Some(pane) = show(cx, initial, token, activity) {
            let window = ordinary_handle(cx);
            to_select.shown_in(cx, &app, window, pane);
        }
        return;
    }
    if let Some(window) = window {
        reopen_in(cx, &app, window, initial, token, launched, to_select);
        return;
    }
    let location = initial.unwrap_or_else(|| startup_location(&app));
    open_new(cx, &app, location, token, to_select);
}

/// A launch shown in `window`, the user's own up: brought forward, its
/// location opened in a tab of it or a window of its own as the setting
/// says.
fn reopen_in(
    cx: &mut App,
    app: &Arc<skwir_core::App>,
    window: WindowHandle<Shell>,
    initial: Option<Location>,
    token: Option<String>,
    launched: bool,
    to_select: ToSelect,
) {
    let in_tab = app
        .settings
        .get::<String>(crate::settings::LAUNCH_OPENS_KEY)
        .is_some_and(|opens| opens == crate::settings::LAUNCH_IN_TAB);
    if !launched || (in_tab && initial.is_none()) {
        let _ = window.update(cx, |_, window, _| {
            window.activate_window_with_token(token.as_deref());
        });
        return;
    }
    if in_tab && let Some(location) = initial {
        // What another program asks is shown as it is, with no pane's lens.
        let _ = window.update(cx, |shell, window, cx| {
            let pane = shell.window_pane();
            match shell.app.new_tab_as_kept(Some(pane), location, None, true) {
                Ok((_, pane)) => {
                    shell.app.reveal_names(pane, to_select.select);
                    if to_select.properties {
                        shell.show_properties(window, cx);
                    }
                }
                Err(error) => shell.set_status(Words::of_error(error), true, cx),
            }
            window.activate_window_with_token(token.as_deref());
        });
        return;
    }
    let location = initial.unwrap_or_else(|| startup_location(app));
    open_new(cx, app, location, token, to_select);
}

/// A new window of the user's own, on `location`.
fn open_new(
    cx: &mut App,
    app: &Arc<skwir_core::App>,
    location: Location,
    token: Option<String>,
    to_select: ToSelect,
) {
    match app.open_window(location) {
        Ok((id, _, pane)) => {
            open_window(cx, id, false, token, false, None);
            cx.global_mut::<Finishing>().raised = Some(id);
            let window = cx
                .global::<Finishing>()
                .windows
                .iter()
                .find(|(up, _)| *up == id)
                .map(|(_, handle)| *handle);
            to_select.shown_in(cx, app, window, pane);
        }
        Err(error) => say_in_active(cx, Words::of_error(error)),
    }
}

/// Another program's dialog (ADR-141): a window of its own, on where it
/// starts (`chooser::start_location`). The windows asleep, with none of the
/// user's own up, stay asleep. One already answered (closed meanwhile)
/// opens nothing.
fn open_chooser(cx: &mut App, asking: crate::chooser::Asking) {
    let choosing = asking.choosing.clone();
    if choosing.is_settled() {
        return;
    }
    let state = cx.global_mut::<Finishing>();
    let app = Arc::clone(&state.app);
    let up: HashSet<WindowId> = state.windows.iter().map(|(id, _)| *id).collect();
    {
        let ws = app.workspace.read();
        let own_up = up
            .iter()
            .any(|id| ws.window(*id).is_some_and(WindowTabs::is_own));
        if !own_up {
            state.asleep.extend(
                ws.windows()
                    .iter()
                    .map(|w| w.id)
                    .filter(|id| !up.contains(id)),
            );
        }
    }
    let start = crate::chooser::start_location(&app, choosing.asked(), &asking.gone());
    match app.open_dialog_window(start) {
        Ok((id, _, _)) => {
            if !open_window(cx, id, false, None, false, Some(asking)) {
                choosing.answer(Answer::Failed);
            }
        }
        Err(error) => {
            tracing::warn!("another program's dialog has no window: {error:#}");
            choosing.answer(Answer::Failed);
        }
    }
}

/// The front window up that is the user's own, not another program's
/// dialog (`front_of`): the one used last of them.
fn ordinary_handle(cx: &App) -> Option<WindowHandle<Shell>> {
    let state = cx.global::<Finishing>();
    front_of(&own_windows(state), &by_use(&state.app)).map(|(_, handle)| *handle)
}

/// The windows up that are the user's own: all but those answering
/// another program's dialog (ADR-141), which take nothing that names no
/// window (what asks an answer, what is asked from elsewhere).
fn own_windows(state: &Finishing) -> Vec<(WindowId, WindowHandle<Shell>)> {
    let ws = state.app.workspace.read();
    state
        .windows
        .iter()
        .filter(|(id, _)| ws.window(*id).is_none_or(WindowTabs::is_own))
        .copied()
        .collect()
}

/// Whether windows of the user's own sleep, none being up: `show` wakes
/// them.
fn asleep_windows(cx: &App) -> bool {
    let state = cx.global::<Finishing>();
    let ws = state.app.workspace.read();
    ws.windows()
        .iter()
        .any(|w| w.is_own() && !state.windows.iter().any(|(up, _)| *up == w.id))
}

/// What a launch asks of its folder once shown: another program's files
/// selected there, Properties shown (ADR-140).
#[derive(Default)]
struct ToSelect {
    select: Vec<std::ffi::OsString>,
    properties: bool,
}

impl ToSelect {
    /// Asked of `pane`, in `window`: its names selected once listed.
    fn shown_in(
        self,
        cx: &mut App,
        app: &skwir_core::App,
        window: Option<WindowHandle<Shell>>,
        pane: PaneId,
    ) {
        app.reveal_names(pane, self.select);
        if self.properties
            && let Some(window) = window
        {
            let _ = window.update(cx, Shell::show_properties);
        }
    }
}

/// How far a window opened beside another is put from it, where the
/// system lets a window say where it goes.
const CASCADE: f32 = 32.;

/// The size of a window answering another program's dialog until a
/// dialog was sized (ADR-144, 4), at 100 %: a dialog's, beside the program
/// it answers.
const DIALOG_WIDTH: f32 = 1000.;
const DIALOG_HEIGHT: f32 = 680.;

/// What a window is for, named for the window rules people write (ADR-141,
/// 9): Wayland's toplevel tag, X11's window role. An interface their
/// configuration names: never translated, and renamed only as a breaking
/// change. Every window of the user's own is the main window; every window
/// answering another program's Open or Save dialog, its file chooser,
/// whichever it asks; every window viewing files, a viewer (ADR-151, 3).
const MAIN_WINDOW_TAG: &str = "main window";
const CHOOSER_TAG: &str = "file chooser";
const VIEWER_TAG: &str = "viewer";

/// The tag of a window of `kind` (`MAIN_WINDOW_TAG`, `CHOOSER_TAG`,
/// `VIEWER_TAG`, as the core's window says it, `WindowTabs::kind`), and
/// what it means in the reader's language, which the compositor may show
/// or a screen reader read. Said once each time the languages move
/// (`locale::revision`), as the window's language for assistive technology
/// is (`a11y_language::of_window`): a frame asks it.
fn window_tag(kind: WindowKind) -> gpui::WindowTag {
    thread_local! {
        static SAID: RefCell<Option<(u64, [gpui::SharedString; 3])>> = const { RefCell::new(None) };
    }
    let now = skwir_core::locale::revision();
    let [main, dialog, viewer] = SAID.with(|said| {
        if let Some((at, descriptions)) = said.borrow().as_ref()
            && *at == now
        {
            return descriptions.clone();
        }
        // Text that leaves the window: no mark isolating a name.
        let descriptions = [
            skwir_core::words!(
                window_tag_main = "Main window",
                note = "What an ordinary Skwir window is for, as the desktop may show it (a window rule's list, a screen reader)."
            )
            .say_plain()
            .into(),
            skwir_core::words!(
                window_tag_chooser = "File chooser",
                note = "What a window answering another program's Open or Save dialog is for, as the desktop may show it (a window rule's list, a screen reader)."
            )
            .say_plain()
            .into(),
            skwir_core::words!(
                window_tag_viewer = "File viewer",
                note = "What a window showing one file's preview alone (skwir view) is for, as the desktop may show it (a window rule's list, a screen reader)."
            )
            .say_plain()
            .into(),
        ];
        *said.borrow_mut() = Some((now, descriptions.clone()));
        descriptions
    });
    let (tag, description) = match kind {
        WindowKind::Own => (MAIN_WINDOW_TAG, main),
        WindowKind::Chooser => (CHOOSER_TAG, dialog),
        WindowKind::Viewer => (VIEWER_TAG, viewer),
    };
    gpui::WindowTag {
        tag: tag.into(),
        description,
    }
}

/// Says the window's tag again, its description in the language the
/// window's words are said in now (ADR-141, 9): asked once a frame, as its
/// title is (`Shell::sync_title`), gpui telling the compositor only when it
/// changed. The tag stays the one it opened with.
pub(crate) fn tag_again(window: &mut gpui::Window) {
    let Some(kind) = window.tag().map(|tag| match &*tag.tag {
        CHOOSER_TAG => WindowKind::Chooser,
        VIEWER_TAG => WindowKind::Viewer,
        _ => WindowKind::Own,
    }) else {
        return;
    };
    window.set_tag(window_tag(kind));
}

/// Open a window drawing the core's window `id`, shaped and placed as it
/// was left (restored, reopened), else as the window it was made from,
/// else as the window used last (`Placement::opening`); `split` splits it
/// as that was. What runs is shared: the program finished it without a
/// window. Whether it opened. A window answering another program's dialog
/// (`choosing`, ADR-141) is shaped as the last one, a dialog's size at
/// most, never maximized, the compositor placing it.
fn open_window(
    cx: &mut App,
    id: WindowId,
    split: bool,
    token: Option<String>,
    activity: bool,
    asking: Option<crate::chooser::Asking>,
) -> bool {
    let choosing = asking.as_ref().map(|asking| asking.choosing.clone());
    let state = cx.global::<Finishing>();
    let (app, keymap) = (Arc::clone(&state.app), state.keymap.clone());
    // The first window is timed from the process's start, one opened again
    // from now: the program may have run for hours without one.
    let first_frame = if state.opened == Opened::Never {
        crate::shell::FirstFrame {
            from: state.started,
            after: "start",
        }
    } else {
        crate::shell::FirstFrame {
            from: Instant::now(),
            after: "opening",
        }
    };
    let work = Rc::clone(&state.work);
    let (own, from, kind) = {
        let ws = app.workspace.read();
        let window = ws.window(id);
        (
            window.and_then(|w| w.shape().cloned()),
            window.and_then(WindowTabs::made_from),
            window.map_or(WindowKind::Own, WindowTabs::kind),
        )
    };
    let source = from.and_then(|from| {
        state
            .windows
            .iter()
            .find(|(up, _)| *up == from)
            .map(|(_, handle)| *handle)
    });
    // Its own shape, where it was (restored, reopened; a step from the
    // others when it never said where); else the window it comes from, set
    // a step from it; else the window used last, a step from it while
    // windows are up, where it was when none is.
    let up = !state.windows.is_empty();
    // A dialog's window takes the dialogs' layout (ADR-144, 4 and 5), the
    // compositor placing it; a viewer's, the size the last was left at
    // (ADR-151, 3).
    let dialog = match kind {
        WindowKind::Viewer => Some(crate::session::Session {
            window: Some(crate::viewer::placement(&app)),
            ..crate::session::Session::default()
        }),
        _ => choosing
            .as_ref()
            .map(|c| crate::session::dialog_shape(&app, crate::chooser::asks_pictures(c.asked()))),
    };
    let (shape, cascade) = match own.and_then(crate::session::from_value) {
        _ if dialog.is_some() => (dialog, false),
        Some(own) => {
            let placed = own
                .window
                .as_ref()
                .is_some_and(|window| window.at.is_some());
            (Some(own), up && !placed)
        }
        None => match source.and_then(|h| h.read(cx).ok().map(Shell::session)) {
            Some(source) => (Some(source), true),
            None => (crate::session::restore(&app), up),
        },
    };
    let mut placement = shape
        .as_ref()
        .and_then(|shape| shape.window.clone())
        .unwrap_or(crate::session::Placement {
            width: 1200.,
            height: 800.,
            maximized: false,
            at: None,
        });
    // A dialog's window is the size the dialogs were left at, else a
    // dialog's (ADR-144, 4); never maximized, the compositor placing it.
    if choosing.is_some() {
        let left = shape.as_ref().and_then(|shape| shape.window.as_ref());
        placement = crate::session::Placement {
            width: left.map_or(DIALOG_WIDTH, |left| left.width),
            height: left.map_or(DIALOG_HEIGHT, |left| left.height),
            maximized: false,
            at: None,
        };
    }
    let (displays, primary) = crate::session::Screen::all(cx);
    let opening = placement.opening(
        if cascade { CASCADE } else { 0. },
        &displays,
        primary.as_ref(),
    );
    let start = crate::shell::Start {
        shape,
        split,
        first_frame,
        placed: opening.asked,
    };
    // The system's title bar, or none for skwir's own (ADR-138): what
    // `ui.title_bar` says, asked again as it moves (`Shell::sync`). On
    // macOS and Windows the window is made so (its title bar transparent,
    // or hidden), as asking once it is open would show the other a moment.
    let title_bar = crate::title_bar::TitleBar::read(
        app.settings
            .get::<String>(crate::settings::TITLE_BAR_KEY)
            .as_deref(),
    );
    let asks = title_bar.asks();
    let opened = cx.open_window(
        gpui::WindowOptions {
            window_bounds: Some(opening.bounds),
            display_id: opening.display,
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("skwir".into()),
                appears_transparent: asks == gpui::WindowDecorations::Client,
                ..Default::default()
            }),
            app_id: Some(skwir_core::APP_ID.into()),
            window_decorations: Some(asks),
            // Over the program whose dialog it answers (ADR-141, 9).
            foreign_parent: choosing
                .as_ref()
                .and_then(|c| crate::chooser::foreign_parent(&c.asked().parent_window)),
            // Whether or not it found a parent: where the compositor does
            // not keep a dialog over its asker, a rule naming the tag can.
            tag: Some(window_tag(kind)),
            ..Default::default()
        },
        |window, cx| {
            cx.new(|cx| {
                let mut shell = Shell::new(app, id, start, keymap, work, window, cx);
                // What the window was made asking: not asked again at its
                // first sync, whose answer would wait on the first.
                shell.prefs.title_bar = title_bar;
                shell.title_bar.answered = title_bar;
                if let Some(asking) = asking.clone() {
                    shell.answer_dialog(asking, window, cx);
                }
                // A viewer's draws its preview alone from its first frame
                // (ADR-151, 3); its files follow (`open_viewer`).
                if kind == WindowKind::Viewer {
                    shell.view_files(Vec::new(), None, None, cx);
                }
                shell
            })
        },
    );
    let window = match opened {
        // The first window drew once Skwir started again in software: the
        // cache remembers this machine, whose later starts draw in software
        // at once (`rendering::remember`, a file written apart).
        Ok(window)
            if cx.global::<Finishing>().opened == Opened::Never
                && skwir_platform::rendering::restarted() =>
        {
            let remembered = std::thread::Builder::new()
                .name("skwir-software".into())
                .spawn(|| {
                    if let Err(error) = skwir_platform::rendering::remember() {
                        tracing::warn!("drawing in software not remembered: {error}");
                    }
                });
            if let Err(error) = remembered {
                tracing::warn!("drawing in software not remembered: {error}");
            }
            window
        }
        Ok(window) => window,
        // At start, nothing can go on without it.
        Err(error) if cx.global::<Finishing>().opened == Opened::Never => {
            // No GPU could draw it (one too old for what gpui asks, issue
            // #34): once, Skwir starts again in place, drawing in software
            // (`rendering`); where the cache remembers that, or the user
            // asked, it already does. What failed then is said as before.
            // Only where nothing asked otherwise: a user's own value (`0`
            // included, which keeps software out) or Skwir's own (started
            // again, or remembered) says what failed as before.
            #[cfg(target_os = "linux")]
            if std::env::var_os(skwir_platform::rendering::SOFTWARE).is_none() {
                tracing::warn!("the window could not open ({error:#}): starting again in software");
                let failed = skwir_platform::rendering::start_again_in_software();
                tracing::error!("could not start again in software: {failed}");
            }
            panic!("open window: {error:#}")
        }
        Err(error) => {
            tracing::error!("a window could not open: {error:#}");
            // Out of the core: it would stay the active window, and be
            // asked to open again at every wake (the last one stays).
            let app = Arc::clone(&cx.global::<Finishing>().app);
            if let Err(error) = app.close_window(id) {
                tracing::warn!("a window that did not open closes: {error:#}");
            }
            return false;
        }
    };
    tracing::debug!(
        ms = first_frame.from.elapsed().as_millis() as u64,
        after = first_frame.after,
        "window opened"
    );
    let state = cx.global_mut::<Finishing>();
    state.opened = state
        .opened
        .max(if choosing.is_some() || kind != WindowKind::Own {
            Opened::Apart
        } else {
            Opened::Own
        });
    // A request that came as the program ended unasked opened this: it
    // was asked after all.
    ENDED_UNASKED.store(false, Ordering::Release);
    // Gone as it was made: another program closed its dialog meanwhile,
    // which the window answers as it is made (`Shell::answer_dialog`), its
    // core window going with it. It left before it was up: never one of the
    // windows up, and gpui lets go of it now.
    if state.app.workspace.read().window(id).is_none() {
        tracing::debug!("a window went as it was made");
        let _ = window.update(cx, |_, window, _| window.remove_window());
        return true;
    }
    state.windows.push((id, window));
    if state.shown.take().is_some() {
        state.work.borrow().present(None);
    }
    let _ = window.update(cx, |shell, window, cx| {
        // Saving for another program, the name it is saved under takes the
        // keyboard; else the files.
        if !shell.chooser_focus(window, cx) && !shell.viewer_focus(window, cx) {
            window.focus(&shell.ui().focus, cx);
        }
        cx.activate(true);
        if token.is_some() {
            window.activate_window_with_token(token.as_deref());
        }
        // Opened for what runs: Activity shows it, once the strip it opens
        // above is laid out.
        if activity {
            cx.on_next_frame(window, |shell, window, cx| {
                if !shell.activity_open() {
                    shell.toggle_activity(&serde_json::json!({}), window, cx);
                }
            });
        }
    });
    true
}

/// macOS asks whether the program may quit (Quit from the Dock, logging
/// out, restarting): yes when nothing is under way; else no, and the
/// window, opened again if need be, asks the user as Quit does. A log out
/// is then cancelled, the system saying by which program.
pub(crate) fn may_quit(cx: &mut App) -> bool {
    let Some(state) = cx.try_global::<Finishing>() else {
        return true;
    };
    if state.quitting || state.stopping {
        return true;
    }
    let busy = under_way(&state.app) || !state.app.plugins.being_edited().is_empty();
    // A viewer's own program, its window gone, has none to ask in, nor
    // opens the user's (ADR-151, 1): it ends as a signal ends it, what runs
    // stopped.
    if !busy || (state.viewer && state.windows.is_empty()) {
        cx.global_mut::<Finishing>().quitting = true;
        return true;
    }
    if cx.global::<Finishing>().windows.is_empty() {
        show(cx, None, None, false);
    }
    // Asked in a window of the user's own, where one is up.
    if let Some(window) = ordinary_handle(cx).or_else(|| active_handle(cx)) {
        // The system's Quit, not the user's: the tabs' question is not
        // asked (`shell::leaving`), only what runs.
        let _ = window.update(cx, |shell, window, cx| {
            window.activate_window();
            shell.quit_asked(window, cx);
        });
    }
    false
}

/// How long a restart waits for the program to let go of later launches
/// (`LetGo::wait`): beyond what the pipe's end takes on Windows.
const RESTART_LET_GO: Duration = Duration::from_secs(3);

/// Start `program` again as this one ends (`ui.restart`).
pub(crate) fn restart_at_end(cx: &mut App, program: std::path::PathBuf) {
    if cx.has_global::<Finishing>() {
        cx.global_mut::<Finishing>().restart = Some(program);
    }
}

/// Whether a window answers another program's dialog (ADR-141).
pub(crate) fn answers_a_dialog(app: &skwir_core::App) -> bool {
    app.workspace
        .read()
        .windows()
        .iter()
        .any(skwir_core::workspace::WindowTabs::chooses)
}

/// Whether a window views files for another program's launch (ADR-151):
/// it stays while the launch waits for it, so the program would too.
pub(crate) fn views_files(app: &skwir_core::App) -> bool {
    app.workspace
        .read()
        .windows()
        .iter()
        .any(skwir_core::workspace::WindowTabs::views)
}

/// End the program: what the desktop shows of it taken back and the last
/// notice told, then gpui's quit, whose handler stops what still runs
/// (`lib.rs`, `wind_down`).
fn quit(cx: &mut App) {
    let state = cx.global_mut::<Finishing>();
    state.quitting = true;
    // Aside as well: the thread lets go of the marker as the plans stop,
    // and a bus that does not answer cannot hold the program's end.
    let let_go = stop_taking_over(&state.takers);
    // A restart's program, once this one takes no launch over: it takes
    // launches over itself. Of the same build (a restart asked with no
    // update), it would otherwise find this one's name or marker still
    // there, be refused, and stay a program of its own that takes none
    // (ADR-122); the window is gone already, the wait no one's.
    if let Some(program) = state.restart.take() {
        if !let_go.is_none_or(|let_go| let_go.wait(RESTART_LET_GO)) {
            tracing::warn!("restarting before the program let go of later launches");
        }
        let mut command = skwir_platform::process::command(&program);
        if let Err(error) = skwir_platform::process::spawn_detached(&mut command) {
            tracing::warn!("the restart did not start Skwir again: {error}");
        }
    }
    {
        let mut work = state.work.borrow_mut();
        if state.shown.take().is_some() {
            work.present(None);
        }
        work.finish(TOLD_WITHIN);
    }
    let (decoded, skipped, bytes) = state.app.thumbnails.stats();
    tracing::info!(decoded, skipped, cached_bytes = bytes, "thumbnail stats");
    cx.quit();
}

/// SIGTERM (a log out, a shutdown going on anyway), SIGINT and SIGHUP stop
/// what runs and end the program, as Stop and quit does: what a copy was in
/// the middle of is taken back rather than left for the next start to
/// sweep. Asked twice, the program ends at once.
#[cfg(unix)]
fn end_on_signals(app: &skwir_core::App, ending: &Arc<AtomicBool>) {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    let mut signals = match signal_hook::iterator::Signals::new([SIGTERM, SIGINT, SIGHUP]) {
        Ok(signals) => signals,
        Err(error) => {
            tracing::debug!("signals end the program at once: {error}");
            return;
        }
    };
    let (wake, ending) = (app.waker_handle(), Arc::clone(ending));
    let started = std::thread::Builder::new()
        .name("skwir-signals".into())
        .spawn(move || {
            for signal in signals.forever() {
                if ending.swap(true, Ordering::AcqRel) {
                    std::process::exit(128 + signal);
                }
                tracing::info!(signal, "asked to end: stopping what runs");
                wake();
            }
        });
    if let Err(error) = started {
        tracing::debug!("signals end the program at once: {error}");
    }
}

#[cfg(test)]
mod tests {
    use skwir_core::words::Words;
    use std::time::Duration;

    use skwir_core::op::{PlanId, RunKind, Transfer};
    use skwir_core::workspace::WindowId;
    use skwir_platform::desktop::Standing;

    use super::{front_of, presence, said_in, sort_asked_meanwhile};
    use crate::activity::{Stopped, Under};
    use crate::toast::Running;
    use crate::work::Work;

    fn copying(plan: u64, title: &str, paused: bool) -> (Running, Transfer) {
        let mut running = Running::for_test(PlanId(plan), title, RunKind::Apply, 3);
        running.paused = paused;
        let transfer = Transfer {
            done: 1 << 30,
            planned: Some(4 << 30),
            left: Some(Duration::from_secs(170)),
            ..Transfer::default()
        };
        (running, transfer)
    }

    /// The folder asked at start is shown in the pane and in those of its
    /// split that show nothing; one that cannot be shown is told once,
    /// whatever the panes, the others left as they were.
    #[test]
    fn a_folder_asked_at_start_is_shown_in_every_empty_pane_or_told_once() {
        use skwir_core::Location;
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(
            tmp.path().join("state"),
        ))
        .unwrap();
        let first = app.workspace.read().active_id();
        let others = {
            let mut ws = app.workspace.write();
            [ws.add_pane(), ws.add_pane()]
        };
        let shown = |pane| {
            app.workspace
                .read()
                .pane(pane)
                .and_then(|p| p.location().cloned())
        };
        let nowhere = Location::new("no-such-scheme", "/field notes");
        let (pane, failed) = super::show_asked(&app, first, &others, &nowhere);
        assert_eq!(pane, None);
        assert!(failed.is_some(), "told");
        assert!(
            [first, others[0], others[1]]
                .iter()
                .all(|p| shown(*p).is_none()),
            "the others not asked"
        );
        let folder = Location::from_path(tmp.path());
        let (pane, failed) = super::show_asked(&app, first, &others, &folder);
        assert_eq!(pane, Some(first));
        assert!(failed.is_none());
        assert!(
            [first, others[0], others[1]]
                .iter()
                .all(|p| shown(*p).as_ref() == Some(&folder)),
            "every pane shows it"
        );
    }

    /// What names no window goes to the active window while it is up, else
    /// to the one used last that is up, else the one opened last: never to
    /// one that did not open. Another program's dialog in use, the user's
    /// own front window is the one they used last of theirs.
    #[test]
    fn what_names_no_window_goes_to_one_that_is_up() {
        let up = [(WindowId(1), "first"), (WindowId(2), "second")];
        let front = |used: &[u32]| {
            let used: Vec<WindowId> = used.iter().copied().map(WindowId).collect();
            front_of(&up, &used).map(|(_, name)| *name)
        };
        assert_eq!(front(&[1, 2]), Some("first"));
        assert_eq!(front(&[2, 1]), Some("second"));
        assert_eq!(front(&[9, 1, 2]), Some("first"), "a dialog in use");
        assert_eq!(front(&[9]), Some("second"), "none of them up");
        assert_eq!(front_of::<&str>(&[], &[WindowId(1)]), None);
    }

    /// What a window's action says is said there, a dialog's window too,
    /// though a window of the user's own is in front: Recent Folders' Clear
    /// and its Undo, which runs only where the dialog is (ADR-144, 2). What
    /// no window said, or one gone, goes to the front; a question that stays
    /// only to the user's own, waiting while none is up.
    #[test]
    fn what_a_window_says_goes_to_that_window() {
        use skwir_core::workspace::PaneId;
        let (own, dialog) = (WindowId(1), WindowId(2));
        let in_window = std::collections::HashMap::from([(PaneId(10), own), (PaneId(20), dialog)]);
        let said =
            |pane, stays, own_front, front| said_in(pane, stays, &in_window, own_front, front);
        assert_eq!(said(Some(PaneId(20)), false, Some(own), own), Some(dialog));
        assert_eq!(said(Some(PaneId(10)), false, Some(own), dialog), Some(own));
        assert_eq!(said(None, false, Some(own), own), Some(own), "no window's");
        assert_eq!(
            said(Some(PaneId(30)), false, Some(own), own),
            Some(own),
            "gone"
        );
        assert_eq!(
            said(None, false, None, dialog),
            Some(dialog),
            "dialogs alone"
        );
        assert_eq!(said(Some(PaneId(20)), true, Some(own), own), Some(own));
        assert_eq!(said(Some(PaneId(20)), true, None, dialog), None, "waits");
    }

    /// Started by the bus without a window, a script's request starts no
    /// window system: it waits, and Quit ends the program there, once the
    /// taking over has settled, with the status the bus is told; what waited
    /// goes with it.
    #[test]
    fn quit_ends_a_program_the_bus_started_with_no_window_system() {
        use skwir_core::command::Invocation;
        skwir_platform::handover::keep_apart();
        let tmp = tempfile::tempdir().unwrap();
        let app = std::sync::Arc::new(
            skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap(),
        );
        let (wake, wakes) = flume::bounded::<()>(1);
        app.set_waker(Some(std::sync::Arc::new(move || {
            let _ = wake.try_send(());
        })));
        app.request_front(Invocation::new("ui.toggle_sidebar"));
        app.request_front(Invocation::new("ui.quit"));
        let waited = super::wait_asked(
            &app,
            &wakes,
            std::sync::Arc::default(),
            super::Windowless::Portal,
        );
        assert!(waited.is_none(), "ended where it waited");
        assert!(
            super::ended_unasked(),
            "the bus is told it answered nothing"
        );
        assert!(app.take_front_requests().is_empty(), "nothing left asked");
    }

    /// The program's end waits for what must be written, whatever thread
    /// writes it, a bound at most: a skwir the bus started for one dialog
    /// would otherwise end before the files chosen join the recently used.
    #[test]
    fn the_end_waits_for_what_must_be_written() {
        use super::{Writing, wait_written};
        assert!(wait_written(Duration::ZERO), "nothing under way");
        let writing = Writing::new();
        let written = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            drop(writing);
        });
        assert!(wait_written(Duration::from_secs(10)), "waited for");
        written.join().unwrap();
        let stuck = Writing::new();
        assert!(!wait_written(Duration::from_millis(20)), "a bound at most");
        drop(stuck);
        assert!(wait_written(Duration::ZERO));
    }

    /// What says a program started without a window is over: never while
    /// it passes a request on (`passing`), whatever its wait says. What
    /// sets the two, `a_program_passing_a_request_on_ends_once_it_is_passed`.
    #[test]
    fn a_program_passing_a_request_on_is_not_over() {
        use std::sync::atomic::Ordering;
        let takers = super::Takers::new(std::sync::Arc::default(), true);
        assert!(!takers.over(), "nothing said yet");
        takers.passing.store(true, Ordering::Release);
        takers
            .windowless
            .as_ref()
            .unwrap()
            .store(true, Ordering::Release);
        assert!(!takers.over(), "passing a request on");
        takers.passing.store(false, Ordering::Release);
        assert!(takers.over());
        assert!(!super::Takers::new(std::sync::Arc::default(), false).over());
    }

    /// A notice clicked goes to the window whose work it told of while it
    /// is up, Activity open unless that is a dialog's (FN-2); else to the
    /// user's front window; with only dialogs up, a dialog's work brings
    /// one forward, the user's windows asleep staying so, and what is the
    /// user's (or names no window) brings them back, as with none up.
    #[test]
    fn a_notice_clicked_goes_to_the_window_whose_work_it_told_of() {
        use super::{NoticeGoes, Told, notice_goes};
        let (own, dialog, other) = (WindowId(1), WindowId(2), WindowId(3));
        let of = |window, dialog| {
            Some(Told {
                plan: PlanId(7),
                window,
                dialog,
            })
        };
        // Both up.
        let up = [own, dialog];
        assert_eq!(
            notice_goes(of(dialog, true), &up, Some(own), Some(own)),
            NoticeGoes::To(dialog, false),
            "the dialog's, no Activity"
        );
        assert_eq!(
            notice_goes(of(own, false), &up, Some(own), Some(dialog)),
            NoticeGoes::To(own, true)
        );
        assert_eq!(
            notice_goes(None, &up, Some(own), Some(dialog)),
            NoticeGoes::To(own, true),
            "naming no window: the user's"
        );
        // The dialog that asked it gone: the user's front window.
        assert_eq!(
            notice_goes(of(other, true), &up, Some(own), Some(dialog)),
            NoticeGoes::To(own, true)
        );
        // Dialogs alone up.
        let up = [dialog];
        assert_eq!(
            notice_goes(of(dialog, true), &up, None, Some(dialog)),
            NoticeGoes::To(dialog, false)
        );
        assert_eq!(
            notice_goes(of(other, true), &up, None, Some(dialog)),
            NoticeGoes::To(dialog, false),
            "another dialog's work: the user's windows stay asleep"
        );
        assert_eq!(
            notice_goes(of(own, false), &up, None, Some(dialog)),
            NoticeGoes::Back,
            "the user's work: their windows back"
        );
        assert_eq!(notice_goes(None, &up, None, Some(dialog)), NoticeGoes::Back);
        // None up.
        assert_eq!(
            notice_goes(of(dialog, true), &[], None, None),
            NoticeGoes::Back
        );
    }

    /// The bus as a skwir it started finds it while another Skwir holds
    /// launches: what it passes on there waits for the test's answer (a
    /// sender dropped: a panic as it is passed on).
    struct Relay {
        asked: flume::Sender<()>,
        answer: flume::Receiver<bool>,
    }

    impl super::Handing for Relay {
        fn take(
            &self,
            _: impl Fn(skwir_platform::handover::Opening) + Send + Sync + 'static,
            _: impl Fn(skwir_platform::chooser::Choosing) + Send + Sync + 'static,
            _: impl Fn(skwir_platform::handover::Viewed) + Send + Sync + 'static,
        ) -> Result<skwir_platform::handover::TakingOver, skwir_platform::handover::NotTaken>
        {
            Err(skwir_platform::handover::NotTaken::Elsewhere)
        }

        fn pass_on(
            &self,
            _: Option<skwir_platform::handover::Opening>,
            _: Option<super::Windowless>,
            _: Duration,
        ) -> bool {
            self.asked.send(()).unwrap();
            self.answer
                .recv()
                .expect("passing the request on fails (the test's stand-in)")
        }

        fn asked_within(&self) -> Duration {
            Duration::from_millis(20)
        }
    }

    /// An edit that could not end keeps the program without a window, and
    /// asks for the user; one ending is under way, and asks nothing yet.
    #[test]
    fn an_edit_that_cannot_end_keeps_the_program_and_asks() {
        use skwir_core::plugin::{Group, Plugin};
        struct Editing(std::sync::atomic::AtomicBool);
        impl Plugin for Editing {
            fn id(&self) -> &'static str {
                "test.editing"
            }
            fn title(&self) -> Words {
                Words::as_written("Editing")
            }
            fn group(&self) -> Option<Group> {
                None
            }
            fn register(&self, _app: &skwir_core::App) {}
            fn being_edited(&self) -> Vec<std::path::PathBuf> {
                let edited = self.0.load(std::sync::atomic::Ordering::Relaxed);
                edited
                    .then(|| "/docs/diary.txt.age".into())
                    .into_iter()
                    .collect()
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let editing = std::sync::Arc::new(Editing(true.into()));
        app.plugins.add(
            std::sync::Arc::clone(&editing) as std::sync::Arc<dyn Plugin>,
            &app,
        );
        let work = Work::default();
        let task = app
            .tasks
            .start(Words::as_written("Encrypt"), app.lifetime().child());
        assert!(super::keeps(&app, &work));
        assert!(!super::asks(&app), "it is still ending");
        drop(task);
        assert!(super::keeps(&app, &work) && super::asks(&app));
        editing.0.store(false, std::sync::atomic::Ordering::Relaxed);
        assert!(!super::keeps(&app, &work) && !super::asks(&app));
    }

    /// A program the bus started without a window, passing its request on
    /// to the Skwir that holds launches (RC-1), is never ended by its own
    /// wait while the request waits there: it ends once the request was
    /// taken there (`handed_away`), at once where none came to pass on,
    /// and after its wait where passing it on failed (a panic on that
    /// thread, FN-1): never a program that waits for good.
    #[test]
    fn a_program_passing_a_request_on_ends_once_it_is_passed() {
        use std::sync::atomic::Ordering;
        let tmp = tempfile::tempdir().unwrap();
        let app = std::sync::Arc::new(
            skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap(),
        );
        let until = |what: &dyn Fn() -> bool, said: &str| {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            while !what() {
                assert!(std::time::Instant::now() < deadline, "{said}");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        for answer in [Some(true), Some(false), None] {
            let takers = super::Takers::new(std::sync::Arc::default(), true);
            let (asked, asking) = flume::bounded(1);
            let (answering, answered) = flume::bounded(1);
            super::take_over_by(
                &app,
                &takers,
                None,
                Some(super::Windowless::Portal),
                Relay {
                    asked,
                    answer: answered,
                },
            );
            let passing = || takers.passing.load(Ordering::Acquire);
            assert!(passing(), "from the start");
            asking.recv_timeout(Duration::from_secs(10)).unwrap();
            // Ten times its own wait, the request still waiting there: no
            // wait of its own runs.
            std::thread::sleep(Duration::from_millis(200));
            assert!(passing() && !takers.over(), "{answer:?}: passing it on");
            match answer {
                Some(taken) => answering.send(taken).unwrap(),
                None => drop(answering),
            }
            until(&|| !passing(), "let go of");
            let handed = takers.handed_away.load(Ordering::Acquire);
            match answer {
                Some(true) => {
                    assert!(handed);
                    // What ends it is its request taken there, no wait.
                    std::thread::sleep(Duration::from_millis(100));
                    assert!(!takers.over());
                }
                Some(false) => assert!(!handed && takers.over(), "none came: over at once"),
                None => {
                    assert!(!handed);
                    until(&|| takers.over(), "over after its wait");
                }
            }
        }
    }

    /// The tags are an interface people's window rules name (ADR-141, 9):
    /// never translated, renamed only as a breaking change. The description
    /// beside is the reader's language, said again when it moves.
    #[test]
    fn a_window_s_tag_stays_and_its_description_follows_the_language() {
        use super::{CHOOSER_TAG, MAIN_WINDOW_TAG, VIEWER_TAG, WindowKind, window_tag};
        assert_eq!(MAIN_WINDOW_TAG, "main window");
        assert_eq!(CHOOSER_TAG, "file chooser");
        assert_eq!(VIEWER_TAG, "viewer");
        skwir_core::locale::set_chosen(None);
        skwir_core::locale::set_system(Vec::new());
        let main = window_tag(WindowKind::Own);
        let chooser = window_tag(WindowKind::Chooser);
        let viewer = window_tag(WindowKind::Viewer);
        assert_eq!(&*main.tag, "main window");
        assert_eq!(&*main.description, "Main window");
        assert_eq!(&*chooser.tag, "file chooser");
        assert_eq!(&*chooser.description, "File chooser");
        assert_eq!(&*viewer.tag, "viewer");
        assert_eq!(&*viewer.description, "File viewer");
        skwir_core::locale::set_chosen(Some(skwir_core::words::PSEUDO.into()));
        let pseudo = window_tag(WindowKind::Chooser);
        assert_eq!(pseudo.tag, chooser.tag, "never translated");
        assert_ne!(pseudo.description, chooser.description, "said again");
        skwir_core::locale::set_chosen(None);
        assert_eq!(window_tag(WindowKind::Chooser), chooser);
    }

    /// What scripts ask of the window while none of the user's own is up:
    /// Quit is done now, Close window let go, never left for a window
    /// opened later; the rest waits, in the order asked.
    #[test]
    fn what_ends_a_window_never_waits_for_one() {
        use skwir_core::command::Invocation;
        let asked = [
            "ui.toggle_sidebar",
            "ui.close_window",
            "ui.quit",
            "ui.palette",
        ]
        .map(Invocation::new)
        .to_vec();
        let (quit, waiting) = sort_asked_meanwhile(asked);
        assert!(quit);
        let names: Vec<&str> = waiting.iter().map(|asked| &*asked.name).collect();
        assert_eq!(names, ["ui.toggle_sidebar", "ui.palette"]);
        let (quit, waiting) = sort_asked_meanwhile(vec![Invocation::new("ui.close_window")]);
        assert!(!quit);
        assert!(waiting.is_empty());
    }

    /// Without a window, the presence says what runs as the strip does,
    /// and offers what the menu can do with it.
    #[test]
    fn the_presence_says_what_runs_as_the_strip_does() {
        let work = Work::default();
        let one = Under {
            plans: vec![copying(1, "copy 3 items to Backup", false)],
            tasks: Vec::new(),
            ended: 0,
            waiting: 0,
            next: None,
        };
        let shown = presence(&work, &one, false);
        assert_eq!(shown.title, "Finishing 1 operation");
        assert_eq!(shown.about, "Copy 3 items to Backup");
        assert_eq!(
            shown.said,
            "Copy 3 items to Backup · 25% · about 3\u{a0}min left"
        );
        assert_eq!(shown.standing, Standing::Running);
        assert_eq!(shown.pause, Some(true), "Pause all");
        assert!((shown.fraction.unwrap() - 0.25).abs() < 1e-6);

        let paused = Under {
            plans: vec![
                copying(1, "copy 3 items to Backup", true),
                copying(2, "copy 1 item to Stick", true),
            ],
            tasks: Vec::new(),
            ended: 0,
            waiting: 0,
            next: None,
        };
        let shown = presence(&work, &paused, false);
        assert_eq!(shown.title, "Finishing 2 operations");
        assert_eq!(shown.about, "2 operations: paused");
        assert_eq!(shown.standing, Standing::Paused);
        assert_eq!(shown.pause, Some(false), "Go on");
    }

    /// While only something waits its turn, the presence says so, draws no
    /// share until something of the spell ended, and offers no Pause:
    /// there is nothing to pause.
    #[test]
    fn the_presence_says_what_waits_with_nothing_running() {
        let work = Work::default();
        let first = Under {
            plans: Vec::new(),
            tasks: Vec::new(),
            ended: 0,
            waiting: 2,
            next: None,
        };
        let shown = presence(&work, &first, false);
        assert_eq!(shown.title, "Finishing 2 operations");
        assert_eq!(shown.about, "Waiting its turn");
        assert_eq!(shown.said, "2 waiting");
        assert_eq!(shown.standing, Standing::Running);
        assert_eq!(shown.fraction, None, "no share yet");
        assert_eq!(shown.pause, None, "nothing to pause");

        let between = Under {
            ended: 1,
            waiting: 1,
            next: None,
            ..first
        };
        let shown = presence(&work, &between, false);
        assert_eq!(shown.title, "Finishing 1 operation");
        assert_eq!(shown.said, "1 of 2 · 50% · 1 waiting");
        assert!((shown.fraction.unwrap() - 0.5).abs() < 1e-6);
        assert_eq!(shown.pause, None);
    }

    /// What keeps the program with nothing running says so: a question
    /// first, then an action stopped since the window closed.
    #[test]
    fn the_presence_says_why_it_stays_with_nothing_running() {
        let mut work = Work::default();
        let nothing = Under {
            plans: Vec::new(),
            tasks: Vec::new(),
            ended: 0,
            waiting: 0,
            next: None,
        };
        work.stopped = Some(Stopped::new(
            PlanId(5),
            &Words::as_written("copy 3 items to Backup"),
            true,
        ));
        let shown = presence(&work, &nothing, false);
        assert_eq!(shown.standing, Standing::Stopped);
        assert_eq!(shown.title, "An operation stopped");
        assert_eq!(shown.about, "Copy 3 items to Backup: stopped");
        assert_eq!(shown.fraction, None);
        assert_eq!(shown.pause, None, "nothing to pause");

        let shown = presence(&work, &nothing, true);
        assert_eq!(shown.standing, Standing::Asks);
        assert_eq!(shown.title, "An operation needs an answer");
        assert_eq!(shown.about, "Open Skwir to answer");
    }
}
