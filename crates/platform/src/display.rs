//! Which display a window opens on (Linux): the one the environment names
//! where it answers, or the one it should have named (#75).
//!
//! Started by the session bus (`--portal`, `--file-manager`), skwir gets
//! the environment of the user's service manager, which may still name the
//! display of an earlier session: `WAYLAND_DISPLAY=wayland-0`, the
//! compositor on `wayland-1`. gpui takes what it is named and panics where
//! nothing answers there. [`find`] looks first, and never guesses between
//! two: the display named, else the one Wayland compositor that answers in
//! the user's runtime folder, else the X server named.
//!
//! Skwir's own environment is left as it is: threads run by then. What it
//! starts is given the display found in place of the one named ([`given`],
//! which `process::command` asks): an application opened from the window
//! opens beside it.

use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs as _};
use std::os::linux::net::SocketAddrExt as _;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

/// The display to open windows on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Display {
    /// What the environment names, to be taken from there.
    AsNamed,
    /// This Wayland socket, which the environment does not name.
    Wayland(OsString),
    /// The X server the environment names, its Wayland one gone.
    X11,
    /// None answers.
    None,
}

/// What the environment says of displays.
struct Named {
    /// `WAYLAND_DISPLAY`.
    wayland: Option<OsString>,
    /// Whether a connection was handed over (`WAYLAND_SOCKET`).
    handed: bool,
    /// `DISPLAY`.
    x11: Option<OsString>,
    /// The runtime folder, where compositors listen.
    runtime: Option<PathBuf>,
    /// Whether the user's session started this program for itself (the
    /// bus, a timer), rather than the user from a shell ([`find`]).
    by_session: bool,
}

impl Named {
    fn here(by_session: bool) -> Named {
        let set = |name| std::env::var_os(name).filter(|value| !value.is_empty());
        Named {
            wayland: set("WAYLAND_DISPLAY"),
            handed: set("WAYLAND_SOCKET").is_some(),
            x11: set("DISPLAY"),
            runtime: skwir_core::xdg::runtime_dir(),
            by_session,
        }
    }
}

/// The display this program's windows are on, once [`find`] found it.
static FOUND: OnceLock<Display> = OnceLock::new();

/// The display to open windows on, said in the log where it is not the one
/// named, and kept for what skwir starts ([`given`]). Asks each display by
/// connecting to it, as gpui does next: call it once, just before.
///
/// `by_session`: the session bus started this program, whose environment
/// may name no Wayland display because the service manager was never told
/// of the compositor. The one that answers is then the desktop the request
/// came from. A program the user starts naming no Wayland display is left
/// without one: from a shell over SSH, or a console, the window would open
/// on a screen they may not be at.
#[must_use]
pub fn find(by_session: bool) -> Display {
    let named = Named::here(by_session);
    let found = named.find();
    let _ = FOUND.set(found.clone());
    let gone = named.wayland.as_deref().unwrap_or_default();
    match &found {
        Display::AsNamed => {}
        Display::Wayland(socket) => tracing::warn!(
            named = %gone.display(),
            found = %socket.display(),
            "no compositor answers at WAYLAND_DISPLAY: opening on the one that does"
        ),
        Display::X11 => tracing::warn!(
            named = %gone.display(),
            "no compositor answers at WAYLAND_DISPLAY: opening on the X server"
        ),
        Display::None => tracing::error!(
            wayland = %gone.display(),
            x11 = %named.x11.as_deref().unwrap_or_default().display(),
            "no display answers"
        ),
    }
    found
}

/// The display that answers for a program of the session's own that opens
/// no window (`skwir index`, which a timer starts): as [`find`], neither
/// said nor kept.
pub(crate) fn of_session() -> Display {
    Named::here(true).find()
}

/// What a program skwir starts is given in place of what skwir was: the
/// Wayland display found, or none where the windows are on the X server.
/// Nothing where they are on the display named, or none was looked for.
pub(crate) fn given() -> Option<(&'static str, Option<OsString>)> {
    match FOUND.get()? {
        Display::AsNamed | Display::None => None,
        Display::Wayland(display) => Some(("WAYLAND_DISPLAY", Some(display.clone()))),
        Display::X11 => Some(("WAYLAND_DISPLAY", None)),
    }
}

