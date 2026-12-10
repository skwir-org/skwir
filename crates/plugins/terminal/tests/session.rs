//! A real shell on a real pseudo-terminal, through the provider the UI uses:
//! what is typed runs, the shell and the pane keep to the same folder, a
//! line typed at the prompt comes back after the shell follows, and
//! disabling the plugin hangs up on the shell. A POSIX shell, and bash,
//! zsh, fish and dash where the machine has them: Unix's (the Windows
//! terminal is step H, ADR-035).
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
/// `name` in `dir`, which starts `real` with `vars` set and `args`.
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

/// zsh in its emacs keys (`$EDITOR` naming vi would choose vi's), `$ `
/// for a prompt, and `more` in its `.zshrc`.
fn wrapped_zsh(root: &Path, zsh: &Path, more: &str) -> PathBuf {
    let dir = root.join("shell");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(".zshenv"), "unsetopt GLOBAL_RCS\n").unwrap();
    std::fs::write(
        dir.join(".zshrc"),
        format!("PS1='$ '\nunsetopt PROMPT_SP\nbindkey -e\n{more}\n"),
    )
    .unwrap();
    wrapped(
        &dir,
        "zsh",
        zsh,
        &[("ZDOTDIR", dir.display().to_string())],
        &[],
    )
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

/// What was typed at the prompt and not run comes back once the shell has
/// followed the pane, and runs there; an empty prompt stays empty, though
/// a line was killed before (the kill ring's last line is not yanked).
fn a_line_typed_comes_back(root: &Path, program: &Path) {
    let first = root.join("it's here");
    let second = root.join(r"an\other one");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let (app, _plugin) = app_running(root, program.to_str().unwrap());
    let shell = Shell::open(&app, &first);
    // A line killed (Ctrl+U), then another run.
    shell.type_line("stale words\x15echo killed-before");
    shell.until("a line run after one killed", |s| {
        has_line(s, "killed-before")
    });

    let typed = r#"$ echo "kept=$PWD""#;
    shell
        .session
        .send(Input::Text(r#"echo "kept=$PWD""#.to_owned()));
    shell.until("the line typed", |s| last_line(s) == typed);
    shell.session.send(Input::Follow(second.clone()));
    shell.until("the shell following the pane, the line typed back", |s| {
        s.cwd.as_deref() == Some(second.as_path()) && last_line(s) == typed
    });
    shell.session.send(Input::Text("\r".to_owned()));
    let ran = format!("kept={}", second.display());
    shell.until("the line run where the pane is", |s| has_line(s, &ran));

    // The prompt empty: nothing comes back, the line killed last (the one
    // typed, with the `#` after it) included.
    shell.session.send(Input::Follow(first.clone()));
    shell.until("the shell back", |s| {
        s.cwd.as_deref() == Some(first.as_path())
    });
    shell.type_line("echo after");
    let screen = shell.until("a line typed after", |s| has_line(s, "after"));
    assert!(
        has_line(&screen, "$ echo after"),
        "typed at an empty prompt:\n{}",
        text(&screen)
    );
    assert_eq!(screen.moved, 0, "the plugin's cds are not the user's");
    drop(app);
}

/// A shell that suggests the rest of a line (fish, zsh-autosuggestions)
/// takes it into the line on Ctrl+E at its end: the line comes back as
/// typed, the suggestion left out.
fn a_suggestion_is_not_taken(root: &Path, program: &Path) {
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
    shell.until("the shell following the pane", |s| {
        s.cwd.as_deref() == Some(there.as_path())
    });
    shell.session.send(Input::Text("\r".to_owned()));
    shell.until("the line typed run, alone", |s| has_line(s, "kept"));
    drop(app);
}

/// bash's line editor, readline: in its emacs keys, and in vi's insert
/// mode, where Ctrl+A and Ctrl+E are text.
#[test]
fn bash_puts_back_a_line_typed() {
    let Some(bash) = bash() else { return };
    for (mode, inputrc) in [("emacs", ""), ("vi", "set editing-mode vi\n")] {
        let tmp = home_tempdir();
        let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
        eprintln!("bash, {mode}");
        a_line_typed_comes_back(&root, &wrapped_bash(&root, &bash, inputrc));
    }
}

#[test]
fn zsh_puts_back_a_line_typed() {
    let Some(zsh) = installed("zsh", "true", &[]) else {
        return;
    };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    a_line_typed_comes_back(&root, &wrapped_zsh(&root, &zsh, ""));
}

#[test]
fn fish_puts_back_a_line_typed_not_its_suggestion() {
    let Some(fish) = installed("fish", "true", &[]) else {
        return;
    };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    a_line_typed_comes_back(&root, &wrapped_fish(&root, &fish));
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    a_suggestion_is_not_taken(&root, &wrapped_fish(&root, &fish));
}

/// zsh-autosuggestions, where a package put it (a data folder's
/// `zsh-autosuggestions`, Arch's `zsh/plugins`).
#[test]
fn zsh_autosuggestions_suggestion_is_not_taken() {
    let Some(zsh) = installed("zsh", "true", &[]) else {
        return;
    };
    let script = skwir_core::xdg::data_dirs()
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
    a_suggestion_is_not_taken(&root, &wrapped_zsh(&root, &zsh, &source));
}

/// A shell with no line editor (dash) has the terminal's own line: the
/// line typed is cleared and lost, as before the plugin put lines back,
/// and Ctrl+Y and Backspace cancel out in the next line: nothing is left
/// in front of what is typed at the next prompt.
#[test]
fn a_shell_without_a_line_editor_is_left_a_clean_line() {
    let Some(dash) = installed("dash", "true", &[]) else {
        return;
    };
    let tmp = home_tempdir();
    let root = skwir_core::os_path::canonical(tmp.path()).unwrap();
    let there = root.join("there");
    std::fs::create_dir_all(&there).unwrap();
    let program = wrapped(
        &root.join("shell"),
        "dash",
        &dash,
        &[("PS1", "$ ".to_owned()), ("ENV", String::new())],
        &[],
    );
    let (app, _plugin) = app_running(&root, program.to_str().unwrap());
    let shell = Shell::open(&app, &root);
    shell.type_line("echo ready");
    shell.until("the shell ready", |s| has_line(s, "ready"));
    shell.session.send(Input::Text("echo lost".to_owned()));
    shell.until("the line typed", |s| last_line(s) == "$ echo lost");
    shell.session.send(Input::Follow(there.clone()));
    shell.until("the shell following the pane", |s| {
        s.cwd.as_deref() == Some(there.as_path())
    });
    shell.type_line("echo after");
    let screen = shell.until("a line typed after", |s| has_line(s, "after"));
    assert!(!has_line(&screen, "lost"), "{}", text(&screen));
    drop(app);
}
