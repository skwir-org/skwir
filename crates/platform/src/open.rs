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
    opener::open(OsStr::new(uri))
}

/// Open a page of the Mac's System Settings, by its address
/// (`x-apple.systempreferences:` and the page): Skwir's own, never what a
/// file names. It starts a program: call it on a worker.
#[cfg(target_os = "macos")]
pub(crate) fn open_settings_page(uri: &str) -> anyhow::Result<()> {
    debug_assert!(uri.starts_with("x-apple.systempreferences:"));
    opener::open(OsStr::new(uri))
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
    opener::open(OsStr::new(uri))
}

/// The schemes of the game launchers' own addresses, which each registers
/// as it is installed: what [`open_launcher_uri`] hands over, and no other.
const LAUNCHERS: [&str; 4] = ["steam:", "heroic:", "lutris:", "com.epicgames.launcher:"];

/// Ask a game launcher for a game, by an address of its own (ADR-184),
/// and nothing else: plain characters alone, so no text of a file reads as
/// more than the address. It starts a program: call it on a worker.
pub fn open_launcher_uri(uri: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        is_launcher_uri(uri),
        words!(
            open_not_launcher = "not a game launcher's address",
            note = "Why a game is not started: its address is none of a launcher's own."
        )
    );
    opener::open(OsStr::new(uri))
}

fn is_launcher_uri(uri: &str) -> bool {
    LAUNCHERS.iter().any(|scheme| uri.starts_with(scheme))
        && uri
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:/%?=&".contains(&b))
}

/// Open `path` with the system default application, detached.
pub fn open_path(path: &Path) -> anyhow::Result<()> {
    // Windows asks which application, as Explorer does, where none takes
    // the file's type.
    #[cfg(windows)]
    let opened = opener::open_file(path);
    #[cfg(not(windows))]
    let opened = opener::open(path.as_os_str());
    opened.map_err(|error| {
        words!(
            open_path_failed = "open { $path }: { $error }",
            path = path.display().to_string(),
            error = error,
            note = "The desktop's default application could not be started for a file. path: the file; error: why."
        )
        .into()
    })
}

/// The desktop's opener, which hands a file or an address to the
/// application the user chose for its type. It is started as every program
/// is ([`crate::process::command`]): what Skwir set for itself alone
/// (ADR-002's driver filter) is not the application's. The `open` crate
/// starts its programs itself, with all of Skwir's environment, and is
/// refused elsewhere (`clippy.toml`).
#[cfg(not(windows))]
mod opener {
    use std::ffi::{OsStr, OsString};
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::time::Duration;

    use skwir_core::words;

    /// A program the opener may be, tried in order.
    pub(super) struct Opener<'a> {
        pub(super) program: &'a str,
        /// What comes before what it opens (`gio`'s `open`).
        pub(super) args: &'a [&'a str],
        /// Whether it reads `--` as the end of its options. Where it does
        /// not, what starts with `-` is given as `./-…`, so it is never
        /// taken for an option.
        pub(super) separator: bool,
    }

    /// The desktop's `xdg-open`; where it is not installed or fails at
    /// once, `GLib`'s `gio open`, then KDE's `kde-open` (Plasma 6's, 5's,
    /// older): the `open` crate's order, less GNOME 2's `gnome-open`.
    #[cfg(not(target_os = "macos"))]
    const OPENERS: [Opener<'static>; 5] = [
        Opener {
            program: "xdg-open",
            args: &[],
            separator: false,
        },
        Opener {
            program: "gio",
            args: &["open"],
            separator: false,
        },
        Opener {
            program: "kde-open6",
            args: &[],
            separator: true,
        },
        Opener {
            program: "kde-open5",
            args: &[],
            separator: true,
        },
        Opener {
            program: "kde-open",
            args: &[],
            separator: true,
        },
    ];

    /// How long an opener is watched for a failure (the `open` crate's
    /// time): one fails within milliseconds (a type nothing opens), and one
    /// still running then has handed the file over, or runs the
    /// application itself (`xdg-open` outside a desktop it knows), which is
    /// left to run.
    #[cfg(not(target_os = "macos"))]
    const FAILS_WITHIN: Duration = Duration::from_millis(250);

    /// A Mac's `open`, which hands the file to Launch Services and returns.
    /// Compiled, never run (ADR-035).
    #[cfg(target_os = "macos")]
    const OPENERS: [Opener<'static>; 1] = [Opener {
        program: "/usr/bin/open",
        args: &[],
        separator: true,
    }];

    /// How long `open` is waited for: it returns once Launch Services took
    /// the file, at once where nothing opens it (as `open -a`, `imp::watched`).
    #[cfg(target_os = "macos")]
    const FAILS_WITHIN: Duration = Duration::from_secs(30);

    /// Hand `target`, a path or an address, to the desktop's opener. It
    /// starts a program and waits for it a moment: call it on a worker.
    pub(super) fn open(target: &OsStr) -> anyhow::Result<()> {
        open_with(&OPENERS, target, FAILS_WITHIN)
    }

    /// Hand `target` to the first of `openers` (never none) that takes it:
    /// one that is not installed, or ends unsuccessfully `within` its
    /// start, gives way to the next; one that succeeded, or still runs
    /// then, took it. Where none did, why the first that ran failed, else
    /// why the first could not start (`xdg-open is not installed`). One
    /// that ends unsuccessfully later has nobody to tell but the log.
    pub(super) fn open_with(
        openers: &[Opener<'_>],
        target: &OsStr,
        within: Duration,
    ) -> anyhow::Result<()> {
        let mut failed: Option<anyhow::Error> = None;
        let mut unstarted: Option<std::io::Error> = None;
        for opener in openers {
            let mut command = crate::process::command(opener.program);
            command.args(opener.args);
            if opener.separator {
                command.arg("--").arg(target);
            } else {
                command.arg(option_safe(target));
            }
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let (ended, end) = mpsc::sync_channel(1);
            let program = opener.program.to_owned();
            let started = crate::process::spawn_watched(&mut command, move |status| {
                // Ended after it was left to run: nobody waits to be told.
                if let Err(mpsc::TrySendError::Disconnected(status)) = ended.try_send(status)
                    && let Some(why) = status.ok().and_then(crate::process::ended_in_background)
                {
                    tracing::debug!(%program, why = %why.english(), "the opener ended");
                }
            });
            if let Err(error) = started {
                if unstarted.is_none() {
                    unstarted = Some(error);
                }
                continue;
            }
            match end.recv_timeout(within) {
                Ok(Ok(status)) if status.success() => return Ok(()),
                Ok(Ok(status)) => {
                    if failed.is_none() {
                        failed = Some(failure(opener.program, status));
                    }
                }
                // It started: its end unread is no failure to try another
                // after, which could open the file twice.
                Ok(Err(error)) => return Err(error.into()),
                Err(_) => return Ok(()),
            }
        }
        match (failed, unstarted) {
            (Some(failed), _) => Err(failed),
            (None, Some(unstarted)) => Err(unstarted.into()),
            (None, None) => Ok(()),
        }
    }

    /// Why the opener `program` did not open what it was handed: how it
    /// ended.
    fn failure(program: &str, status: std::process::ExitStatus) -> anyhow::Error {
        words!(
            open_opener_failed = "{ $opener }: { $ending }",
            opener = program,
            ending = crate::process::ended_said(status, ""),
            note = "The desktop's opener (xdg-open, gio, a Mac's open) did not open a file or an address it was handed: what an error opening it says after the file. opener: its program's name; ending: how it ended (it ended with status 4)."
        )
        .into()
    }

    /// `target` as an opener without `--` reads it whole: one starting with
    /// `-` is given as `./-…`, a path from the folder Skwir runs in, as it
    /// was.
    pub(super) fn option_safe(target: &OsStr) -> OsString {
        if target.as_encoded_bytes().first() == Some(&b'-') {
            let mut safe = OsString::from("./");
            safe.push(target);
            safe
        } else {
            target.to_owned()
        }
    }
}

