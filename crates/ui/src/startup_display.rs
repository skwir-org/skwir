//! The display server a Linux start connects to (issue #75).
//!
//! gpui connects to the display the environment names when the window system
//! starts, and panics when that display cannot be reached. A stale
//! `WAYLAND_DISPLAY` left in a session's environment (the socket went away
//! with the compositor that made it) must not take Skwir down: when the
//! Wayland socket cannot be reached, Skwir connects to X11 instead where
//! `DISPLAY` names a reachable X server, and otherwise ends with an error the
//! desktop portal reads (so it can try its next back end) rather than a
//! panic.

use std::ffi::OsString;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

/// How long a TCP X display is given to accept a connection.
const TCP_PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// The display server the window system starts on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Start {
    /// The environment as it is: Wayland, X11 or none.
    Environment,
    /// The wayland display cannot be reached: connect to this X11 display.
    X11 { display: OsString, reason: String },
}

/// The display variables a start reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Displays {
    /// `WAYLAND_DISPLAY`: a socket name relative to [`Displays::xdg_runtime_dir`], or an
    /// absolute path.
    pub wayland: Option<OsString>,
    /// `WAYLAND_SOCKET` is set and not empty: the process inherited a connection.
    pub wayland_socket: bool,
    /// `XDG_RUNTIME_DIR`: the directory Wayland sockets live in.
    pub xdg_runtime_dir: Option<OsString>,
    /// `DISPLAY`: the X11 display name.
    pub x11: Option<OsString>,
}

impl Displays {
    /// Reads the display variables from this process's environment.
    fn from_environment() -> Self {
        let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
        Self {
            wayland: set("WAYLAND_DISPLAY"),
            wayland_socket: set("WAYLAND_SOCKET").is_some(),
            xdg_runtime_dir: set("XDG_RUNTIME_DIR"),
            x11: set("DISPLAY"),
        }
    }
}

/// Decides which display server this start connects to, probing only the
/// display servers the environment names.
///
/// `probe_wayland` and `probe_x11` say whether their display server accepts a
/// connection, or why it does not.
pub(crate) fn decide<W, X>(
    displays: &Displays,
    probe_wayland: W,
    probe_x11: X,
) -> Result<Start, String>
where
    W: FnOnce(&Displays) -> Result<(), String>,
    X: FnOnce(&Displays) -> Result<(), String>,
{
    let wayland_named = displays
        .wayland
        .as_deref()
        .is_some_and(|value| !value.is_empty());
    let x11_named = displays
        .x11
        .as_deref()
        .is_some_and(|value| !value.is_empty());

    if wayland_named {
        // An inherited connection needs no socket to connect to.
        let wayland = if displays.wayland_socket {
            Ok(())
        } else {
            probe_wayland(displays)
        };
        let Err(reason) = wayland else {
            return Ok(Start::Environment);
        };
        if x11_named && probe_x11(displays).is_ok() {
            return Ok(Start::X11 {
                display: displays.x11.clone().unwrap_or_default(),
                reason,
            });
        }
        if x11_named {
            let x11 = displays
                .x11
                .as_deref()
                .unwrap_or_default()
                .to_string_lossy();
            return Err(format!(
                "cannot reach the Wayland display ({reason}) or the X11 display {x11:?}"
            ));
        }
        return Err(format!("cannot reach the Wayland display ({reason})"));
    }

    if x11_named
        && !displays.wayland_socket
        && let Err(reason) = probe_x11(displays)
    {
        return Err(format!("cannot reach the X11 display ({reason})"));
    }

    Ok(Start::Environment)
}

/// Decides which display server this start connects to, reading this process's
/// environment and probing the display servers it names.
///
/// [`Start::Environment`] keeps the environment as it is: where it names no
/// display server, gpui starts headless as before.
pub(crate) fn at_start() -> Result<Start, String> {
    decide(&Displays::from_environment(), probe_wayland, probe_x11)
}

/// The path of the socket `WAYLAND_DISPLAY` names, as libwayland resolves it.
fn wayland_socket_path(displays: &Displays) -> Option<PathBuf> {
    let wayland = displays
        .wayland
        .as_deref()
        .filter(|value| !value.is_empty())?;
    let path = PathBuf::from(wayland);
    if path.is_absolute() {
        return Some(path);
    }
    let runtime = displays
        .xdg_runtime_dir
        .as_deref()
        .filter(|value| !value.is_empty())?;
    Some(PathBuf::from(runtime).join(path))
}

