//! Open with the default application; open a terminal.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use skwir_core::words;

/// Whether `uri` is a web link this surface follows: `http` or `https`,
/// with a host, and nothing a handler could take for another argument.
/// What a file names (a download's origin) comes here, so nothing else
/// reaches the desktop's handlers.
pub fn is_web_uri(uri: &str) -> bool {
    let lower = uri.get(..8).unwrap_or(uri).to_ascii_lowercase();
    let rest = if lower.starts_with("https://") {
        &uri[8..]
    } else if lower.starts_with("http://") {
        &uri[7..]
    } else {
        return false;
    };
    !rest.is_empty()
        && !rest.starts_with('/')
        && !uri.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Whether `uri` is a mail address to write to: `mailto:` and someone,
/// with nothing a handler could take for another argument.
pub fn is_mail_uri(uri: &str) -> bool {
    uri.get(..7)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("mailto:"))
        && uri.len() > 7
        && !uri.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Follow an address a document or the terminal shows, when the user asks:
/// a web page goes to the browser, a mail address to the mail client
/// (`is_web_uri`, `is_mail_uri`), and nothing else reaches the desktop's
/// handlers from a file's text. It starts a program: call it on a worker.
pub fn open_address(uri: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        is_web_uri(uri) || is_mail_uri(uri),
        words!(
            open_not_web_or_mail = "only web and mail links open from here",
            note = "Why a link in a document or the terminal is not followed: it is neither a web page nor a mail address."
        )
    );
    open::that_detached(uri).map_err(Into::into)
}

/// Show a place in the desktop's maps application: a `geo:` URI (RFC 5870)
/// and nothing else, so no other scheme's handler runs from here.
pub fn open_geo_uri(uri: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        uri.starts_with("geo:") && !uri.contains(char::is_whitespace),
        words!(
            open_not_geo = "not a map location",
            note = "Why a position is not shown in the desktop's maps application: it is no geo: address."
        )
    );
    open::that_detached(uri).map_err(Into::into)
}

/// Open `path` with the system default application, detached.
pub fn open_path(path: &Path) -> anyhow::Result<()> {
    open::that_detached(path).map_err(|e| {
        words!(
            open_path_failed = "open { $path }: { $error }",
            path = path.display().to_string(),
            error = anyhow::Error::from(e),
            note = "The desktop's default application could not be started for a file. path: the file; error: why."
        )
        .into()
    })
}

/// Open a terminal in `dir` running `argv`, and call `on_exit` once the
/// program, and so the terminal, has ended (on the reaper thread, see
/// [`crate::process::OnExit`]). Terminals that would hand the command to an
/// already running instance and return at once are asked to wait for it;
/// a Mac's, which all do, run it from a script that says when it ended
/// (`script::watched`).
pub fn open_terminal_watched<S: AsRef<OsStr>>(
    dir: &Path,
    argv: &[S],
    on_exit: impl FnOnce(std::io::Result<std::process::ExitStatus>) + Send + 'static,
) -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    {
        imp::watched(dir, argv, on_exit)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let mut command = imp::terminal_with(dir, argv)?;
        crate::process::spawn_watched(&mut command, on_exit).map_err(|e| launch_failed(&command, e))
    }
}

/// A command a terminal application runs and returns from at once (a
/// Mac's hand it to a window): written into a script it opens, which says
/// its process as it starts and its status as it ends, in a private
/// folder of its own; a thread waits for that process to end, so that
/// what waits for the program (an editor's buffer read back) waits for it
/// there as anywhere. Unix's alone; tried on Linux with a shell standing
/// in for the terminal.
#[cfg(unix)]
#[cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, reason = "a Mac's, tried on Linux")
)]
mod script {
    use std::ffi::OsStr;
    use std::io;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::process::ExitStatusExt;
    use std::path::Path;
    use std::process::ExitStatus;
    use std::time::{Duration, Instant};

    /// How long a terminal may take to run the script before it is said
    /// not to have: a terminal application starting cold.
    const STARTS: Duration = Duration::from_secs(60);
    /// How often the script's process is looked for while it runs.
    const LOOK_EVERY: Duration = Duration::from_millis(250);