/// Whether skwir's windows are on a Wayland display: the one found, or
/// until one is looked for, whether the environment names one.
pub(crate) fn is_wayland() -> bool {
    match FOUND.get() {
        Some(Display::Wayland(_)) => true,
        Some(Display::X11) => false,
        Some(Display::AsNamed | Display::None) | None => {
            std::env::var_os("WAYLAND_DISPLAY").is_some_and(|display| !display.is_empty())
        }
    }
}

impl Named {
    fn find(&self) -> Display {
        if self.handed {
            return Display::AsNamed;
        }
        if let Some(wayland) = &self.wayland
            && self.socket(wayland).is_some_and(|at| answers(&at))
        {
            return Display::AsNamed;
        }
        // The X server is asked only where its answer counts: one on
        // another machine may take a while.
        let x11 = || self.x11.as_deref().is_some_and(x_answers);
        let compositor = || self.only_compositor().map(Display::Wayland);
        if self.wayland.is_some() {
            return compositor()
                .or_else(|| x11().then_some(Display::X11))
                .unwrap_or(Display::None);
        }
        if x11() {
            return Display::AsNamed;
        }
        let found = self.by_session.then(compositor).flatten();
        found.unwrap_or(Display::None)
    }

    /// Where `display` listens: a path of its own, or a name in the runtime
    /// folder.
    fn socket(&self, display: &OsStr) -> Option<PathBuf> {
        if Path::new(display).is_absolute() {
            return Some(PathBuf::from(display));
        }
        Some(self.runtime.as_ref()?.join(display))
    }

    /// The one compositor that answers in the runtime folder, by the name
    /// libwayland gives its sockets (`wayland-0`, `wayland-1`…). `None` where
    /// several do (a compositor nested in another): which one the user looks
    /// at cannot be told.
    fn only_compositor(&self) -> Option<OsString> {
        let mut found = None;
        for entry in std::fs::read_dir(self.runtime.as_ref()?).ok()?.flatten() {
            let name = entry.file_name();
            let numbered = name
                .to_str()
                .and_then(|name| name.strip_prefix("wayland-"))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
            if numbered && answers(&entry.path()) && found.replace(name).is_some() {
                return None;
            }
        }
        found
    }
}

/// Whether something listens at `socket`. Only what says that nothing does
/// (no such file, a file nobody listens at) is a no: anything else is left
/// to who connects, whose error says more.
fn answers(socket: &Path) -> bool {
    listens(UnixStream::connect(socket))
}

fn listens(connected: std::io::Result<UnixStream>) -> bool {
    match connected {
        Ok(_) => true,
        Err(error) => !matches!(
            error.kind(),
            ErrorKind::NotFound | ErrorKind::ConnectionRefused | ErrorKind::NotADirectory
        ),
    }
}

/// How long an X server on another machine is given to answer.
const REMOTE_WAIT: Duration = Duration::from_secs(5);

/// Whether the X server `display` names answers: one of this machine
/// (`:0`, `unix:0`, `unix/:0`) at its socket, by its path or its abstract
/// name, then for `:0` over TCP; one named with a host (another machine's,
/// or ssh's here: `localhost:10.0`) over TCP, as libxcb connects to it.
fn x_answers(display: &OsStr) -> bool {
    let named = display.to_str().filter(|name| !name.starts_with('/'));
    let Some((host, rest)) = named.and_then(|name| name.rsplit_once(':')) else {
        // A socket's own path, or no display's name: X's to judge.
        return true;
    };
    let Ok(number) = rest.split('.').next().unwrap_or_default().parse::<u32>() else {
        return true;
    };
    let (protocol, host) = match host.rsplit_once('/') {
        Some((protocol, host)) => (Some(protocol), host),
        None => (None, host),
    };
    if !protocol.map_or(host.is_empty() || host == "unix", |by| by == "unix") {
        // A protocol with no host is this machine's socket, which X opens
        // by none but its own.
        return !host.is_empty() && x_answers_at(host, number);
    }
    let path = format!("/tmp/.X11-unix/X{number}");
    answers(Path::new(&path))
        || SocketAddr::from_abstract_name(&path)
            .is_ok_and(|address| listens(UnixStream::connect_addr(&address)))
        || (protocol.is_none() && host.is_empty() && x_answers_at("localhost", number))
}

