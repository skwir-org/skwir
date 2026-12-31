//! One terminal: a shell on a pseudo-terminal, the engine that keeps its
//! screen, and the thread that answers the UI.
//!
//! Three threads, none of them the UI's. The engine's event loop reads the
//! shell's output, reads in it the marks the shell's line editor writes
//! (`Watched`), and parses it into the grid. This session's thread takes
//! what the UI sent (keys, text, the wheel, the pointer, a new size), and
//! after output publishes a new [`Screen`] and wakes the app; at most one
//! screen per [`INTERVAL`], so a flood of output costs the UI a frame per
//! display refresh, not one per read. Idle, both threads sleep in the
//! kernel: nothing polls.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener, OnResize, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Osc52, Term, TermMode};
use alacritty_terminal::tty::{self, EventedPty, EventedReadWrite};
use alacritty_terminal::vte::ansi::{ClearMode, Handler};
use parking_lot::{Condvar, Mutex, RwLock};
use polling::{Event as Interest, PollMode, Poller};
use skwir_core::location::Waker;
use skwir_core::terminal::{
    At, Input, Key, KeyCode, Mods, Palette, Screen, Size, Spawn, TerminalSession, Unit,
};
use skwir_core::words;
use skwir_core::words::Name;

use crate::follow::{self, Follow};
use crate::prompt::{self, Editor};
use crate::{keys, links, screen};

/// What the session keeps to ask who has the terminal: the controller's
/// descriptor on Unix; on Windows, the programs the shell started, which
/// a job holds (`process::Programs`: no process group says it there).
#[cfg(unix)]
type Controller = std::os::fd::OwnedFd;
#[cfg(windows)]
type Controller = Option<skwir_platform::process::Programs>;
#[cfg(not(any(unix, windows)))]
type Controller = ();

/// Who has the terminal: the shell's process group, or a program it runs
/// in the foreground (a command, a shell it starts, `ssh`). Asked by the
/// session's thread, and by the pty as a mark passes (`Watched`): a mark
/// read while a program has the terminal is the program's.
struct Front {
    controller: Controller,
    /// The shell's, which leads its process group.
    #[cfg(unix)]
    pid: u32,
}

impl Front {
    /// Whether the shell's process group has the terminal.
    #[cfg(unix)]
    fn shell_has_terminal(&self) -> bool {
        rustix::termios::tcgetpgrp(&self.controller)
            .is_ok_and(|group| u32::try_from(group.as_raw_nonzero().get()).ok() == Some(self.pid))
    }

    /// Whether the shell runs no console's program, which would read
    /// what is typed: a window's (Notepad) reads none. Not known (Windows
    /// refused the job): never, so no `cd` is typed over a program.
    #[cfg(windows)]
    fn shell_has_terminal(&self) -> bool {
        self.controller
            .as_ref()
            .is_some_and(|programs| !programs.console_runs())
    }

    /// Not known elsewhere: never, so no `cd` is typed over a program the
    /// shell runs.
    #[cfg(not(any(unix, windows)))]
    fn shell_has_terminal(&self) -> bool {
        let () = self.controller;
        false
    }
}

/// The least time between two screens published: about one frame.
const INTERVAL: Duration = Duration::from_millis(8);
/// How often a hidden session looks at its shell while output comes: for
/// a folder the pane follows, not for a screen.
const HIDDEN_INTERVAL: Duration = Duration::from_millis(250);
/// How long output must pause for its screen to be read for links: while
/// it floods in, every word of every new line would be a path to check.
/// Once it pauses, the screen is published again with them.
const QUIET: Duration = Duration::from_millis(60);
/// How long after the last key a `cd` may be typed at what looks like an
/// empty prompt: the shell has done what the key asked (Ctrl+C), which a
/// look between the two would miss. Where only output tells that an Enter
/// was answered (`prompt::Line::settles_on_output`), the terminal must be
/// still that long, nothing written either: the shell has done what
/// follows the Enter (its line editor leaving the terminal, a program
/// taking it).
const SETTLE: Duration = Duration::from_millis(100);

/// How a terminal is started, from the plugin's settings.
#[derive(Clone, Debug)]
pub struct Options {
    /// The shell; `None` for the user's login shell.
    pub program: Option<String>,
    /// Lines of history kept above the screen.
    pub scrollback: usize,
    /// Whether the terminal and the pane keep to the same folder; shared by
    /// every session, so a change in Settings reaches the open ones.
    pub follow: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    inputs: Vec<Input>,
    /// The engine has news: output was parsed, the title changed.
    dirty: bool,
    /// When output last came from the shell or a program it runs, since
    /// the session's thread last looked.
    wrote: Option<Instant>,
    exited: bool,
    stopped: bool,
}

impl State {
    /// The terminal's program wrote: its output was parsed.
    fn output(&mut self) {
        self.dirty = true;
        self.wrote = Some(Instant::now());
    }
}

/// What the session's threads share with the engine's listener and with
/// the UI's handle.
pub(crate) struct Shared {
    state: Mutex<State>,
    nudge: Condvar,
    screen: RwLock<Arc<Screen>>,
    revision: AtomicU64,
    waker: Waker,
    /// The event loop's inbox: bytes for the shell, a new size, shutdown.
    sender: OnceLock<EventLoopSender>,
    palette: Mutex<Palette>,
    size: Mutex<WindowSize>,
    title: Mutex<String>,
}

impl Shared {
    fn with_state(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock());
        self.nudge.notify_one();
    }

    fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        if let Some(sender) = self.sender.get() {
            let _ = sender.send(Msg::Input(bytes.into()));
        }
    }

    /// End the session: its thread stops the event loop, which hangs up
    /// on the shell.
    pub(crate) fn stop(&self) {
        self.with_state(|state| state.stopped = true);
    }
}

