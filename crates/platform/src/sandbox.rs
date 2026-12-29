//! Converters, thumbnailers and the document readers' helpers run on a
//! file nobody vouched for, isolated from everything else (ADR-003,
//! ADR-030, ADR-031, ADR-039, ADR-041): no network,
//! only the system runtime and the input readable, and only a disposable
//! working folder writable. On Linux this is bubblewrap; on macOS the
//! system's own sandbox, `sandbox-exec` with a profile of skwir's; on
//! Windows nothing yet (`AppContainer`, ADR-039). A sandbox that cannot
//! start is an error: a conversion is never retried without it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// The program that isolates others here, for a plugin's requirements:
/// what the settings say is missing when nothing can.
pub const PROGRAM: Option<&str> = if cfg!(target_os = "linux") {
    Some("bwrap")
} else if cfg!(target_os = "macos") {
    Some("sandbox-exec")
} else {
    None
};

/// What every isolated program may read, where it exists: the system's
/// programs, libraries and fonts. `/etc/alternatives` holds Debian's links
/// to programs; `/run/current-system` is NixOS's.
#[cfg(target_os = "linux")]
const SYSTEM: &[&str] = &[
    "/nix/store",
    "/run/current-system",
    "/usr",
    "/bin",
    "/sbin",
    "/lib",
    "/lib32",
    "/lib64",
    "/etc/alternatives",
    "/etc/fonts",
    "/etc/ld.so.cache",
    "/etc/localtime",
    "/var/cache/fontconfig",
];

/// What an isolated program is handed of skwir's environment, as an
/// allow-list: what finds programs and libraries (NixOS's loader for a
/// program built elsewhere too), the language and the time zone, fonts
/// and the system's data, the modules decoders load (a desktop
/// thumbnailer's image loaders, `GStreamer`'s plugins), and the `PDFium`
/// library skwir's PDF helper is told of. Nothing else of the session
/// reaches it (ADR-045, 4): no token, no key's agent, no display, no
/// session bus. The sandbox sets its home, cache and temporary folders,
/// and a caller what its program is told besides.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const PASSED: &[&str] = &[
    "PATH",
    "LD_LIBRARY_PATH",
    "NIX_LD",
    "NIX_LD_LIBRARY_PATH",
    "LANG",
    "LANGUAGE",
    "LOCPATH",
    "TZ",
    "TZDIR",
    "FONTCONFIG_FILE",
    "FONTCONFIG_PATH",
    "XDG_DATA_DIRS",
    "XDG_CONFIG_DIRS",
    "GDK_PIXBUF_MODULE_FILE",
    "GDK_PIXBUF_MODULEDIR",
    "GST_PLUGIN_SYSTEM_PATH",
    "GST_PLUGIN_SYSTEM_PATH_1_0",
    "GST_PLUGIN_PATH",
    "GST_PLUGIN_PATH_1_0",
    "GST_PLUGIN_SCANNER",
    "GST_PLUGIN_SCANNER_1_0",
    "SKWIR_PDFIUM_LIBRARY",
    "RUST_BACKTRACE",
];

/// Names passed by their start: the locale's categories (`LC_TIME`…) and
/// NixOS's locale archives, one a version of its C library.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const PASSED_STARTS: &[&str] = &["LC_", "LOCALE_ARCHIVE"];

/// And to a plugin that may use the network: where the certificates that
/// vouch for servers are. Not a proxy's address, which can hold its
/// password.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const PASSED_NETWORK: &[&str] = &["SSL_CERT_FILE", "SSL_CERT_DIR", "NIX_SSL_CERT_FILE"];

/// `command` handed only what [`PASSED`] lets through of skwir's own
/// environment (with `network`, [`PASSED_NETWORK`] too): what the caller
/// sets on it after this, it is told.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn hand_environment(command: &mut Command, network: bool) {
    command.env_clear();
    command.envs(std::env::vars_os().filter(|(name, _)| {
        name.to_str().is_some_and(|name| {
            PASSED.contains(&name)
                || PASSED_STARTS.iter().any(|start| name.starts_with(start))
                || (network && PASSED_NETWORK.contains(&name))
        })
    }));
}

/// Whether a program can run isolated here: on Linux, whether bubblewrap
/// is installed and can make its namespaces, which a container or a
/// kernel that restricts them refuses; on macOS, whether `sandbox-exec`
/// runs a program under skwir's profile. Asked once, on a worker.
pub fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(isolates)
}

#[cfg(target_os = "linux")]
fn isolates() -> bool {
    let Ok(bwrap) = crate::process::required("bwrap") else {
        return false;
    };
    let isolated = crate::process::run(
        crate::process::command(bwrap).args([
            "--unshare-all",
            "--die-with-parent",
            "--ro-bind",
            "/",
            "/",
            "--",
            "true",
        ]),
        &skwir_core::CancelToken::new(),
        std::time::Duration::from_secs(5),
    );
    if let Err(error) = &isolated {
        tracing::debug!("bubblewrap cannot isolate here: {error:#}");
    }
    isolated.is_ok()
}