/// Whether the Wayland socket can be connected to.
fn probe_wayland(displays: &Displays) -> Result<(), String> {
    if displays.wayland_socket {
        return Ok(());
    }
    let socket = wayland_socket_path(displays).ok_or_else(|| {
        "WAYLAND_DISPLAY is not absolute and XDG_RUNTIME_DIR is not set".to_owned()
    })?;
    UnixStream::connect(&socket)
        .map(drop)
        .map_err(|error| format!("{}: {error}", socket.display()))
}

/// Where an X11 display listens: an X server's socket or a TCP address.
#[derive(Clone, Debug, PartialEq, Eq)]
enum X11Target {
    /// An X server on this machine, by its socket path.
    Local(PathBuf),
    /// An X server reached over TCP, by its address.
    Tcp(SocketAddr),
}

/// Reads an X11 display name (`:0`, `:0.0`, `unix:1`, `host:10.0`, and the
/// `unix/` and `tcp/` protocol prefixes) as Xlib does.
fn x11_target(display: &str) -> Option<X11Target> {
    let (protocol, rest) = match display.split_once('/') {
        Some((protocol, rest)) => (Some(protocol), rest),
        None => (None, display),
    };
    let (host, number) = rest.rsplit_once(':')?;
    let number: u32 = number.split('.').next()?.parse().ok()?;
    let unix = protocol.is_none_or(|protocol| protocol.eq_ignore_ascii_case("unix"));
    let local = host.is_empty() || host.eq_ignore_ascii_case("unix");
    if protocol.is_some_and(|protocol| protocol.eq_ignore_ascii_case("tcp")) {
        let port = u16::try_from(6000 + number).ok()?;
        return (host, port)
            .to_socket_addrs()
            .ok()?
            .next()
            .map(X11Target::Tcp);
    }
    if unix && local {
        return Some(X11Target::Local(PathBuf::from(format!(
            "/tmp/.X11-unix/X{number}"
        ))));
    }
    // A host name (`host:10.0`, `localhost:10.0`): X's TCP port.
    let port = u16::try_from(6000 + number).ok()?;
    (host, port)
        .to_socket_addrs()
        .ok()?
        .next()
        .map(X11Target::Tcp)
}