/// The engine's listener. It is called on the event loop's thread, often
/// with the grid locked: it must never lock the grid itself.
struct Listener(Arc<Shared>);

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let shared = &self.0;
        match event {
            Event::Wakeup | Event::MouseCursorDirty => shared.with_state(State::output),
            Event::Title(title) => {
                *shared.title.lock() = title;
                shared.with_state(State::output);
            }
            Event::ResetTitle => {
                shared.title.lock().clear();
                shared.with_state(State::output);
            }
            // Answers the terminal owes the program: device attributes,
            // cursor position, the colours and size it asks about.
            Event::PtyWrite(text) => shared.write(text.into_bytes()),
            Event::ColorRequest(index, format) => {
                let [r, g, b] = screen::answer(&shared.palette.lock(), index);
                shared.write(format(alacritty_terminal::vte::ansi::Rgb { r, g, b }).into_bytes());
            }
            Event::TextAreaSizeRequest(format) => {
                let size = *shared.size.lock();
                shared.write(format(size).into_bytes());
            }
            Event::ChildExit(_) | Event::Exit => shared.with_state(|s| {
                s.exited = true;
                s.dirty = true;
            }),
            // The clipboard is not a program's to read or write (OSC 52 is
            // off), and nothing blinks or rings.
            Event::ClipboardStore(..)
            | Event::ClipboardLoad(..)
            | Event::CursorBlinkingChange
            | Event::Bell => {}
        }
    }
}

/// The shell's side of the pseudo-terminal, as the engine's event loop
/// reads it: what the shell writes is read for its line editor's marks
/// (`prompt::Scan`) and where it says it is as it passes, just before the
/// engine parses it, so none is missed between two looks.
struct Watched {
    pty: tty::Pty,
    scan: prompt::Scan,
    seen: Arc<Mutex<prompt::Seen>>,
    told: Arc<prompt::Told>,
    front: Arc<Front>,
}

impl std::io::Read for Watched {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.pty.reader().read(buf)?;
        let front = &self.front;
        self.scan.feed(&buf[..read], &self.seen, &self.told, || {
            front.shell_has_terminal()
        });
        Ok(read)
    }
}

impl EventedReadWrite for Watched {
    type Reader = Self;
    type Writer = <tty::Pty as EventedReadWrite>::Writer;

    /// The pty's sources, which this holds for as long as they are
    /// registered: the caller's promise that they outlive their
    /// registration holds for them, and is passed on.
    // Unsafe because alacritty's trait declares it so; it forwards the
    // call unchanged to the pty this owns.
    #[allow(unsafe_code)]
    unsafe fn register(
        &mut self,
        poll: &Arc<Poller>,
        interest: Interest,
        mode: PollMode,
    ) -> std::io::Result<()> {
        // SAFETY: as above; the sources are the pty's, not this.
        unsafe { self.pty.register(poll, interest, mode) }
    }

    fn reregister(
        &mut self,
        poll: &Arc<Poller>,
        interest: Interest,
        mode: PollMode,
    ) -> std::io::Result<()> {
        self.pty.reregister(poll, interest, mode)
    }

    fn deregister(&mut self, poll: &Arc<Poller>) -> std::io::Result<()> {
        self.pty.deregister(poll)
    }

    fn reader(&mut self) -> &mut Self {
        self
    }

    fn writer(&mut self) -> &mut Self::Writer {
        self.pty.writer()
    }
}

impl EventedPty for Watched {
    fn next_child_event(&mut self) -> Option<tty::ChildEvent> {
        self.pty.next_child_event()
    }
}

impl OnResize for Watched {
    fn on_resize(&mut self, size: WindowSize) {
        self.pty.on_resize(size);
    }
}

/// The UI's handle. Dropping it ends the session.
pub struct Session {
    shared: Arc<Shared>,
    /// The shell's program, by its name (none where none is named), and
    /// how it quotes a word.
    shell: Option<String>,
    family: Option<follow::Family>,
}

impl TerminalSession for Session {
    fn send(&self, input: Input) {
        self.shared.with_state(|state| state.inputs.push(input));
    }

    fn screen(&self) -> Arc<Screen> {
        Arc::clone(&self.shared.screen.read())
    }

    fn revision(&self) -> u64 {
        self.shared.revision.load(Ordering::Acquire)
    }

