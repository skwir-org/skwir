//! A real shell on a real pseudo-terminal, through the provider the UI uses:
//! what is typed runs, the shell and the pane keep to the same folder, the
//! shell follows only at an empty prompt (a line typed runs where it was
//! typed, then the shell follows), and disabling the plugin hangs up on
//! the shell. A POSIX shell, and bash, zsh, fish, dash and PowerShell
//! where the machine has them: Unix's (the Windows terminal is step H,
//! ADR-035).
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use skwir_core::app::{App, AppConfig};
use skwir_core::plugin::Plugin;
use skwir_core::terminal::{
    Input, Key, KeyCode, Mods, Palette, Screen, Size, Spawn, TerminalSession,
};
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

    /// Wait until the screen has not changed for half a second: by then
    /// the plugin has typed what it would on its own after the shell's
    /// last output (a look, then `SETTLE`).
    fn settled(&self) -> Arc<Screen> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let revision = self.session.revision();
            let woken = self.woken.recv_timeout(Duration::from_millis(500));
            if woken.is_err() && self.session.revision() == revision {
                return self.session.screen();
            }
            assert!(
                Instant::now() < deadline,
                "the screen never settled:\n{}",
                text(&self.session.screen())
            );
        }
    }

    /// Type `line` once the shell waits at its prompt (`/bin/sh`'s ends in
    /// `$`): typed before, the terminal echoes it at once, and what it
    /// prints follows the prompt on its line (`$ left`), as on a busy
    /// runner where the shell starts or runs a `cd` later.
    fn type_line(&self, line: &str) {
        self.until("the shell's prompt", |s| last_line(s).ends_with('$'));
        self.session.send(Input::Text(format!("{line}\r")));
    }
}

/// The last line with something on it: the prompt, and what is typed there.
fn last_line(screen: &Screen) -> String {
    text(screen)
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default()
        .to_owned()
}

fn has_line(screen: &Screen, wanted: &str) -> bool {
    text(screen).lines().any(|line| line == wanted)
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
    // Typed before the prompt, the first line printed would follow it
    // (`$ [...]`), as on a busy runner (`type_line`).
    shell.until("the shell's prompt", |s| last_line(s).ends_with('$'));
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

/// The first `name` on `PATH`, else at one of `also`, that runs `check`
/// (with `-c`), or none, said so: a test of a shell the machine lacks is
/// skipped.
fn installed(name: &str, check: &str, also: &[&str]) -> Option<PathBuf> {
    let found = skwir_core::os_path::find_programs(name)
        .into_iter()
        .chain(also.iter().map(PathBuf::from))
        .find(|shell| {
            skwir_platform::process::command(shell)
                .args(["-c", check])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        });
    match &found {
        Some(shell) => eprintln!("{name}: {}", shell.display()),
        None => eprintln!("skipped: no {name} here that runs `{check}`"),
    }
    found
}

/// A bash with its line editor (readline; a build without it, as Nix's
/// plain `bash`, has the terminal's line), wherever systems put one.
fn bash() -> Option<PathBuf> {
    installed(
        "bash",
        r#"[ -n "$BASH_VERSION" ] && set -o emacs"#,
        &[
            "/bin/bash",
            "/usr/bin/bash",
            "/usr/local/bin/bash",
            "/opt/homebrew/bin/bash",
            "/run/current-system/sw/bin/bash",
        ],
    )
}

/// The panel's shell as the user's would start, with none of the machine's
/// or the user's startup files but those the test writes: a script named
/// `name` in `dir`, which starts `real` with `vars` set and `args`, then
/// what the plugin starts the script with (PowerShell's start).
fn wrapped(dir: &Path, name: &str, real: &Path, vars: &[(&str, String)], args: &[&str]) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let quoted = |word: &str| format!("'{}'", word.replace('\'', r"'\''"));
    let mut words = vec!["exec".to_owned(), "env".to_owned()];
    words.extend(
        vars.iter()
            .map(|(name, value)| quoted(&format!("{name}={value}"))),
    );
    words.push(quoted(real.to_str().expect("a shell's path is text")));
    words.extend(args.iter().map(|arg| quoted(arg)));
    words.push("\"$@\"".to_owned());
    std::fs::create_dir_all(dir).unwrap();
    let script = dir.join(name);
    std::fs::write(&script, format!("#!/bin/sh\n{}\n", words.join(" "))).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

/// bash with `inputrc` read for its line editor, and `$ ` for a prompt.
fn wrapped_bash(root: &Path, bash: &Path, inputrc: &str) -> PathBuf {
    let dir = root.join("shell");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("inputrc"), inputrc).unwrap();
    let vars = [
        ("INPUTRC", dir.join("inputrc").display().to_string()),
        ("HISTFILE", String::new()),
        ("PS1", "$ ".to_owned()),
    ];
    wrapped(&dir, "bash", bash, &vars, &["--norc", "--noprofile"])
}

/// zsh with `$ ` for a prompt and `more` in its `.zshrc`: in its emacs
/// keys, or in the vi keys it takes by itself where `$EDITOR` names vi.
fn wrapped_zsh(root: &Path, zsh: &Path, vi: bool, more: &str) -> PathBuf {
    let dir = root.join("shell");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(".zshenv"), "unsetopt GLOBAL_RCS\n").unwrap();
    let keys = if vi { "" } else { "bindkey -e\n" };
    std::fs::write(
        dir.join(".zshrc"),
        format!("PS1='$ '\nunsetopt PROMPT_SP\n{keys}{more}\n"),
    )
    .unwrap();
    let editor = if vi { "vi" } else { "" };
    let vars = [
        ("ZDOTDIR", dir.display().to_string()),
        ("EDITOR", editor.to_owned()),
        ("VISUAL", editor.to_owned()),
    ];
    wrapped(&dir, "zsh", zsh, &vars, &[])
}