    /// Run `argv` in `dir` from a script `open` hands the terminal, and
    /// call `on_exit` with its status once its process ended.
    pub(super) fn watched<S: AsRef<OsStr>>(
        dir: &Path,
        argv: &[S],
        open: impl FnOnce(&Path) -> anyhow::Result<()>,
        on_exit: impl FnOnce(io::Result<ExitStatus>) + Send + 'static,
    ) -> anyhow::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        // In the user's own temporary folder, readable by them alone.
        let folder = tempfile::Builder::new()
            .prefix("skwir-terminal-")
            .tempdir()?;
        let path = folder.path().join("run.command");
        std::fs::write(&path, script(folder.path(), dir, argv))?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))?;
        open(&path)?;
        std::thread::Builder::new()
            .name("skwir-terminal-wait".into())
            .spawn(move || {
                let status = wait(folder.path());
                drop(folder);
                on_exit(status);
            })?;
        Ok(())
    }

    /// The script: it says its process, runs `argv` in `dir`, then says
    /// its status, each file written whole (beside, then renamed). Every
    /// word a literal, single-quoted: no shell reads a name.
    pub(super) fn script<S: AsRef<OsStr>>(folder: &Path, dir: &Path, argv: &[S]) -> Vec<u8> {
        let at = |name: &str| quoted(folder.join(name).as_os_str());
        let mut script = b"#!/bin/sh\n".to_vec();
        script.extend_from_slice(b"echo $$ > ");
        script.extend(at("pid.part"));
        script.extend_from_slice(b" && mv ");
        script.extend(at("pid.part"));
        script.push(b' ');
        script.extend(at("pid"));
        script.extend_from_slice(b"\ncd ");
        script.extend(quoted(dir.as_os_str()));
        script.extend_from_slice(b" || exit 1\n");
        for (at_word, word) in argv.iter().enumerate() {
            if at_word > 0 {
                script.push(b' ');
            }
            script.extend(quoted(word.as_ref()));
        }
        script.extend_from_slice(b"\necho $? > ");
        script.extend(at("status.part"));
        script.extend_from_slice(b" && mv ");
        script.extend(at("status.part"));
        script.push(b' ');
        script.extend(at("status"));
        script.push(b'\n');
        script
    }

    /// `word` as the shell reads it literally: single-quoted, a quote in
    /// it closed, escaped and opened again.
    fn quoted(word: &OsStr) -> Vec<u8> {
        let mut quoted = vec![b'\''];
        for &byte in word.as_bytes() {
            if byte == b'\'' {
                quoted.extend_from_slice(b"'\\''");
            } else {
                quoted.push(byte);
            }
        }
        quoted.push(b'\'');
        quoted
    }

    /// Wait for the script to start, then for its process to end: its
    /// status, or a hang-up's where it said none (its window closed).
    fn wait(folder: &Path) -> io::Result<ExitStatus> {
        let begun = Instant::now();
        let pid = loop {
            if let Some(pid) = std::fs::read_to_string(folder.join("pid"))
                .ok()
                .and_then(|pid| pid.trim().parse::<i32>().ok())
                .and_then(rustix::process::Pid::from_raw)
            {
                break pid;
            }
            if begun.elapsed() > STARTS {
                return Err(io::Error::other(skwir_core::words!(
                    open_terminal_never_ran = "the terminal did not run the command",
                    note = "Why a program run in a terminal window was not waited for: the terminal application never started it."
                )));
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        while rustix::process::test_kill_process(pid).is_ok() {
            std::thread::sleep(LOOK_EVERY);
        }
        let said = std::fs::read_to_string(folder.join("status"))
            .ok()
            .and_then(|status| status.trim().parse::<i32>().ok());
        // A wait status: the code in its second byte, else a signal's.
        Ok(ExitStatus::from_raw(
            said.map_or(1, |code| (code & 0xff) << 8),
        ))
    }
}

/// `argv` as a terminal runs it to stay open once it ends, on the user's
/// shell, so that what it wrote can be read. On Unix, an interactive
/// `$SHELL` after it, wrapped in `/bin/sh` whatever the user's shell
/// speaks. On Windows, PowerShell (`pwsh` where installed) left open
/// (`-NoExit`), given the call as an encoded command, each argument a
/// literal string: no command line or shell reads a name (`a&calc.txt`,
/// `%PATH%`), as `cmd /k` would.
pub fn then_your_shell(argv: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let words: Vec<Vec<u16>> = argv
            .into_iter()
            .map(|arg| arg.encode_wide().collect())
            .collect();
        let shell = skwir_core::os_path::find_program("pwsh").map_or_else(
            || OsString::from("powershell.exe"),
            std::path::PathBuf::into_os_string,
        );
        vec![
            shell,
            "-NoLogo".into(),
            "-NoExit".into(),
            "-EncodedCommand".into(),
            encoded_command(&powershell_call(&words)).into(),
        ]
    }
    #[cfg(not(windows))]
    {
        let mut wrapped: Vec<OsString> = vec![
            "/bin/sh".into(),
            "-c".into(),
            "\"$@\"; exec \"${SHELL:-/bin/sh}\"".into(),
            "skwir".into(),
        ];
        wrapped.extend(argv);
        wrapped
    }
}