    fn quote(&self, paths: &[PathBuf]) -> anyhow::Result<String> {
        let Some(family) = self.family else {
            match &self.shell {
                Some(shell) => anyhow::bail!(words!(
                    terminal_unknown_quoting =
                        "Skwir does not know how { $shell } quotes a path: it types none there",
                    shell = shell.clone(),
                    note = "An error when files are dropped on the terminal: the shell's program (its name, bash, fish) is not one Skwir knows how to quote a path for."
                )),
                None => anyhow::bail!(words!(
                    terminal_unknown_quoting_unnamed =
                        "Skwir does not know how this shell quotes a path: it types none there",
                    note = "An error when files are dropped on the terminal: its shell is none Skwir knows how to quote a path for."
                )),
            }
        };
        let words = paths
            .iter()
            .map(|path| {
                follow::word(family, path).ok_or_else(|| {
                    let name = path
                        .file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy();
                    anyhow::anyhow!(words!(
                        terminal_untypable = "{ $name } cannot be typed at a prompt",
                        name = Name(name.escape_debug().to_string()),
                        note = "An error when a file is dropped on the terminal: its name holds what a shell's prompt cannot take."
                    ))
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok(words.join(" "))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shared.stop();
    }
}

fn window_size(size: Size) -> WindowSize {
    WindowSize {
        num_lines: size.rows.max(1),
        num_cols: size.cols.max(2),
        cell_width: size.cell_width.max(1),
        cell_height: size.cell_height.max(1),
    }
}

fn term_size(size: WindowSize) -> TermSize {
    TermSize::new(usize::from(size.num_cols), usize::from(size.num_lines))
}

/// The shell a terminal starts, as named, and the file it is: `set`, the
/// setting's, else `$SHELL` (empty, it names none), else the user's login
/// shell (`users::login_shell`), else `/bin/sh`. Looked for as a start
/// looks for it: a name on `PATH` (and, on a Mac, where Homebrew puts
/// it), a path with a `/` from `dir`, the folder it starts in. One that is
/// not there is said so, as a start refused would be (`NotFound`,
/// `process::not_installed_said`): started through `/bin/sh`
/// ([`shell_command`]), it would end at once, saying nothing. Where the
/// crate's own start runs it (no setting, nothing Skwir set for itself),
/// the crate asks the system's user database (NSS: a directory's users
/// too) where `$SHELL` names none, which `users::login_shell`, reading
/// `/etc/passwd` (on a Mac, Directory Services' local node), may not know
/// (a directory's users, LDAP's): there the shell named is a guess, for
/// how it quotes a path.
#[cfg(unix)]
fn shell_of(set: Option<&str>, dir: &Path) -> std::io::Result<(String, PathBuf)> {
    let program = set
        .map(str::to_owned)
        .or_else(|| {
            std::env::var("SHELL")
                .ok()
                .filter(|shell| !shell.is_empty())
        })
        .or_else(skwir_platform::users::login_shell)
        .unwrap_or_else(|| "/bin/sh".to_owned());
    let named = Path::new(&program);
    let at = if named.is_relative() && named.components().count() > 1 {
        dir.join(named)
    } else {
        named.to_path_buf()
    };
    match skwir_core::os_path::find_program(&at) {
        Some(found) => Ok((program, found)),
        None => Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            skwir_platform::process::not_installed_said(&program),
        )),
    }
}

/// What starts `program`, the shell, found at `found` ([`shell_of`]). It
/// gets the environment every program skwir starts does
/// (`process::given_variables`): `out`, the variables left out there (what
/// skwir set for itself alone, ADR-002's driver filter; the Wayland
/// display named where the windows are on the X server, #75), on Linux
/// alone.
/// - None left out: the setting's shell, at the path it was found
///   at (a Mac's Homebrew, which an application started from the Finder
///   lacks on `PATH`); with no setting, the crate's own start: `$SHELL`,
///   else the user database's shell, a Mac's as a login's.
/// - Else the crate, which starts the shell itself and only adds
///   variables, starts `/bin/sh`, which unsets them and becomes the shell
///   found (`exec`): no name is read as anything but a name, whatever it
///   holds.
///
/// A path that is no text (a folder of `PATH`'s) is given as the name,
/// which the start looks for as `find_program` did. `args` follow the
/// shell's name ([`start_args`]): given any, the shell is started here
/// whether or not it was set.
#[cfg(unix)]
fn shell_command(
    set: Option<&str>,
    program: &str,
    found: &Path,
    args: &[String],
    out: &[&str],
) -> Option<tty::Shell> {
    let found = found.to_str().unwrap_or(program).to_owned();
    if out.is_empty() {
        return (set.is_some() || !args.is_empty()).then(|| tty::Shell::new(found, args.to_vec()));
    }
    // `$0`, the shell's path, is what runs, with `args`, each quoted as
    // one word; the rest, the names unset.
    let mut exec = "unset -v \"$@\"; exec \"$0\"".to_owned();
    for arg in args {
        exec.push(' ');
        exec.push_str(&sh_word(arg));
    }
    let mut args = vec!["-c".to_owned(), exec, found];
    args.extend(out.iter().map(|name| (*name).to_owned()));
    Some(tty::Shell::new("/bin/sh".to_owned(), args))
}

/// `text` as one word of `sh`'s: in single quotes, each of its own ended,
/// escaped and begun again.
#[cfg(unix)]
fn sh_word(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// What starts the shell: `program` ([`program_named`]) with `args`
/// ([`start_args`]). Skwir sets no variable for itself here (ADR-002's
/// filter reads Linux's sysfs), so none is left out.
#[cfg(not(unix))]
fn shell_command(program: &str, args: Vec<String>) -> tty::Shell {
    tty::Shell::new(program.to_owned(), args)
}

/// The environment variable that hands PowerShell its session's key
/// ([`session_key`]), which [`POWERSHELL_START`] takes and removes once
/// its profile has run: what the profile starts inherits it (the user's
/// own, which can write to the terminal anyway), nothing the user runs at
/// its prompt. Never the command line, which other users of the machine
/// may read.
const KEY_VARIABLE: &str = "SKWIR_TERMINAL_KEY";

/// A key only this session knows, for PowerShell's reports of where it is
/// (`prompt::Scan`): 128 bits drawn from the system's randomness, which
/// seeds `RandomState`, in `prompt::KEY_LEN` hexadecimal digits.
fn session_key() -> String {
    use std::hash::BuildHasher as _;
    let draw = || std::hash::RandomState::new().hash_one(());
    format!("{:016x}{:016x}", draw(), draw())
}

/// What Skwir starts PowerShell with, once its profile has run: where it
/// is said each time it waits for a line, in Skwir's own OSC
/// (`prompt::TELLS`) with the session's key, which it takes from
/// [`KEY_VARIABLE`], and a number one more each time; the location in the
/// file system alone (a registry key's is no folder). PowerShell keeps its
/// location apart from its process's folder on every system, so that
/// folder, which Skwir reads for every other shell, never moves.
///
/// Said by `PSConsoleHostReadLine`, which the console host calls to read
/// each line and `PSReadLine` provides (Windows PowerShell 5.1 and
/// PowerShell 7 alike), and which no prompt of oh-my-posh's, starship's
/// or posh-git's replaces; only where `PSReadLine` is not loaded, by the
/// prompt, the user's run first, which a prompt set later replaces. Either
/// way what the user's part reads of the last command (`$?`) is the
/// command's: Skwir's leaves it as it found it, and whatever it meets
/// (a stream closed) is caught there, so the line is always read.
/// Where the language is constrained (an `AppLocker` or App Control
/// policy), which refuses the .NET calls that say it, nothing is
/// installed: the pane stays where it is, and the shell prints nothing.
///
/// One line once its lines are joined ([`powershell_start`]), each
/// statement ended by `;`: no double quote, backslash or comment, so it is
/// passed whole as `-Command`'s one argument however a command line is
/// quoted (alacritty's on Windows, `sh_word` through `/bin/sh`).
const POWERSHELL_START: &str = r"& {
    $key = $env:SKWIR_TERMINAL_KEY;
    Remove-Item -LiteralPath Env:SKWIR_TERMINAL_KEY -ErrorAction Ignore;
    if (-not $key -or $ExecutionContext.SessionState.LanguageMode -ne 'FullLanguage') { return };
    $told = @{ n = 0 };
    $say = {
        $here = $ExecutionContext.SessionState.Path.CurrentLocation;
        if ($here.Provider.Name -eq 'FileSystem') {
            $told.n += 1;
            $path = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($here.ProviderPath));
            [Console]::Out.Write([string][char]27 + ']7701;' + $key + ';' + $told.n + ';' + $path + [char]27 + [char]92)
        }
    }.GetNewClosure();
    $read = Get-Command -Name PSConsoleHostReadLine -CommandType Function -ErrorAction Ignore;
    if ($read) {
        $inner = $read.ScriptBlock;
        Set-Item -LiteralPath Function:global:PSConsoleHostReadLine -Value {
            $ok = $?;
            try { & $say } catch {};
            if (-not $ok) { Write-Error -Message 'failed' -ErrorAction Ignore };
            & $inner
        }.GetNewClosure()
    } else {
        $inner = $function:prompt;
        if (-not $inner) { $inner = { 'PS> ' } };
        Set-Item -LiteralPath Function:global:prompt -Value {
            $ok = $?;
            if (-not $ok) { Write-Error -Message 'failed' -ErrorAction Ignore };
            & $inner;
            try { & $say } catch {}
        }.GetNewClosure()
    };
    try { & $say } catch {}
}";

/// [`POWERSHELL_START`] on one line, as `-Command` takes it.
fn powershell_start() -> String {
    POWERSHELL_START
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}

/// What the shell is started with beside its name: nothing, but for
/// PowerShell (`family`), [`POWERSHELL_START`], run once its profile has
/// been (`-NoExit -Command`, plain, which security software reads as it
/// reads any command, where an encoded one is a sign it watches for);
/// first, as a login shell (`login`: a Mac's start of the user's own
/// shell, which the crate would have made a login's, `-Login`).
fn start_args(family: Option<follow::Family>, login: bool) -> Vec<String> {
    if family != Some(follow::Family::PowerShell) {
        return Vec::new();
    }
    let mut args = Vec::new();
    if login {
        args.push("-Login".to_owned());
    }
    args.push("-NoExit".to_owned());
    args.push("-Command".to_owned());
    args.push(powershell_start());
    args
}

/// The shell started off Unix: the setting's, else the one
/// `alacritty_terminal` starts with none, Windows' PowerShell, named so
/// that how it quotes a path and is told a folder is known
/// (`follow::family`). Never `$SHELL`, which MSYS2 and Git's Bash set to a
/// program not started here.
#[cfg(any(not(unix), test))]
fn program_named(set: Option<&str>) -> String {
    set.map_or_else(|| "powershell".to_owned(), ToOwned::to_owned)
}

/// Start a shell in `spawn.dir`. Returns the UI's handle and what the
/// plugin keeps to stop it.
pub(crate) fn open(
    spawn: Spawn,
    waker: Waker,
    options: &Options,
) -> anyhow::Result<(Arc<Session>, Arc<Shared>)> {
    let size = window_size(spawn.size);
    let shared = Arc::new(Shared {
        state: Mutex::default(),
        nudge: Condvar::new(),
        screen: RwLock::default(),
        revision: AtomicU64::new(0),
        waker,
        sender: OnceLock::new(),
        palette: Mutex::new(spawn.palette),
        size: Mutex::new(size),
        title: Mutex::default(),
    });
    let config = Config {
        scrolling_history: options.scrollback,
        osc52: Osc52::Disabled,
        ..Config::default()
    };
    let term = Arc::new(FairMutex::new(Term::new(
        config,
        &term_size(size),
        Listener(Arc::clone(&shared)),
    )));
    let mut env = HashMap::from([
        ("TERM".to_owned(), "xterm-256color".to_owned()),
        ("COLORTERM".to_owned(), "truecolor".to_owned()),
        ("TERM_PROGRAM".to_owned(), "skwir".to_owned()),
    ]);
    // What starts, and so how it quotes, is the shell found (where the
    // crate's own start asks the user database, the one it is taken for).
    #[cfg(unix)]
    let (program, command) = {
        let (program, found) = shell_of(options.program.as_deref(), &spawn.dir)?;
        // The crate's own start of the user's shell is a login's on a Mac.
        let login = cfg!(target_os = "macos") && options.program.is_none();
        let args = start_args(follow::family(&program), login);
        // What the crate adds is set here, what is left out unset as the
        // shell starts.
        let mut out = Vec::new();
        for (name, value) in skwir_platform::process::given_variables() {
            match value.and_then(|value| value.into_string().ok()) {
                Some(value) => drop(env.insert(name.to_owned(), value)),
                None => out.push(name),
            }
        }
        let set = options.program.as_deref();
        let command = shell_command(set, &program, &found, &args, &out);
        (Some(program), command)
    };
    #[cfg(not(unix))]
    let (program, command) = {
        let program = program_named(options.program.as_deref());
        let args = start_args(follow::family(&program), false);
        let command = shell_command(&program, args);
        (Some(program), Some(command))
    };
    let family = program.as_deref().and_then(follow::family);
    // PowerShell says where it is with a key only this session knows.
    let key = (family == Some(follow::Family::PowerShell)).then(session_key);
    if let Some(key) = &key {
        env.insert(KEY_VARIABLE.to_owned(), key.clone());
    }
    let pty = tty::new(
        &tty::Options {
            shell: command,
            working_directory: Some(spawn.dir.clone()),
            drain_on_exit: true,
            env,
            #[cfg(windows)]
            escape_args: true,
        },
        size,
        0,
    )?;
    // Kept to ask who has the terminal; the event loop owns the original.
    #[cfg(unix)]
    let (controller, pid): (Controller, u32) = (pty.file().try_clone()?.into(), pty.child().id());
    #[cfg(windows)]
    let (controller, pid): (Controller, u32) = {
        let pid = pty
            .child_watcher()
            .pid()
            .map_or(0, std::num::NonZeroU32::get);
        (skwir_platform::process::Programs::of(pid), pid)
    };
    let shell = program
        .as_deref()
        .and_then(|program| Path::new(program).file_name())
        .map(|name| name.to_string_lossy().into_owned());
    let seen = Arc::new(Mutex::new(prompt::Seen::default()));
    let told = Arc::new(prompt::Told::default());
    let front = Arc::new(Front {
        controller,
        #[cfg(unix)]
        pid,
    });
    let pty = Watched {
        pty,
        scan: prompt::Scan::with_key(key.as_deref()),
        seen: Arc::clone(&seen),
        told: Arc::clone(&told),
        front: Arc::clone(&front),
    };
    let event_loop = EventLoop::new(
        Arc::clone(&term),
        Listener(Arc::clone(&shared)),
        pty,
        true,
        false,
    )?;
    let _ = shared.sender.set(event_loop.channel());
    // Detached: when the shell ends or the session stops, the loop returns
    // and the pty is dropped on its own thread (hang up, then reap).
    drop(event_loop.spawn());
    let found = Arc::clone(&shared);
    let worker = Worker {
        shared: Arc::clone(&shared),
        term,
        front,
        pid,
        family,
        follow_on: Arc::clone(&options.follow),
        cwd: Some(spawn.dir.clone()),
        follow: Follow::starting_in(spawn.dir),
        // PowerShell runs its programs in its own process group: a mark
        // one writes would be taken for its line editor's.
        line: prompt::Line::new(if family == Some(follow::Family::PowerShell) {
            Editor::Raw
        } else {
            Editor::Marks
        }),
        seen,
        told,
        keyed: Instant::now(),
        stirred: Instant::now(),
        recheck: None,
        // A path found to lead somewhere is a link more to publish.
        links: links::Finder::new(move || found.with_state(|state| state.dirty = true)),
        shown: true,
        stale: false,
        unread: false,
        selected: None,
    };
    std::thread::Builder::new()
        .name("skwir-terminal".into())
        .spawn(move || worker.run())?;
    Ok((
        Arc::new(Session {
            shared: Arc::clone(&shared),
            shell,
            family,
        }),
        shared,
    ))
}

/// The last line with something written on it, or the cursor's if it is
/// lower: everything selected ends there, not at the blank rows under the
/// prompt.
fn last_written<T>(term: &Term<T>) -> Line {
    let cursor = term.grid().cursor.point.line;
    let mut line = term.bottommost_line();
    while line > cursor && term.grid()[line].is_clear() {
        line -= 1;
    }
    line
}

/// Whether the shell waits at an empty prompt, where a `cd` may be typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Prompt {
    Ready,
    /// It looks so: ready then, the last key (or output, where only output
    /// tells an Enter answered) far enough behind.
    Settling(Instant),
    /// A line is typed, a program has the terminal, or the shell runs a
    /// command.
    Busy,
}

