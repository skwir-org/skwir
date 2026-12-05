//! A real shell on a real pseudo-terminal, through the provider the UI uses:
//! what is typed runs, the shell and the pane keep to the same folder, and
//! disabling the plugin hangs up on the shell. A POSIX shell: Unix's (the
//! Windows terminal is step H, ADR-035).
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::plugin::Plugin;
use skwir_core::terminal::{Input, Palette, Screen, Size, Spawn, TerminalSession};
use skwir_plugin_terminal::TerminalPlugin;

/// On the home filesystem, like every test that needs real directories.
fn home_tempdir() -> tempfile::TempDir {
    let base = PathBuf::from(std::env::var_os("HOME").expect("HOME"))
        .join(".cache")
        .join("skwir-tests");
    std::fs::create_dir_all(&base).expect("test base");
    tempfile::Builder::new()
        .prefix("t-")
        .tempdir_in(base)
        .expect("tempdir")
}

fn text(screen: &Screen) -> String {
    let mut out = String::new();
    for line in &screen.lines {
        let mut row = String::new();
        for run in line {
            while row.chars().count() < usize::from(run.col) {
                row.push(' ');
            }
            row.push_str(&run.text);
        }
        out.push_str(row.trim_end());
        out.push('\n');
    }
    out
}

struct Shell {
    session: Arc<dyn TerminalSession>,
    woken: mpsc::Receiver<()>,
}

impl Shell {
    fn open(app: &App, dir: &Path) -> Self {
        let (tx, woken) = mpsc::channel();
        let session = app
            .terminals
            .provider()
            .expect("the plugin provides terminals")
            .open(
                spawn(dir),
                Arc::new(move || {
                    let _ = tx.send(());
                }),
            )
            .expect("a shell starts");
        Self { session, woken }
    }

    /// Wait for a screen that satisfies `test`, each one announced by a wake.
    fn until(&self, what: &str, test: impl Fn(&Screen) -> bool) -> Arc<Screen> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let screen = self.session.screen();
            if test(&screen) {
                return screen;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "{what}; the screen:\n{}", text(&screen));
            let _ = self
                .woken
                .recv_timeout(left.min(Duration::from_millis(200)));
        }
    }

    /// Type `line` once the shell waits at its prompt (`/bin/sh`'s ends in
    /// `$`): typed before, the terminal echoes it at once, and what it
    /// prints follows the prompt on its line (`$ left`), as on a busy
    /// runner where the shell starts or runs a `cd` later.
    fn type_line(&self, line: &str) {
        self.until("the shell's prompt", |s| {
            text(s)
                .lines()
                .rev()
                .find(|line| !line.trim().is_empty())
                .is_some_and(|line| line.trim_end().ends_with('$'))
        });
        self.session.send(Input::Text(format!("{line}\r")));
    }
}

/// A terminal of the usual size in `dir`.
fn spawn(dir: &Path) -> Spawn {
    Spawn {
        dir: dir.to_owned(),
        size: Size {
            cols: 100,
            rows: 30,
            cell_width: 8,
            cell_height: 16,
        },
        palette: Palette {
            ansi: [[0; 3]; 16],
            fg: [255; 3],
            bg: [0; 3],
        },
    }
}

fn app(root: &Path) -> (Arc<App>, Arc<TerminalPlugin>) {
    // A shell whose prompt and quoting the test knows, whatever the user's.
    app_running(root, "/bin/sh")
}

/// An app whose terminal runs `program`.
fn app_running(root: &Path, program: &str) -> (Arc<App>, Arc<TerminalPlugin>) {
    let app = App::new(AppConfig::ephemeral(root.join("app"))).expect("app");
    app.settings
        .set("terminal.program", toml::Value::String(program.into()));
    let plugin = Arc::new(TerminalPlugin::default());
    app.plugins
        .add(Arc::clone(&plugin) as Arc<dyn Plugin>, &app);
    (app, plugin)
}

#[test]
fn what_is_typed_runs_and_the_shell_and_the_pane_follow_each_other() {
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let first = root.join("it's a dir");
    let second = root.join("an\\other");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let (app, _plugin) = app(&root);
    let shell = Shell::open(&app, &first);

    shell.type_line("echo hel''lo");
    shell.until("the command's output", |s| {
        text(s).lines().any(|line| line == "hello")
    });

    // The pane goes elsewhere: the shell follows, and that is not the user
    // moving.
    shell.session.send(Input::Follow(second.clone()));
    // There before anything more is typed: the plugin types its `cd`.
    shell.until("the shell following the pane", |s| {
        s.cwd.as_deref() == Some(second.as_path())
    });
    shell.type_line("echo done-following");
    let screen = shell.until("the shell in the pane's folder", |s| {
        s.cwd.as_deref() == Some(second.as_path())
            && text(s).lines().any(|line| line == "done-following")
    });
    assert_eq!(screen.moved, 0, "the plugin's own cd is not the user's");

    // The user changes directory: the pane is told once.
    shell.type_line("cd ..");
    let screen = shell.until("the user's cd seen", |s| {
        s.cwd.as_deref() == Some(root.as_path())
    });
    assert_eq!(screen.moved, 1);
    // The pane follows it there; nothing is typed back.
    shell.session.send(Input::Follow(root.clone()));
    shell.type_line("echo still-here");
    let screen = shell.until("the shell left alone", |s| {
        text(s).lines().any(|line| line == "still-here")
    });
    assert_eq!(
        text(&screen).matches(" cd '").count(),
        1,
        "one cd was typed for the user, the first"
    );

    drop(app);
}