/// PowerShell's call of `words` (UTF-16, the program first): `& 'program'
/// 'argument'`, each a single-quoted string, which PowerShell reads
/// literally, a quote in it doubled; the typographic ones it takes for
/// quotes too (‘ ’ ‚ ‛) are doubled alike.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows' alone, tested everywhere")
)]
fn powershell_call(words: &[Vec<u16>]) -> Vec<u16> {
    let is_quote = |unit: u16| matches!(unit, 0x27 | 0x2018 | 0x2019 | 0x201A | 0x201B);
    let mut call: Vec<u16> = "&".encode_utf16().collect();
    for word in words {
        call.push(u16::from(b' '));
        call.push(0x27);
        for &unit in word {
            if is_quote(unit) {
                call.push(unit);
            }
            call.push(unit);
        }
        call.push(0x27);
    }
    call
}

/// `-EncodedCommand`'s argument: the script in UTF-16LE, in base64.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows' alone, tested everywhere")
)]
fn encoded_command(script: &[u16]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let at = |i: usize| chunk.get(i).copied().map_or(0, u32::from);
        let triple = (at(0) << 16) | (at(1) << 8) | at(2);
        for i in 0..4 {
            if i <= chunk.len() {
                encoded.push(char::from(
                    ALPHABET[((triple >> (18 - 6 * i)) & 63) as usize],
                ));
            } else {
                encoded.push('=');
            }
        }
    }
    encoded
}

/// Open a terminal emulator in `dir`, detached.
pub fn open_terminal(dir: &Path) -> anyhow::Result<()> {
    let mut command = imp::terminal(dir)?;
    crate::process::spawn_detached(&mut command).map_err(|e| launch_failed(&command, e))
}

/// Why the terminal `command` did not start.
fn launch_failed(command: &std::process::Command, error: std::io::Error) -> anyhow::Error {
    words!(
        open_launch_failed = "launch { $program }: { $error }",
        program = command.get_program().display().to_string(),
        error = anyhow::Error::from(error),
        note = "A terminal could not be started. program: the terminal's program; error: why."
    )
    .into()
}

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::{OsStr, OsString};
    use std::path::Path;
    use std::process::{Command, Stdio};

    use skwir_core::os_path::find_program;

    const CANDIDATES: [&str; 8] = [
        "kitty",
        "ghostty",
        "alacritty",
        "foot",
        "wezterm",
        "gnome-terminal",
        "konsole",
        "xterm",
    ];

    fn program() -> anyhow::Result<OsString> {
        std::env::var_os("TERMINAL")
            .filter(|t| !t.is_empty())
            .or_else(|| {
                CANDIDATES
                    .iter()
                    .find(|c| find_program(c).is_some())
                    .map(OsString::from)
            })
            .ok_or_else(|| {
                skwir_core::words!(
                    open_no_terminal = "no terminal emulator found (set $TERMINAL)",
                    note = "No terminal program is installed that Skwir knows; $TERMINAL is the environment variable that names one (not translated)."
                )
                .into()
            })
    }

    fn detached(term: &OsStr, dir: &Path) -> Command {
        let mut c = crate::process::command(term);
        c.current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        c
    }

    pub fn terminal(dir: &Path) -> anyhow::Result<Command> {
        Ok(detached(&program()?, dir))
    }

    /// The flag that makes each known terminal run a command, and wait for
    /// it: `-e` for most, `--wait --` for gnome-terminal (whose client
    /// otherwise returns at once), `start --always-new-process --` for
    /// wezterm.
    pub fn terminal_with<S: AsRef<OsStr>>(dir: &Path, argv: &[S]) -> anyhow::Result<Command> {
        anyhow::ensure!(
            !argv.is_empty(),
            skwir_core::words!(
                open_no_command = "no command to run",
                note = "A terminal was asked to run a program, and none was given."
            )
        );
        let term = program()?;
        let name = Path::new(&term)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut cmd = detached(&term, dir);
        match name.as_str() {
            "gnome-terminal" => {
                cmd.args(["--wait", "--"]);
            }
            "wezterm" => {
                cmd.args(["start", "--always-new-process", "--"]);
            }
            _ => {
                cmd.arg("-e");
            }
        }
        cmd.args(argv);
        Ok(cmd)
    }
}