/// The session's thread.
struct Worker {
    shared: Arc<Shared>,
    term: Arc<FairMutex<Term<Listener>>>,
    front: Arc<Front>,
    pid: u32,
    family: Option<follow::Family>,
    follow_on: Arc<AtomicBool>,
    follow: Follow,
    /// The prompt's line, as the user's keys and the shell's answers left
    /// it.
    line: prompt::Line,
    /// The marks the shell's line editor wrote, as `Watched` read them.
    seen: Arc<Mutex<prompt::Seen>>,
    /// Where the shell last said it is, as `Watched` read it.
    told: Arc<prompt::Told>,
    /// When bytes were last sent for the user: keys, text, a paste.
    keyed: Instant,
    /// When the terminal last moved: output, or bytes sent to it.
    stirred: Instant,
    /// When to look at the shell again for a folder held while it looked
    /// at its prompt (`Prompt::Settling`), output or none.
    recheck: Option<Instant>,
    /// Where the shell is, as last read: what paths printed now are read
    /// from.
    cwd: Option<PathBuf>,
    links: links::Finder,
    /// Whether the panel shows it (`Input::Shown`).
    shown: bool,
    /// Output came while it was hidden, and was not published: shown
    /// again, it publishes at once.
    stale: bool,
    /// A screen was published without its links read (output flooding
    /// in): once it pauses for `QUIET`, it is published again with them.
    unread: bool,
    /// The selection the last screen's text was read for.
    selected: Option<alacritty_terminal::selection::SelectionRange>,
}