/// The shell gets the environment skwir was started with, as every program
/// skwir starts does: what skwir set for itself alone (ADR-002's driver
/// filter) is not the shell's, though the crate starts it. Started through
/// `/bin/sh`, it is still the shell the pane and the shell follow, at a
/// path `env` would take for a variable (`a=b`).
#[test]
#[allow(
    unsafe_code,
    reason = "nextest runs each test in a process of its own, and this one sets its variable before the app starts a thread"
)]
fn the_shell_gets_the_environment_skwir_was_started_with() {
    // SAFETY: see the allowance: nothing else reads the environment yet.
    unsafe { own_variable() };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let other = root.join("it's elsewhere");
    std::fs::create_dir_all(&other).unwrap();
    let bin = root.join("a=b");
    std::fs::create_dir_all(&bin).unwrap();
    std::os::unix::fs::symlink("/bin/sh", bin.join("sh")).unwrap();
    let (app, _plugin) = app_running(&root, bin.join("sh").to_str().unwrap());
    let shell = Shell::open(&app, &root);
    shell.type_line("echo \"own=${SKWIR_TEST_OWN-unset} path=${PATH:+kept}\"");
    shell.until("the shell's environment told", |s| {
        text(s).lines().any(|line| line == "own=unset path=kept")
    });
    shell.session.send(Input::Follow(other.clone()));
    shell.until("the shell following the pane", |s| {
        s.cwd.as_deref() == Some(other.as_path())
    });
    shell.type_line("cd ..");
    let screen = shell.until("the user's cd seen", |s| {
        s.cwd.as_deref() == Some(root.as_path())
    });
    assert_eq!(screen.moved, 1);
    drop(app);
}

/// Set a variable for skwir alone, as ADR-002's driver filter is.
///
/// # Safety
///
/// As `process::set_own_variables`: before the test starts a thread.
#[allow(
    unsafe_code,
    reason = "the caller's promise: nextest runs each test in a process of its own"
)]
unsafe fn own_variable() {
    // SAFETY: the caller's promise.
    unsafe {
        skwir_platform::process::set_own_variables(&[(
            "SKWIR_TEST_OWN",
            std::ffi::OsStr::new("skwir's alone"),
        )]);
    }
}

/// A shell that is not there is said so as the terminal starts, though
/// what skwir set for itself alone makes it start through another: the
/// terminal does not open to close at once, saying nothing. A name not on
/// `PATH`, a path to nothing.
#[test]
#[allow(
    unsafe_code,
    reason = "nextest runs each test in a process of its own, and this one sets its variable before the app starts a thread"
)]
fn a_shell_not_installed_is_said_so() {
    // SAFETY: see the allowance: nothing else reads the environment yet.
    unsafe { own_variable() };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let gone = root.join("gone").join("zsh");
    for (at, missing) in [
        ("named", "skwir-no-such-shell"),
        ("path", gone.to_str().unwrap()),
    ] {
        let place = root.join(at);
        std::fs::create_dir_all(&place).unwrap();
        let (app, _plugin) = app_running(&place, missing);
        let refused = app
            .terminals
            .provider()
            .expect("the plugin provides terminals")
            .open(spawn(&place), Arc::new(|| {}))
            .err()
            .expect("no shell starts");
        assert_eq!(refused.to_string(), format!("{missing} is not installed"));
        assert_eq!(
            refused
                .downcast_ref::<std::io::Error>()
                .map(std::io::Error::kind),
            Some(std::io::ErrorKind::NotFound),
            "as a start refused"
        );
        drop(app);
    }
}

/// A shell in a folder of a volume about to be let go of leaves it for the
/// folder given, following or not, and the pane is not told it moved
/// (ADR-149, amended); one elsewhere stays.
#[test]
fn a_shell_on_a_volume_let_go_of_leaves_it() {
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let volume = root.join("a drive");
    let inside = volume.join("it's inside");
    let home = root.join("home");
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let (app, _plugin) = app(&root);
    app.settings
        .set("terminal.follow", toml::Value::Boolean(false));
    let shell = Shell::open(&app, &inside);
    // Its prompt up, so what is typed is echoed once.
    shell.type_line("echo ready");
    shell.until("the shell in its folder, ready", |s| {
        s.cwd.as_deref() == Some(inside.as_path()) && text(s).lines().any(|line| line == "ready")
    });
    // Elsewhere: nothing typed.
    shell.session.send(Input::Leave {
        below: root.join("another drive"),
        to: home.clone(),
    });
    shell.session.send(Input::Leave {
        below: volume.clone(),
        to: home.clone(),
    });
    // Gone before anything more is typed: the plugin types its `cd`.
    shell.until("the shell leaving the volume", |s| {
        s.cwd.as_deref() == Some(home.as_path())
    });
    shell.type_line("echo left");
    let screen = shell.until("the shell gone home", |s| {
        s.cwd.as_deref() == Some(home.as_path()) && text(s).lines().any(|line| line == "left")
    });
    assert_eq!(screen.moved, 0, "the pane stays where it is");
    assert_eq!(
        text(&screen).matches(" cd '").count(),
        1,
        "one cd typed:\n{}",
        text(&screen)
    );
    drop(app);
}