/// Whether the X11 display can be connected to.
fn probe_x11(displays: &Displays) -> Result<(), String> {
    let display = displays
        .x11
        .as_deref()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "DISPLAY is not set".to_owned())?;
    let text = display
        .to_str()
        .ok_or_else(|| "DISPLAY is not valid UTF-8".to_owned())?;
    let target =
        x11_target(text).ok_or_else(|| format!("DISPLAY {text:?} is not a valid display name"))?;
    match target {
        X11Target::Local(socket) => UnixStream::connect(&socket)
            .map(drop)
            .map_err(|error| format!("{}: {error}", socket.display())),
        X11Target::Tcp(address) => TcpStream::connect_timeout(&address, TCP_PROBE_TIMEOUT)
            .map(drop)
            .map_err(|error| format!("{address}: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn displays(wayland: Option<&str>, x11: Option<&str>) -> Displays {
        Displays {
            wayland: wayland.map(OsString::from),
            wayland_socket: false,
            xdg_runtime_dir: Some(OsString::from("/run/user/1000")),
            x11: x11.map(OsString::from),
        }
    }

    fn unreachable(displays: &Displays) -> Result<(), String> {
        let wayland = displays
            .wayland
            .as_deref()
            .unwrap_or_default()
            .to_string_lossy();
        Err(format!("no display at {wayland}"))
    }

    fn reachable(_: &Displays) -> Result<(), String> {
        Ok(())
    }

    #[test]
    fn reachable_wayland_is_kept() {
        let d = displays(Some("wayland-1"), Some(":1"));
        let start = decide(&d, reachable, |_| panic!("X11 is not probed")).unwrap();
        assert_eq!(start, Start::Environment);
    }

    #[test]
    fn unreachable_wayland_falls_back_to_reachable_x11() {
        let d = displays(Some("wayland-0"), Some(":1"));
        let start = decide(&d, unreachable, reachable).unwrap();
        assert_eq!(
            start,
            Start::X11 {
                display: OsString::from(":1"),
                reason: "no display at wayland-0".to_owned(),
            }
        );
    }

    #[test]
    fn unreachable_wayland_without_x11_is_an_error() {
        let d = displays(Some("wayland-0"), None);
        let error = decide(&d, unreachable, reachable).unwrap_err();
        assert!(
            error.contains("cannot reach the Wayland display"),
            "{error}"
        );
        assert!(!error.contains("X11"), "{error}");
    }

    #[test]
    fn unreachable_wayland_and_x11_is_an_error() {
        let d = displays(Some("wayland-0"), Some(":1"));
        let error = decide(&d, unreachable, |_| Err("no X server".to_owned())).unwrap_err();
        assert!(error.contains("Wayland display"), "{error}");
        assert!(error.contains("X11 display"), "{error}");
        assert!(error.contains(":1"), "{error}");
    }

    #[test]
    fn inherited_wayland_socket_is_kept() {
        let mut d = displays(Some("wayland-0"), None);
        d.wayland_socket = true;
        let start = decide(
            &d,
            |_| panic!("the inherited socket needs no probe"),
            reachable,
        )
        .unwrap();
        assert_eq!(start, Start::Environment);
    }

    #[test]
    fn reachable_x11_without_wayland_is_kept() {
        let d = displays(None, Some(":1"));
        let start = decide(&d, reachable, reachable).unwrap();
        assert_eq!(start, Start::Environment);
    }

    #[test]
    fn unreachable_x11_without_wayland_is_an_error() {
        let d = displays(None, Some(":1"));
        let error = decide(&d, reachable, |_| Err("no X server".to_owned())).unwrap_err();
        assert!(error.contains("cannot reach the X11 display"), "{error}");
    }

    #[test]
    fn no_display_starts_as_before() {
        let d = displays(None, None);
        let start = decide(&d, reachable, reachable).unwrap();
        assert_eq!(start, Start::Environment);
    }

    #[test]
    fn wayland_socket_paths_resolve_as_libwayland_does() {
        let mut d = displays(Some("wayland-1"), None);
        assert_eq!(
            wayland_socket_path(&d),
            Some(PathBuf::from("/run/user/1000/wayland-1"))
        );
        d.wayland = Some(OsString::from("/tmp/wayland-9"));
        assert_eq!(
            wayland_socket_path(&d),
            Some(PathBuf::from("/tmp/wayland-9"))
        );
        d.wayland = Some(OsString::from("wayland-1"));
        d.xdg_runtime_dir = None;
        assert_eq!(wayland_socket_path(&d), None);
    }

    #[test]
    fn x11_names_resolve_to_sockets_and_addresses() {
        assert_eq!(
            x11_target(":0"),
            Some(X11Target::Local(PathBuf::from("/tmp/.X11-unix/X0")))
        );
        assert_eq!(
            x11_target(":1.0"),
            Some(X11Target::Local(PathBuf::from("/tmp/.X11-unix/X1")))
        );
        assert_eq!(
            x11_target("unix:2"),
            Some(X11Target::Local(PathBuf::from("/tmp/.X11-unix/X2")))
        );
        assert_eq!(
            x11_target("unix/:3"),
            Some(X11Target::Local(PathBuf::from("/tmp/.X11-unix/X3")))
        );
        match x11_target("localhost:10.0") {
            Some(X11Target::Tcp(address)) => {
                assert_eq!(address.port(), 6010);
                assert!(address.ip().is_loopback(), "{address}");
            }
            other => panic!("unexpected target {other:?}"),
        }
        assert_eq!(x11_target("not a display"), None);
        assert_eq!(x11_target(":abc"), None);
    }

    #[test]
    fn probe_wayland_connects_to_a_listening_socket() {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("skwir-startup-display-test-{pid}"));
        std::fs::create_dir_all(&dir).unwrap();
        let socket = dir.join("wayland-test");
        let _ = std::fs::remove_file(&socket);
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let d = Displays {
            wayland: Some(OsString::from("wayland-test")),
            wayland_socket: false,
            xdg_runtime_dir: Some(dir.as_os_str().to_owned()),
            x11: None,
        };
        assert_eq!(probe_wayland(&d), Ok(()));
        drop(listener);
        std::fs::remove_file(&socket).unwrap();
        assert!(probe_wayland(&d).is_err(), "a missing socket fails");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