/// macOS: the terminal application is `$TERMINAL` (an application's
/// name, `iTerm`) or Terminal, opened in the folder by `open -a`. Compiled,
/// never run (ADR-035).
#[cfg(target_os = "macos")]
// One signature on every system: Linux's can fail to find a terminal.
#[allow(clippy::unnecessary_wraps)]
mod imp {
    use std::ffi::{OsStr, OsString};
    use std::path::Path;
    use std::process::{Command, Stdio};

    pub fn terminal(dir: &Path) -> anyhow::Result<Command> {
        let app = std::env::var_os("TERMINAL")
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| OsString::from("Terminal"));
        let mut c = crate::process::command("/usr/bin/open");
        c.arg("-a")
            .arg(app)
            .arg(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Ok(c)
    }

    /// Run `argv` in `dir` in the terminal application, waited for: it
    /// hands the command to a window and returns at once, so the command
    /// runs from a script that says when it ended (`script::watched`).
    /// Compiled, never run (ADR-035).
    pub fn watched<S: AsRef<OsStr>>(
        dir: &Path,
        argv: &[S],
        on_exit: impl FnOnce(std::io::Result<std::process::ExitStatus>) + Send + 'static,
    ) -> anyhow::Result<()> {
        let app = std::env::var_os("TERMINAL")
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| OsString::from("Terminal"));
        super::script::watched(
            dir,
            argv,
            |script| {
                let mut c = crate::process::command("/usr/bin/open");
                c.arg("-a").arg(&app).arg(script);
                crate::process::run(
                    &mut c,
                    &skwir_core::CancelToken::new(),
                    std::time::Duration::from_secs(30),
                )
                .map(drop)
            },
            on_exit,
        )
    }
}

/// Windows: Windows Terminal (`wt`) where it is installed, else a console
/// of its own; a program to run gets a console of its own, which is the
/// terminal it runs in and ends with it, so waiting for the program waits
/// for the terminal. Run under Wine only as far as Wine has consoles.
#[cfg(windows)]
// One signature on every system: Linux's can fail to find a terminal.
#[allow(clippy::unnecessary_wraps)]
mod imp {
    use std::ffi::OsStr;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::{Command, Stdio};

    /// `CREATE_NEW_CONSOLE`: the program gets a console window of its own,
    /// in place of the none `process::command` gives.
    const NEW_CONSOLE: u32 = 0x10;