#[test]
fn the_shell_ends_on_exit_and_disabling_hangs_up_on_it() {
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let (app, _plugin) = app(&root);

    let leaving = Shell::open(&app, &root);
    leaving.type_line("exit");
    leaving.until("the end of the shell", |s| s.exited);

    let staying = Shell::open(&app, &root);
    staying.type_line("echo pid=$$");
    let screen = staying.until("the shell's pid", |s| {
        text(s).lines().any(|line| line.starts_with("pid="))
    });
    let pid: u32 = text(&screen)
        .lines()
        .find_map(|line| line.strip_prefix("pid="))
        .and_then(|pid| pid.trim().parse().ok())
        .expect("a pid");
    assert!(alive(pid));
    assert!(app.plugins.set_enabled("terminal", false, &app));
    assert!(app.terminals.provider().is_none());
    // Hung up on and reaped, though the UI still holds its handle.
    let deadline = Instant::now() + Duration::from_secs(10);
    while alive(pid) {
        assert!(Instant::now() < deadline, "the shell outlived its plugin");
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(staying);
}

/// Whether the process `pid` is there, a zombie until it is reaped, as a
/// signal of none finds it: on every Unix, where `/proc` is Linux's.
fn alive(pid: u32) -> bool {
    i32::try_from(pid)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
        .is_some_and(|pid| rustix::process::test_kill_process(pid).is_ok())
}

/// Select all takes the history and the screen down to the last line
/// written, not the blank rows under the prompt; clearing the history
/// forgets the lines above the screen and keeps the screen.
#[test]
fn everything_is_selected_and_the_history_cleared() {
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let (app, _plugin) = app(&root);
    let shell = Shell::open(&app, &root);

    // More lines than the 30 rows, then the screen cleared: what it showed
    // goes to the history, and the prompt stands over blank rows.
    shell.type_line("seq 1 100; echo the-end; printf '\\033[H\\033[2J'");
    let screen = shell.until("the screen cleared over a history", |s| {
        s.history > 100 && text(s).trim_end().lines().count() == 1
    });
    let prompt = text(&screen).trim_end().to_owned();

    shell.session.send(Input::SelectAll);
    let screen = shell.until("everything selected", |s| s.selected_text.is_some());
    let all = screen.selected_text.clone().unwrap();
    let lines: Vec<&str> = all.lines().map(str::trim_end).collect();
    assert!(
        lines[0].contains("seq 1 100"),
        "from the first line: {all:?}"
    );
    assert!(lines.contains(&"100") && lines.contains(&"the-end"));
    assert_eq!(lines.last().copied(), Some(prompt.as_str()));
    assert!(!all.trim_end_matches(' ').ends_with('\n'), "{all:?}");

    shell.session.send(Input::ClearHistory);
    let screen = shell.until("the history cleared", |s| s.history == 0);
    assert_eq!(text(&screen).trim_end(), prompt, "the screen stays");
}

/// Paths typed at the prompt, quoted by the session for its shell, come
/// back from it as they are; one a shell line cannot carry is refused
/// with its name.
#[test]
fn paths_typed_at_the_prompt_are_read_back_as_they_are() {
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let (app, _plugin) = app(&root);
    let shell = Shell::open(&app, &root);
    let paths = [root.join("it's a dir"), root.join(r"an\other one")];

    let words = shell.session.quote(&paths).expect("quoted for sh");
    shell
        .session
        .send(Input::Text("printf '[%s]\\n' ".to_owned()));
    shell.session.send(Input::Paste(format!("{words} ")));
    shell.session.send(Input::Text("\r".to_owned()));
    let screen = shell.until("the paths printed back", |s| {
        text(s).lines().filter(|line| line.starts_with('[')).count() == 2
    });
    let printed: Vec<String> = text(&screen)
        .lines()
        .filter_map(|line| line.strip_prefix('[')?.strip_suffix(']'))
        .map(str::to_owned)
        .collect();
    let expected: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    assert_eq!(printed, expected);

    let error = shell
        .session
        .quote(&[root.join("two\nlines")])
        .expect_err("a line break is refused")
        .to_string();
    assert!(error.contains(r"two\nlines"), "{error}");
}
