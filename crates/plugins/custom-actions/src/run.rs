//! Running an action: what it is given and where, taken when it is asked,
//! then run off the window's thread in the lane of where it runs.

use crate::action::{Action, Applies, Count, Runs, Told};
use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, Outcome};
use skwir_core::op::EntryArg;
use skwir_core::words;
use skwir_core::words::{List, Name, Words};
use skwir_core::workspace::PaneId;
use skwir_platform::process;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// How much an action whose output is copied may write, all its runs
/// together, and each run to its errors. It may run as long as it takes:
/// Activity shows it, with Cancel.
pub(crate) const OUTPUT_SIZE: u64 = 1 << 20;

/// How many of one request's runs in the background (`%f`'s, one a file)
/// run at once: a selection of thousands starts them in turns, the others
/// as those end. Each request counts its own: a program with a window of
/// its own may stay open for hours, and never holds back another action.
pub(crate) const BACKGROUND_AT_ONCE: usize = 16;

/// What an action is run on, taken when it is asked.
struct Asked {
    action: Action,
    /// Where it runs.
    dir: PathBuf,
    files: Vec<PathBuf>,
    /// The types of those the pane lists, as their names say, and what it
    /// has whatever its name (a folder).
    typed: Vec<(OsString, Option<&'static str>)>,
    /// Those it does not list (named by a script or an agent), typed where
    /// it runs, as they lead.
    unlisted: Vec<PathBuf>,
}

/// Run the action `id` on `entries`, else the pane's selection (the
/// folder it shows, for an action of the folder's background). From the
/// window, it runs on a worker and says what failed; elsewhere (an agent,
/// a script), here, its output the answer.
pub fn run(
    app: &App,
    actions: Vec<Action>,
    id: &str,
    pane: Option<PaneId>,
    entries: Vec<EntryArg>,
    lifetime: CancelToken,
) -> anyhow::Result<Outcome> {
    let Some(action) = actions.into_iter().find(|a| a.id == id) else {
        anyhow::bail!(words!(
            custom_actions_no_such =
                "no custom action has the id { $id }: it may have been removed",
            id = Name(id.to_owned()),
            note = "A key or a script ran a custom action that is no longer in the list. id: what names it, as written."
        ));
    };
    anyhow::ensure!(
        action.enabled,
        words!(
            custom_actions_off = "{ $action } is turned off",
            action = action.named(),
            note = "A key or a script ran a custom action the user turned off in its list."
        )
    );
    let asked = gather(app, action, app.pane_or_active(pane), entries)?;
    // What Cancel in Activity stops: this run alone.
    let stop = lifetime.child();
    if !skwir_core::scheduler::on_window_thread() {
        return Ok(match carry_out(app, &asked, &stop)? {
            Some(text) => Outcome::Clipboard {
                said: copied(&asked.action),
                text,
            },
            None => Outcome::Done,
        });
    }
    let weak = app.weak();
    let lane = skwir_core::fs::reach::lane(&asked.dir);
    app.scheduler.spawn_in(
        lane,
        skwir_core::scheduler::Priority::Visible,
        crate::RUN,
        lifetime,
        move || {
            let Some(app) = weak.upgrade() else {
                return;
            };
            if let Err(error) = holds(&asked) {
                app.notify(NotifyLevel::Error, failed(&asked.action, error));
                return;
            }
            if !asked.action.runs.waits() {
                told(&app, &asked, &stop, carried(&app, &asked, &stop));
                return;
            }
            // Waited for to its end on a thread of its own: a job would
            // hold its worker for as long as the programs run, and a
            // remote's lane, which runs two of its jobs at once, with it.
            let action = asked.action.clone();
            let waits = std::thread::Builder::new()
                .name("skwir-action".into())
                .spawn(move || {
                    if let Some(app) = weak.upgrade() {
                        told(&app, &asked, &stop, carried(&app, &asked, &stop));
                    }
                });
            if let Err(error) = waits {
                app.notify(NotifyLevel::Error, failed(&action, error.into()));
            }
        },
    );
    Ok(Outcome::Done)
}

/// Say in the window how a run asked there went: what it wrote copied,
/// or why it failed.
fn told(app: &App, asked: &Asked, stop: &CancelToken, result: anyhow::Result<Option<String>>) {
    match result {
        Ok(Some(text)) => app.request_front(Invocation::with_args(
            "ui.copy_text",
            &serde_json::json!({ "text": text, "what": copied(&asked.action).to_data() }),
        )),
        Ok(None) => {}
        // Stopped from Activity, or the plugin let go of: no news to the
        // one who stopped it.
        Err(error) if stop.is_cancelled() => drop(error),
        Err(error) => app.notify(NotifyLevel::Error, failed(&asked.action, error)),
    }
}

/// "Copied the output of …", what is put on the clipboard.
fn copied(action: &Action) -> Words {
    words!(
        custom_actions_copied = "the output of { $action }",
        action = action.named(),
        note = "What was put on the clipboard, placed in the window's “Copied …”: what a custom action wrote. action: its name, as the user wrote it."
    )
}

fn failed(action: &Action, error: anyhow::Error) -> Words {
    words!(
        custom_actions_failed = "{ $action } did not run: { $error }",
        action = action.named(),
        error = error,
        note = "A custom action could not be started, or ended with an error. action: its name, as the user wrote it; error: why."
    )
}

/// What `action` is run on and where, from what the window shows.
fn gather(
    app: &App,
    action: Action,
    pane: PaneId,
    entries: Vec<EntryArg>,
) -> anyhow::Result<Asked> {
    if action.applies == Applies::Here {
        let folder = match entries.into_iter().next() {
            Some(entry) => entry.into_ref()?.path,
            // The folder shown; the Folders pane's under its cursor
            // (ADR-154, 7).
            None => app.works_in(pane)?,
        };
        admitted(&folder)?;
        return Ok(Asked {
            action,
            dir: folder.clone(),
            files: vec![folder],
            typed: Vec::new(),
            unlisted: Vec::new(),
        });
    }
    let refs = app.targets(Some(pane), entries)?;
    let (mut typed, mut unlisted) = (Vec::new(), Vec::new());
    {
        let ws = app.workspace.read();
        let listed = ws.pane(pane);
        for r in &refs {
            match listed.and_then(|p| p.entry_at(r.id, &r.path)) {
                Some(entry) => typed.push((entry.type_name().to_owned(), entry.inode_type())),
                None => unlisted.push(r.path.clone()),
            }
        }
    }
    let dir = match skwir_core::app::common_parent(refs.iter().map(|r| r.path.as_path())) {
        Some(dir) => dir,
        None => app.work_dir(pane)?,
    };
    admitted(&dir)?;
    Ok(Asked {
        action,
        dir,
        files: refs.into_iter().map(|r| r.path).collect(),
        typed,
        unlisted,
    })
}

/// Refuse an agent's call the folder an action would run in, where it is
/// private (ADR-044): the folder shown, or the one its files share, is no
/// argument the agent wrote, which the control plugin checked, and what
/// runs there answers the agent (its output copied).
fn admitted(dir: &Path) -> anyhow::Result<()> {
    match skwir_core::permissions::agent_call() {
        Some(privacy) => privacy.checker().admits(dir),
        None => Ok(()),
    }
}

/// Whether what it is given is what it applies to: a menu asked before it
/// showed the action, a key or the palette did not.
fn holds(asked: &Asked) -> anyhow::Result<()> {
    let action = &asked.action;
    if action.applies == Applies::Here {
        return Ok(());
    }
    let mut typed = asked.typed.clone();
    for path in &asked.unlisted {
        typed.push(type_of(path));
    }
    let n = asked.files.len();
    let dirs = typed
        .iter()
        .filter(|(_, inode)| *inode == Some("inode/directory"))
        .count();
    let said = match (action.applies, action.count) {
        (Applies::Files, _) if dirs > 0 => Some(words!(
            custom_actions_for_files = "{ $action } is for files",
            action = action.named(),
            note = "A custom action for files was asked for a folder (by a key or the palette)."
        )),
        (Applies::Folders, _) if dirs < n => Some(words!(
            custom_actions_for_folders = "{ $action } is for folders",
            action = action.named(),
            note = "A custom action for folders was asked for a file (by a key or the palette)."
        )),
        (_, Count::One) if n != 1 => Some(words!(
            custom_actions_for_one = "{ $action } is for one item at a time",
            action = action.named(),
            note = "A custom action for one item was asked for several (by a key or the palette)."
        )),
        (_, Count::Several) if n < 2 => Some(words!(
            custom_actions_for_several = "{ $action } is for several items at once",
            action = action.named(),
            note = "A custom action for several items was asked for one (by a key or the palette)."
        )),
        _ => None,
    };
    if let Some(said) = said {
        anyhow::bail!(said);
    }
    if !action.types.is_empty() {
        let selection = skwir_platform::mime::SelectionTypes::of(
            typed.iter().map(|(name, inode)| (name.as_os_str(), *inode)),
        );
        anyhow::ensure!(
            selection.every(&action.types.join(",")),
            words!(
                custom_actions_for_types = "{ $action } is for { $types }",
                action = action.named(),
                types = List::or(action.types.iter().map(|t| Name(t.clone()))),
                note = "A custom action for some types was asked for others (by a key or the palette). types: the kinds, types or extensions it is for, as the user wrote them."
            )
        );
    }
    Ok(())
}

/// What an entry no pane lists is, typed as a listing types it
/// (`Entry::type_name`, `Entry::inode_type`: a link as what it leads to, a
/// folder, a pipe or a link that leads nowhere whatever its name): stat-ed,
/// on a worker. One gone is typed by its name, as it was given.
fn type_of(path: &Path) -> (OsString, Option<&'static str>) {
    match skwir_core::fs::stat_path(path) {
        Some(entry) => (entry.type_name().to_owned(), entry.inode_type()),
        None => (
            path.file_name()
                .map(OsStr::to_os_string)
                .unwrap_or_default(),
            None,
        ),
    }
}

/// Run what was asked, where it runs, once what it is given is what it
/// applies to; what it wrote when it is copied.
fn carry_out(app: &App, asked: &Asked, cancel: &CancelToken) -> anyhow::Result<Option<String>> {
    holds(asked)?;
    carried(app, asked, cancel)
}

/// Run what was asked, [`holds`] already asked; what it wrote when it is
/// copied. It waits for its programs to end where [`Runs::waits`] says
/// so.
fn carried(app: &App, asked: &Asked, cancel: &CancelToken) -> anyhow::Result<Option<String>> {
    let runs = asked.action.line.runs(&asked.files);
    let told = variables(asked);
    match asked.action.runs {
        Runs::Background => {
            start_in_turns(app, asked, runs, told, cancel);
            Ok(None)
        }
        Runs::Terminal => {
            for argv in runs {
                // Kept open on the user's shell for what it wrote, else
                // closed with the program (Vim quit, the terminal goes).
                let argv = if asked.action.keeps_terminal {
                    skwir_platform::open::then_your_shell(argv)
                } else {
                    argv
                };
                skwir_platform::open::open_terminal_watched(&asked.dir, &argv, |_| {})?;
            }
            Ok(None)
        }
        Runs::Output => {
            let task = app.tasks.start(working(asked), cancel.clone());
            output(app, asked, runs, &told, &task)
                .map(Some)
                .map_err(|error| stopped(asked, &task, error))
        }
        Runs::Operation => {
            let task = app.tasks.start(working(asked), cancel.clone());
            until_ended(app, asked, &runs, &told, &task)
                .map(|()| None)
                .map_err(|error| stopped(asked, &task, error))
        }
    }
}

/// `error`, or that the action was stopped where its task was cancelled
/// (Cancel in Activity): what an agent or a script is told; the window
/// says nothing more.
fn stopped(asked: &Asked, task: &skwir_core::task::Task, error: anyhow::Error) -> anyhow::Error {
    if task.cancel_token().is_cancelled() {
        anyhow::anyhow!(words!(
            custom_actions_stopped = "{ $action } was stopped",
            action = asked.action.named(),
            note = "A custom action under way was stopped with Cancel in the window's Activity panel: what an agent or a script that ran it is told. action: its name, as the user wrote it."
        ))
    } else {
        error
    }
}

/// What Activity says an action under way does: "Convert to PNG on
/// “photo.jpg”".
fn working(asked: &Asked) -> Words {
    let named = |path: &Path| {
        Name(
            path.file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
        )
    };
    match asked.files.as_slice() {
        [one] => words!(
            custom_actions_working_one = "{ $action } on { $name }",
            action = asked.action.named(),
            name = named(one),
            note = "What the window's Activity panel says of a custom action under way on one item. action: its name, as the user wrote it; name: the file's or folder's."
        ),
        many => words!(
            custom_actions_working_many = "{ $count ->
                [one] { $action } on { $count } item
               *[other] { $action } on { $count } items
            }",
            action = asked.action.named(),
            count = many.len(),
            note = "What the window's Activity panel says of a custom action under way on several items. action: its name, as the user wrote it; count: how many."
        ),
    }
}