/// Windows: the shell's opener, its default verb (`ShellExecuteExW`, no
/// verb named), what Explorer runs on a double click. No console window
/// opens: no program of Skwir's comes between, and the shell starts the
/// application as Explorer starts it, speaking DDE or starting a
/// `DelegateExecute` handler itself where the type's verb asks. Made on
/// the shell's thread, whose apartment lives on and hands its messages on
/// (`crate::windows::shell`), so what goes on after the call returns finds
/// it. The application gets all of Skwir's environment, which holds
/// nothing Skwir set for itself there: ADR-002's driver filter is Linux's.
#[cfg(windows)]
mod opener {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::Win32::Foundation::ERROR_NO_ASSOCIATION;
    use windows_sys::Win32::UI::Shell::{
        SE_ERR_ASSOCINCOMPLETE, SE_ERR_NOASSOC, SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW,
        ShellExecuteExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    use crate::windows::shell::{no_shell, on_shell};

    /// Why the shell's default verb opened nothing: Windows' reason, and
    /// whether it is that no application takes the target's type.
    pub(super) struct Unopened {
        pub(super) reason: std::io::Error,
        pub(super) no_application: bool,
    }

    /// Hand `target`, a path or an address, to the shell's opener. What
    /// Windows would say in a box of its own (no application for the
    /// type, a file gone) comes back as the error. Waits for the shell:
    /// call from a worker.
    pub(super) fn open(target: &OsStr) -> anyhow::Result<()> {
        match execute(target)? {
            None => Ok(()),
            Some(unopened) => Err(unopened.reason.into()),
        }
    }

    /// Open `file` as Explorer does on a double click: by its default
    /// verb, and where no application takes its type, by Windows' Open
    /// with dialog for it, which opens it with what is chosen there, its
    /// Always box as Windows offers it (Explorer's "How do you want to
    /// open this file?"). Over the window in front where it is Skwir's,
    /// as the menus' dialog; refused while another is open. Waits for
    /// the dialog: call from a worker.
    pub(super) fn open_file(file: &Path) -> anyhow::Result<()> {
        let owner = crate::apps::Owner::in_front();
        open_file_by(file, execute, |file| {
            crate::apps::choose_system_default(file, true, owner).map(drop)
        })
    }

    /// `file` handed to `execute`, then to `choose` where no application
    /// takes its type.
    pub(super) fn open_file_by(
        file: &Path,
        execute: impl FnOnce(&OsStr) -> anyhow::Result<Option<Unopened>>,
        choose: impl FnOnce(&Path) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        match execute(file.as_os_str())? {
            None => Ok(()),
            Some(Unopened {
                no_application: true,
                ..
            }) => choose(file),
            Some(Unopened { reason, .. }) => Err(reason.into()),
        }
    }

    /// Whether what `ShellExecute` said (its error, and the code it leaves
    /// in `hInstApp`) is that no application takes the target's type,
    /// or that what does is registered only in part.
    pub(super) fn no_application(error: Option<i32>, instance: usize) -> bool {
        error.is_some_and(|code| code.cast_unsigned() == ERROR_NO_ASSOCIATION)
            || matches!(
                u32::try_from(instance),
                Ok(SE_ERR_NOASSOC | SE_ERR_ASSOCINCOMPLETE)
            )
    }

    /// The shell's default verb for `target`, on its thread: nothing
    /// where it opened, else why not.
    #[allow(unsafe_code)]
    pub(super) fn execute(target: &OsStr) -> anyhow::Result<Option<Unopened>> {
        debug_assert!(
            crate::process::own_variables().is_empty(),
            "the shell would hand what Skwir set for itself alone to the application"
        );
        let wide: Vec<u16> = target.encode_wide().chain(Some(0)).collect();
        on_shell(move || {
            let mut info = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_FLAG_NO_UI,
                lpFile: wide.as_ptr(),
                nShow: SW_SHOWNORMAL,
                ..SHELLEXECUTEINFOW::default()
            };
            // SAFETY: a structure of its own size naming a NUL-terminated
            // target that outlives the call; no verb (the default), no
            // window, nothing asked back but its code.
            if unsafe { ShellExecuteExW(&raw mut info) } != 0 {
                return None;
            }
            // Read on the thread that called, at once.
            let reason = std::io::Error::last_os_error();
            let no_application = no_application(reason.raw_os_error(), info.hInstApp.addr());
            Some(Unopened {
                reason,
                no_application,
            })
        })
        .ok_or_else(no_shell)
    }
}

/// Open `files` with the application `app`, a package (ADR-158: files
/// dropped on a Mac's application), detached: the system's opener hands
/// them to it at once (`open -a`). `app` is a whole path (from `/`) to an
/// application on disk, or refused: the opener takes a bare word for an
/// application's name, and what is no application for a file to open.
/// Paths are whole, as entries name them, so none is taken for an option.
/// Where the opener fails once started (an application that cannot
/// start), `failed` is told why, on the thread that waits for every
/// program Skwir started. Reads `app`'s folder: call from a worker.
/// Elsewhere no folder is an application.
///
/// # Errors
/// Where `app` is no application on disk, or the opener cannot start.
pub fn open_with_package(
    app: &Path,
    files: &[std::path::PathBuf],
    failed: impl FnOnce(skwir_core::words::Words) + Send + 'static,
) -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    {
        if !is_application_at(app) {
            return Err(words!(
                open_with_package_not_an_application = "{ $app } is no application",
                app = skwir_core::words::Name::of(app),
                note = "An agent or a script asked to open files with an application (a Mac's .app) that is none, or is not there. app: the name it gave."
            )
            .into());
        }
        let said = |app: &Path, error: anyhow::Error| {
            words!(
                open_with_package_failed = "open with { $app }: { $error }",
                app = app.display().to_string(),
                error = error,
                note = "Files dropped on an application (a Mac's .app) could not be handed to it. app: the application's path; error: why (it ended with status 1)."
            )
        };
        let mut command = crate::process::command("/usr/bin/open");
        command
            .args(with_package_args(app, files))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let named = app.to_path_buf();
        crate::process::spawn_watched(&mut command, move |status| {
            if let Some(why) = status.ok().and_then(crate::process::ended_in_background) {
                failed(said(&named, anyhow::anyhow!(why)));
            }
        })
        .map_err(|e| said(app, anyhow::Error::from(e)).into())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, files, failed);
        Err(skwir_core::system::not_yet_words(words!(
            open_with_package_not_yet = "Opening files with an application package is not available on { $system } yet",
            system = skwir_core::system::named(),
            note = "An agent or a script asked to open files with a Mac's application (a folder shown as one file) where the system has none."
        ))
        .into())
    }
}

/// Whether `app` is an application on disk: a whole path to a folder the
/// system types as an application package (`mime::is_application`).
#[cfg(any(target_os = "macos", test))]
fn is_application_at(app: &Path) -> bool {
    app.is_absolute()
        && std::fs::metadata(app).is_ok_and(|meta| meta.is_dir())
        && app.file_name().is_some_and(crate::mime::is_application)
}

/// The opener's arguments for [`open_with_package`]: the application, then
/// every file.
#[cfg(any(target_os = "macos", test))]
fn with_package_args(app: &Path, files: &[std::path::PathBuf]) -> Vec<OsString> {
    let mut args = vec![OsString::from("-a"), app.as_os_str().to_owned()];
    args.extend(files.iter().map(|file| file.as_os_str().to_owned()));
    args
}

/// Open a terminal in `dir` running `argv`, and call `on_exit` once the
/// program has ended, with its status, on a thread of its own (the reaper's
/// on Windows, see [`crate::process::OnExit`]). Many a terminal hands the
/// command to one already running and returns at once, and some keep their
/// window open once it ended: on Linux and on a Mac every one runs it from
/// a script that says when it ended (`script::watched`), whatever its
/// program does.
pub fn open_terminal_watched<S: AsRef<OsStr>>(
    dir: &Path,
    argv: &[S],
    on_exit: impl FnOnce(std::io::Result<std::process::ExitStatus>) + Send + 'static,
) -> anyhow::Result<()> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        imp::watched(dir, argv, on_exit)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let mut command = imp::terminal_with(dir, argv)?;
        crate::process::spawn_watched(&mut command, on_exit).map_err(|e| launch_failed(&command, e))
    }
}

/// A command run in a terminal, waited for whatever the terminal's program
/// does (it may hand it to a window and return at once, or stay once it
/// ended): written into a script the terminal runs, which says its process
/// as it starts and its status as it ends, in a private folder of its own;
/// a thread waits for that process to end, so that what waits for the
/// program (an editor's buffer read back) waits for it there as anywhere.
///
/// The folder is in skwir's own of the session (`folders::runtime`), named
/// by the Skwir that made it: one that ended first left it, and the next
/// command run clears it ([`clear_left`]). A terminal from a Flatpak that
/// runs its commands on the system, as those made to be the desktop's do,
/// finds it there; one that runs them inside its sandbox sees neither it
/// nor the system's programs, and is said not to have run the command.
/// Unix's alone; tried on Linux with a shell standing in for the terminal.
#[cfg(unix)]
#[cfg_attr(
    not(any(target_os = "macos", target_os = "linux")),
    allow(dead_code, reason = "a Mac's and Linux's, tried on Linux")
)]
mod script {
    use std::ffi::OsStr;
    use std::io;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::process::ExitStatusExt;
    use std::path::{Path, PathBuf};
    use std::process::ExitStatus;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    /// How long a terminal may take to run the script before it is said
    /// not to have: a terminal application starting cold.
    const STARTS: Duration = Duration::from_secs(60);
    /// How often the script's process is looked for while it runs, where
    /// the system does not tell its end ([`ended`]).
    const LOOK_EVERY: Duration = Duration::from_millis(250);

    /// Set by what starts the terminal once its program ended with a
    /// failure (no display, an option it does not know): one that did not
    /// run the script by then never will.
    pub(super) type Failed = Arc<AtomicBool>;

    /// Where the scripts' folders are, the user's alone.
    fn scripts() -> io::Result<PathBuf> {
        let folder = skwir_core::folders::runtime()
            .unwrap_or_else(std::env::temp_dir)
            .join("terminal");
        skwir_core::folders::private(&folder)?;
        Ok(folder)
    }