/// fish with `$ ` for a prompt, no greeting, and a history of its own run
/// (private mode: none read or written).
fn wrapped_fish(root: &Path, fish: &Path) -> PathBuf {
    let dir = root.join("shell");
    std::fs::create_dir_all(dir.join("config/fish")).unwrap();
    std::fs::write(
        dir.join("config/fish/config.fish"),
        "set -g fish_greeting ''\nfunction fish_prompt; echo -n '$ '; end\nfunction fish_right_prompt; end\n",
    )
    .unwrap();
    let vars = [
        ("XDG_CONFIG_HOME", dir.join("config").display().to_string()),
        ("fish_private_mode", "1".to_owned()),
    ];
    wrapped(&dir, "fish", fish, &vars, &[])
}

/// A key with Alt, as the panel sends it.
fn alt(code: KeyCode) -> Input {
    Input::Key(Key {
        code,
        mods: Mods {
            alt: true,
            ..Mods::default()
        },
    })
}

/// A key with Ctrl, as the panel sends it.
fn ctrl(c: char) -> Input {
    Input::Key(Key {
        code: KeyCode::Char(c),
        mods: Mods {
            ctrl: true,
            ..Mods::default()
        },
    })
}

/// A line typed and not run is left whole while the pane goes elsewhere:
/// the `cd` waits, the line runs where it was typed, and then the shell
/// follows. At an empty prompt it follows at once, and (`ctrl_c`) after
/// Ctrl+C drops a line.
fn a_line_typed_runs_where_it_was_typed(root: &Path, program: &Path, ctrl_c: bool) {
    let first = root.join("it's here");
    let second = root.join(r"an\other one");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let (app, _plugin) = app_running(root, program.to_str().unwrap());
    let shell = Shell::open(&app, &first);
    shell.until("the shell's prompt", |s| last_line(s) == "$");

    shell
        .session
        .send(Input::Text(r#"echo "ran=$PWD""#.to_owned()));
    shell.session.send(Input::Follow(second.clone()));
    // Typed after the pane went: nothing came between the two.
    shell.session.send(Input::Text(" more".to_owned()));
    let screen = shell.until("the line typed, whole", |s| {
        last_line(s) == r#"$ echo "ran=$PWD" more"#
    });
    assert_eq!(screen.cwd.as_deref(), Some(first.as_path()));
    shell.session.send(Input::Text("\r".to_owned()));
    let ran = format!("ran={} more", first.display());
    let screen = shell.until(
        "the line run where it was typed, then the shell following",
        // The shell may be there before what it says of it is drawn.
        |s| {
            has_line(s, &ran)
                && s.cwd.as_deref() == Some(second.as_path())
                && text(s).contains(" cd '")
        },
    );
    assert_eq!(
        text(&screen).matches(" cd '").count(),
        1,
        "{}",
        text(&screen)
    );

    // An empty prompt: at once.
    shell.session.send(Input::Follow(first.clone()));
    shell.until("the shell following at once", |s| {
        s.cwd.as_deref() == Some(first.as_path())
    });

    if !ctrl_c {
        drop(app);
        return;
    }
    // A line dropped with Ctrl+C: then the shell follows.
    shell.until("the shell's prompt", |s| last_line(s) == "$");
    shell.session.send(Input::Text("echo never".to_owned()));
    shell.session.send(Input::Follow(second.clone()));
    shell.until("the line typed", |s| last_line(s) == "$ echo never");
    shell.session.send(ctrl('c'));
    shell.until("the shell following once the line is dropped", |s| {
        s.cwd.as_deref() == Some(second.as_path())
    });
    shell.type_line("echo after");
    let screen = shell.until("a line typed after", |s| has_line(s, "after"));
    assert!(
        has_line(&screen, "$ echo after") && !has_line(&screen, "never"),
        "typed at an empty prompt, the line dropped not run:\n{}",
        text(&screen)
    );
    assert_eq!(screen.moved, 0, "the plugin's cds are not the user's");
    drop(app);
}

/// Lines typed with Alt+Enter, which zsh and fish take for a line more at
/// the prompt, are not run by the `cd`'s Enter: the shell follows once the
/// user's Enter ran them all, where they were typed.
fn lines_typed_with_alt_enter_run_where_they_were_typed(root: &Path, program: &Path) {
    let first = root.join("first");
    let second = root.join("second");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let (app, _plugin) = app_running(root, program.to_str().unwrap());
    let shell = Shell::open(&app, &first);
    // A line run first: the shell has shown how its line editor takes one.
    shell.type_line("echo ready");
    shell.until("a line run", |s| {
        has_line(s, "ready") && last_line(s) == "$"
    });
    shell
        .session
        .send(Input::Text(r#"echo "$PWD"-one"#.to_owned()));
    shell.session.send(alt(KeyCode::Enter));
    shell
        .session
        .send(Input::Text(r#"echo "$PWD"-two"#.to_owned()));
    shell.session.send(alt(KeyCode::Enter));
    shell.session.send(Input::Follow(second.clone()));
    let screen = shell.settled();
    assert!(
        screen.cwd.as_deref() == Some(first.as_path()) && !text(&screen).contains(" cd '"),
        "held:\n{}",
        text(&screen)
    );
    shell.session.send(Input::Text("\r".to_owned()));
    let one = format!("{}-one", first.display());
    let two = format!("{}-two", first.display());
    let screen = shell.until("the lines run, then the shell following", |s| {
        has_line(s, &one) && has_line(s, &two) && s.cwd.as_deref() == Some(second.as_path())
    });
    assert_eq!(
        text(&screen).matches(" cd '").count(),
        1,
        "{}",
        text(&screen)
    );
    drop(app);
}

/// A program reading the terminal that the user's line starts in the
/// shell itself (`read`) is not given the `cd`: it waits for the prompt.
fn a_command_reading_the_terminal_is_not_given_the_cd(root: &Path, program: &Path) {
    let there = root.join("there");
    std::fs::create_dir_all(&there).unwrap();
    let (app, _plugin) = app_running(root, program.to_str().unwrap());
    let shell = Shell::open(&app, root);
    shell.until("the shell's prompt", |s| last_line(s) == "$");
    // A second for a `cd` to come, which none does.
    shell
        .session
        .send(Input::Text(r#"read -t 1 x; echo "got=[$x]""#.to_owned()));
    shell.session.send(Input::Follow(there.clone()));
    shell.session.send(Input::Text("\r".to_owned()));
    let screen = shell.until("the read ended, then the shell following", |s| {
        text(s).lines().any(|line| line.starts_with("got="))
            && s.cwd.as_deref() == Some(there.as_path())
    });
    assert!(has_line(&screen, "got=[]"), "{}", text(&screen));
    drop(app);
}

/// A command in the shell's own process group (PowerShell runs every
/// program so) reading keys one by one on the alternate screen, as a
/// full-screen program does: the terminal is out of its canonical mode as
/// at a prompt without bracketed paste, and still it is not given the
/// `cd`. The number of bytes it read says so.
fn a_full_screen_command_is_not_given_the_cd(root: &Path, program: &Path) {
    let there = root.join("there");
    std::fs::create_dir_all(&there).unwrap();
    let (app, _plugin) = app_running(root, program.to_str().unwrap());
    let shell = Shell::open(&app, root);
    shell.until("the shell's prompt", |s| last_line(s) == "$");
    shell.session.send(Input::Text(
        r#"printf '\033[?1049h'; read -t 1 -n 1 x; printf '\033[?1049l'; echo "got=${#x}""#
            .to_owned(),
    ));
    shell.session.send(Input::Follow(there.clone()));
    shell.session.send(Input::Text("\r".to_owned()));
    let screen = shell.until("the command ended, then the shell following", |s| {
        text(s).lines().any(|line| line.starts_with("got="))
            && s.cwd.as_deref() == Some(there.as_path())
    });
    assert!(has_line(&screen, "got=0"), "{}", text(&screen));
    drop(app);
}

/// bash's line editor, readline: in its emacs keys and vi's; with
/// bracketed paste, which shows it reading, and without, where the
/// terminal's mode does.
#[test]
fn bash_follows_only_at_an_empty_prompt() {
    let Some(bash) = bash() else { return };
    for (mode, inputrc) in [
        ("emacs", ""),
        ("vi", "set editing-mode vi\n"),
        ("no bracketed paste", "set enable-bracketed-paste off\n"),
    ] {
        eprintln!("bash, {mode}");
        let tmp = home_tempdir();
        let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
        a_line_typed_runs_where_it_was_typed(&root, &wrapped_bash(&root, &bash, inputrc), true);
        let tmp = home_tempdir();
        let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
        a_command_reading_the_terminal_is_not_given_the_cd(
            &root,
            &wrapped_bash(&root, &bash, inputrc),
        );
    }
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let inputrc = "set enable-bracketed-paste off\n";
    a_full_screen_command_is_not_given_the_cd(&root, &wrapped_bash(&root, &bash, inputrc));
}

/// bash shows bracketed paste at its prompt or never: a command of the
/// user's that turns it on and off is not taken for its line editor, and
/// the shell follows at its prompt after. Where it shows it, output that
/// never stops (a job in the background) does not hold the shell back.
#[test]
fn bash_follows_whatever_its_commands_write() {
    let Some(bash) = bash() else { return };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let there = root.join("there");
    std::fs::create_dir_all(&there).unwrap();
    let program = wrapped_bash(&root, &bash, "set enable-bracketed-paste off\n");
    let (app, _plugin) = app_running(&root, program.to_str().unwrap());
    let shell = Shell::open(&app, &root);
    shell.type_line(r"printf '\033[?2004h'");
    shell.until("the first run", |s| {
        last_line(s) == "$" && text(s).matches("printf").count() == 1
    });
    shell.type_line(r"printf '\033[?2004l'");
    shell.until("the second run", |s| {
        last_line(s) == "$" && text(s).matches("printf").count() == 2
    });
    shell.session.send(Input::Follow(there.clone()));
    shell.until("the shell following", |s| {
        s.cwd.as_deref() == Some(there.as_path())
    });
    drop(app);

    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let there = root.join("there");
    std::fs::create_dir_all(&there).unwrap();
    let program = wrapped_bash(&root, &bash, "");
    let (app, _plugin) = app_running(&root, program.to_str().unwrap());
    let shell = Shell::open(&app, &root);
    shell.type_line("echo ready");
    shell.until("a line run", |s| {
        has_line(s, "ready") && last_line(s) == "$"
    });
    // A dot every 50 ms for 20 s, longer than `until` waits.
    shell.type_line("for ((i = 0; i < 400; i++)); do printf .; sleep 0.05; done &");
    shell.until("the job writing", |s| last_line(s).ends_with(".."));
    shell.session.send(Input::Follow(there.clone()));
    shell.until("the shell following while the job writes", |s| {
        s.cwd.as_deref() == Some(there.as_path())
    });
    drop(app);
}

/// zsh in its emacs keys, and in vi's, which it takes by itself where
/// `$EDITOR` names vi.
#[test]
fn zsh_follows_only_at_an_empty_prompt() {
    let Some(zsh) = installed("zsh", "true", &[]) else {
        return;
    };
    for vi in [false, true] {
        eprintln!("zsh, vi keys: {vi}");
        let tmp = home_tempdir();
        let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
        a_line_typed_runs_where_it_was_typed(&root, &wrapped_zsh(&root, &zsh, vi, ""), true);
        let tmp = home_tempdir();
        let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
        a_command_reading_the_terminal_is_not_given_the_cd(
            &root,
            &wrapped_zsh(&root, &zsh, vi, ""),
        );
    }
    // In emacs keys only: in vi's, Escape then Enter takes the line, and
    // Alt+Enter runs it.
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    lines_typed_with_alt_enter_run_where_they_were_typed(
        &root,
        &wrapped_zsh(&root, &zsh, false, ""),
    );
}

/// In zsh's vi keys, Ctrl+U kills back only to where insert began: a line
/// left for vi's command mode and taken up again is never run with the
/// `cd`, as nothing is typed into it.
#[test]
fn zsh_vi_keys_never_run_a_line_with_the_cd() {
    let Some(zsh) = installed("zsh", "true", &[]) else {
        return;
    };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let first = root.join("first");
    let second = root.join("second");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let program = wrapped_zsh(&root, &zsh, true, "");
    let (app, _plugin) = app_running(&root, program.to_str().unwrap());
    let shell = Shell::open(&app, &first);
    shell.until("the shell's prompt", |s| last_line(s) == "$");
    shell
        .session
        .send(Input::Text(r#"echo "$PWD" one two"#.to_owned()));
    shell.session.send(Input::Key(Key {
        code: KeyCode::Escape,
        mods: Mods::default(),
    }));
    shell.session.send(Input::Text("A three".to_owned()));
    shell.session.send(Input::Follow(second.clone()));
    shell.session.send(Input::Text(" four".to_owned()));
    shell.until("the line typed, whole", |s| {
        last_line(s) == r#"$ echo "$PWD" one two three four"#
    });
    shell.session.send(Input::Text("\r".to_owned()));
    let ran = format!("{} one two three four", first.display());
    shell.until("the line run alone, then the shell following", |s| {
        has_line(s, &ran) && s.cwd.as_deref() == Some(second.as_path())
    });
    drop(app);
}

/// A prompt zsh filled again by itself (`print -z`) is not the user's
/// line: in emacs keys the `cd` clears it, and it does not run.
#[test]
fn zsh_clears_a_prompt_it_filled_for_the_cd() {
    let Some(zsh) = installed("zsh", "true", &[]) else {
        return;
    };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let there = root.join("there");
    std::fs::create_dir_all(&there).unwrap();
    let program = wrapped_zsh(&root, &zsh, false, "");
    let (app, _plugin) = app_running(&root, program.to_str().unwrap());
    let shell = Shell::open(&app, &root);
    shell.type_line("print -z 'echo filled'");
    shell.until("the prompt filled", |s| last_line(s) == "$ echo filled");
    shell.session.send(Input::Follow(there.clone()));
    shell.until("the shell following", |s| {
        s.cwd.as_deref() == Some(there.as_path())
    });
    shell.type_line("echo after");
    let screen = shell.until("a line typed after", |s| has_line(s, "after"));
    assert!(
        has_line(&screen, "$ echo after") && !has_line(&screen, "filled"),
        "{}",
        text(&screen)
    );
    drop(app);
}

/// A widget on Ctrl+G that reads a key itself, as fzf's do, pushes the
/// user's line and runs one of its own, turning nothing on.
const READING_WIDGET: &str = "w() { local k; read -k1 k </dev/tty; zle push-line; \
    BUFFER=true; zle accept-line }\nzle -N w\nbindkey -M viins '^G' w\nbindkey -M emacs '^G' w\n";

/// The Enter a widget's program reads is not the user's line run: the
/// widget runs its own line, the user's comes back at the next prompt, and
/// the shell follows once that is run, in zsh's emacs keys and vi's.
#[test]
fn zsh_widgets_reading_keys_leave_the_line_typed() {
    let Some(zsh) = installed("zsh", "true", &[]) else {
        return;
    };
    for vi in [false, true] {
        eprintln!("zsh, vi keys: {vi}");
        let tmp = home_tempdir();
        let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
        let program = wrapped_zsh(&root, &zsh, vi, READING_WIDGET);
        let keys = [(ctrl('g'), ""), (Input::Text("\r".to_owned()), "")];
        a_widget_leaves_the_line_typed(&root, &program, &keys, None);
    }
}

/// zsh with fzf's keys (`fzf --zsh`), in its emacs keys or vi's, where
/// both are found, with none of the user's fzf settings.
fn zsh_with_fzf(root: &Path, vi: bool) -> Option<PathBuf> {
    let zsh = installed("zsh", "true", &[])?;
    let Some(fzf) = skwir_core::os_path::find_programs("fzf").into_iter().next() else {
        eprintln!("skipped: no fzf here");
        return None;
    };
    let rc = format!(
        "unset FZF_DEFAULT_OPTS FZF_DEFAULT_OPTS_FILE FZF_DEFAULT_COMMAND FZF_ALT_C_COMMAND \
         FZF_ALT_C_OPTS FZF_CTRL_R_OPTS FZF_TMUX FZF_TMUX_OPTS\nsource <('{}' --zsh)\n",
        fzf.display()
    );
    Some(wrapped_zsh(root, &zsh, vi, &rc))
}

/// fzf's Alt+C: fzf turns bracketed paste on again while it reads, its
/// Enter runs the widget's `cd`, and the user's line comes back at the
/// next prompt, in the folder chosen.
#[test]
fn zsh_fzf_alt_c_leaves_the_line_typed() {
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let Some(program) = zsh_with_fzf(&root, false) else {
        return;
    };
    // fzf counts what it lists (`1/1`) once it reads.
    let keys = [
        (alt(KeyCode::Char('c')), "1/1"),
        (Input::Text("sub".to_owned()), ""),
        (Input::Text("\r".to_owned()), ""),
    ];
    a_widget_leaves_the_line_typed(&root, &program, &keys, Some("sub"));
}

/// fzf's Ctrl+R left with Escape, then its Alt+C: each fzf gives the
/// terminal back to the line editor, its line kept, so the second fzf's
/// Enter is not the line's either, in zsh's emacs keys and vi's.
#[test]
fn zsh_fzf_ctrl_r_left_then_alt_c_leaves_the_line_typed() {
    for vi in [false, true] {
        eprintln!("zsh, vi keys: {vi}");
        let tmp = home_tempdir();
        let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
        let Some(program) = zsh_with_fzf(&root, vi) else {
            return;
        };
        let escape = Input::Key(Key {
            code: KeyCode::Escape,
            mods: Mods::default(),
        });
        let keys = [
            (ctrl('r'), ""),
            (escape, ""),
            (alt(KeyCode::Char('c')), "1/1"),
            (Input::Text("sub".to_owned()), ""),
            (Input::Text("\r".to_owned()), ""),
        ];
        a_widget_leaves_the_line_typed(&root, &program, &keys, Some("sub"));
    }
}

/// A line taken from fzf's Ctrl+R and run leaves the prompt empty: the
/// shell follows at once.
#[test]
fn zsh_fzf_ctrl_r_line_run_follows_at_once() {
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let Some(program) = zsh_with_fzf(&root, false) else {
        return;
    };
    let first = root.join("first");
    let second = root.join("second");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let (app, _plugin) = app_running(&root, program.to_str().unwrap());
    let shell = Shell::open(&app, &first);
    let line = r#"echo "$PWD"-hist"#;
    shell.type_line(line);
    let ran = format!("{}-hist", first.display());
    shell.until("a line run", |s| has_line(s, &ran) && last_line(s) == "$");
    shell.session.send(ctrl('r'));
    shell.settled();
    shell.session.send(Input::Text("-hist".to_owned()));
    shell.settled();
    shell.session.send(Input::Text("\r".to_owned()));
    shell.until("the line taken from the history", |s| {
        last_line(s) == format!("$ {line}")
    });
    shell.session.send(Input::Text("\r".to_owned()));
    shell.until("the line run again", |s| {
        text(s).matches(&ran).count() == 2 && last_line(s) == "$"
    });
    shell.session.send(Input::Follow(second.clone()));
    shell.until("the shell following at once", |s| {
        s.cwd.as_deref() == Some(second.as_path())
    });
    drop(app);
}

/// A line typed, then `keys` running a widget that runs a line of its own
/// (a `cd` to `moved`, below the first folder, where given), each sent
/// once the text paired with it shows, or once the screen is still: the
/// user's line comes back, is held through a follow, and runs where the
/// shell is.
fn a_widget_leaves_the_line_typed(
    root: &Path,
    program: &Path,
    keys: &[(Input, &str)],
    moved: Option<&str>,
) {
    let first = root.join("first");
    let second = root.join("second");
    std::fs::create_dir_all(first.join("sub")).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let (app, _plugin) = app_running(root, program.to_str().unwrap());
    let shell = Shell::open(&app, &first);
    shell.type_line("echo ready");
    shell.until("a line run", |s| {
        has_line(s, "ready") && last_line(s) == "$"
    });
    let line = r#"echo "$PWD"-pushed"#;
    shell.session.send(Input::Text(line.to_owned()));
    shell.until("the line typed", |s| last_line(s) == format!("$ {line}"));
    for (key, shows) in keys {
        shell.session.send(key.clone());
        if shows.is_empty() {
            shell.settled();
        } else {
            shell.until(shows, |s| text(s).contains(shows));
        }
    }
    let there = moved.map_or_else(|| first.clone(), |sub| first.join(sub));
    shell.until("the widget's line run, the user's back", |s| {
        last_line(s) == format!("$ {line}") && s.cwd.as_deref() == Some(there.as_path())
    });
    shell.session.send(Input::Follow(second.clone()));
    held(&shell, &there, &format!("$ {line}"), 0);
    shell.session.send(Input::Text("\r".to_owned()));
    let ran = format!("{}-pushed", there.display());
    let screen = shell.until("the line run, then the shell following", |s| {
        has_line(s, &ran) && s.cwd.as_deref() == Some(second.as_path())
    });
    assert_eq!(
        text(&screen).matches(" cd '").count(),
        1,
        "{}",
        text(&screen)
    );
    drop(app);
}

/// A shell the user's line starts (`inner`, as `ssh` starts one on a
/// server), killed at its prompt as a lost connection ends it: it leaves
/// bracketed paste on, but that was its own (its process group had the
/// terminal), and the shell follows once back at its prompt.
fn a_shell_killed_at_its_prompt_leaves_nothing_held(root: &Path, program: &Path, inner: &str) {
    let first = root.join("first");
    let second = root.join("second");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let pid_file = root.join("inner.pid");
    let (app, _plugin) = app_running(root, program.to_str().unwrap());
    let shell = Shell::open(&app, &first);
    shell.type_line("echo ready");
    shell.until("a line run", |s| {
        has_line(s, "ready") && last_line(s) == "$"
    });
    shell.type_line(&format!(
        "sh -c 'echo $$ > \"{}\"; exec {inner}'",
        pid_file.display()
    ));
    shell.until("the inner shell's prompt", |s| last_line(s) == "inner>");
    let pid = std::fs::read_to_string(&pid_file).unwrap();
    let killed = skwir_platform::process::command("kill")
        .args(["-KILL", pid.trim()])
        .status()
        .unwrap();
    assert!(killed.success());
    shell.until("the shell's prompt again", |s| {
        last_line(s) == "$" && text(s).contains("inner>")
    });
    shell.session.send(Input::Follow(second.clone()));
    shell.until("the shell following", |s| {
        s.cwd.as_deref() == Some(second.as_path())
    });
    drop(app);
}

#[test]
fn bash_follows_after_a_shell_killed_at_its_prompt() {
    let Some(bash) = bash() else { return };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let program = wrapped_bash(&root, &bash, "");
    let inner = format!(
        "env INPUTRC=/dev/null PS1=\"inner> \" \"{}\" --norc --noprofile -i",
        bash.display()
    );
    a_shell_killed_at_its_prompt_leaves_nothing_held(&root, &program, &inner);
}

#[test]
fn zsh_follows_after_a_shell_killed_at_its_prompt() {
    let Some(zsh) = installed("zsh", "true", &[]) else {
        return;
    };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let program = wrapped_zsh(&root, &zsh, false, "");
    let dir = root.join("inner");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(".zshenv"), "unsetopt GLOBAL_RCS\n").unwrap();
    std::fs::write(dir.join(".zshrc"), "PS1='inner> '\nbindkey -e\n").unwrap();
    let inner = format!("env ZDOTDIR=\"{}\" \"{}\" -i", dir.display(), zsh.display());
    a_shell_killed_at_its_prompt_leaves_nothing_held(&root, &program, &inner);
}

/// A pager run twice from the prompt and quit leaves nothing typed there.
#[test]
fn bash_follows_after_a_pager_quit_twice() {
    let Some(bash) = bash() else { return };
    if skwir_core::os_path::find_programs("less").is_empty() {
        eprintln!("skipped: no less here");
        return;
    }
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let first = root.join("first");
    let second = root.join("second");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    std::fs::write(first.join("notes.txt"), "a line\n".repeat(200)).unwrap();
    let program = wrapped_bash(&root, &bash, "");
    let (app, _plugin) = app_running(&root, program.to_str().unwrap());
    let shell = Shell::open(&app, &first);
    for _ in 0..2 {
        shell.type_line("LESS= less notes.txt");
        shell.until("the pager", |s| text(s).matches("a line").count() > 10);
        shell.session.send(Input::Text("q".to_owned()));
        shell.until("the prompt again", |s| last_line(s) == "$");
    }
    shell.session.send(Input::Follow(second.clone()));
    shell.until("the shell following", |s| {
        s.cwd.as_deref() == Some(second.as_path())
    });
    drop(app);
}

/// fish, whose Ctrl+C clears its line without a word.
#[test]
fn fish_follows_only_at_an_empty_prompt() {
    let Some(fish) = installed("fish", "true", &[]) else {
        return;
    };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    a_line_typed_runs_where_it_was_typed(&root, &wrapped_fish(&root, &fish), true);
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    a_suggestion_is_left_to_the_user(&root, &wrapped_fish(&root, &fish));
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    lines_typed_with_alt_enter_run_where_they_were_typed(&root, &wrapped_fish(&root, &fish));
}

/// PowerShell with `$ ` for a prompt, set by its profile as a user's
/// would be, and none of the machine's or the user's files: what Skwir
/// starts it with wraps that one. The profile notes what the last command
/// left in `$?` where the user's part reads it (`$global:seen`): in its
/// own `PSConsoleHostReadLine` wrapping `PSReadLine`'s, which reads it
/// for its prompt's error mark, or, without `PSReadLine`, in the prompt.
/// An Enter typed before `PSReadLine` has the terminal, as a busy runner
/// allows between the prompt and its first read, arrives as the line feed
/// the terminal makes of it (`ICRNL`), which `PSReadLine` runs nothing for:
/// the profile has it run the line as an Enter does.
fn wrapped_pwsh(root: &Path, pwsh: &Path) -> PathBuf {
    let dir = root.join("shell");
    let profile = dir.join("config").join("powershell");
    std::fs::create_dir_all(&profile).unwrap();
    std::fs::write(
        profile.join("Microsoft.PowerShell_profile.ps1"),
        "function prompt { $global:seen = $?; '$ ' }\n\
         $global:hostread = (Get-Command -Name PSConsoleHostReadLine -ErrorAction Ignore).ScriptBlock\n\
         if ($global:hostread) {\n\
             function global:PSConsoleHostReadLine { $global:seen = $?; & $global:hostread }\n\
             Set-PSReadLineKeyHandler -Chord 'Ctrl+j','Ctrl+Enter' -Function AcceptLine\n\
         }\n",
    )
    .unwrap();
    let vars = [
        ("XDG_CONFIG_HOME", dir.join("config").display().to_string()),
        ("XDG_DATA_HOME", dir.join("data").display().to_string()),
        ("XDG_CACHE_HOME", dir.join("cache").display().to_string()),
        ("POWERSHELL_TELEMETRY_OPTOUT", "1".to_owned()),
        ("POWERSHELL_UPDATECHECK", "Off".to_owned()),
    ];
    wrapped(&dir, "pwsh", pwsh, &vars, &["-NoLogo"])
}

/// pwsh, which `just test-all` puts on `PATH` from the flake's nixpkgs
/// for its run and requires (`SKWIR_TEST_PWSH=required`); elsewhere,
/// without one, its test is skipped, and says so.
fn pwsh() -> Option<PathBuf> {
    let found = installed("pwsh", "exit 0", &[]);
    if found.is_none() {
        assert!(
            std::env::var_os("SKWIR_TEST_PWSH").is_none_or(|wanted| wanted != "required"),
            "no pwsh on PATH, and this run requires it (SKWIR_TEST_PWSH=required)"
        );
        eprintln!(
            "SKIPPED: PowerShell's test needs pwsh on PATH; `just test-all` runs it with pwsh \
             from the flake's nixpkgs"
        );
    }
    found
}

/// PowerShell keeps its location apart from its process's folder, on
/// Linux too: what Skwir starts it with says where it is each time it
/// waits for a line, and the shell and the pane follow each other as with
/// every other shell, a prompt set later included; what it prints says
/// nowhere, and what the last command left in `$?` is read as it left it.
#[test]
fn powershell_and_the_pane_follow_each_other() {
    let Some(pwsh) = pwsh() else {
        return;
    };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let first = root.join("it's a dir");
    let second = root.join("an \u{2019}other");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let program = wrapped_pwsh(&root, &pwsh);
    let (app, _plugin) = app_running(&root, program.to_str().unwrap());
    let shell = Shell::open(&app, &first);

    shell.type_line("Write-Output ('hel' + 'lo')");
    shell.until("the command's output", |s| has_line(s, "hello"));

    // The pane goes elsewhere: the shell follows, which it says at its
    // next prompt, and that is not the user moving.
    shell.session.send(Input::Follow(second.clone()));
    shell.until("the shell following the pane", |s| {
        s.cwd.as_deref() == Some(second.as_path())
    });
    shell.type_line("Write-Output done-following");
    let screen = shell.until("the shell in the pane's folder", |s| {
        s.cwd.as_deref() == Some(second.as_path()) && has_line(s, "done-following")
    });
    assert_eq!(
        screen.moved, 0,
        "the plugin's own Set-Location is not the user's"
    );

    // The user's `Set-Location`: the pane is told once.
    shell.type_line("Set-Location ..");
    let screen = shell.until("the user's Set-Location seen", |s| {
        s.cwd.as_deref() == Some(root.as_path())
    });
    assert_eq!(screen.moved, 1);
    assert_eq!(
        text(&screen)
            .matches(" Set-Location -LiteralPath '")
            .count(),
        1,
        "one Set-Location was typed for the user"
    );

    // A file printed that says the shell is elsewhere, by a program in
    // the shell's process group and by PowerShell itself: reports keyed
    // otherwise and not at all, and other terminals' (`OSC 9;9`, which
    // Skwir read before it had its own, and `OSC 7`).
    let elsewhere = base64(first.to_str().unwrap().as_bytes());
    let forged = root.join("forged");
    std::fs::write(
        &forged,
        format!(
            "\x1b]7701;0123456789abcdef0123456789abcdef;99;{elsewhere}\x1b\\\
             \x1b]7701;99;{elsewhere}\x1b\\\
             \x1b]9;9;\"{first}\"\x07\x1b]9;9;{first}\x1b\\\
             \x1b]7;file://localhost{first}\x07\n",
            first = first.display()
        ),
    )
    .unwrap();
    shell.type_line("/bin/cat forged; Get-Content -LiteralPath forged; 'prin' + 'ted'");
    let screen = shell.until("the file printed", |s| has_line(s, "printed"));
    assert_eq!(
        screen.cwd.as_deref(),
        Some(root.as_path()),
        "it moved nowhere"
    );
    assert_eq!(screen.moved, 1, "the pane was not told");

    // What the user's part reads of the last command (`$?`) is the
    // command's, Skwir's report said between: a failure, then a success.
    shell.type_line("'fail' + 'ing'; Get-Item -LiteralPath nowhere-at-all");
    shell.until("the failure", |s| {
        has_line(s, "failing") && last_line(s) == "$"
    });
    shell.type_line("'status ' + $global:seen + ' ' + $?");
    shell.until("a failure read as one", |s| {
        has_line(s, "status False False")
    });
    shell.type_line("'status ' + $global:seen + ' ' + $?");
    shell.until("a success read as one", |s| has_line(s, "status True True"));

    // A prompt set once Skwir's start ran (oh-my-posh's, starship's):
    // where the shell is is said still.
    shell.type_line("function global:prompt { 'new $ ' }");
    shell.until("the new prompt", |s| last_line(s) == "new $");
    shell.type_line("Set-Location -LiteralPath shell");
    let screen = shell.until("the Set-Location after the new prompt", |s| {
        s.cwd.as_deref() == Some(root.join("shell").as_path())
    });
    assert_eq!(screen.moved, 2);
    drop(app);
}

/// `bytes` in Base64, as PowerShell writes a path it reports.
fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let at = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let group = (at(0) << 16) | (at(1) << 8) | at(2);
        for digit in 0..4 {
            out.push(if digit <= chunk.len() {
                char::from(DIGITS[(group >> (18 - 6 * digit)) as usize & 63])
            } else {
                '='
            });
        }
    }
    out
}

/// The screen settled with the shell in `dir`, the line typed `line`, and
/// `cds` lines of the plugin's on it: what was typed is held.
fn held(shell: &Shell, dir: &Path, line: &str, cds: usize) {
    let screen = shell.settled();
    assert!(
        screen.cwd.as_deref() == Some(dir)
            && last_line(&screen) == line
            && text(&screen).matches(" cd '").count() == cds,
        "held at {line:?} in {}:\n{}",
        dir.display(),
        text(&screen)
    );
}

/// An Enter in fish's pagers takes what they offer (a file after Tab, a
/// line of the history after Ctrl+R) and runs nothing: the line it fills
/// is left whole, and the shell follows once that line is run. fish says
/// when it runs a line (OSC 133), and turns bracketed paste off and on
/// around its completions too.
#[test]
fn fish_pagers_enter_runs_no_line() {
    let Some(fish) = installed("fish", "true", &[]) else {
        return;
    };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let first = root.join("first");
    let second = root.join("second");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    std::fs::write(first.join("alpha1"), "").unwrap();
    std::fs::write(first.join("alpha2"), "").unwrap();
    let program = wrapped_fish(&root, &fish);
    let (app, _plugin) = app_running(&root, program.to_str().unwrap());
    let shell = Shell::open(&app, &first);
    let hist = r#"echo "$PWD"-hist"#;
    shell.type_line(hist);
    let ran = format!("{}-hist", first.display());
    shell.until("a line run", |s| has_line(s, &ran) && last_line(s) == "$");

    // Tab shows the files, Tab chooses the first, Enter takes it.
    shell
        .session
        .send(Input::Text(r#"echo "$PWD" al"#.to_owned()));
    shell.session.send(Input::Text("\t".to_owned()));
    shell.until("the pager", |s| text(s).contains("alpha2"));
    shell.session.send(Input::Text("\t".to_owned()));
    shell.session.send(Input::Text("\r".to_owned()));
    let taken = r#"$ echo "$PWD" alpha1"#;
    shell.until("the file taken", |s| last_line(s) == taken);
    shell.session.send(Input::Follow(second.clone()));
    held(&shell, &first, taken, 0);
    shell.session.send(Input::Text("\r".to_owned()));
    let alpha = format!("{} alpha1", first.display());
    shell.until("the line run, then the shell following", |s| {
        has_line(s, &alpha) && s.cwd.as_deref() == Some(second.as_path())
    });

    // Ctrl+R shows the history, typing narrows it, Enter takes a line.
    shell.until("the prompt", |s| last_line(s) == "$");
    shell.session.send(ctrl('r'));
    shell.session.send(Input::Text("-hist".to_owned()));
    shell.until("the history", |s| last_line(s) != "$");
    shell.session.send(Input::Text("\r".to_owned()));
    let taken = format!("$ {hist}");
    shell.until("the line taken", |s| last_line(s) == taken);
    shell.session.send(Input::Follow(first.clone()));
    held(&shell, &second, &taken, 1);
    shell.session.send(Input::Text("\r".to_owned()));
    let ran = format!("{}-hist", second.display());
    shell.until("the line run, then the shell following", |s| {
        has_line(s, &ran) && s.cwd.as_deref() == Some(first.as_path())
    });
    drop(app);
}

/// fish keeps reading a block left open, and its `read` draws a prompt of
/// its own while the line runs: neither is given the `cd`, which waits for
/// the block to run and for `read` to have its answer.
#[test]
fn fish_open_block_and_read_wait_for_their_line() {
    let Some(fish) = installed("fish", "true", &[]) else {
        return;
    };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let first = root.join("first");
    let second = root.join("second");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let program = wrapped_fish(&root, &fish);
    let (app, _plugin) = app_running(&root, program.to_str().unwrap());
    let shell = Shell::open(&app, &first);
    shell.type_line("echo ready");
    shell.until("a line run", |s| {
        has_line(s, "ready") && last_line(s) == "$"
    });

    shell.session.send(Input::Text("begin\r".to_owned()));
    shell
        .session
        .send(Input::Text(r#"echo "$PWD"-in"#.to_owned()));
    shell.session.send(Input::Text("\r".to_owned()));
    shell.session.send(Input::Follow(second.clone()));
    let screen = shell.settled();
    assert!(
        screen.cwd.as_deref() == Some(first.as_path()) && !text(&screen).contains(" cd '"),
        "held in the block:\n{}",
        text(&screen)
    );
    shell.session.send(Input::Text("end\r".to_owned()));
    let ran = format!("{}-in", first.display());
    shell.until("the block run, then the shell following", |s| {
        has_line(s, &ran) && s.cwd.as_deref() == Some(second.as_path())
    });

    shell.type_line(r#"read x; echo "got=[$x]""#);
    shell.until("read's prompt", |s| last_line(s) == "read>");
    shell.session.send(Input::Follow(first.clone()));
    held(&shell, &second, "read>", 1);
    shell.session.send(Input::Text("an answer\r".to_owned()));
    shell.until("read answered, then the shell following", |s| {
        has_line(s, "got=[an answer]") && s.cwd.as_deref() == Some(first.as_path())
    });
    drop(app);
}

/// A shell that suggests the rest of a line (fish, zsh-autosuggestions)
/// runs what was typed on Enter, the suggestion left out, and the shell
/// follows after.
fn a_suggestion_is_left_to_the_user(root: &Path, program: &Path) {
    let there = root.join("there");
    std::fs::create_dir_all(&there).unwrap();
    let (app, _plugin) = app_running(root, program.to_str().unwrap());
    let shell = Shell::open(&app, root);
    shell.type_line("echo kept and more");
    shell.until("a line in the history", |s| has_line(s, "kept and more"));
    shell.session.send(Input::Text("echo kept".to_owned()));
    shell.until("the rest of it suggested", |s| {
        last_line(s) == "$ echo kept and more"
    });
    shell.session.send(Input::Follow(there.clone()));
    shell.session.send(Input::Text("\r".to_owned()));
    shell.until("the line typed run alone, then the shell following", |s| {
        has_line(s, "kept") && s.cwd.as_deref() == Some(there.as_path())
    });
    drop(app);
}

/// zsh-autosuggestions, where a package put it (a data folder's
/// `zsh-autosuggestions`, Arch's `zsh/plugins`).
#[test]
fn zsh_autosuggestions_suggestion_is_left_to_the_user() {
    let Some(zsh) = installed("zsh", "true", &[]) else {
        return;
    };
    // A distribution's data folders, Linux's; Homebrew's on a Mac.
    #[cfg(target_os = "linux")]
    let data = skwir_core::xdg::data_dirs();
    #[cfg(not(target_os = "linux"))]
    let data: Vec<PathBuf> = Vec::new();
    let script = data
        .into_iter()
        .chain(["/usr/share", "/usr/local/share", "/opt/homebrew/share"].map(PathBuf::from))
        .flat_map(|dir| {
            [
                dir.join("zsh-autosuggestions"),
                dir.join("zsh/plugins/zsh-autosuggestions"),
            ]
        })
        .map(|dir| dir.join("zsh-autosuggestions.zsh"))
        .find(|script| script.is_file());
    let Some(script) = script else {
        eprintln!("skipped: no zsh-autosuggestions here");
        return;
    };
    eprintln!("zsh-autosuggestions: {}", script.display());
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let source = format!(
        "source '{}'",
        script.display().to_string().replace('\'', r"'\''")
    );
    a_suggestion_is_left_to_the_user(&root, &wrapped_zsh(&root, &zsh, false, &source));
}

/// A shell with no line editor (dash) has the terminal's own line, which
/// the plugin reads the same: a line typed is left whole, runs where it
/// was typed, and the shell follows after. Not after Ctrl+C: dash drops
/// the line read after one at its prompt, whoever types it.
#[test]
fn a_shell_without_a_line_editor_follows_only_at_an_empty_prompt() {
    let Some(dash) = installed("dash", "true", &[]) else {
        return;
    };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let program = wrapped(
        &root.join("shell"),
        "dash",
        &dash,
        &[("PS1", "$ ".to_owned()), ("ENV", String::new())],
        &[],
    );
    a_line_typed_runs_where_it_was_typed(&root, &program, false);
}