/// How many of an operation's runs (`%f`'s, one a file) go at once: as
/// many as the processors, two at least (a run often waits on the disk),
/// eight at most (each may be a heavy program of its own).
fn at_once() -> usize {
    std::thread::available_parallelism()
        .map_or(2, std::num::NonZero::get)
        .clamp(2, 8)
}

/// Run each to its end, [`at_once`] at a time, in order, as long as they
/// take until the task is cancelled: Activity shows how many ended. One
/// failing stops none of the others; it is said once all ended, with how
/// many did.
fn until_ended(
    app: &App,
    asked: &Asked,
    runs: &[Vec<OsString>],
    told: &Variables,
    task: &skwir_core::task::Task,
) -> anyhow::Result<()> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let total = runs.len();
    let cancel = task.cancel_token();
    let next = AtomicUsize::new(0);
    let ended = AtomicUsize::new(0);
    let failed: parking_lot::Mutex<Vec<(usize, anyhow::Error)>> =
        parking_lot::Mutex::new(Vec::new());
    let worker = || {
        loop {
            if cancel.is_cancelled() {
                return;
            }
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(argv) = runs.get(at) else {
                return;
            };
            // Each start waits for the folder to answer, in its lane: a
            // server that stopped answering since holds no thread here.
            if reached(app, &asked.dir, cancel).is_err() {
                return;
            }
            if let Err(error) = run_to_end(&asked.dir, argv, told, cancel) {
                if cancel.is_cancelled() {
                    return;
                }
                failed.lock().push((at, error));
            }
            let done = ended.fetch_add(1, Ordering::Relaxed) + 1;
            if total > 1 {
                #[allow(clippy::cast_precision_loss, reason = "a fraction shown")]
                task.went(done as f64 / total as f64);
            }
        }
    };
    // Before a thread more is started for its runs.
    reached(app, &asked.dir, cancel)?;
    std::thread::scope(|scope| {
        let worker = &worker;
        let started = (0..at_once().min(total))
            .filter(|_| {
                std::thread::Builder::new()
                    .name("skwir-action-run".into())
                    .spawn_scoped(scope, worker)
                    .is_ok()
            })
            .count();
        // No thread to spare: they run here, one after another.
        if started == 0 {
            worker();
        }
    });
    anyhow::ensure!(!cancel.is_cancelled(), "cancelled");
    let mut failed = failed.into_inner();
    failed.sort_by_key(|(at, _)| *at);
    let count = failed.len();
    match failed.into_iter().next() {
        None => Ok(()),
        Some((_, error)) if total == 1 => Err(error),
        Some((_, error)) => Err(anyhow::anyhow!(words!(
            custom_actions_runs_failed = "{ $failed } of { $count } runs failed: { $error }",
            failed = count,
            count = total,
            error = error,
            note = "Why a custom action run once for each item (%f) failed: how many of its runs ended badly, then why the first did."
        ))),
    }
}