    /// Take away what a Skwir that ended left in `scripts`: a folder whose
    /// Skwir runs no more and whose script ended too, or was not run while
    /// a terminal may still have been starting.
    pub(super) fn clear_left(scripts: &Path) {
        let ended = |pid: u32| crate::process::runs(pid) == Some(false);
        for folder in std::fs::read_dir(scripts).into_iter().flatten().flatten() {
            let path = folder.path();
            let left = folder
                .file_name()
                .to_str()
                .and_then(|name| name.split('-').next()?.parse().ok())
                .is_some_and(ended);
            let over = || match pid_said(&path) {
                Some(pid) => u32::try_from(pid.as_raw_nonzero().get()).is_ok_and(ended),
                None => folder
                    .metadata()
                    .and_then(|m| m.modified())
                    .is_ok_and(|made| made.elapsed().is_ok_and(|age| age > STARTS)),
            };
            if left && over() {
                let _ = std::fs::remove_dir_all(&path);
            }
        }
    }

    /// Run `argv` in `dir` from a script `open` hands the terminal, and
    /// call `on_exit` with its status once its process ended. The script
    /// may be run as a program (a Mac's `open`) where the folder's volume
    /// lets one, and by `/bin/sh` anywhere.
    pub(super) fn watched<S: AsRef<OsStr>>(
        dir: &Path,
        argv: &[S],
        open: impl FnOnce(&Path, &Failed) -> anyhow::Result<()>,
        on_exit: impl FnOnce(io::Result<ExitStatus>) + Send + 'static,
    ) -> anyhow::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        anyhow::ensure!(!argv.is_empty(), super::no_command());
        let scripts = scripts()?;
        clear_left(&scripts);
        let folder = tempfile::Builder::new()
            .prefix(&format!("{}-", std::process::id()))
            .tempdir_in(&scripts)?;
        let path = folder.path().join("run.command");
        std::fs::write(&path, script(folder.path(), dir, argv))?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))?;
        let failed = Failed::default();
        open(&path, &failed)?;
        std::thread::Builder::new()
            .name("skwir-terminal-wait".into())
            .spawn(move || {
                let status = wait(folder.path(), &failed);
                drop(folder);
                on_exit(status);
            })?;
        Ok(())
    }

    /// The script: it says its process, runs `argv` in `dir`, then says
    /// its status (1 when it could not go there), each file written whole
    /// (beside, then renamed). Every word a literal, single-quoted: no
    /// shell reads a name. Its status is said by a function a shell finds
    /// before any program of its name, quoted or not, so named as no
    /// program is (`skwir_status_`). Ctrl+C is the program's: the script
    /// outlives it to say how it ended (a signal caught, not ignored, is
    /// the program's as ever).
    pub(super) fn script<S: AsRef<OsStr>>(folder: &Path, dir: &Path, argv: &[S]) -> Vec<u8> {
        let at = |name: &str| quoted(folder.join(name).as_os_str());
        let mut script = b"#!/bin/sh\nskwir_status_() { echo \"$1\" > ".to_vec();
        script.extend(at("status.part"));
        script.extend_from_slice(b" && mv ");
        script.extend(at("status.part"));
        script.push(b' ');
        script.extend(at("status"));
        script.extend_from_slice(b"; }\ntrap : INT QUIT\necho $$ > ");
        script.extend(at("pid.part"));
        script.extend_from_slice(b" && mv ");
        script.extend(at("pid.part"));
        script.push(b' ');
        script.extend(at("pid"));
        script.extend_from_slice(b"\ncd ");
        script.extend(quoted(dir.as_os_str()));
        script.extend_from_slice(b" || { skwir_status_ 1; exit 1; }\n");
        for (at_word, word) in argv.iter().enumerate() {
            if at_word > 0 {
                script.push(b' ');
            }
            script.extend(quoted(word.as_ref()));
        }
        script.extend_from_slice(b"\nskwir_status_ $?\n");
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

    /// The process the script in `folder` said is its own, once it runs.
    fn pid_said(folder: &Path) -> Option<rustix::process::Pid> {
        let pid = std::fs::read_to_string(folder.join("pid")).ok()?;
        rustix::process::Pid::from_raw(pid.trim().parse().ok()?)
    }

    /// Wait for the process `pid` to end as the system tells it, waking for
    /// nothing meanwhile (a terminal may stay open all day); at once where
    /// it does not tell it, and its caller looks again and again.
    fn ended(pid: rustix::process::Pid) {
        #[cfg(target_os = "linux")]
        {
            use rustix::event::{PollFd, PollFlags, poll};
            let Ok(process) =
                rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty())
            else {
                return;
            };
            let mut fds = [PollFd::new(&process, PollFlags::IN)];
            while poll(&mut fds, None) == Err(rustix::io::Errno::INTR) {}
        }
        #[cfg(not(target_os = "linux"))]
        let _ = pid;
    }

    /// Wait for the script to start, then for its process to end: its
    /// status, or a hang-up's where it said none (its window closed).
    fn wait(folder: &Path, failed: &AtomicBool) -> io::Result<ExitStatus> {
        let begun = Instant::now();
        let pid = loop {
            // Asked before the script's process: a terminal that ran it
            // and then failed ran it.
            let never = failed.load(Ordering::Acquire) || begun.elapsed() > STARTS;
            if let Some(pid) = pid_said(folder) {
                break pid;
            }
            if never {
                return Err(io::Error::other(skwir_core::words!(
                    open_terminal_never_ran = "the terminal did not run the command",
                    note = "Why a program run in a terminal window was not waited for: the terminal application never started it."
                )));
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        // Its status said is its end, whoever has its pid by then; a
        // window closed under it says none, and its process is gone.
        let status = folder.join("status");
        if !status.exists() {
            ended(pid);
        }
        while !status.exists() && rustix::process::test_kill_process(pid).is_ok() {
            std::thread::sleep(LOOK_EVERY);
        }
        let said = std::fs::read_to_string(&status)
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
/// (`-NoExit`), given as an encoded command a script that starts the
/// program as a run without PowerShell starts it ([`windows_start`]): at
/// the path std's `Command` finds it at ([`started_program`]), never a
/// command of PowerShell's own (`sort`, `diff`), with the command line
/// std would give it, a batch file's run by `cmd` with every argument
/// quoted and its `%` kept, so no shell reads a name (`R&D.txt`,
/// `%PATH%`). A program not found so, or a batch file's argument that
/// `cmd` cannot be given (a line break), is run as asked, not kept open:
/// std refuses it, and says why (not installed), where PowerShell or
/// `cmd` would have looked in the files' folder first.
pub fn then_your_shell(argv: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let argv: Vec<OsString> = argv.into_iter().collect();
        let Some((program, given)) = argv.split_first() else {
            return argv;
        };
        let path = std::env::var_os("PATH").unwrap_or_default();
        let places = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .into_iter()
            .chain(system_folders())
            .chain(std::env::split_paths(&path));
        let exists = |path: &Path| path.symlink_metadata().is_ok();
        let Some(program) = started_program(program, places, exists) else {
            return argv;
        };
        let program = program.into_os_string();
        let wide = |arg: &OsString| -> Vec<u16> { arg.encode_wide().collect() };
        let given: Vec<Vec<u16>> = given.iter().map(wide).collect();
        let cmd = std::env::var_os("SystemRoot").map_or_else(
            || OsString::from("cmd.exe"),
            |root| {
                std::path::Path::new(&root)
                    .join("System32")
                    .join("cmd.exe")
                    .into_os_string()
            },
        );
        let Some((application, arguments)) = windows_start(&wide(&program), &given, &wide(&cmd))
        else {
            return argv;
        };
        let shell = skwir_core::os_path::find_program("pwsh").map_or_else(
            || OsString::from("powershell.exe"),
            std::path::PathBuf::into_os_string,
        );
        vec![
            shell,
            "-NoLogo".into(),
            "-NoExit".into(),
            "-EncodedCommand".into(),
            encoded_command(&powershell_start(&application, &arguments)).into(),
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

/// Where a kept-open run finds `program` on Windows, as std's `Command`
/// finds it (its `resolve_exe`), so that a run kept open and one closed
/// with its program start the same one. A name alone is looked for in
/// `places`, in std's order (the folder skwir's program is in, the
/// system's folder, Windows' own, then each folder of `PATH`, an empty one
/// skipped), as an `.exe` unless it holds a dot (`python3.12` as written;
/// std adds no other extension, where `PATHEXT` would). A path is taken
/// as written, `.exe` added where that names a file, made whole against
/// skwir's working folder, as `CreateProcess` reads it for std. Only what
/// `CreateProcess` starts is taken, an `.exe` or a `.com`, or a batch
/// file `cmd` runs: None otherwise (a script, `.vbs`, `.ps1`) and where
/// nothing `exists`, and never looked for in the folder the terminal
/// starts in, which the files' is and which `CreateProcess` and `cmd`
/// search first for a bare name.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows' alone, tested everywhere")
)]
fn started_program(
    program: &OsStr,
    places: impl IntoIterator<Item = std::path::PathBuf>,
    exists: impl Fn(&Path) -> bool,
) -> Option<std::path::PathBuf> {
    let bytes = program.as_encoded_bytes();
    if bytes.is_empty() {
        return None;
    }
    let found = if bytes.iter().any(|&b| b == b'/' || b == b'\\') {
        let as_written = std::path::absolute(program).ok()?;
        let exe = bytes.len() >= 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".exe");
        let mut with_exe = as_written.clone().into_os_string();
        with_exe.push(".exe");
        let with_exe = std::path::PathBuf::from(with_exe);
        if !exe && exists(&with_exe) {
            with_exe
        } else {
            as_written
        }
    } else {
        let dotted = bytes.contains(&b'.');
        places
            .into_iter()
            .filter(|place| !place.as_os_str().is_empty())
            .find_map(|place| {
                let mut path = place.join(program);
                if !dotted {
                    path.set_extension("exe");
                }
                exists(&path).then_some(path)
            })?
    };
    if !exists(&found) {
        return None;
    }
    let extension = found.extension()?.to_str()?.to_ascii_lowercase();
    matches!(extension.as_str(), "exe" | "com" | "bat" | "cmd").then_some(found)
}

/// The system's folder and Windows' own, as std's `Command` searches them
/// (`GetSystemDirectoryW`, `GetWindowsDirectoryW`).
#[cfg(windows)]
fn system_folders() -> Vec<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::SystemInformation::{
        GetSystemDirectoryW, GetWindowsDirectoryW,
    };
    let mut folders = Vec::new();
    for system in [true, false] {
        let mut buffer = [0_u16; 1024];
        let room = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        // SAFETY: the buffer is writable for the length passed; each call
        // writes at most that many units and answers how many it wrote
        // (0 on failure, more than the room when it did not fit).
        #[allow(unsafe_code)]
        let written = unsafe {
            if system {
                GetSystemDirectoryW(buffer.as_mut_ptr(), room)
            } else {
                GetWindowsDirectoryW(buffer.as_mut_ptr(), room)
            }
        };
        let written = usize::try_from(written).unwrap_or(usize::MAX);
        if written > 0 && written < buffer.len() {
            folders.push(std::path::PathBuf::from(OsString::from_wide(
                &buffer[..written],
            )));
        }
    }
    folders
}

/// What starts `program` (UTF-16, as found) with `args` on Windows as
/// std's `Command` starts it: the application, and the arguments of its
/// command line. Each argument is quoted as a program's C runtime reads it
/// back (std's `append_arg`). A batch file (`.bat`, `.cmd`) is run by
/// `cmd` (`cmd_exe`), which reads its line as a shell: there every
/// argument holding anything but letters, digits and `#$*+-./:?@\_` is
/// quoted, a quote doubled, and each `%` followed by `%cd:~,%`, which
/// expands to nothing, so no `%VAR%` is expanded (std's `make_bat_command_line`,
/// its fix of CVE-2024-24576). None for what std refuses a batch file: a
/// line break in an argument, which would cut the line, or a name that
/// holds a quote or ends with `\`.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows' alone, tested everywhere")
)]
fn windows_start(
    program: &[u16],
    args: &[Vec<u16>],
    cmd_exe: &[u16],
) -> Option<(Vec<u16>, Vec<u16>)> {
    let unit = |c: char| u16::try_from(u32::from(c)).unwrap_or(0);
    let batch = {
        let lower: Vec<u16> = program
            .iter()
            .map(|&u| {
                if (0x41..=0x5A).contains(&u) {
                    u + 0x20
                } else {
                    u
                }
            })
            .collect();
        lower.ends_with(&".bat".encode_utf16().collect::<Vec<_>>())
            || lower.ends_with(&".cmd".encode_utf16().collect::<Vec<_>>())
    };
    let mut line: Vec<u16> = Vec::new();
    if !batch {
        for (at, arg) in args.iter().enumerate() {
            if at > 0 {
                line.push(unit(' '));
            }
            append_arg(&mut line, arg);
        }
        return Some((program.to_vec(), line));
    }
    if program.contains(&unit('"')) || program.last() == Some(&unit('\\')) {
        return None;
    }
    line.extend("/e:ON /v:OFF /d /c \"\"".encode_utf16());
    line.extend_from_slice(program);
    line.push(unit('"'));
    for arg in args {
        if arg.contains(&unit('\r')) || arg.contains(&unit('\n')) {
            return None;
        }
        line.push(unit(' '));
        append_bat_arg(&mut line, arg);
    }
    line.push(unit('"'));
    Some((cmd_exe.to_vec(), line))
}