impl Worker {
    fn run(mut self) {
        let mut published = Instant::now()
            .checked_sub(INTERVAL)
            .unwrap_or_else(Instant::now);
        let mut pending = true;
        loop {
            let (inputs, exited) = {
                let mut state = self.shared.state.lock();
                loop {
                    pending |= std::mem::take(&mut state.dirty);
                    if let Some(at) = state.wrote.take() {
                        self.stirred = self.stirred.max(at);
                        self.line.wrote();
                    }
                    if state.stopped || !state.inputs.is_empty() {
                        break;
                    }
                    if !pending {
                        let now = Instant::now();
                        if self.recheck.is_some_and(|at| at <= now) {
                            // A folder held: looked at again, as after
                            // output.
                            self.recheck = None;
                            pending = true;
                            continue;
                        }
                        // Read for links once output pauses.
                        let quiet = (self.unread && self.shown).then(|| now + QUIET);
                        match quiet.into_iter().chain(self.recheck).min() {
                            Some(until) => {
                                if self.shared.nudge.wait_until(&mut state, until).timed_out()
                                    && quiet == Some(until)
                                {
                                    pending = true;
                                }
                            }
                            None => self.shared.nudge.wait(&mut state),
                        }
                        continue;
                    }
                    let since = published.elapsed();
                    if since >= self.interval() {
                        break;
                    }
                    self.shared
                        .nudge
                        .wait_for(&mut state, self.interval().saturating_sub(since));
                }
                if state.stopped {
                    break;
                }
                (std::mem::take(&mut state.inputs), state.exited)
            };
            for input in inputs {
                pending |= self.apply(input);
            }
            if pending && published.elapsed() >= self.interval() {
                // Hidden, only what the window acts on is published: the
                // shell gone, or in another folder for the pane.
                let moved = self.follow.moved;
                if !self.shown && !exited {
                    self.look_at_shell();
                }
                if self.shown || exited || self.follow.moved != moved {
                    // Right after the last one, output floods in.
                    let quiet = published.elapsed() >= QUIET;
                    self.publish(exited, quiet);
                    self.stale = false;
                } else {
                    self.stale = true;
                }
                published = Instant::now();
                pending = false;
                if exited {
                    break;
                }
            }
        }
        if let Some(sender) = self.shared.sender.get() {
            let _ = sender.send(Msg::Shutdown);
        }
    }