/// The most one variable may hold, its name, `=` and the end of its text
/// counted: Linux's bound on one string of what a program is started
/// with (`MAX_ARG_STRLEN`, 32 pages), past which `execve` refuses the whole
/// run (E2BIG), its arguments with it. Measured on Linux 6.18 with pages
/// of 4 KiB: a variable `V` of 131,069 bytes starts a program, one byte
/// more does not (131,072 in all). Larger pages allow more: the smallest
/// stands for every system.
const ONE_VARIABLE: usize = 32 * 4096;

/// Wait until the folder `dir` answers, where it is on a remote
/// (`fs::reach`), asked by a job of its lane: a server that stopped
/// answering holds that job (a lane runs two of its jobs at once), never a
/// thread of its own, as the start that follows would, a child's `chdir`
/// holding its parent until its program starts. The wait ends at once
/// once `cancel` is: Cancel in Activity stops it there. On this machine,
/// at once.
fn reached(app: &App, dir: &Path, cancel: &CancelToken) -> anyhow::Result<()> {
    use std::sync::mpsc::RecvTimeoutError;
    if skwir_core::fs::reach::of(dir).is_none() {
        return Ok(());
    }
    let (answered, answer) = std::sync::mpsc::channel::<bool>();
    let stopped = answered.clone();
    let _hook = cancel.on_cancel(move || {
        let _ = stopped.send(false);
    });
    let asked = dir.to_path_buf();
    app.scheduler.spawn_in(
        skwir_core::fs::reach::lane(dir),
        skwir_core::scheduler::Priority::Visible,
        "custom-actions.reached",
        cancel.clone(),
        move || {
            // Whatever it found: what starts there says what is wrong.
            let _ = std::fs::metadata(&asked);
            let _ = answered.send(true);
        },
    );
    loop {
        match answer.recv_timeout(Duration::from_secs(1)) {
            Ok(true) => return Ok(()),
            Err(RecvTimeoutError::Timeout) if !cancel.is_cancelled() => {}
            // Never while the hook holds its end; were it let go of, start.
            Err(RecvTimeoutError::Disconnected) if !cancel.is_cancelled() => return Ok(()),
            // Told by the hook, or a look found it cancelled.
            Ok(false) | Err(_) => anyhow::bail!("cancelled"),
        }
    }
}