#[cfg(target_os = "macos")]
fn isolates() -> bool {
    // The profile itself, on a program and a file of the system's: one
    // this macOS no longer reads (or no sandbox-exec) isolates nothing.
    let isolated = tempfile::tempdir()
        .map_err(anyhow::Error::from)
        .and_then(|work| {
            let mut run = isolated(
                Path::new("/usr/bin/true"),
                Some(Path::new("/etc/hosts")),
                &[],
                work.path(),
                &[],
                &[],
            )?;
            crate::process::run(
                &mut run.command,
                &skwir_core::CancelToken::new(),
                std::time::Duration::from_secs(5),
            )
        });
    if let Err(error) = &isolated {
        tracing::debug!("sandbox-exec cannot isolate here: {error:#}");
    }
    isolated.is_ok()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn isolates() -> bool {
    false
}

/// Why a program that must run isolated does not run here.
fn needed() -> anyhow::Error {
    if cfg!(any(target_os = "linux", target_os = "macos")) {
        needed_words().into()
    } else {
        skwir_core::system::not_yet_words(needed_words()).into()
    }
}

/// [`needed`]'s words: what a program that must run isolated is told
/// where [`available`] says no, said in place of installing it, which
/// would change nothing.
pub fn needed_words() -> skwir_core::words::Words {
    if cfg!(target_os = "linux") {
        skwir_core::words!(
            sandbox_needs_bubblewrap = "This needs bubblewrap, to run isolated from your files",
            note = "Why a converter or plugin program does not run: bubblewrap, a program's name, is not installed."
        )
    } else if cfg!(target_os = "macos") {
        skwir_core::words!(
            sandbox_needs_sandbox =
                "This needs the system's sandbox, to run isolated from your files",
            note = "Why a converter or plugin program does not run on macOS: the system's sandbox does not work here."
        )
    } else {
        skwir_core::words!(
            sandbox_converter_not_yet =
                "Running a converter isolated from your files is not available on { $system } yet",
            system = skwir_core::system::named(),
            note = "Why a converter does not run. system: the system's name (Windows)."
        )
    }
}

/// The default name `input` has inside the sandbox: `document`, then its
/// extension kept to ASCII letters and digits, so no program reads a
/// bracket, a percent sign or a colon of it as syntax.
pub fn inside_name(input: &Path) -> String {
    let extension: String = crate::inspection::extension(input)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(16)
        .collect();
    if extension.is_empty() {
        "/input/document".to_owned()
    } else {
        format!("/input/document.{extension}")
    }
}

/// A synthetic input name no companion can occupy, even as a directory.
/// Reserve names case-insensitively too: macOS commonly folds case. The
/// public default stays stable for callers without companion files.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn inside_beside(input: &Path, beside: &[(PathBuf, PathBuf)]) -> String {
    let occupied: std::collections::HashSet<_> = beside
        .iter()
        .filter_map(|(_, relative)| relative.components().next())
        .map(|component| component.as_os_str().to_string_lossy().to_lowercase())
        .collect();
    let base = inside_name(input);
    let suffix = base.trim_start_matches("/input/document");
    let mut inside = base.clone();
    let mut number = 0;
    while occupied.contains(&inside["/input/".len()..].to_lowercase()) {
        number += 1;
        inside = format!("/input/document-{number}{suffix}");
    }
    inside
}

/// What becomes of a program run on a file nobody vouched for where the
/// system cannot isolate it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Otherwise {
    /// It does not run: a converter (`LibreOffice`, a Pandoc without its
    /// own sandbox) or `ImageMagick`, which a file can make do anything
    /// they can.
    Refuse,
    /// It runs as it would without skwir: a decoder the desktop runs on
    /// the same files all the same (`ffmpeg`, Poppler's tools, skwir's
    /// own helpers, a desktop thumbnailer), or a program that keeps itself
    /// to the files it is named (Pandoc's `--sandbox`, ADR-039).
    Run,
}

/// A program set to read a file nobody vouched for, and the paths to give
/// it, which inside a sandbox may not be the real ones (bubblewrap's
/// `/input` and `/work`).
pub struct Untrusted {
    pub command: Command,
    /// Where it reads the input.
    pub input: PathBuf,
    /// Its working folder, where it may write: what it writes there is in
    /// the real `work` folder.
    pub work: PathBuf,
    /// Whether it runs isolated.
    pub isolated: bool,
}

/// `program` set to read `input`, a file nobody vouched for, and to write
/// in `work` (its current folder): isolated where the system can
/// (`command`), else as `otherwise` says (`plain`). The one way skwir runs
/// a program on a file that is not ours; the caller adds the program's
/// arguments, naming the input and the folder as returned.
pub fn untrusted(
    program: &Path,
    input: &Path,
    work: &Path,
    otherwise: Otherwise,
) -> anyhow::Result<Untrusted> {
    untrusted_reading(program, input, work, otherwise, &[])
}

/// `untrusted`, the program also reading `readable` where it runs
/// isolated: files or folders it needs beside the system's (a helper's own
/// folder, where a package carries its libraries; a library the settings
/// name), read-only at their own paths. One that does not exist is left
/// out.
pub fn untrusted_reading(
    program: &Path,
    input: &Path,
    work: &Path,
    otherwise: Otherwise,
    readable: &[&Path],
) -> anyhow::Result<Untrusted> {
    untrusted_beside(program, input, &[], work, otherwise, readable)
}

/// `untrusted_reading`, with files the input names beside it (a glTF
/// model's buffers): each `(path, relative)` readable where the program
/// reads the input, at `relative` from it, as it is from the input
/// outside. The caller checks that each `relative` stays below the
/// input's folder; one that does not exist is left out. The input's
/// synthetic basename is chosen free of every companion's path.
pub fn untrusted_beside(
    program: &Path,
    input: &Path,
    beside: &[(PathBuf, PathBuf)],
    work: &Path,
    otherwise: Otherwise,
    readable: &[&Path],
) -> anyhow::Result<Untrusted> {
    if available() {
        return isolated(program, Some(input), beside, work, readable, &[]);
    }
    if otherwise == Otherwise::Refuse {
        return Err(needed());
    }
    Ok(plain(program, input, work))
}

/// `program` set to read nothing of the user's but what skwir hands it on
/// its standard input, and to write in `work` (its current folder):
/// isolated where the system can (no input, the rest as `command`), else
/// as `otherwise` says. An archive made of the user's files (ADR-059):
/// skwir reads them, the program opens none.
pub fn fed(program: &Path, work: &Path, otherwise: Otherwise) -> anyhow::Result<Untrusted> {
    if available() {
        return isolated(program, None, &[], work, &[], &[]);
    }
    if otherwise == Otherwise::Refuse {
        return Err(needed());
    }
    Ok(plain(program, Path::new(""), work))
}

/// Whether an isolated program reads `path` whatever it is told: it lies
/// in the system's folders, which every sandbox reads (Linux's `SYSTEM`,
/// macOS's profile). Nothing is where nothing is isolated.
pub fn reads_anyway(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    let system = SYSTEM;
    #[cfg(target_os = "macos")]
    let system = PROFILE_READS;
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let system: &[&str] = &[];
    system.iter().any(|folder| path.starts_with(folder))
}