    /// Whether the shell's process group has the terminal: a program it
    /// runs in the foreground has it instead.
    fn shell_has_terminal(&self) -> bool {
        self.front.shell_has_terminal()
    }

    /// Whether the terminal is out of its canonical mode, as a line editor
    /// (or a full-screen program) sets it: the controller's answer is the
    /// terminal's.
    #[cfg(unix)]
    fn terminal_raw(&self) -> bool {
        use rustix::termios::LocalModes;
        rustix::termios::tcgetattr(&self.front.controller)
            .is_ok_and(|modes| !modes.local_modes.contains(LocalModes::ICANON))
    }

    #[cfg(not(unix))]
    #[allow(clippy::unused_self)]
    fn terminal_raw(&self) -> bool {
        false
    }

    /// Whether the shell waits at an empty prompt, where a `cd` may be
    /// typed: it has the terminal, on the main screen (a full-screen
    /// program has the alternate one, in the shell's own process group
    /// too: PowerShell runs its programs there), its line editor reads and
    /// nothing is typed there, as its marks and the keys tell
    /// (`prompt::Line`), and the last key was `SETTLE` ago (the terminal
    /// still that long where only output tells an Enter answered).
    fn at_prompt(&mut self) -> Prompt {
        if !self.at_shell() {
            return Prompt::Busy;
        }
        let seen = *self.seen.lock();
        let raw = self.terminal_raw();
        if !self.line.look(&seen, raw) || !self.line.is_empty() {
            return Prompt::Busy;
        }
        let since = if self.line.settles_on_output() {
            self.stirred
        } else {
            self.keyed
        };
        let still = since + SETTLE;
        if Instant::now() < still {
            Prompt::Settling(still)
        } else {
            Prompt::Ready
        }
    }

    /// Whether the shell's process group has the terminal and the main
    /// screen shows: the keys sent go to the shell.
    fn at_shell(&self) -> bool {
        self.shell_has_terminal() && !self.mode().contains(TermMode::ALT_SCREEN)
    }

    /// Look again once the shell may be at its prompt, for a folder held.
    fn settle(&mut self, prompt: Prompt) {
        self.recheck = match prompt {
            Prompt::Settling(at) if self.follow.wants() => Some(at),
            _ => None,
        };
    }

    /// Send `bytes` to the shell for the user: keys, text, a paste. While
    /// the shell has the terminal on the main screen, they may be its
    /// line's (`prompt::Line::keys`).
    fn type_for_user(&mut self, bytes: Vec<u8>) {
        if self.at_shell() {
            let seen = *self.seen.lock();
            self.line.keys(&bytes, &seen);
        }
        self.keyed = Instant::now();
        self.stirred = self.keyed;
        self.shared.write(bytes);
        // Emptied without a word from the shell (fish's Ctrl+C at an empty
        // prompt): look again once still.
        if self.line.is_empty() && self.follow.wants() {
            self.recheck = Some(self.stirred + SETTLE);
        }
    }

    /// Where the shell is now: as PowerShell last said it, once it has
    /// (`prompt::Told`: its location is not its process's folder), else
    /// as the system says (`process::working_dir`), where every other
    /// shell's `cd` moves it.
    fn shell_dir(&self) -> Option<PathBuf> {
        if self.family == Some(follow::Family::PowerShell)
            && let Some(told) = self.told.lock().clone()
        {
            return Some(told);
        }
        skwir_platform::process::working_dir(self.pid)
    }

    /// Type a `cd` at an empty prompt: the line's until the shell runs it.
    fn type_cd(&mut self, dir: &std::path::Path) {
        if let Some(line) = self.family.and_then(|family| follow::cd_line(family, dir)) {
            let seen = *self.seen.lock();
            self.line.keys(&line, &seen);
            self.stirred = Instant::now();
            self.shared.write(line);
        }
    }

    fn mode(&self) -> TermMode {
        *self.term.lock().mode()
    }