/// What an action's runs are told beside their arguments (`Action::told`):
/// Nautilus's variables, as Nautilus sets them for its scripts, each path
/// and address followed by a newline. One that would pass
/// [`ONE_VARIABLE`] (a selection of a thousand files or so) is told unset:
/// the arguments still name every file, and a script reading the
/// variable finds none, as Nautilus leaves it for what is not local.
fn variables(asked: &Asked) -> Arc<Variables> {
    match asked.action.told {
        Told::Arguments => Arc::new([]),
        Told::Nautilus => {
            let (mut paths, mut uris) = (OsString::new(), String::new());
            for file in &asked.files {
                paths.push(file);
                paths.push("\n");
                uris.push_str(&skwir_platform::uri::file_uri(file));
                uris.push('\n');
            }
            let told = [
                ("NAUTILUS_SCRIPT_SELECTED_FILE_PATHS", paths),
                ("NAUTILUS_SCRIPT_SELECTED_URIS", uris.into()),
                (
                    "NAUTILUS_SCRIPT_CURRENT_URI",
                    skwir_platform::uri::file_uri(&asked.dir).into(),
                ),
            ];
            told.into_iter()
                .map(|(name, value)| {
                    let fits = name.len() + value.as_encoded_bytes().len() + 2 <= ONE_VARIABLE;
                    (name, fits.then_some(value))
                })
                .collect()
        }
    }
}