    pub fn terminal(dir: &Path) -> anyhow::Result<Command> {
        if let Some(wt) = skwir_core::os_path::find_program("wt") {
            let mut c = crate::process::command(wt);
            c.arg("-d")
                .arg(dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            return Ok(c);
        }
        let shell = std::env::var_os("COMSPEC").unwrap_or_else(|| "cmd.exe".into());
        let mut c = crate::process::command(shell);
        c.current_dir(dir).creation_flags(NEW_CONSOLE);
        Ok(c)
    }

    pub fn terminal_with<S: AsRef<OsStr>>(dir: &Path, argv: &[S]) -> anyhow::Result<Command> {
        let (program, rest) = argv.split_first().ok_or_else(|| {
            anyhow::Error::from(skwir_core::words!(
                open_no_command = "no command to run",
                note = "A terminal was asked to run a program, and none was given."
            ))
        })?;
        let mut c = crate::process::command(program);
        c.args(rest).current_dir(dir).creation_flags(NEW_CONSOLE);
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::{encoded_command, is_mail_uri, is_web_uri, powershell_call};

    /// A command a terminal hands to a window and returns from (a Mac's)
    /// is waited for through the script it runs: its status once it
    /// ended, each word and the folder as given, a quote, a `$(…)` and a
    /// space among them. A shell stands in for the terminal.
    #[cfg(unix)]
    #[test]
    fn a_command_handed_to_a_window_is_waited_for_by_its_script() {
        use std::time::Duration;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("it's here");
        std::fs::create_dir(&dir).unwrap();
        let out = tmp.path().join("said");
        let out_said = out.to_str().unwrap().to_owned();
        let argv = [
            "sh",
            "-c",
            "printf '%s\\n' \"$1\" > \"$2\"; pwd >> \"$2\"; exit 3",
            "sh",
            "a 'b' $(touch x)",
            out_said.as_str(),
        ];
        let open = |script: &std::path::Path| -> anyhow::Result<()> {
            let mut child = crate::process::command("sh")
                .arg(script)
                .stdin(std::process::Stdio::null())
                .spawn()?;
            std::thread::spawn(move || drop(child.wait()));
            Ok(())
        };
        let (tx, rx) = std::sync::mpsc::channel();
        super::script::watched(&dir, &argv, open, move |status| {
            tx.send(status.map(|status| status.code()).ok()).unwrap();
        })
        .unwrap();
        let code = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(code, Some(Some(3)));
        assert_eq!(
            std::fs::read_to_string(&out).unwrap(),
            format!("a 'b' $(touch x)\n{}\n", dir.display())
        );
        assert!(!dir.join("x").exists() && !tmp.path().join("x").exists());
    }

    /// What PowerShell is given to stay open after a program (Windows'
    /// terminal kept open): each argument a literal string, any quote in
    /// it doubled, typographic ones too; in UTF-16LE, in base64.
    #[test]
    fn powershell_is_given_each_argument_as_a_literal() {
        let words: Vec<Vec<u16>> = [r"C:\a b.exe", "it's", "‘x’ & %PATH% $(calc)"]
            .iter()
            .map(|word| word.encode_utf16().collect())
            .collect();
        assert_eq!(
            String::from_utf16(&powershell_call(&words)).unwrap(),
            r"& 'C:\a b.exe' 'it''s' '‘‘x’’ & %PATH% $(calc)'"
        );
        let dir: Vec<u16> = "dir".encode_utf16().collect();
        assert_eq!(encoded_command(&dir), "ZABpAHIA");
        let call = powershell_call(&words[..2]);
        assert_eq!(
            encoded_command(&call),
            "JgAgACcAQwA6AFwAYQAgAGIALgBlAHgAZQAnACAAJwBpAHQAJwAnAHMAJwA="
        );
    }

    #[test]
    fn only_web_links_reach_the_desktop() {
        for ok in [
            "https://example.org/pic.jpg",
            "http://example.org",
            "HTTPS://example.org/a?b=c#d",
            "https://example.org/it%27s%20here",
        ] {
            assert!(is_web_uri(ok), "{ok}");
        }
        for refused in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ftp://example.org",
            "smb://server/share",
            "https://",
            "https:///local",
            "https://example.org/a b",
            "https://example.org/\n--new-window",
            "--help",
            "",
            "héhé",
        ] {
            assert!(!is_web_uri(refused), "{refused}");
        }
    }

    #[test]
    fn a_mail_address_reaches_the_mail_client_alone() {
        assert!(is_mail_uri("mailto:someone@example.org?subject=Hi"));
        assert!(is_mail_uri("MAILTO:someone@example.org"));
        for refused in ["mailto:", "mailto:a b@c", "mailto:a@b\n-x", "mail:a@b", ""] {
            assert!(!is_mail_uri(refused), "{refused}");
        }
    }
}