/// `fed`, the program also reading `readable` where it runs isolated
/// (files or folders it needs beside the system's: the grammars a parser
/// loads), read-only at their own paths. One that does not exist is left
/// out.
pub fn fed_reading(
    program: &Path,
    work: &Path,
    otherwise: Otherwise,
    readable: &[&Path],
) -> anyhow::Result<Untrusted> {
    fed_reading_writing(program, work, otherwise, readable, &[])
}

/// `fed_reading`, the program also writing in the folders `writable` (a
/// cache of its own, kept in skwir's) at their own paths. One that is not
/// a folder is left out.
pub fn fed_reading_writing(
    program: &Path,
    work: &Path,
    otherwise: Otherwise,
    readable: &[&Path],
    writable: &[&Path],
) -> anyhow::Result<Untrusted> {
    if available() {
        return isolated(program, None, &[], work, readable, writable);
    }
    if otherwise == Otherwise::Refuse {
        return Err(needed());
    }
    Ok(plain(program, Path::new(""), work))
}

/// `program` set to read `input` and write in `work`, its current folder,
/// as it would without skwir: not isolated. Only through `untrusted`'s
/// `Otherwise::Run`, and for tests of what runs so.
pub fn plain(program: &Path, input: &Path, work: &Path) -> Untrusted {
    let mut command = crate::process::command(program);
    command.current_dir(work);
    Untrusted {
        command,
        input: input.to_owned(),
        work: work.to_owned(),
        isolated: false,
    }
}

/// `program` set to run isolated: `input` readable at the path returned
/// (named as `inside_name` says), and its working folder, `work`, writable
/// at the path returned, also its home, cache and current folder. The
/// caller adds the program's own arguments, naming the paths returned,
/// and runs it with `process::run`, whose cancellation kills the sandbox
/// with it. An error where the system cannot isolate (`available`).
pub fn command(program: &Path, input: &Path, work: &Path) -> anyhow::Result<Untrusted> {
    if !available() {
        return Err(needed());
    }
    isolated(program, Some(input), &[], work, &[], &[])
}

/// A relocatable package's private runtime is readable by its helpers
/// (ADR-052). Derive it from Skwir itself, in `bin`, never from a plugin's
/// ancestry: an outside plugin must not grant itself access to an
/// enclosing folder by placing a marker there. Only programs in this
/// runtime need it.
#[cfg(target_os = "linux")]
fn package_runtime<'a>(bin: &'a Path, program: &Path) -> Option<&'a Path> {
    let prefix = bin.parent()?;
    (bin.file_name()? == "bin"
        && prefix.file_name()? == "usr"
        && program.strip_prefix(prefix).is_ok_and(|relative| {
            !relative
                .components()
                .any(|part| part == std::path::Component::ParentDir)
        })
        && prefix.join("share/skwir/appimage-runtime").is_file())
    .then_some(prefix)
}

#[cfg(target_os = "linux")]
fn bind_package_runtime(command: &mut Command, program: &Path) {
    if let Some(bin) = skwir_core::folders::program()
        && let Some(runtime) = package_runtime(bin, program)
    {
        // Called after the private /tmp, which may hide the AppImage's
        // mount. Bind only usr, read-only, not the user's mount folder.
        command.arg("--ro-bind").arg(runtime).arg(runtime);
    }
}

/// Folders a program is installed in, each in a folder of its own:
/// `/usr/lib/libreoffice` holds `/usr/lib/libreoffice/program/soffice`.
#[cfg(target_os = "linux")]
const INSTALLED_IN: &[&str] = &[
    "/usr/lib",
    "/usr/lib64",
    "/usr/lib32",
    "/usr/libexec",
    "/usr/local/lib",
    "/opt",
];

/// How deep a program's installation is looked through for links, and at
/// most how many of its entries.
#[cfg(target_os = "linux")]
const LINKS_DEPTH: usize = 4;
#[cfg(target_os = "linux")]
const LINKS_LOOKED_AT: usize = 20_000;

/// The folder a program is installed in, of its own: the one under a
/// folder of [`INSTALLED_IN`] that holds `real`, its real path. None for a
/// program among others (`/usr/bin/ffmpeg`), or in a folder of every
/// library of a machine's kind (`/usr/lib/x86_64-linux-gnu`).
#[cfg(target_os = "linux")]
fn installation(real: &Path) -> Option<PathBuf> {
    INSTALLED_IN.iter().find_map(|root| {
        let rest = real.strip_prefix(root).ok()?;
        let mut parts = rest.components();
        let own = parts.next()?;
        let name = own.as_os_str().to_str()?;
        (parts.next().is_some() && !name.contains("-linux-")).then(|| Path::new(root).join(own))
    })
}

/// What `installation` links to in the system's configuration (`etc`,
/// `/etc`), that no isolated program reads otherwise (`SYSTEM`): a
/// distribution may keep a package's configuration there and link it from
/// where the package is installed (Debian's, Ubuntu's and Mint's
/// `LibreOffice`, whose `share/registry` is `/etc/libreoffice/registry`:
/// without it `LibreOffice` ends as it starts). Each as a pair: where it
/// really is, links followed, to be bound where the link says. Only what
/// is strictly below `/etc` both as written and really, and read nowhere
/// else: a link to `/etc` itself, or to a path there that leads elsewhere
/// (a user's file), is never made readable; and none is bound where the
/// link writes another link (through the installation's own, or
/// `/etc/alternatives`), which bubblewrap refuses to mount on.
#[cfg(target_os = "linux")]
fn configuration_linked(installation: &Path, etc: &Path) -> Vec<(PathBuf, PathBuf)> {
    let unread = |path: &Path| !SYSTEM.iter().any(|system| path.starts_with(system));
    let etc_written = lexical(etc);
    let etc = std::fs::canonicalize(etc).unwrap_or_else(|_| etc.to_path_buf());
    let mut found: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut folders = vec![(installation.to_path_buf(), 0)];
    let mut looked = 0;
    while let Some((folder, depth)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            looked += 1;
            if looked > LINKS_LOOKED_AT {
                return found;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth + 1 < LINKS_DEPTH {
                folders.push((entry.path(), depth + 1));
            } else if kind.is_symlink()
                && let Ok(target) = std::fs::read_link(entry.path())
            {
                let written = lexical(&folder.join(target));
                let Ok(real) = std::fs::canonicalize(&written) else {
                    continue;
                };
                if written.starts_with(&etc_written)
                    && written != etc_written
                    && unread(&written)
                    && real.starts_with(&etc)
                    && real != etc
                    && unread(&real)
                    && !found.iter().any(|(_, at)| *at == written)
                {
                    found.push((real, written));
                }
            }
        }
    }
    found
}