    /// Typing returns the view to the bottom, where the prompt is.
    fn to_bottom(&self) -> bool {
        let mut term = self.term.lock();
        let scrolled = term.grid().display_offset() > 0;
        if scrolled {
            term.scroll_display(Scroll::Bottom);
        }
        scrolled
    }

    fn point(term: &Term<Listener>, at: At) -> (Point, Side) {
        let offset = i32::try_from(term.grid().display_offset()).unwrap_or(i32::MAX);
        let last = i32::try_from(term.screen_lines()).unwrap_or(i32::MAX) - 1;
        let row = i32::from(at.row).min(last);
        let col = usize::from(at.col).min(term.columns().saturating_sub(1));
        (
            Point::new(Line(row - offset), Column(col)),
            if at.right { Side::Right } else { Side::Left },
        )
    }

    /// Carry out what the UI sent. Returns whether the screen changed.
    fn apply(&mut self, input: Input) -> bool {
        match input {
            Input::Text(text) => {
                self.type_for_user(text.into_bytes());
                self.to_bottom()
            }
            Input::Key(key) => {
                let app_cursor = self.mode().contains(TermMode::APP_CURSOR);
                self.type_for_user(keys::encode(key, app_cursor));
                self.to_bottom()
            }
            Input::Paste(text) => {
                let bracketed = self.mode().contains(TermMode::BRACKETED_PASTE);
                self.type_for_user(keys::paste(&text, bracketed));
                self.to_bottom()
            }
            Input::Resize(size) => {
                let size = window_size(size);
                let mut current = self.shared.size.lock();
                if (
                    current.num_cols,
                    current.num_lines,
                    current.cell_width,
                    current.cell_height,
                ) == (
                    size.num_cols,
                    size.num_lines,
                    size.cell_width,
                    size.cell_height,
                ) {
                    return false;
                }
                *current = size;
                drop(current);
                self.term.lock().resize(term_size(size));
                if let Some(sender) = self.shared.sender.get() {
                    let _ = sender.send(Msg::Resize(size));
                }
                true
            }
            Input::Wheel(lines) => {
                let mode = self.mode();
                if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
                    // A pager or an editor scrolls itself: give it arrows.
                    let code = if lines > 0 {
                        KeyCode::Up
                    } else {
                        KeyCode::Down
                    };
                    let arrow = keys::encode(
                        Key {
                            code,
                            mods: Mods::default(),
                        },
                        mode.contains(TermMode::APP_CURSOR),
                    );
                    let bytes = arrow.repeat(lines.unsigned_abs() as usize);
                    self.type_for_user(bytes);
                    false
                } else {
                    self.term.lock().scroll_display(Scroll::Delta(lines));
                    true
                }
            }
            Input::Page(pages) => {
                let mut term = self.term.lock();
                if pages == 0 {
                    term.scroll_display(Scroll::Bottom);
                }
                for _ in 0..pages.unsigned_abs() {
                    term.scroll_display(if pages > 0 {
                        Scroll::PageUp
                    } else {
                        Scroll::PageDown
                    });
                }
                true
            }
            Input::Select { at, unit } => {
                let mut term = self.term.lock();
                let (point, side) = Self::point(&term, at);
                let kind = match unit {
                    Unit::Char => SelectionType::Simple,
                    Unit::Word => SelectionType::Semantic,
                    Unit::Line => SelectionType::Lines,
                };
                term.selection = Some(Selection::new(kind, point, side));
                true
            }
            Input::Extend(at) => {
                let mut term = self.term.lock();
                let (point, side) = Self::point(&term, at);
                match term.selection.as_mut() {
                    Some(selection) => {
                        selection.update(point, side);
                        true
                    }
                    None => false,
                }
            }
            Input::Deselect => self.term.lock().selection.take().is_some(),
            Input::SelectAll => {
                let mut term = self.term.lock();
                let top = Point::new(term.topmost_line(), Column(0));
                let end = Point::new(last_written(&term), term.last_column());
                let mut all = Selection::new(SelectionType::Simple, top, Side::Left);
                all.update(end, Side::Right);
                term.selection = Some(all);
                true
            }
            Input::ClearHistory => {
                let mut term = self.term.lock();
                if term.history_size() == 0 {
                    return false;
                }
                // As a program clearing it would (`CSI 3 J`): the view back
                // at the bottom, a selection in the history let go of.
                term.clear_screen(ClearMode::Saved);
                true
            }
            Input::Follow(dir) => {
                if self.follow_on.load(Ordering::Relaxed) && self.family.is_some() {
                    let prompt = self.at_prompt();
                    if let Some(dir) = self.follow.pane_at(dir, prompt == Prompt::Ready) {
                        self.type_cd(&dir);
                    }
                    self.settle(prompt);
                }
                false
            }
            Input::Leave { below, to } => {
                // Not held for later: the volume is let go of now. A prompt
                // still settling will do: a volume let go of does not come
                // right after an Enter typed, which the shell answered.
                if self.family.is_some()
                    && self.at_prompt() != Prompt::Busy
                    && self.shell_dir().is_some_and(|dir| dir.starts_with(&below))
                    && let Some(dir) = self.follow.leave_to(to)
                {
                    self.type_cd(&dir);
                }
                false
            }
            Input::Palette(palette) => {
                *self.shared.palette.lock() = palette;
                false
            }
            Input::Shown(shown) => {
                self.shown = shown;
                // Shown again after output it did not publish: at once.
                shown && self.stale
            }
        }
    }

    /// The least time between two looks at output: a screen's while shown.
    fn interval(&self) -> Duration {
        if self.shown {
            INTERVAL
        } else {
            HIDDEN_INTERVAL
        }
    }

    /// Where the shell is, when it is looked at after output: where the
    /// paths it printed are read from, and where the pane follows it.
    fn look_at_shell(&mut self) {
        let Some(cwd) = self.shell_dir() else {
            return;
        };
        self.cwd = Some(cwd.clone());
        // Also reads the shell's answers and learns how its line editor
        // shows them, at each look, for a volume to leave when following
        // is off.
        let prompt = self.at_prompt();
        if !self.follow_on.load(Ordering::Relaxed) {
            return;
        }
        if let Some(dir) = self.follow.shell_at(&cwd, prompt == Prompt::Ready) {
            self.type_cd(&dir);
        }
        self.settle(prompt);
    }

    /// Publish the screen. `quiet`: output paused, so its links are read,
    /// and its selection's text; flooding in, what was read before stays.
    fn publish(&mut self, exited: bool, quiet: bool) {
        if !exited {
            self.look_at_shell();
        }
        let mut term = self.term.lock();
        if quiet {
            self.links.stamp(&mut term, self.cwd.as_deref());
        }
        self.unread = !quiet;
        let range = term.selection.as_ref().and_then(|s| s.to_range(&term));
        let selected = if !quiet && range == self.selected {
            screen::Selected::Kept(self.shared.screen.read().selected_text.clone())
        } else {
            screen::Selected::Read
        };
        self.selected = range;
        let mut screen = screen::build(&term, &self.links.stamps(), selected);
        drop(term);
        screen.title.clone_from(&self.shared.title.lock());
        screen.cwd = self.follow.seen().map(PathBuf::from);
        screen.moved = self.follow.moved;
        screen.exited = exited;
        *self.shared.screen.write() = Arc::new(screen);
        self.shared.revision.fetch_add(1, Ordering::Release);
        (self.shared.waker)();
    }
}