/// What a run is told beside its arguments, by name: a value, or none,
/// the variable then unset, whatever skwir's own environment holds (skwir
/// started from a Nautilus script holds the selection Nautilus had).
type Variables = [(&'static str, Option<OsString>)];

/// One run's command: `program` given `args` in `dir`, told `told`.
fn command_of(
    program: &OsStr,
    args: &[OsString],
    dir: &Path,
    told: &Variables,
) -> std::process::Command {
    let mut command = process::command(program);
    command.args(args).current_dir(dir);
    for (name, value) in told {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    command
}

/// Run `argv` in `dir` to its end, until `cancel`; ended badly, its status
/// and what it wrote to its errors.
fn run_to_end(
    dir: &Path,
    argv: &[OsString],
    told: &Variables,
    cancel: &CancelToken,
) -> anyhow::Result<()> {
    let Some((program, rest)) = argv.split_first() else {
        return Ok(());
    };
    let mut command = command_of(program, rest, dir, told);
    let finished = process::run_until_end(&mut command, cancel)?;
    if finished.status.success() {
        Ok(())
    } else {
        Err(ended_with(finished.status, &finished.stderr))
    }
}

/// Start each run in the background, [`BACKGROUND_AT_ONCE`] of them at
/// most: the others start as those end.
fn start_in_turns(
    app: &App,
    asked: &Asked,
    runs: Vec<Vec<OsString>>,
    told: Arc<Variables>,
    cancel: &CancelToken,
) {
    let start = Start {
        app: app.weak(),
        action: asked.action.clone(),
        dir: asked.dir.clone(),
        told,
        queue: Arc::new(parking_lot::Mutex::new(Queue {
            runs: runs.into(),
            running: 0,
        })),
        cancel: cancel.clone(),
    };
    start.next();
}

/// What starts one request's runs in turns.
#[derive(Clone)]
struct Start {
    app: std::sync::Weak<App>,
    action: Action,
    dir: PathBuf,
    told: Arc<Variables>,
    queue: Arc<parking_lot::Mutex<Queue>>,
    cancel: CancelToken,
}

/// The runs of a request not started yet, and how many of it run.
struct Queue {
    runs: std::collections::VecDeque<Vec<OsString>>,
    running: usize,
}

impl Start {
    /// Start as many runs as there is room for.
    fn next(&self) {
        loop {
            let run = {
                let mut queue = self.queue.lock();
                if self.cancel.is_cancelled() || queue.running >= BACKGROUND_AT_ONCE {
                    return;
                }
                let Some(run) = queue.runs.pop_front() else {
                    return;
                };
                queue.running += 1;
                run
            };
            let Some((program, args)) = run.split_first() else {
                self.queue.lock().running -= 1;
                continue;
            };
            let mut command = command_of(program, args, &self.dir, &self.told);
            command
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            let start = self.clone();
            if let Err(error) = process::spawn_watched(&mut command, move |status| {
                start.ended(status.ok());
            }) {
                // What cannot start one cannot start the others either
                // (the program is gone): said once, the rest let go of.
                {
                    let mut queue = self.queue.lock();
                    queue.running -= 1;
                    queue.runs.clear();
                }
                if let Some(app) = self.app.upgrade() {
                    app.notify(NotifyLevel::Error, failed(&self.action, error.into()));
                }
                return;
            }
        }
    }

    /// One run ended, said where it failed; told on the thread that saw it
    /// end, which waits for every program skwir started (the reaper). The
    /// next runs start on a worker, in the lane of the folder they run in:
    /// started here, a folder on a server that stopped answering would
    /// hold that thread, and every other program's end with it.
    fn ended(self, status: Option<std::process::ExitStatus>) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if let Some(status) = status
            && !status.success()
        {
            app.notify(
                NotifyLevel::Error,
                failed(&self.action, ended_with(status, "")),
            );
        }
        let more = {
            let mut queue = self.queue.lock();
            queue.running -= 1;
            !queue.runs.is_empty()
        };
        if more {
            let (lane, cancel) = (skwir_core::fs::reach::lane(&self.dir), self.cancel.clone());
            app.scheduler.spawn_in(
                lane,
                skwir_core::scheduler::Priority::Visible,
                "custom-actions.start",
                cancel,
                move || self.next(),
            );
        }
    }
}

/// A run that ended badly: its status, and what it wrote to its errors.
fn ended_with(status: std::process::ExitStatus, errors: &str) -> anyhow::Error {
    let status = status
        .code()
        .map_or_else(|| status.to_string(), |code| code.to_string());
    let errors = errors.trim();
    if errors.is_empty() {
        anyhow::anyhow!(words!(
            custom_actions_ended = "it ended with status { $status }",
            status = status,
            note = "Why a custom action failed: the program it ran ended badly. status: its exit status, a number."
        ))
    } else {
        anyhow::anyhow!(words!(
            custom_actions_ended_saying = "it ended with status { $status }: { $errors }",
            status = status,
            errors = Words::as_written(errors.to_owned()),
            note = "Why a custom action failed: the program it ran ended badly. status: its exit status, a number; errors: what the program wrote, in its own words."
        ))
    }
}

/// Run each to its end in turn, within [`OUTPUT_SIZE`] in all, as long as
/// they take until the task is cancelled, and give what they wrote,
/// joined.
fn output(
    app: &App,
    asked: &Asked,
    runs: Vec<Vec<OsString>>,
    told: &Variables,
    task: &skwir_core::task::Task,
) -> anyhow::Result<String> {
    let cancel = task.cancel_token();
    // No time limit: Activity shows it, with Cancel.
    let left = Duration::MAX;
    let total = runs.len();
    let mut written: Vec<u8> = Vec::new();
    for (done, argv) in runs.into_iter().enumerate() {
        let Some((program, args)) = argv.split_first() else {
            continue;
        };
        if total > 1 {
            #[allow(clippy::cast_precision_loss, reason = "a fraction shown")]
            task.went(done as f64 / total as f64);
        }
        reached(app, &asked.dir, cancel)?;
        let mut command = command_of(program, args, &asked.dir, told);
        // Each run within the bound, its errors too (what it says of its
        // work on the way); what is copied within it in all, counted here:
        // what the runs before wrote leaves less room to copy, never less
        // to say.
        #[cfg(unix)]
        let finished =
            process::run_capped_without_terminal(&mut command, None, cancel, left, OUTPUT_SIZE)?;
        #[cfg(not(unix))]
        let finished = process::run_capped(&mut command, None, cancel, left, OUTPUT_SIZE)?;
        if !finished.status.success() {
            return Err(ended_with(finished.status, &finished.stderr));
        }
        anyhow::ensure!(
            (written.len() + finished.stdout.len()) as u64 <= OUTPUT_SIZE,
            words!(
                custom_actions_output_too_much =
                    "together its runs wrote more than { $size }, too much to copy",
                size = skwir_core::words::Size(OUTPUT_SIZE),
                note = "Why a custom action whose output is copied failed: run once for each item (%f), what its runs wrote in all is more than the clipboard is given. size: the bound, a size (1 MiB)."
            )
        );
        written.extend_from_slice(&finished.stdout);
    }
    Ok(String::from_utf8_lossy(&written).into_owned())
}