/// `arg` on a command line as a C runtime reads it back: quoted when empty
/// or holding a space or a tab, a quote escaped, and the backslashes
/// before a quote doubled (std's `append_arg`).
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows' alone, tested everywhere")
)]
fn append_arg(line: &mut Vec<u16>, arg: &[u16]) {
    let (space, tab, quote, backslash) = (0x20, 0x09, 0x22, 0x5C);
    let quoted = arg.is_empty() || arg.iter().any(|&u| u == space || u == tab);
    if quoted {
        line.push(quote);
    }
    let mut backslashes = 0;
    for &u in arg {
        if u == backslash {
            backslashes += 1;
        } else {
            if u == quote {
                line.extend(std::iter::repeat_n(backslash, backslashes + 1));
            }
            backslashes = 0;
        }
        line.push(u);
    }
    if quoted {
        line.extend(std::iter::repeat_n(backslash, backslashes));
        line.push(quote);
    }
}

/// `arg` on a batch file's line, which `cmd` reads (std's
/// `append_bat_arg`): quoted unless only letters, digits and
/// `#$*+-./:?@\_` (or when empty, or ending with `\`), a quote doubled,
/// the backslashes before one doubled, and a `%` followed by `%cd:~,%`.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows' alone, tested everywhere")
)]
fn append_bat_arg(line: &mut Vec<u16>, arg: &[u16]) {
    let (quote, backslash, percent) = (0x22, 0x5C, 0x25);
    let plain = |u: u16| {
        char::from_u32(u32::from(u)).is_some_and(|c| {
            !c.is_control()
                && (!c.is_ascii() || c.is_ascii_alphanumeric() || r"#$*+-./:?@\_".contains(c))
        })
    };
    let quoted = arg.is_empty() || arg.last() == Some(&backslash) || !arg.iter().all(|&u| plain(u));
    if quoted {
        line.push(quote);
    }
    let mut backslashes = 0;
    for &u in arg {
        if u == backslash {
            backslashes += 1;
        } else {
            if u == quote {
                line.extend(std::iter::repeat_n(backslash, backslashes));
                line.push(quote);
            } else if u == percent {
                line.extend("%%cd:~,".encode_utf16());
            }
            backslashes = 0;
        }
        line.push(u);
    }
    if quoted {
        line.extend(std::iter::repeat_n(backslash, backslashes));
        line.push(quote);
    }
}