#[cfg(test)]
mod tests {
    /// Off Unix with no setting, the shell started is named, so its
    /// family is known: PowerShell, as the crate starts it.
    #[test]
    fn windows_default_shell_is_named() {
        assert_eq!(
            super::program_named(None).as_str(),
            "powershell",
            "the crate's own"
        );
        assert_eq!(
            crate::follow::family(&super::program_named(None)),
            Some(crate::follow::Family::PowerShell)
        );
        assert_eq!(super::program_named(Some("cmd")).as_str(), "cmd");
    }

    /// With nothing Skwir set for itself, the setting's shell starts at the
    /// path it was found at, a Mac's Homebrew's beyond `PATH` included;
    /// with no setting, the crate's own start runs (`$SHELL`, else the
    /// user database's shell, a directory's users' too), but for a shell
    /// given arguments (PowerShell's start), started here.
    #[cfg(unix)]
    #[test]
    fn the_shell_found_is_the_one_started() {
        use alacritty_terminal::tty::Shell;
        use std::path::Path;
        assert_eq!(
            super::shell_command(
                Some("fish"),
                "fish",
                Path::new("/opt/homebrew/bin/fish"),
                &[],
                &[]
            ),
            Some(Shell::new("/opt/homebrew/bin/fish".to_owned(), Vec::new()))
        );
        assert_eq!(
            super::shell_command(None, "/bin/sh", Path::new("/bin/sh"), &[], &[]),
            None
        );
        let args = super::start_args(crate::follow::family("pwsh"), true);
        assert_eq!(
            super::shell_command(None, "pwsh", Path::new("/usr/bin/pwsh"), &args, &[]),
            Some(Shell::new("/usr/bin/pwsh".to_owned(), args))
        );
    }

    /// PowerShell alone is started with what says where it is, run once
    /// its profile has, a login's first where asked, as a plain command of
    /// one line that any command line passes whole (no double quote,
    /// backslash or comment); it takes its key from the environment, never
    /// the command line.
    #[test]
    fn powershell_is_started_with_what_says_where_it_is() {
        use crate::follow::{Family, family};
        for shell in ["bash", "fish", "cmd", "nu"] {
            assert!(super::start_args(family(shell), true).is_empty(), "{shell}");
        }
        let args = super::start_args(Some(Family::PowerShell), false);
        assert_eq!(args[..2], ["-NoExit", "-Command"]);
        assert_eq!(args.len(), 3);
        assert_eq!(
            super::start_args(Some(Family::PowerShell), true)[..3],
            ["-Login", "-NoExit", "-Command"]
        );
        let script = &args[2];
        assert!(!script.contains(['\n', '\r', '"', '\\', '#']), "{script}");
        assert!(script.contains("]7701;"), "{script}");
        assert!(script.contains(super::KEY_VARIABLE), "{script}");
        assert!(script.starts_with("& { $key = "), "{script}");
        // Installed only where the language is whole, and said where
        // nothing it meets can keep the line from being read.
        assert!(
            script.contains("LanguageMode -ne 'FullLanguage'"),
            "{script}"
        );
        assert_eq!(
            script.matches("& $say").count(),
            script.matches("try { & $say } catch {}").count(),
            "{script}"
        );
    }

    /// A session's key is as long as the scan reads, hexadecimal, and
    /// another each time.
    #[test]
    fn a_session_key_is_its_own() {
        let key = super::session_key();
        assert_eq!(key.len(), crate::prompt::KEY_LEN);
        assert!(key.bytes().all(|byte| byte.is_ascii_hexdigit()), "{key}");
        assert_ne!(key, super::session_key());
    }

    /// An argument passed through `/bin/sh` is one word, as it was, its
    /// quotes, spaces and Escape included: PowerShell's start, which holds
    /// single quotes, arrives whole.
    #[cfg(unix)]
    #[test]
    fn an_argument_passes_through_sh_whole() {
        for text in [
            super::powershell_start(),
            "it's 'quoted' $HOME `x` \\ \"\u{1b}".to_owned(),
            String::new(),
        ] {
            let out = skwir_platform::process::command("/bin/sh")
                .args(["-c", &format!("printf %s {}", super::sh_word(&text))])
                .output()
                .unwrap();
            assert!(out.status.success());
            assert_eq!(String::from_utf8(out.stdout).unwrap(), text);
        }
    }
}