/// `path` with its `.` and `..` taken out, as written, links not followed.
#[cfg(target_os = "linux")]
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

/// What `program` reads of its own installation ([`installation`]),
/// looked for once a program in a run: the folder itself where no folder
/// of `SYSTEM` holds it (`/opt/libreoffice25.8`, a program's own runtime
/// and libraries), and what it links to in `/etc`
/// ([`configuration_linked`]). Bound where present when the sandbox
/// starts (`--ro-bind-try`): a file an upgrade took away since it was
/// found keeps no conversion from starting.
#[cfg(target_os = "linux")]
fn bind_installation(command: &mut Command, program: &Path) {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    type Binds = Arc<[(PathBuf, PathBuf)]>;
    static FOUND: OnceLock<Mutex<HashMap<PathBuf, Binds>>> = OnceLock::new();
    let found = FOUND.get_or_init(Mutex::default);
    let known = found
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(program)
        .cloned();
    let binds = known.unwrap_or_else(|| {
        let binds: Binds = std::fs::canonicalize(program)
            .ok()
            .and_then(|real| installation(&real))
            .map(|installation| {
                let read = SYSTEM.iter().any(|system| installation.starts_with(system));
                (!read)
                    .then(|| (installation.clone(), installation.clone()))
                    .into_iter()
                    .chain(configuration_linked(&installation, Path::new("/etc")))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
            .into();
        found
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(program.to_path_buf(), Arc::clone(&binds));
        binds
    });
    for (real, at) in binds.iter() {
        command.arg("--ro-bind-try").arg(real).arg(at);
    }
}

/// Bubblewrap: the system's folders read-only, the input at `/input`, the
/// working folder at `/work`, nothing else; no network, no session, of
/// skwir's environment only what `PASSED` lets through. A
/// program outside the system's folders is bound at its own path, and so
/// is what it also reads (`readable`).
#[cfg(target_os = "linux")]
fn isolated(
    program: &Path,
    input: Option<&Path>,
    beside: &[(PathBuf, PathBuf)],
    work: &Path,
    readable: &[&Path],
    writable: &[&Path],
) -> anyhow::Result<Untrusted> {
    let bwrap = crate::process::required("bwrap")?;
    let mut command = crate::process::command(bwrap);
    hand_environment(&mut command, false);
    command.args(["--unshare-all", "--die-with-parent", "--new-session"]);
    for system in SYSTEM {
        if Path::new(system).exists() {
            command.args(["--ro-bind", system, system]);
        }
    }
    let inside = input
        .map(|input| inside_beside(input, beside))
        .unwrap_or_default();
    command.args([
        "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--dir", "/input",
    ]);
    bind_package_runtime(&mut command, program);
    bind_installation(&mut command, program);
    // After the private /tmp, which would hide a program kept there.
    let outside =
        |path: &Path| path.is_absolute() && !SYSTEM.iter().any(|system| path.starts_with(system));
    if outside(program) {
        command.arg("--ro-bind").arg(program).arg(program);
    }
    for path in readable {
        if outside(path) && path.exists() {
            command.arg("--ro-bind").arg(path).arg(path);
        }
    }
    for path in writable {
        if outside(path) && path.is_dir() {
            command.arg("--bind").arg(path).arg(path);
        }
    }
    if let Some(input) = input {
        command.arg("--ro-bind").arg(input).arg(&inside);
    }
    for (path, relative) in beside {
        if path.exists() {
            command
                .arg("--ro-bind")
                .arg(path)
                .arg(Path::new("/input").join(relative));
        }
    }
    command
        .arg("--bind")
        .arg(work)
        .arg("/work")
        .args([
            "--chdir",
            "/work",
            "--setenv",
            "HOME",
            "/work/home",
            "--setenv",
            "XDG_CACHE_HOME",
            "/work/cache",
            // Folders of its own for what a program keeps (`dbus-daemon`,
            // which LibreOffice's wrapper starts, looks for the user's in
            // the password database without them, which the sandbox has
            // not, and fails).
            "--setenv",
            "XDG_CONFIG_HOME",
            "/work/config",
            "--setenv",
            "XDG_DATA_HOME",
            "/work/data",
            "--setenv",
            "XDG_STATE_HOME",
            "/work/state",
            // GIO reads files itself instead of asking gvfs over the
            // session bus, which is not there.
            "--setenv",
            "GIO_USE_VFS",
            "local",
            "--",
        ])
        .arg(program);
    Ok(Untrusted {
        command,
        input: inside.into(),
        work: "/work".into(),
        isolated: true,
    })
}

/// What a program run by `sandbox-exec` may do (Seatbelt's profile
/// language): nothing but what it says. It runs, and what it runs is held
/// the same; it reads the system's programs, libraries, frameworks and
/// fonts, what a package manager installed, itself (its `.app` with it),
/// the input and its folder; it writes only in its folder; it may learn
/// where things are, never what they hold; it asks the system for fonts,
/// the user's name and the preferences' defaults, as programs do to
/// start. No network: nothing allows it.
#[cfg(target_os = "macos")]
const PROFILE: &str = r#"(version 1)
(deny default)
(allow process-exec process-fork)
(allow signal (target same-sandbox))
(allow process-info* (target same-sandbox))
(allow sysctl-read)
(allow ipc-posix-sem ipc-posix-shm)
(allow file-read*
    (subpath "/System")
    (subpath "/usr")
    (subpath "/bin")
    (subpath "/sbin")
    (subpath "/Library/Fonts")
    (subpath "/Library/Frameworks")
    (subpath "/private/etc")
    (subpath "/private/var/db/timezone")
    (subpath "/opt/homebrew")
    (subpath "/opt/local")
    (subpath "/nix/store")
    (literal (param "PROGRAM"))
    (subpath (param "BUNDLE"))
    (literal (param "INPUT"))
    (subpath (param "WORK")))
(allow file-read-metadata)
(allow file-write* (subpath (param "WORK")))
(allow file-read* file-write-data
    (literal "/dev/null")
    (literal "/dev/zero")
    (literal "/dev/random")
    (literal "/dev/urandom")
    (literal "/dev/dtracehelper"))
(allow mach-lookup
    (global-name "com.apple.fonts")
    (global-name "com.apple.FontObjectsServer")
    (global-name "com.apple.system.opendirectoryd.libinfo")
    (global-name "com.apple.system.logger")
    (global-name "com.apple.cfprefsd.daemon")
    (global-name "com.apple.cfprefsd.agent"))
(allow user-preference-read)
"#;

/// The folders `PROFILE` lets every isolated program read, as it names
/// them (`reads_anyway`).
#[cfg(target_os = "macos")]
const PROFILE_READS: &[&str] = &[
    "/System",
    "/usr",
    "/bin",
    "/sbin",
    "/Library/Fonts",
    "/Library/Frameworks",
    "/private/etc",
    "/private/var/db/timezone",
    "/opt/homebrew",
    "/opt/local",
    "/nix/store",
];

/// `sandbox-exec` with `PROFILE`: paths are the real ones, which the
/// profile names (Seatbelt cannot move a file elsewhere), so the input is
/// reached through a link in the working folder under a plain name
/// (`inside_name`), and everything is named by its canonical path
/// (`/private/var`, not `/var`), which the profile compares.
#[cfg(target_os = "macos")]
fn isolated(
    program: &Path,
    input: Option<&Path>,
    beside: &[(PathBuf, PathBuf)],
    work: &Path,
    readable: &[&Path],
    writable: &[&Path],
) -> anyhow::Result<Untrusted> {
    use std::ffi::OsString;
    let work = std::fs::canonicalize(work)?;
    let program = std::fs::canonicalize(program)?;
    // With none, the profile's input is the program, readable already.
    let input = match input {
        Some(input) => Some(std::fs::canonicalize(input)?),
        None => None,
    };
    // An application's bundle, read with it: its libraries and resources.
    let bundle = program
        .ancestors()
        .find(|dir| dir.extension().is_some_and(|e| e == "app"))
        .unwrap_or(&program)
        .to_owned();
    let inside = match &input {
        Some(input) => {
            let inside = work.join(inside_beside(input, beside).trim_start_matches('/'));
            std::fs::create_dir_all(work.join("input"))?;
            // A folder run in before keeps the link of that run.
            let _ = std::fs::remove_file(&inside);
            std::os::unix::fs::symlink(input, &inside)?;
            inside
        }
        None => PathBuf::new(),
    };
    let input = input.unwrap_or_else(|| program.clone());
    // What the input names beside it, linked where it looks, and read.
    let mut also: Vec<PathBuf> = Vec::new();
    for (path, relative) in beside {
        let Ok(path) = std::fs::canonicalize(path) else {
            continue;
        };
        let link = work.join("input").join(relative);
        if let Some(parent) = link.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&path, &link)?;
        also.push(path);
    }
    for folder in ["home", "cache", "config", "data", "state", "tmp"] {
        std::fs::create_dir_all(work.join(folder))?;
    }
    // What it also reads, each a parameter of its own: a path is never
    // written into the profile's text.
    let readable: Vec<PathBuf> = readable
        .iter()
        .filter_map(|path| std::fs::canonicalize(path).ok())
        .chain(also)
        .collect();
    let writable: Vec<PathBuf> = writable
        .iter()
        .filter_map(|path| std::fs::canonicalize(path).ok())
        .collect();
    let mut profile = PROFILE.to_owned();
    profile.extend(
        (0..readable.len())
            .map(|n| format!("(allow file-read* (subpath (param \"READABLE{n}\")))\n")),
    );
    profile
        .extend((0..writable.len()).map(|n| {
            format!("(allow file-read* file-write* (subpath (param \"WRITABLE{n}\")))\n")
        }));
    let mut command = crate::process::command("/usr/bin/sandbox-exec");
    hand_environment(&mut command, false);
    command.arg("-p").arg(profile);
    let named = [
        ("WORK".to_owned(), &work),
        ("INPUT".to_owned(), &input),
        ("PROGRAM".to_owned(), &program),
        ("BUNDLE".to_owned(), &bundle),
    ];
    let also = readable
        .iter()
        .enumerate()
        .map(|(n, path)| (format!("READABLE{n}"), path))
        .chain(
            writable
                .iter()
                .enumerate()
                .map(|(n, path)| (format!("WRITABLE{n}"), path)),
        );
    for (name, value) in named.into_iter().chain(also) {
        let mut parameter = OsString::from(format!("{name}="));
        parameter.push(value);
        command.arg("-D").arg(parameter);
    }
    command
        .arg(&program)
        .current_dir(&work)
        .env("HOME", work.join("home"))
        .env("XDG_CACHE_HOME", work.join("cache"))
        .env("XDG_CONFIG_HOME", work.join("config"))
        .env("XDG_DATA_HOME", work.join("data"))
        .env("XDG_STATE_HOME", work.join("state"))
        .env("TMPDIR", work.join("tmp"));
    Ok(Untrusted {
        command,
        input: inside,
        work,
        isolated: true,
    })
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn isolated(
    _program: &Path,
    _input: Option<&Path>,
    _beside: &[(PathBuf, PathBuf)],
    _work: &Path,
    _readable: &[&Path],
    _writable: &[&Path],
) -> anyhow::Result<Untrusted> {
    Err(needed())
}

/// A plugin from outside skwir that runs as a program (ADR-045), set to
/// run isolated for as long as it serves: the system's programs and
/// libraries readable, its own `folder` readable at its own path, its
/// working folder `work` writable (its home, its cache, its current
/// folder), nothing of the user's, of skwir's environment only what
/// `PASSED` lets through; no network unless `network`. It reads
/// files only through skwir, which hands it the bytes. An error where the
/// system cannot isolate: such a plugin never runs otherwise.
///
/// # Errors
/// No sandbox here (`available`), or the paths cannot be read.
pub fn plugin(
    program: &Path,
    folder: &Path,
    work: &Path,
    network: bool,
) -> anyhow::Result<Command> {
    if !available() {
        return Err(needed());
    }
    plugin_isolated(program, folder, work, network)
}

/// What a program that uses the network reads to reach it: names, routes
/// and the certificates that vouch for servers.
#[cfg(target_os = "linux")]
const NETWORK: &[&str] = &[
    "/etc/resolv.conf",
    "/etc/hosts",
    "/etc/nsswitch.conf",
    "/etc/ssl",
    "/etc/pki",
    "/etc/ca-certificates",
    "/etc/static/ssl",
];

#[cfg(target_os = "linux")]
fn plugin_isolated(
    program: &Path,
    folder: &Path,
    work: &Path,
    network: bool,
) -> anyhow::Result<Command> {
    let bwrap = crate::process::required("bwrap")?;
    let mut command = crate::process::command(bwrap);
    hand_environment(&mut command, network);
    command.args(["--unshare-all", "--die-with-parent", "--new-session"]);
    if network {
        command.arg("--share-net");
    }
    let readable = SYSTEM
        .iter()
        .chain(if network { NETWORK } else { &[] })
        .map(Path::new);
    for path in readable {
        // A link under /etc (resolv.conf) is bound as what it leads to.
        if path.exists() {
            command.arg("--ro-bind").arg(path).arg(path);
        }
    }
    command.args(["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"]);
    bind_package_runtime(&mut command, program);
    // After the private /tmp, which would hide a plugin kept there.
    command.arg("--ro-bind").arg(folder).arg(folder);
    // A program of the system's is there already: bound again, a link
    // there (NixOS's `/bin/sh`) is refused as a place to mount on.
    let system = SYSTEM.iter().any(|system| program.starts_with(system));
    if !program.starts_with(folder) && program.is_absolute() && !system {
        command.arg("--ro-bind").arg(program).arg(program);
    }
    command
        .arg("--bind")
        .arg(work)
        .arg("/work")
        .args([
            "--chdir",
            "/work",
            "--setenv",
            "HOME",
            "/work/home",
            "--setenv",
            "XDG_CACHE_HOME",
            "/work/cache",
            // Folders of its own for what a program keeps (`dbus-daemon`,
            // which LibreOffice's wrapper starts, looks for the user's in
            // the password database without them, which the sandbox has
            // not, and fails).
            "--setenv",
            "XDG_CONFIG_HOME",
            "/work/config",
            "--setenv",
            "XDG_DATA_HOME",
            "/work/data",
            "--setenv",
            "XDG_STATE_HOME",
            "/work/state",
            "--setenv",
            "TMPDIR",
            "/tmp",
            "--",
        ])
        .arg(program);
    Ok(command)
}

#[cfg(target_os = "macos")]
fn plugin_isolated(
    program: &Path,
    folder: &Path,
    work: &Path,
    network: bool,
) -> anyhow::Result<Command> {
    use std::ffi::OsString;
    let work = std::fs::canonicalize(work)?;
    let folder = std::fs::canonicalize(folder)?;
    let program = std::fs::canonicalize(program)?;
    for inside in ["home", "cache", "config", "data", "state", "tmp"] {
        std::fs::create_dir_all(work.join(inside))?;
    }
    // The converters' profile, the plugin's folder in place of an input,
    // and the network where it may use it.
    let mut profile = PROFILE.replace("(literal (param \"INPUT\"))", "(subpath (param \"INPUT\"))");
    if network {
        profile.push_str("(allow network*)\n");
    }
    let mut command = crate::process::command("/usr/bin/sandbox-exec");
    hand_environment(&mut command, network);
    command.arg("-p").arg(profile);
    for (name, value) in [
        ("WORK", &work),
        ("INPUT", &folder),
        ("PROGRAM", &program),
        ("BUNDLE", &folder),
    ] {
        let mut parameter = OsString::from(format!("{name}="));
        parameter.push(value);
        command.arg("-D").arg(parameter);
    }
    command
        .arg(&program)
        .current_dir(&work)
        .env("HOME", work.join("home"))
        .env("XDG_CACHE_HOME", work.join("cache"))
        .env("XDG_CONFIG_HOME", work.join("config"))
        .env("XDG_DATA_HOME", work.join("data"))
        .env("XDG_STATE_HOME", work.join("state"))
        .env("TMPDIR", work.join("tmp"));
    Ok(command)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn plugin_isolated(
    _program: &Path,
    _folder: &Path,
    _work: &Path,
    _network: bool,
) -> anyhow::Result<Command> {
    Err(skwir_core::system::not_yet_words(skwir_core::words!(
        sandbox_plugin_not_yet =
            "Running a plugin's program isolated from your files is not available on { $system } yet",
        system = skwir_core::system::named(),
        note = "Why a plugin from outside, a program, does not run. system: the system's name (Windows)."
    ))
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program installed in a folder of its own is that folder's; one
    /// among others, or in the machine's folder of libraries, has none.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_is_installed_in_a_folder_of_its_own() {
        let of = |path: &str| installation(Path::new(path));
        assert_eq!(
            of("/usr/lib/libreoffice/program/soffice"),
            Some(PathBuf::from("/usr/lib/libreoffice"))
        );
        assert_eq!(
            of("/usr/lib64/libreoffice/program/soffice"),
            Some(PathBuf::from("/usr/lib64/libreoffice"))
        );
        assert_eq!(
            of("/opt/libreoffice25.8/program/soffice"),
            Some(PathBuf::from("/opt/libreoffice25.8"))
        );
        assert_eq!(of("/usr/bin/ffmpeg"), None);
        assert_eq!(
            of("/usr/lib/soffice"),
            None,
            "a program right in the folder"
        );
        assert_eq!(
            of("/usr/lib/x86_64-linux-gnu/ImageMagick-6/bin/convert"),
            None
        );
    }

    /// What a program's installation links to in `/etc` is made readable
    /// (issue #17: Debian's `LibreOffice` keeps its configuration there);
    /// what it links to inside itself, in the folders every program
    /// reads, or anywhere else, is not.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_configuration_an_installation_links_to_is_readable() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let etc = tmp.path().join("etc");
        let installed = tmp.path().join("lib/office");
        std::fs::create_dir_all(etc.join("office/registry")).unwrap();
        std::fs::write(etc.join("office/printing.conf"), "").unwrap();
        std::fs::create_dir_all(installed.join("share/printing")).unwrap();
        std::fs::create_dir_all(installed.join("program")).unwrap();
        std::fs::create_dir_all(tmp.path().join("home/example")).unwrap();
        // As Debian lays it out: one link to a folder, one to a file,
        // relative, deeper.
        symlink(
            etc.join("office/registry"),
            installed.join("share/registry"),
        )
        .unwrap();
        symlink(
            "../../../../etc/office/printing.conf",
            installed.join("share/printing/printing.conf"),
        )
        .unwrap();
        // Not taken: inside itself, a user's folder, nothing there, the
        // configuration's folder whole, a path in it that leads to a
        // user's folder.
        symlink("../share", installed.join("program/share")).unwrap();
        symlink(
            tmp.path().join("home/example"),
            installed.join("program/home"),
        )
        .unwrap();
        symlink(etc.join("office/gone"), installed.join("program/gone")).unwrap();
        symlink(&etc, installed.join("program/etc")).unwrap();
        symlink(tmp.path().join("home/example"), etc.join("office/user")).unwrap();
        symlink(etc.join("office/user"), installed.join("program/user")).unwrap();
        // Chained through the installation's own link (bubblewrap would be
        // asked to mount on that link): the link it chains to is bound,
        // not this one.
        symlink("../share/registry", installed.join("program/registry")).unwrap();
        let mut found = configuration_linked(&installed, &etc);
        found.sort();
        let real = |path: &str| std::fs::canonicalize(etc.join(path)).unwrap();
        assert_eq!(
            found,
            [
                (
                    real("office/printing.conf"),
                    etc.join("office/printing.conf")
                ),
                (real("office/registry"), etc.join("office/registry")),
            ]
        );
    }

    #[test]
    fn companion_files_and_directories_cannot_occupy_the_input_name() {
        let input = Path::new("a model.gltf");
        assert_eq!(inside_beside(input, &[]), inside_name(input));
        let beside: Vec<_> = [
            "document.gltf",
            "document-1.gltf/mesh.bin",
            "DOCUMENT-2.GLTF",
        ]
        .into_iter()
        .map(|relative| (PathBuf::from("source"), PathBuf::from(relative)))
        .collect();
        assert_eq!(inside_beside(input, &beside), "/input/document-3.gltf");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_our_bundled_helpers_receive_the_private_runtime() {
        let dir = tempfile::tempdir().unwrap();
        let prefix = dir.path().join("App Dir's/usr");
        std::fs::create_dir_all(prefix.join("share/skwir")).unwrap();
        let bin = prefix.join("bin");
        let helper = prefix.join("lib/skwir/skwir-pdf-worker");
        assert!(package_runtime(&bin, &helper).is_none());
        std::fs::write(prefix.join("share/skwir/appimage-runtime"), "runtime").unwrap();
        assert_eq!(package_runtime(&bin, &helper), Some(prefix.as_path()));
        // A host application or an outside plugin gets no extra access.
        assert!(package_runtime(&bin, Path::new("/usr/bin/tool")).is_none());
        assert!(package_runtime(&bin, &dir.path().join("plugin/run")).is_none());
        assert!(package_runtime(&bin, &prefix.join("../plugin/run")).is_none());
        assert!(package_runtime(&dir.path().join("plugin"), &helper).is_none());
    }

    /// Run this test from a synthetic package so `current_exe` has the
    /// packaged shape. Exercise the real sandbox, including an `AppImage`
    /// mounted under /tmp, which its private /tmp would otherwise hide.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_packaged_helper_reads_its_runtime_but_not_the_users_files() {
        const CHILD: &str = "SKWIR_TEST_PACKAGED_SANDBOX";
        if !available() {
            eprintln!("bubblewrap cannot isolate here");
            return;
        }
        if let Some(root) = std::env::var_os(CHILD) {
            let root = Path::new(&root);
            let prefix = root.join("App Dir's/usr");
            let helper = prefix.join("lib/skwir/helper");
            let work = tempfile::tempdir().unwrap();
            let input = root.join("input.txt");
            let mut run = command(&helper, &input, work.path()).unwrap();
            run.command
                .arg(&run.input)
                .arg(prefix.join("lib/shared.txt"))
                .arg(root.join("secret.txt"));
            crate::process::run(
                &mut run.command,
                &skwir_core::CancelToken::new(),
                std::time::Duration::from_secs(10),
            )
            .unwrap();
            assert_eq!(
                std::fs::read_to_string(work.path().join("out")).unwrap(),
                "input\nruntime\nhidden\n"
            );
            assert_eq!(
                std::fs::read_to_string(root.join("secret.txt")).unwrap(),
                "secret"
            );
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let prefix = root.path().join("App Dir's/usr");
        for dir in ["bin", "lib/skwir", "share/skwir"] {
            std::fs::create_dir_all(prefix.join(dir)).unwrap();
        }
        std::fs::write(prefix.join("share/skwir/appimage-runtime"), "runtime").unwrap();
        std::fs::write(prefix.join("lib/shared.txt"), "runtime\n").unwrap();
        std::fs::write(root.path().join("input.txt"), "input\n").unwrap();
        std::fs::write(root.path().join("secret.txt"), "secret").unwrap();
        let helper = prefix.join("lib/skwir/helper");
        std::fs::write(
            &helper,
            "#!/bin/sh\nset -eu\ncat \"$1\" \"$2\" > /work/out\n\
             if cat \"$3\" >> /work/out 2>/dev/null; then exit 1; fi\n\
             echo hidden >> /work/out\n\
             if echo changed > \"$2\" 2>/dev/null; then exit 1; fi\n",
        )
        .unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let executable = prefix.join("bin/skwir");
        let current = std::env::current_exe().unwrap();
        // A hard link avoids copying a large test binary; copy when the
        // temporary folder is on another volume.
        if std::fs::hard_link(&current, &executable).is_err() {
            std::fs::copy(&current, &executable).unwrap();
        }
        assert!(
            Command::new(executable)
                .args([
                    "--exact",
                    "sandbox::tests::a_packaged_helper_reads_its_runtime_but_not_the_users_files",
                    "--nocapture",
                ])
                .env(CHILD, root.path())
                .status()
                .unwrap()
                .success()
        );
    }

    #[test]
    fn the_inside_name_keeps_only_a_plain_extension() {
        assert_eq!(inside_name(Path::new("/a/b.AVIF")), "/input/document.avif");
        assert_eq!(inside_name(Path::new("/a/b.c[0]")), "/input/document.c0");
        assert_eq!(inside_name(Path::new("/a/README")), "/input/document");
        assert_eq!(inside_name(Path::new("/a/x.%d:@")), "/input/document.d");
        assert_eq!(inside_name(Path::new("/a/x.%:@")), "/input/document");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_plugin_reads_its_folder_writes_its_work_and_sees_nothing_else() {
        if !available() {
            eprintln!("bubblewrap cannot isolate here");
            return;
        }
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("plugin");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("data"), "its own").unwrap();
        std::fs::write(home.path().join("secret"), "the user's").unwrap();
        let script = folder.join("run");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\ncat {data} > /work/out\ncat {secret} >> /work/out 2>/dev/null || echo hidden >> /work/out\n",
                data = folder.join("data").display(),
                secret = home.path().join("secret").display(),
            ),
        )
        .unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let work = tempfile::tempdir().unwrap();
        let mut command = plugin(&script, &folder, work.path(), false).unwrap();
        crate::process::run(
            &mut command,
            &skwir_core::CancelToken::new(),
            std::time::Duration::from_secs(20),
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(work.path().join("out")).unwrap(),
            "its ownhidden\n"
        );
    }

    /// Of skwir's environment, an isolated program and a plugin are handed
    /// what they need to run (where programs are, the language), never the
    /// rest: a token in the session is not theirs to read.
    #[cfg(unix)]
    #[test]
    fn an_isolated_program_is_handed_only_what_it_needs_of_the_environment() {
        if !available() {
            eprintln!("nothing can isolate here");
            return;
        }
        // SAFETY: nextest runs each test in a process of its own, and
        // nothing else reads the environment before this.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("SKWIR_TEST_TOKEN", "a session's secret");
            std::env::set_var("LC_TIME", "C.UTF-8");
        }
        let base = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let dir = tempfile::Builder::new()
            .prefix("sandbox-")
            .tempdir_in(base)
            .unwrap();
        let input = dir.path().join("it's an input.txt");
        std::fs::write(&input, "input").unwrap();
        let folder = dir.path().join("plugin");
        std::fs::create_dir(&folder).unwrap();
        let script = folder.join("tell");
        std::fs::write(&script, "#!/bin/sh\nenv > seen.txt\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let seen = |mut command: Command, work: &Path| {
            crate::process::run(
                &mut command,
                &skwir_core::CancelToken::new(),
                std::time::Duration::from_secs(20),
            )
            .unwrap();
            std::fs::read_to_string(work.join("seen.txt")).unwrap()
        };
        let work = dir.path().join("work");
        std::fs::create_dir(&work).unwrap();
        let mut run = command(&script, &input, &work).unwrap();
        run.command.env("SKWIR_TEST_TOLD", "what the caller says");
        let converter = seen(run.command, &work);
        let work = dir.path().join("plugin work");
        std::fs::create_dir(&work).unwrap();
        let plugin = seen(plugin(&script, &folder, &work, false).unwrap(), &work);
        for seen in [&converter, &plugin] {
            assert!(!seen.contains("SKWIR_TEST_TOKEN"), "{seen}");
            assert!(seen.lines().any(|line| line == "LC_TIME=C.UTF-8"), "{seen}");
            assert!(seen.lines().any(|line| line.starts_with("PATH=")), "{seen}");
        }
        assert!(
            converter
                .lines()
                .any(|line| line == "SKWIR_TEST_TOLD=what the caller says"),
            "what its caller sets reaches it: {converter}"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_isolated_program_sees_the_input_and_writes_only_its_folder() {
        if !available() {
            eprintln!("bubblewrap cannot isolate here");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("a photo’s [name].txt");
        std::fs::write(&input, "inside").unwrap();
        // A program kept outside the system's folders, as a test's is.
        let script = dir.path().join("copy");
        std::fs::write(
            &script,
            "#!/bin/sh\nread line < \"$1\"\necho \"$line\" > /work/out\necho escaped > \"$2\" 2>/dev/null\nexit 0\n",
        )
        .unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let work = tempfile::tempdir().unwrap();
        let mut run = command(&script, &input, work.path()).unwrap();
        assert_eq!(run.input, Path::new("/input/document.txt"));
        assert_eq!(run.work, Path::new("/work"));
        run.command.arg(&run.input).arg(dir.path().join("escaped"));
        crate::process::run(
            &mut run.command,
            &skwir_core::CancelToken::new(),
            std::time::Duration::from_secs(10),
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(work.path().join("out")).unwrap(),
            "inside\n"
        );
        assert!(
            !dir.path().join("escaped").exists(),
            "nothing is written outside its folder"
        );
    }

    /// What the input names beside it (a glTF's buffer) is read where the
    /// program reads the input, at the same path from it.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_beside_the_input_is_read_beside_it() {
        if !available() {
            eprintln!("bubblewrap cannot isolate here");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("model.gltf");
        std::fs::write(&input, "{}").unwrap();
        std::fs::create_dir(dir.path().join("data")).unwrap();
        std::fs::write(dir.path().join("data/it's a box.bin"), "buffer").unwrap();
        let script = dir.path().join("read");
        std::fs::write(
            &script,
            "#!/bin/sh\ncat \"$(dirname \"$1\")/data/it's a box.bin\" > /work/out\n",
        )
        .unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let work = tempfile::tempdir().unwrap();
        let beside = [(
            dir.path().join("data/it's a box.bin"),
            PathBuf::from("data/it's a box.bin"),
        )];
        let mut run = untrusted_beside(
            &script,
            &input,
            &beside,
            work.path(),
            Otherwise::Refuse,
            &[],
        )
        .unwrap();
        run.command.arg(&run.input);
        crate::process::run(
            &mut run.command,
            &skwir_core::CancelToken::new(),
            std::time::Duration::from_secs(10),
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(work.path().join("out")).unwrap(),
            "buffer"
        );
    }
}