/// The script PowerShell runs, then stays open: it starts `application`
/// with the command line's `arguments` as they are (`UseShellExecute`
/// off: no shell, its console shared), waits for it, and leaves its
/// status in `$LASTEXITCODE`; a start that fails says why once, its
/// status 1. Each is a single-quoted string, which
/// PowerShell reads literally, a quote in it doubled; the typographic
/// ones it takes for quotes too (‘ ’ ‚ ‛) are doubled alike.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Windows' alone, tested everywhere")
)]
fn powershell_start(application: &[u16], arguments: &[u16]) -> Vec<u16> {
    let literal = |text: &[u16]| {
        let is_quote = |unit: u16| matches!(unit, 0x27 | 0x2018 | 0x2019 | 0x201A | 0x201B);
        let mut quoted = vec![0x27];
        for &unit in text {
            if is_quote(unit) {
                quoted.push(unit);
            }
            quoted.push(unit);
        }
        quoted.push(0x27);
        quoted
    };
    let mut script: Vec<u16> =
        "$p = New-Object System.Diagnostics.Process\n$p.StartInfo.FileName = "
            .encode_utf16()
            .collect();
    script.extend(literal(application));
    script.extend("\n$p.StartInfo.Arguments = ".encode_utf16());
    script.extend(literal(arguments));
    script.extend(
        concat!(
            "\n$p.StartInfo.UseShellExecute = $false\n",
            "try { [void]$p.Start() } catch { $e = $_.Exception; ",
            "if ($e.InnerException) { $e = $e.InnerException }; ",
            "[Console]::Error.WriteLine($e.Message); $global:LASTEXITCODE = 1; return }\n",
            "$p.WaitForExit()\n$global:LASTEXITCODE = $p.ExitCode\n",
        )
        .encode_utf16(),
    );
    script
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

/// That a terminal was asked to run a program, and given none.
fn no_command() -> skwir_core::words::Words {
    words!(
        open_no_command = "no command to run",
        note = "A terminal was asked to run a program, and none was given."
    )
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
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    use crate::terminals::{self, Sources, Terminal};

    /// The terminal the user chose (`terminals::chosen`, #60).
    fn chosen() -> anyhow::Result<Terminal> {
        Sources::session(terminals::chosen).ok_or_else(|| {
            skwir_core::words!(
                open_no_terminal = "no terminal emulator found (set $TERMINAL)",
                note = "No terminal program is installed that Skwir knows; $TERMINAL is the environment variable that names one (not translated)."
            )
            .into()
        })
    }

    fn detached(terminal: &Terminal, dir: &Path) -> Command {
        let mut c = crate::process::command(&terminal.argv[0]);
        c.args(&terminal.argv[1..])
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        c
    }

    pub fn terminal(dir: &Path) -> anyhow::Result<Command> {
        Ok(detached(&chosen()?, dir))
    }

    /// How a terminal whose way Skwir knows runs a command and waits for
    /// it, by its program's name: the words before the command, which
    /// replace those its source gave it (`wezterm start --cwd .` from its
    /// entry would take a second `start` for the program to run).
    /// gnome-terminal's client returns at once unless `--wait`; wezterm
    /// and ptyxis hand a command to one running unless told to start
    /// anew; xfce4-terminal and mate-terminal take one string after `-e`,
    /// and the rest of the line after `-x`. That a terminal waits is not
    /// relied on: what it runs says when it ended (`watched_in`).
    fn known_way(name: &str) -> Option<&'static [&'static str]> {
        Some(match name {
            "gnome-terminal" => &["--wait", "--"],
            "wezterm" => &["start", "--always-new-process", "--"],
            "ptyxis" => &["--standalone", "--"],
            "kgx" => &["--"],
            "xfce4-terminal" | "mate-terminal" => &["-x"],
            _ => return None,
        })
    }

    /// `terminal`, Debian's `x-terminal-emulator` followed to the terminal
    /// it stands for where Skwir knows its way: Debian's own way to run a
    /// command there, `-e`, is not each terminal's (xfce4-terminal takes
    /// one string after it). A terminal's `….wrapper`, which gives it that
    /// way, stands for the terminal beside it.
    fn followed(terminal: &Terminal) -> Terminal {
        let stands_for = || {
            let program = skwir_core::os_path::find_program(&terminal.argv[0])?;
            let real = std::fs::canonicalize(program).ok()?;
            let real = match real.extension() {
                Some(wrapper) if wrapper == "wrapper" => real.with_extension(""),
                _ => real,
            };
            let real = Terminal::program(real.as_os_str());
            let name = real.name();
            (known_way(&name).is_some() || name == "tilix").then_some(real)
        };
        (terminal.name() == "x-terminal-emulator")
            .then(stands_for)
            .flatten()
            .unwrap_or_else(|| terminal.clone())
    }

    /// Run `argv` in `dir` in the terminal chosen, and call `on_exit` once
    /// it ended.
    pub fn watched<S: AsRef<OsStr>>(
        dir: &Path,
        argv: &[S],
        on_exit: impl FnOnce(std::io::Result<std::process::ExitStatus>) + Send + 'static,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(!argv.is_empty(), super::no_command());
        watched_in(&chosen()?, dir, argv, on_exit)
    }

    /// [`watched`] in `terminal`. Whatever it is, it runs a script that
    /// says when the command ended and how (`script::watched`): kgx,
    /// xfce4-terminal and others hand a command to one already open and
    /// return at once, kgx and ptyxis keep their window once it ended, and
    /// which does what is no list to keep. `/bin/sh` runs it: a session's
    /// folder may let no program there be started.
    pub(super) fn watched_in<S: AsRef<OsStr>>(
        terminal: &Terminal,
        dir: &Path,
        argv: &[S],
        on_exit: impl FnOnce(std::io::Result<std::process::ExitStatus>) + Send + 'static,
    ) -> anyhow::Result<()> {
        super::script::watched(
            dir,
            argv,
            |script, failed| {
                let mut command =
                    running(&followed(terminal), dir, &[Path::new("/bin/sh"), script]);
                let failed = Arc::clone(failed);
                crate::process::spawn_watched(&mut command, move |status| {
                    if !status.is_ok_and(|status| status.success()) {
                        failed.store(true, Ordering::Release);
                    }
                })
                .map_err(|e| super::launch_failed(&command, e))
            },
            on_exit,
        )
    }

    /// `terminal` made to run `argv` in `dir`: where Skwir
    /// knows its way (`known_way`; tilix, which takes the command as one
    /// string its shell's rules split), that way, from its program alone;
    /// else what its source says goes before a command (`exec-arg`,
    /// `X-TerminalArgExec`), else `-e`.
    fn running<S: AsRef<OsStr>>(terminal: &Terminal, dir: &Path, argv: &[S]) -> Command {
        let name = terminal.name();
        if let Some(way) = known_way(&name) {
            let mut cmd = detached(&Terminal::program(&terminal.argv[0]), dir);
            cmd.args(way).args(argv);
            return cmd;
        }
        if name == "tilix" {
            let mut cmd = detached(&Terminal::program(&terminal.argv[0]), dir);
            cmd.arg("-e").arg(shell_line(argv));
            return cmd;
        }
        let mut cmd = detached(terminal, dir);
        match &terminal.runs_with {
            Some(words) => cmd.args(words),
            None => cmd.arg("-e"),
        };
        cmd.args(argv);
        cmd
    }

    /// `argv` as one line a shell's rules split back into it (`GLib`'s,
    /// which tilix's `-e` reads): each word single-quoted, a quote in it
    /// closed, escaped and opened again.
    fn shell_line<S: AsRef<OsStr>>(argv: &[S]) -> OsString {
        let mut line = Vec::new();
        for (at, word) in argv.iter().enumerate() {
            if at > 0 {
                line.push(b' ');
            }
            line.push(b'\'');
            for &byte in word.as_ref().as_encoded_bytes() {
                if byte == b'\'' {
                    line.extend_from_slice(b"'\\''");
                } else {
                    line.push(byte);
                }
            }
            line.push(b'\'');
        }
        skwir_core::os_path::from_bytes(line)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn args(cmd: &Command) -> Vec<String> {
            cmd.get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect()
        }

        fn entry(argv: &[&str], runs_with: &[&str]) -> Terminal {
            Terminal {
                argv: argv.iter().map(OsString::from).collect(),
                runs_with: Some(runs_with.iter().map(OsString::from).collect()),
            }
        }

        /// A terminal whose way Skwir knows is started its way, what its
        /// entry said left out; tilix is given one line its shell's rules
        /// split back; another as its source says.
        #[test]
        fn each_terminal_runs_a_command_its_way() {
            let dir = Path::new("/example");
            let command = ["vim", "it's a b.txt"];
            let wezterm = running(
                &entry(&["wezterm", "start", "--cwd", "."], &["-e"]),
                dir,
                &command,
            );
            assert_eq!(wezterm.get_program(), "wezterm");
            assert_eq!(
                args(&wezterm),
                ["start", "--always-new-process", "--", "vim", "it's a b.txt"]
            );
            let xfce = running(
                &Terminal::program(OsStr::new("xfce4-terminal")),
                dir,
                &command,
            );
            assert_eq!(args(&xfce), ["-x", "vim", "it's a b.txt"]);
            let tilix = running(&entry(&["tilix"], &["-e"]), dir, &command);
            assert_eq!(args(&tilix), ["-e", "'vim' 'it'\\''s a b.txt'"]);
            let foot = running(&entry(&["foot", "--app-id", "x"], &["--"]), dir, &command);
            assert_eq!(args(&foot), ["--app-id", "x", "--", "vim", "it's a b.txt"]);
            let xterm = running(&Terminal::program(OsStr::new("xterm")), dir, &command);
            assert_eq!(args(&xterm), ["-e", "vim", "it's a b.txt"]);
        }

        /// A stand-in for the terminal `name` in `folder`, a shell script.
        fn stand_in(folder: &Path, name: &str, body: &str) -> Terminal {
            use std::os::unix::fs::PermissionsExt;
            let folder = folder.join(format!("{name} bin"));
            std::fs::create_dir(&folder).unwrap();
            let program = folder.join(name);
            std::fs::write(&program, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
            Terminal::program(program.as_os_str())
        }

        /// Many a terminal hands a command to a window already open and
        /// returns at once: what it ran is waited for all the same,
        /// whatever the terminal, its status once it ended. Stand-ins do
        /// so in each way to run a command; one waits for what it runs (an
        /// xterm's way).
        #[test]
        fn a_command_a_terminal_hands_to_a_window_is_waited_for() {
            use std::time::{Duration, Instant};
            let tmp = tempfile::tempdir().unwrap();
            let dir = tmp.path().join("it's here");
            std::fs::create_dir(&dir).unwrap();
            let stand_in = |name: &str, body: &str| stand_in(tmp.path(), name, body);
            // Past `--`, `-x` or `-e`, run apart, and gone at once.
            let apart = "shift\n( \"$@\" < /dev/null > /dev/null 2>&1 & )\nexit 0";
            let kgx = stand_in("kgx", apart);
            let xfce = stand_in("xfce4-terminal", apart);
            let unknown = stand_in("example-terminal", apart);
            // Past `-e`, run and waited for.
            let xterm = stand_in("xterm", "shift\nexec \"$@\"");
            let argv = [
                "sh",
                "-c",
                "sleep 1; [ \"$(pwd)\" = \"$1\" ] && exit 4",
                "sh",
            ];
            for terminal in [kgx, xfce, unknown, xterm] {
                let mut argv: Vec<OsString> = argv.iter().map(OsString::from).collect();
                argv.push(dir.clone().into_os_string());
                let (tx, rx) = std::sync::mpsc::channel();
                let begun = Instant::now();
                watched_in(&terminal, &dir, &argv, move |status| {
                    tx.send(status.map(|status| status.code()).ok()).unwrap();
                })
                .unwrap();
                let code = rx.recv_timeout(Duration::from_secs(20)).unwrap();
                assert_eq!(code, Some(Some(4)), "{}", terminal.name());
                assert!(
                    begun.elapsed() >= Duration::from_secs(1),
                    "{}",
                    terminal.name()
                );
            }
        }

        /// A terminal that fails before it runs the command (no display) is
        /// said not to have run it at once, not after a minute.
        #[test]
        fn a_terminal_that_fails_is_said_so_at_once() {
            use std::time::Duration;
            let tmp = tempfile::tempdir().unwrap();
            let fails = stand_in(tmp.path(), "example-terminal", "exit 1");
            let (tx, rx) = std::sync::mpsc::channel();
            watched_in(&fails, tmp.path(), &["true"], move |status| {
                tx.send(status.map_err(|e| e.to_string())).unwrap();
            })
            .unwrap();
            let said = rx.recv_timeout(Duration::from_secs(20)).unwrap();
            assert!(said.unwrap_err().contains("did not run"));
        }

        /// Debian's `x-terminal-emulator` is started the way of the
        /// terminal its links lead to, its wrapper's too, where Skwir knows
        /// it; as Debian says (`-e`) where it does not.
        #[test]
        fn x_terminal_emulator_runs_a_command_its_terminal_s_way() {
            let tmp = tempfile::tempdir().unwrap();
            let base = skwir_core::os_path::canonical(tmp.path()).unwrap();
            let dir = Path::new("/example");
            let runs = |real: &str, at: &str| {
                let real = stand_in(&base, real, "exit 0");
                let link = base.join(at).join("x-terminal-emulator");
                std::fs::create_dir(link.parent().unwrap()).unwrap();
                std::os::unix::fs::symlink(&real.argv[0], &link).unwrap();
                let link = Terminal {
                    argv: vec![link.into_os_string()],
                    runs_with: Some(vec!["-e".into()]),
                };
                let command = running(&followed(&link), dir, &["sh", "it's a"]);
                (command.get_program().to_owned(), args(&command))
            };
            let (program, words) = runs("xfce4-terminal", "one");
            assert_eq!(
                Path::new(&program),
                base.join("xfce4-terminal bin/xfce4-terminal")
            );
            assert_eq!(words, ["-x", "sh", "it's a"]);
            let (program, words) = runs("gnome-terminal.wrapper", "two");
            assert_eq!(
                Path::new(&program),
                base.join("gnome-terminal.wrapper bin/gnome-terminal")
            );
            assert_eq!(words, ["--wait", "--", "sh", "it's a"]);
            let (program, words) = runs("example-terminal", "three");
            assert_eq!(Path::new(&program), base.join("three/x-terminal-emulator"));
            assert_eq!(words, ["-e", "sh", "it's a"]);
        }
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
            |script, _| {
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
        let (program, rest) = argv
            .split_first()
            .ok_or_else(|| anyhow::Error::from(super::no_command()))?;
        let mut c = crate::process::command(program);
        c.args(rest).current_dir(dir).creation_flags(NEW_CONSOLE);
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        encoded_command, is_launcher_uri, is_mail_uri, is_web_uri, powershell_start, windows_start,
    };

    /// A game's launcher is asked by its own address alone: no other
    /// scheme's handler runs from there, and nothing in it reads as more.
    #[test]
    fn a_launcher_is_asked_by_its_own_address_alone() {
        for uri in [
            "steam://rungameid/9000001",
            "heroic://launch/gog/1234",
            "lutris:rungameid/7",
            "com.epicgames.launcher://apps/a%3Ab%3Ac?action=launch&silent=true",
        ] {
            assert!(is_launcher_uri(uri), "{uri}");
        }
        for uri in [
            "file:///etc/passwd",
            "https://example.com",
            "steamy://x",
            "steam://rungameid/1 --x",
            "steam://run/1\"&calc",
            "",
        ] {
            assert!(!is_launcher_uri(uri), "{uri}");
        }
    }

    /// Files dropped on an application go to the system's opener with it,
    /// each whole and as it is named, in one call (ADR-158).
    #[test]
    fn files_dropped_on_an_application_are_handed_to_it_at_once() {
        let app = std::path::Path::new("/Applications/Text Edit ü.app");
        let files = [
            std::path::PathBuf::from("/Users/a/it's notes.txt"),
            std::path::PathBuf::from("/Users/a/-dash.md"),
        ];
        let args = super::with_package_args(app, &files);
        assert_eq!(
            args,
            [
                "-a",
                "/Applications/Text Edit ü.app",
                "/Users/a/it's notes.txt",
                "/Users/a/-dash.md"
            ]
        );
        #[cfg(not(target_os = "macos"))]
        assert!(
            super::open_with_package(app, &files, |_| {}).is_err(),
            "no application here"
        );
        // A bare word, a relative path, what is not there, a file: none is
        // an application on disk.
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("Text Edit.app");
        std::fs::write(&file, "").unwrap();
        for not in [
            std::path::Path::new("Text Edit"),
            std::path::Path::new("Applications/Text Edit.app"),
            &tmp.path().join("Missing.app"),
            &file,
        ] {
            assert!(!super::is_application_at(not), "{}", not.display());
        }
    }
    /// A command a terminal hands to a window and returns from (a Mac's)
    /// is waited for through the script it runs: its status once it
    /// ended, each word and the folder as given, a quote, a `$(…)` and a
    /// space among them. A shell stands in for the terminal.
    #[cfg(unix)]
    #[test]
    fn a_command_handed_to_a_window_is_waited_for_by_its_script() {
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::process::ExitStatusExt;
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
        let open = |script: &std::path::Path, _: &super::script::Failed| -> anyhow::Result<()> {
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

        // A folder gone: it says its status, not a window closed; and a
        // command of nothing is refused, as on every system.
        let (tx, rx) = std::sync::mpsc::channel();
        super::script::watched(&tmp.path().join("gone"), &["true"], open, move |status| {
            tx.send(status.map(|status| (status.code(), status.signal())).ok())
                .unwrap();
        })
        .unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(10)).unwrap(),
            Some((Some(1), None))
        );
        let none: [&str; 0] = [];
        let refused = super::script::watched(&dir, &none, open, |_| {}).unwrap_err();
        assert!(refused.to_string().contains("no command"), "{refused}");

        // A program named as the script's own words would be (`said`, a
        // user's script on the path) is the one that runs.
        let bin = tmp.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let said = bin.join("said");
        std::fs::write(&said, "#!/bin/sh\nprintf ran > \"$1\"\n").unwrap();
        std::fs::set_permissions(&said, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::join_paths(std::iter::once(bin.clone()).chain(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        )))
        .unwrap();
        let on_path =
            move |script: &std::path::Path, _: &super::script::Failed| -> anyhow::Result<()> {
                let mut child = crate::process::command("sh")
                    .arg(script)
                    .env("PATH", &path)
                    .stdin(std::process::Stdio::null())
                    .spawn()?;
                std::thread::spawn(move || drop(child.wait()));
                Ok(())
            };
        let ran = tmp.path().join("ran");
        let (tx, rx) = std::sync::mpsc::channel();
        super::script::watched(
            &dir,
            &["said", ran.to_str().unwrap()],
            on_path,
            move |status| {
                tx.send(status.map(|status| status.code()).ok()).unwrap();
            },
        )
        .unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(10)).unwrap(),
            Some(Some(0))
        );
        assert_eq!(std::fs::read_to_string(&ran).unwrap(), "ran");
    }

    /// What a Skwir that ended left of a command run in a terminal goes at
    /// the next one: never a living Skwir's, nor one whose script still
    /// runs or may still be started.
    #[cfg(unix)]
    #[test]
    fn what_an_ended_skwir_left_of_a_terminal_s_command_goes() {
        let tmp = tempfile::tempdir().unwrap();
        let mut child = crate::process::command("true").spawn().unwrap();
        let ended = child.id();
        child.wait().unwrap();
        let me = std::process::id();
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        let folder = |name: String, pid: Option<u32>, old: bool| {
            let folder = tmp.path().join(name);
            std::fs::create_dir(&folder).unwrap();
            std::fs::write(folder.join("run.command"), "").unwrap();
            if let Some(pid) = pid {
                std::fs::write(folder.join("pid"), format!("{pid}\n")).unwrap();
            }
            if old {
                let times = std::fs::FileTimes::new()
                    .set_accessed(long_ago)
                    .set_modified(long_ago);
                std::fs::File::open(&folder)
                    .unwrap()
                    .set_times(times)
                    .unwrap();
            }
            folder
        };
        let gone = [
            folder(format!("{ended}-over"), Some(ended), false),
            folder(format!("{ended}-never"), None, true),
        ];
        let stay = [
            folder(format!("{ended}-runs"), Some(me), true),
            folder(format!("{ended}-starting"), None, false),
            folder(format!("{me}-mine"), Some(ended), true),
            folder("another's ü".into(), None, true),
        ];
        super::script::clear_left(tmp.path());
        for folder in gone {
            assert!(!folder.exists(), "{}", folder.display());
        }
        for folder in stay {
            assert!(folder.exists(), "{}", folder.display());
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    /// A command line read back as a program's C runtime reads it (the
    /// rules `CommandLineToArgvW` follows), for what [`windows_start`]
    /// writes for a program that is no batch file.
    fn read_back(line: &str) -> Vec<String> {
        let mut args = Vec::new();
        let mut chars = line.chars().peekable();
        loop {
            while chars.peek().is_some_and(|c| *c == ' ' || *c == '\t') {
                chars.next();
            }
            if chars.peek().is_none() {
                return args;
            }
            let (mut arg, mut quoted) = (String::new(), false);
            while let Some(&c) = chars.peek() {
                if !quoted && (c == ' ' || c == '\t') {
                    break;
                }
                chars.next();
                match c {
                    '\\' => {
                        let mut backslashes = 1;
                        while chars.peek() == Some(&'\\') {
                            chars.next();
                            backslashes += 1;
                        }
                        if chars.peek() == Some(&'"') {
                            arg.extend(std::iter::repeat_n('\\', backslashes / 2));
                            if backslashes % 2 == 1 {
                                chars.next();
                                arg.push('"');
                            }
                        } else {
                            arg.extend(std::iter::repeat_n('\\', backslashes));
                        }
                    }
                    '"' => quoted = !quoted,
                    c => arg.push(c),
                }
            }
            args.push(arg);
        }
    }

    /// A program kept open in Windows' terminal is started at its path with
    /// the command line std's `Command` gives it: each argument read back
    /// whole, an empty one and one holding quotes too (PowerShell 5.1
    /// drops the one and breaks the other); a batch file through `cmd`,
    /// every argument a shell would read quoted and its `%` kept.
    #[test]
    fn a_program_kept_open_on_windows_is_started_as_std_starts_it() {
        let names = [
            r"C:\work\R&D.txt",
            "",
            "two words",
            r#"say "hi""#,
            r"ends\",
            r"two ends\\",
            r#"a\"b"#,
            "100%PATH%",
        ];
        let args: Vec<Vec<u16>> = names.iter().map(|n| wide(n)).collect();
        let cmd = wide(r"C:\Windows\System32\cmd.exe");
        let (application, line) = windows_start(&wide(r"C:\tools\x.exe"), &args, &cmd).unwrap();
        assert_eq!(String::from_utf16(&application).unwrap(), r"C:\tools\x.exe");
        let line = String::from_utf16(&line).unwrap();
        assert_eq!(read_back(&line), names, "{line}");
        assert_eq!(
            line,
            r#"C:\work\R&D.txt "" "two words" "say \"hi\"" ends\ "two ends\\\\" a\\\"b 100%PATH%"#
        );

        let batch = |program: &str, names: &[&str]| {
            let args: Vec<Vec<u16>> = names.iter().map(|n| wide(n)).collect();
            windows_start(&wide(program), &args, &cmd).map(|(app, line)| {
                (
                    String::from_utf16(&app).unwrap(),
                    String::from_utf16(&line).unwrap(),
                )
            })
        };
        assert_eq!(
            batch(
                r"C:\tools\Convert It.BAT",
                &[
                    r"C:\work\R&D.txt",
                    "100%PATH%",
                    "plain-1.txt",
                    "",
                    r#"say "hi""#,
                    r"C:\a dir\"
                ]
            ),
            Some((
                r"C:\Windows\System32\cmd.exe".to_owned(),
                concat!(
                    r#"/e:ON /v:OFF /d /c ""C:\tools\Convert It.BAT" "C:\work\R&D.txt" "#,
                    r#""100%%cd:~,%PATH%%cd:~,%" plain-1.txt "" "say ""hi""" "C:\a dir\\"""#
                )
                .to_owned()
            ))
        );
        assert!(
            batch(r"C:\t\x.cmd", &["two\nlines"]).is_none(),
            "cut by cmd"
        );
        assert!(batch(r"C:\t\x.cmd", &["plain"]).is_some());
    }

    /// Where PowerShell is installed (`pwsh`, which runs on Linux and
    /// macOS too), the script it is given starts the program with each
    /// argument whole: .NET reads the command line back by the C runtime's
    /// rules on every system, as the program does on Windows.
    #[cfg(unix)]
    #[test]
    fn powershell_starts_the_program_with_each_argument_whole() {
        use std::os::unix::fs::PermissionsExt;
        let Some(pwsh) = skwir_core::os_path::find_program("pwsh") else {
            eprintln!("no pwsh here: nothing to start the script with");
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let said = tmp.path().join("said");
        let program = tmp.path().join("it's a ‘printer’");
        std::fs::write(
            &program,
            "#!/bin/sh\nfor a; do printf '%s\\0' \"$a\"; done > \"$SKWIR_SAID\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let names = [
            "",
            "two words",
            r#"say "hi""#,
            r"ends\",
            r"two ends\\",
            r#"a\"b"#,
            "100%PATH% & R&D",
            "it's ‘q’ $(x) `y`",
        ];
        let args: Vec<Vec<u16>> = names.iter().map(|n| wide(n)).collect();
        let (application, line) =
            windows_start(&wide(program.to_str().unwrap()), &args, &wide("cmd.exe")).unwrap();
        let status = crate::process::command(pwsh)
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
            ])
            .arg(encoded_command(&powershell_start(&application, &line)))
            .env("SKWIR_SAID", &said)
            .env("POWERSHELL_TELEMETRY_OPTOUT", "1")
            .stdin(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "{status}");
        let got = std::fs::read(&said).unwrap();
        let got: Vec<&str> = got
            .split(|&b| b == 0)
            .map(|arg| std::str::from_utf8(arg).unwrap())
            .collect();
        assert_eq!(&got[..got.len() - 1], names);

        // A start that fails says why once, and nothing after it.
        let gone = tmp.path().join("it's gone");
        let out = crate::process::command(skwir_core::os_path::find_program("pwsh").unwrap())
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
            ])
            .arg(encoded_command(&powershell_start(
                &wide(gone.to_str().unwrap()),
                &wide("x"),
            )))
            .env("POWERSHELL_TELEMETRY_OPTOUT", "1")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(said.contains("it's gone"), "{said}");
        assert_eq!(
            said.lines().filter(|l| !l.trim().is_empty()).count(),
            1,
            "{said}"
        );
    }

    /// Kept open on Windows, a program is found as std's `Command` finds
    /// it: a name alone in std's places, in its order, an empty one
    /// skipped, as an `.exe` unless it holds a dot; a path as written,
    /// `.exe` added where that names a file; only what `CreateProcess`
    /// starts. Not found so, nothing is looked for in the files' folder:
    /// the run is made as asked, and std says why.
    #[cfg(unix)]
    #[test]
    fn a_program_kept_open_is_found_as_std_finds_it() {
        use super::started_program;
        use std::ffi::OsStr;
        use std::path::{Path, PathBuf};
        let tmp = tempfile::tempdir().unwrap();
        let place = |name: &str| tmp.path().join(name);
        let (app, system, windows, path) = (
            place("app"),
            place("system"),
            place("windows"),
            place("path"),
        );
        for (dir, names) in [
            (&app, &["beside.exe"][..]),
            (&system, &["sort.exe", "find.exe"][..]),
            (&windows, &["notepad.exe"][..]),
            (
                &path,
                &[
                    "sort.exe",
                    "magick.exe",
                    "build.bat",
                    "tool.vbs",
                    "old.COM",
                    "foo.cmd",
                    "python3.12.exe",
                ][..],
            ),
        ] {
            std::fs::create_dir_all(dir).unwrap();
            for name in names {
                std::fs::write(dir.join(name), "").unwrap();
            }
        }
        std::fs::write(place("by path"), "").unwrap();
        std::fs::write(place("by path.exe"), "").unwrap();
        std::fs::write(place("given.cmd"), "").unwrap();
        let places = [
            app.clone(),
            system.clone(),
            windows.clone(),
            PathBuf::new(),
            path.clone(),
        ];
        let exists = |path: &Path| path.symlink_metadata().is_ok();
        let found = |name: &OsStr| started_program(name, places.clone(), exists);
        let named = |name: &str| found(OsStr::new(name));
        assert_eq!(
            named("beside"),
            Some(app.join("beside.exe")),
            "skwir's own folder first"
        );
        assert_eq!(
            named("sort"),
            Some(system.join("sort.exe")),
            "the system's before PATH"
        );
        assert_eq!(named("notepad"), Some(windows.join("notepad.exe")));
        assert_eq!(named("magick"), Some(path.join("magick.exe")));
        assert_eq!(named("build.bat"), Some(path.join("build.bat")));
        assert_eq!(named("old.COM"), Some(path.join("old.COM")));
        assert_eq!(named("build"), None, "std adds .exe alone");
        assert_eq!(named("foo"), None, "as std, not PATHEXT");
        assert_eq!(named("python3.12"), None, "a dotted name as written");
        assert_eq!(named("tool.vbs"), None, "no program CreateProcess starts");
        assert_eq!(named("gone"), None, "nowhere, not even beside the files");
        assert_eq!(named(""), None);
        assert_eq!(
            found(place("by path").as_os_str()),
            Some(place("by path.exe"))
        );
        assert_eq!(
            found(place("given.cmd").as_os_str()),
            Some(place("given.cmd"))
        );
        assert_eq!(found(place("missing.exe").as_os_str()), None);
    }

    /// What PowerShell is given to stay open after a program (Windows'
    /// terminal kept open): the program and its command line, each a
    /// literal string, any quote in it doubled, typographic ones too; in
    /// UTF-16LE, in base64.
    #[test]
    fn powershell_is_given_the_start_as_literals() {
        let script = powershell_start(
            &wide(r"C:\it's here\x.exe"),
            &wide(r#""‘x’ & %PATH% $(calc)""#),
        );
        assert_eq!(
            String::from_utf16(&script).unwrap(),
            concat!(
                "$p = New-Object System.Diagnostics.Process\n",
                r"$p.StartInfo.FileName = 'C:\it''s here\x.exe'",
                "\n",
                r#"$p.StartInfo.Arguments = '"‘‘x’’ & %PATH% $(calc)"'"#,
                "\n$p.StartInfo.UseShellExecute = $false\n",
                "try { [void]$p.Start() } catch { $e = $_.Exception; ",
                "if ($e.InnerException) { $e = $e.InnerException }; ",
                "[Console]::Error.WriteLine($e.Message); $global:LASTEXITCODE = 1; return }\n",
                "$p.WaitForExit()\n$global:LASTEXITCODE = $p.ExitCode\n",
            )
        );
        assert_eq!(encoded_command(&wide("dir")), "ZABpAHIA");
        assert_eq!(
            encoded_command(&wide(r"& 'C:\a b.exe' 'it''s'")),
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

    /// The desktop's opener starts as every program does, without what
    /// Skwir set for itself alone (ADR-002's driver filter), and is handed
    /// what it opens whole: after `--` where it reads one, else from the
    /// folder Skwir runs in where it starts with `-`. One not installed,
    /// or failing at once, gives way to the next; where none opened it,
    /// the first that failed is said by its name, else the first that was
    /// not there; one still running took it. Scripts stand in for them.
    #[cfg(unix)]
    #[test]
    #[allow(
        unsafe_code,
        reason = "nextest runs each test in a process of its own, and this one sets its variable before it starts a program"
    )]
    fn the_opener_starts_as_every_program_and_gives_way_to_the_next() {
        use super::opener::{Opener, open_with};
        use std::os::unix::fs::PermissionsExt;
        use std::time::{Duration, Instant};
        // SAFETY: see the allowance: nothing else reads the environment.
        unsafe {
            crate::process::set_own_variables(&[(
                "SKWIR_TEST_OWN",
                std::ffi::OsStr::new("skwir's alone"),
            )]);
        };
        let tmp = tempfile::tempdir().unwrap();
        let said = tmp.path().join("said");
        let script = |name: &str, body: &str| -> String {
            let path = tmp.path().join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path.to_str().unwrap().to_owned()
        };
        let telling = script(
            "telling",
            "printf '%s|%s\\n' \"$*\" \"${SKWIR_TEST_OWN-unset}\" >> \"$(dirname \"$0\")/said\"",
        );
        let failing = script("failing", "exit 4");
        let also_failing = script("also failing", "exit 3");
        let running = script("running", "exec sleep 5");
        let opener = |program: &str, separator: bool| Opener {
            program: program.to_owned().leak(),
            args: &[],
            separator,
        };
        let missing = "skwir-no-such-opener";
        let long = Duration::from_secs(10);
        let told = |line: &str| {
            let deadline = Instant::now() + long;
            loop {
                let lines = std::fs::read_to_string(&said).unwrap_or_default();
                if lines.lines().any(|told| told == line) {
                    return;
                }
                assert!(Instant::now() < deadline, "{line:?} not told: {lines:?}");
                std::thread::sleep(Duration::from_millis(20));
            }
        };

        let target = std::ffi::OsStr::new("-it's a file");
        open_with(
            &[opener(missing, false), opener(&telling, false)],
            target,
            long,
        )
        .unwrap();
        told("./-it's a file|unset");
        open_with(
            &[opener(&failing, false), opener(&telling, true)],
            target,
            long,
        )
        .unwrap();
        told("-- -it's a file|unset");

        let error = open_with(
            &[opener(&failing, false), opener(&also_failing, false)],
            target,
            long,
        )
        .unwrap_err()
        .to_string();
        assert_eq!(error, format!("{failing}: it ended with status 4"));
        let error = open_with(
            &[opener(missing, false), opener(missing, true)],
            target,
            long,
        )
        .unwrap_err()
        .to_string();
        assert_eq!(error, format!("{missing} is not installed"));

        let begun = Instant::now();
        open_with(
            &[opener(&running, false), opener(&telling, false)],
            std::ffi::OsStr::new("/a file"),
            Duration::from_millis(100),
        )
        .unwrap();
        assert!(begun.elapsed() < Duration::from_secs(4), "left to run");
        assert!(
            !std::fs::read_to_string(&said)
                .unwrap_or_default()
                .contains("/a file"),
            "taken by the first"
        );
    }

    /// The shell's opener says what Windows would say in a box of its
    /// own: a file that is not there is refused, said so (not taken for
    /// one no application opens, which would ask which), and nothing
    /// opens. Wine runs it (its type has no application, so nothing could
    /// open there either).
    #[cfg(windows)]
    #[test]
    fn the_shells_opener_says_why_it_opened_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("not there 9q.skwir-test");
        let unopened = super::opener::execute(missing.as_os_str())
            .expect("the shell answers")
            .expect("nothing there");
        assert_eq!(unopened.reason.kind(), std::io::ErrorKind::NotFound);
        assert!(!unopened.no_application);
        let said = super::open_path(&missing).expect_err("nothing there");
        assert!(format!("{said:#}").contains("not there 9q"), "{said:#}");
    }

    /// A file no application takes is handed to Windows' Open with
    /// dialog, as Explorer asks "How do you want to open this file?";
    /// any other reason is said, and the dialog is not shown. Asked with
    /// the shell's answer stood in for, the dialog stood in for, then
    /// refused as one is open: Wine runs it, and nothing opens.
    #[cfg(windows)]
    #[test]
    fn a_file_no_application_takes_asks_which_as_explorer_does() {
        use super::opener::{Unopened, no_application, open_file_by};
        use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NO_ASSOCIATION};
        use windows_sys::Win32::UI::Shell::{SE_ERR_FNF, SE_ERR_NOASSOC};
        let code = |code: u32| Some(code.cast_signed());
        assert!(no_application(code(ERROR_NO_ASSOCIATION), 0));
        assert!(no_application(None, SE_ERR_NOASSOC as usize));
        assert!(!no_application(
            code(ERROR_FILE_NOT_FOUND),
            SE_ERR_FNF as usize
        ));
        let file = std::path::Path::new("C:\\files\\it's a “photo”.skwir-test");
        let unopened = |no_application: bool| {
            move |_: &std::ffi::OsStr| {
                Ok(Some(Unopened {
                    reason: std::io::Error::from_raw_os_error(
                        (if no_application {
                            ERROR_NO_ASSOCIATION
                        } else {
                            ERROR_FILE_NOT_FOUND
                        })
                        .cast_signed(),
                    ),
                    no_application,
                }))
            }
        };
        let asked = std::cell::RefCell::new(Vec::new());
        let choose = |chosen: &std::path::Path| {
            asked.borrow_mut().push(chosen.to_path_buf());
            Ok(())
        };
        open_file_by(file, unopened(true), choose).expect("asked which");
        assert_eq!(*asked.borrow(), [file], "the dialog, for the file");
        asked.borrow_mut().clear();
        open_file_by(file, unopened(false), choose).expect_err("said why");
        open_file_by(file, |_| Ok(None), choose).expect("opened");
        assert!(asked.borrow().is_empty(), "no dialog");
        // The dialog itself, refused while another is open.
        let (_open, said) = crate::apps::dialog_held().expect("none open");
        let refused = open_file_by(file, unopened(true), |file| {
            crate::apps::choose_system_default(file, true, None).map(drop)
        })
        .expect_err("one is open");
        assert_eq!(refused.to_string(), said.to_string());
    }
}