/// Whether the X server `number` of `host` takes a connection: an ssh's
/// that ended refuses it, and gpui would panic on it.
fn x_answers_at(host: &str, number: u32) -> bool {
    let Some(port) = number.checked_add(6000).and_then(|p| u16::try_from(p).ok()) else {
        return false;
    };
    // An IPv6 address may stand in brackets.
    let host = (host.strip_prefix('[').and_then(|h| h.strip_suffix(']'))).unwrap_or(host);
    (host, port).to_socket_addrs().is_ok_and(|mut addresses| {
        addresses.any(|at| TcpStream::connect_timeout(&at, REMOTE_WAIT).is_ok())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::os::unix::net::UnixListener;

    /// A runtime folder, short enough for a socket's path.
    fn runtime() -> tempfile::TempDir {
        tempfile::Builder::new().prefix("disp").tempdir().unwrap()
    }

    fn named(runtime: &Path, wayland: Option<&str>, x11: Option<&str>) -> Named {
        Named {
            wayland: wayland.map(OsString::from),
            handed: false,
            x11: x11.map(OsString::from),
            runtime: Some(runtime.to_path_buf()),
            by_session: false,
        }
    }

    /// An X server reached over TCP, and its display's name.
    fn over_tcp() -> (TcpListener, String) {
        // Its own numbers: another test, let go of one, gives it to none.
        let first = 100 + u16::try_from(std::process::id() % 20_000).unwrap();
        (first..first + 900)
            .find_map(|number| {
                let server = TcpListener::bind(("127.0.0.1", 6000 + number)).ok()?;
                Some((server, format!("127.0.0.1:{number}.0")))
            })
            .expect("a free port")
    }

    /// A socket nobody listens at any more, as a compositor that crashed
    /// leaves it.
    fn left_behind(at: &Path) {
        drop(UnixListener::bind(at).unwrap());
        assert!(at.exists());
    }

    #[test]
    fn the_display_named_is_taken_where_it_answers() {
        let folder = runtime();
        let _one = UnixListener::bind(folder.path().join("wayland-0")).unwrap();
        let _two = UnixListener::bind(folder.path().join("wayland-1")).unwrap();
        let by_name = named(folder.path(), Some("wayland-0"), None);
        assert_eq!(by_name.find(), Display::AsNamed);
        let path = folder.path().join("wayland-1");
        let by_path = named(Path::new("/nowhere"), path.to_str(), None);
        assert_eq!(by_path.find(), Display::AsNamed);
    }

    #[test]
    fn a_display_of_an_earlier_session_gives_way_to_the_one_that_answers() {
        let folder = runtime();
        let _live = UnixListener::bind(folder.path().join("wayland-1")).unwrap();
        std::fs::write(folder.path().join("wayland-1.lock"), "").unwrap();
        let _other = UnixListener::bind(folder.path().join("wayland-1-bar")).unwrap();
        let gone = named(folder.path(), Some("wayland-0"), Some(":4000000"));
        assert_eq!(gone.find(), Display::Wayland("wayland-1".into()));
        left_behind(&folder.path().join("wayland-0"));
        assert_eq!(gone.find(), Display::Wayland("wayland-1".into()));
    }

    #[test]
    fn two_compositors_are_not_chosen_between() {
        let folder = runtime();
        let _one = UnixListener::bind(folder.path().join("wayland-1")).unwrap();
        let _two = UnixListener::bind(folder.path().join("wayland-2")).unwrap();
        let (_server, remote) = over_tcp();
        let gone = named(folder.path(), Some("wayland-0"), Some(&remote));
        assert_eq!(gone.find(), Display::X11);
        let alone = named(folder.path(), Some("wayland-0"), None);
        assert_eq!(alone.find(), Display::None);
    }

    #[test]
    fn no_display_is_said_rather_than_opened() {
        let folder = runtime();
        let none = named(folder.path(), None, None);
        assert_eq!(none.find(), Display::None);
        let gone = named(folder.path(), Some("wayland-0"), Some(":4000000"));
        assert_eq!(gone.find(), Display::None);
        let x_gone = named(folder.path(), None, Some("unix:4000000.0"));
        assert_eq!(x_gone.find(), Display::None);
        let handed = Named {
            handed: true,
            ..named(folder.path(), None, None)
        };
        assert_eq!(handed.find(), Display::AsNamed);
    }

    /// ssh's X server, gone with its connection, or another machine's.
    #[test]
    fn an_x_server_over_tcp_is_asked_too() {
        let folder = runtime();
        let (server, remote) = over_tcp();
        let of = |name: &str| named(folder.path(), None, Some(name)).find();
        assert_eq!(of(&remote), Display::AsNamed);
        assert_eq!(of(&format!("tcp/{remote}")), Display::AsNamed);
        let number = remote.rsplit_once(':').unwrap().1;
        assert_eq!(of(&format!(":{number}")), Display::AsNamed, "no socket");
        assert_eq!(of(&format!("tcp/:{number}")), Display::None, "no host");
        drop(server);
        assert_eq!(of(&format!(":{number}")), Display::None);
        assert_eq!(of(&remote), Display::None);
        assert_eq!(of("127.0.0.1:4000000"), Display::None, "no such port");
        assert_eq!(of("unix/:4000000"), Display::None, "this machine's");
        let _live = UnixListener::bind(folder.path().join("wayland-1")).unwrap();
        let stale = named(folder.path(), Some("wayland-0"), Some(&remote));
        assert_eq!(stale.find(), Display::Wayland("wayland-1".into()));
    }

    /// An IPv6 address, in brackets or not.
    #[test]
    fn an_x_server_at_an_ipv6_address_is_asked() {
        let folder = runtime();
        let of = |name: &str| named(folder.path(), None, Some(name)).find();
        let first = 100 + u16::try_from(std::process::id() % 20_000).unwrap();
        let bound = (first..first + 900).find_map(|number| {
            let server = TcpListener::bind(("::1", 6000 + number)).ok()?;
            Some((server, number))
        });
        let Some((_server, number)) = bound else {
            return eprintln!("skipped: this machine has no IPv6");
        };
        assert_eq!(of(&format!("[::1]:{number}.0")), Display::AsNamed);
        assert_eq!(of(&format!("::1:{number}")), Display::AsNamed);
    }

    /// Neither variable set, or an X server gone: the one compositor that
    /// answers is taken for the session's own start alone, never for a
    /// shell's (over SSH, a console), nor before an X server that answers.
    #[test]
    fn a_session_that_names_no_display_gets_the_one_that_answers() {
        let folder = runtime();
        let of = |x11: Option<&str>, by_session| Named {
            by_session,
            ..named(folder.path(), None, x11)
        };
        assert_eq!(of(None, true).find(), Display::None, "none runs");
        let _live = UnixListener::bind(folder.path().join("wayland-1")).unwrap();
        let live = Display::Wayland("wayland-1".into());
        assert_eq!(of(None, true).find(), live);
        assert_eq!(of(Some(":4000000"), true).find(), live);
        assert_eq!(of(None, false).find(), Display::None, "a shell's");
        assert_eq!(of(Some(":4000000"), false).find(), Display::None);
        let (_server, remote) = over_tcp();
        let forwarded = of(Some(&remote), true);
        assert_eq!(forwarded.find(), Display::AsNamed, "an X server first");
        let _other = UnixListener::bind(folder.path().join("wayland-2")).unwrap();
        assert_eq!(of(None, true).find(), Display::None, "never a guess");
    }

    /// What a program started says it was given of `WAYLAND_DISPLAY`, once
    /// `found` was found, skwir's own naming one gone. nextest runs each
    /// test in a process of its own, so each finds once.
    #[allow(
        unsafe_code,
        reason = "nextest runs each test in a process of its own, and this one sets its variable before it starts a program"
    )]
    fn child_once_found(found: Display) -> String {
        // SAFETY: see the allowance: nothing else reads the environment.
        unsafe { std::env::set_var("WAYLAND_DISPLAY", "wayland-gone") };
        FOUND.set(found).unwrap();
        let out = crate::process::command("sh")
            .args(["-c", "echo \"${WAYLAND_DISPLAY-unset}\""])
            .output()
            .unwrap();
        let own = std::env::var("WAYLAND_DISPLAY");
        assert_eq!(own.as_deref(), Ok("wayland-gone"), "skwir's own is kept");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    #[test]
    fn what_skwir_starts_is_given_the_compositor_found() {
        let given = child_once_found(Display::Wayland("wayland-7".into()));
        assert_eq!(given, "wayland-7");
        assert!(is_wayland());
    }

    #[test]
    fn what_skwir_starts_beside_an_x_window_is_given_no_wayland_display() {
        assert_eq!(child_once_found(Display::X11), "unset");
        assert!(!is_wayland());
    }

    #[test]
    fn what_skwir_starts_is_given_the_display_named_where_it_answers() {
        assert_eq!(child_once_found(Display::AsNamed), "wayland-gone");
        assert!(is_wayland());
    }
}
