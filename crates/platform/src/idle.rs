//! Whether the user is away from the session, for what runs without a
//! window (`skwir index`, ADR-089, 4): the display's own idle notice,
//! which needs no window of Skwir's, else what the system says.
//!
//! - **Wayland:** the compositor's idle notification
//!   (`ext-idle-notify-v1`: Hyprland, sway, KDE's, niri…), asked for
//!   the delay given. An idle inhibitor (a film playing, a presentation)
//!   holds it off, as it holds off the screen's blanking.
//! - **X11:** the screen saver extension's time since the last input,
//!   never under a Wayland session, whose X server (Xwayland) hears only
//!   its own clients' input.
//! - **Linux otherwise:** logind's idle hint of the user's graphical
//!   session, where the desktop has set it in this session (GNOME's), at
//!   the desktop's own delay. A desktop that never sets it (Hyprland, sway)
//!   says nothing there: a hint that never moved is no signal.
//! - **macOS:** the time since the session's last input event
//!   (`CGEventSourceSecondsSinceLastEventType`, the combined session state).
//! - **Windows:** the session's last input (`GetLastInputInfo`).
//!
//! The display is the one the environment names (`WAYLAND_DISPLAY`,
//! `DISPLAY`), or the one compositor that answers where that one is gone
//! (`display::of_session`, #75). A program its service manager runs gets them from it:
//! systemd hands every unit its user manager's environment, into which
//! the compositor imports them at its start (Hyprland itself, sway's and
//! GNOME's and KDE's session files: `import-environment`,
//! `dbus-update-activation-environment --systemd`); launchd's agents and a
//! Task Scheduler task with the user's interactive token run in the user's
//! session. A session whose manager holds none of them has no signal here.

use std::time::Duration;

#[cfg(target_os = "linux")]
use crate::display::Display;

/// What says the user is away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The Wayland compositor's idle notification.
    Compositor,
    /// X11's screen saver extension.
    ScreenSaver,
    /// logind's idle hint, which the desktop sets.
    Logind,
    /// The system's time since the last input (macOS, Windows).
    System,
}

/// The session's idle signal, watched: whether the user has been away for
/// the delay asked ([`Away::watch`]).
pub struct Away {
    how: How,
    /// How long without input counts as away.
    after: Duration,
}

enum How {
    #[cfg(target_os = "linux")]
    Wayland(wayland::Notice),
    /// Boxed: its connection is large, the others small.
    #[cfg(target_os = "linux")]
    X11(Box<x11::Saver>),
    #[cfg(target_os = "linux")]
    Logind(logind::Hint),
    #[cfg(any(target_os = "macos", windows))]
    System,
}

impl Away {
    /// The session's idle signal, `after` without input counting as away
    /// (logind's hint keeps the desktop's own delay): the first of
    /// [`Source`]'s that answers here, `None` where none does. Asks the
    /// display or the system bus: on the thread that waits.
    pub fn watch(after: Duration) -> Option<Away> {
        #[cfg(target_os = "linux")]
        {
            let found = crate::display::of_session();
            let compositor = match &found {
                Display::Wayland(display) => Some(display.as_os_str()),
                _ => None,
            };
            let wayland = match found {
                Display::Wayland(_) => true,
                Display::AsNamed => {
                    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|d| !d.is_empty())
                        || std::env::var_os("WAYLAND_SOCKET").is_some()
                }
                Display::X11 | Display::None => false,
            };
            let x11 = std::env::var_os("DISPLAY").is_some_and(|d| !d.is_empty());
            let session = std::env::var("XDG_SESSION_TYPE").ok();
            for kind in tried(wayland, x11, session.as_deref()) {
                let how = match kind {
                    Source::Compositor => {
                        wayland::Notice::open(compositor, after).map(How::Wayland)
                    }
                    Source::ScreenSaver => {
                        x11::Saver::open().map(|saver| How::X11(Box::new(saver)))
                    }
                    Source::Logind => logind::Hint::open().map(How::Logind),
                    Source::System => continue,
                };
                match how {
                    Ok(how) => return Some(Away { how, after }),
                    Err(error) => tracing::debug!(?kind, %error, "no idle signal there"),
                }
            }
            None
        }
        #[cfg(any(target_os = "macos", windows))]
        {
            system_idle()?;
            Some(Away {
                how: How::System,
                after,
            })
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            let _ = after;
            None
        }
    }

    /// What answers.
    pub fn source(&self) -> Source {
        match self.how {
            #[cfg(target_os = "linux")]
            How::Wayland(_) => Source::Compositor,
            #[cfg(target_os = "linux")]
            How::X11(_) => Source::ScreenSaver,
            #[cfg(target_os = "linux")]
            How::Logind(_) => Source::Logind,
            #[cfg(any(target_os = "macos", windows))]
            How::System => Source::System,
        }
    }

    /// Whether the user has been away for the delay asked, now; `None`
    /// where the signal went (the compositor or the X server ended: the
    /// session is over). Never waits for the user: what the display sent
    /// is read as far as it is there.
    pub fn is_away(&mut self) -> Option<bool> {
        let after = self.after;
        match &mut self.how {
            #[cfg(target_os = "linux")]
            How::Wayland(notice) => notice.idle(),
            #[cfg(target_os = "linux")]
            How::X11(saver) => saver.since_input().map(|since| since >= after),
            #[cfg(target_os = "linux")]
            How::Logind(hint) => {
                let _ = after;
                hint.idle()
            }
            #[cfg(any(target_os = "macos", windows))]
            How::System => system_idle().map(|since| since >= after),
        }
    }
}

/// The sources tried, in order, from what the environment names: the
/// compositor's where a Wayland display is named; the X server's where one
/// is named and the session is not Wayland's (Xwayland hears only its own
/// clients); logind's last.
#[cfg(any(target_os = "linux", test))]
fn tried(wayland: bool, x11: bool, session: Option<&str>) -> Vec<Source> {
    let mut tried = Vec::with_capacity(3);
    if wayland {
        tried.push(Source::Compositor);
    }
    if x11 && !wayland && session != Some("wayland") {
        tried.push(Source::ScreenSaver);
    }
    tried.push(Source::Logind);
    tried
}

/// The time since the session's last input, as the system tells it.
#[cfg(target_os = "macos")]
fn system_idle() -> Option<Duration> {
    use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};
    // kCGAnyInputEventType: `~0`.
    let seconds = CGEventSource::seconds_since_last_event_type(
        CGEventSourceStateID::CombinedSessionState,
        CGEventType(u32::MAX),
    );
    Duration::try_from_secs_f64(seconds).ok()
}

/// The time since the session's last input, as the system tells it: its
/// tick count less the last input's, both of `GetTickCount`'s clock, which
/// wraps every 49.7 days (hence the wrapping difference).
#[cfg(windows)]
#[allow(unsafe_code)]
fn system_idle() -> Option<Duration> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut last = LASTINPUTINFO {
        cbSize: u32::try_from(std::mem::size_of::<LASTINPUTINFO>()).ok()?,
        dwTime: 0,
    };
    // SAFETY: `last` is a LASTINPUTINFO of ours with its size set, as the
    // call asks, written only for the call's length; GetTickCount takes
    // nothing.
    let (read, now) = unsafe { (GetLastInputInfo(&raw mut last), GetTickCount()) };
    (read != 0).then(|| Duration::from_millis(u64::from(now.wrapping_sub(last.dwTime))))
}

/// The compositor's idle notification (`ext-idle-notify-v1`).
#[cfg(target_os = "linux")]
mod wayland {
    use std::ffi::OsStr;
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    use wayland_client::backend::WaylandError;
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::{wl_registry, wl_seat};
    use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};
    use wayland_protocols::ext::idle_notify::v1::client::{
        ext_idle_notification_v1, ext_idle_notifier_v1,
    };

    /// What the compositor said last.
    struct State {
        idle: bool,
    }

    /// A notification asked of the compositor, and the queue its events
    /// arrive on.
    pub(super) struct Notice {
        queue: EventQueue<State>,
        state: State,
        // Held: the compositor tells the notification's object, which goes
        // with its proxy.
        _notification: ext_idle_notification_v1::ExtIdleNotificationV1,
    }

    impl Notice {
        /// Ask `display`, or the one the environment names, for a
        /// notification once the seat has had no input for `after`.
        pub(super) fn open(display: Option<&OsStr>, after: Duration) -> anyhow::Result<Notice> {
            let connection = match display {
                Some(display) => {
                    let folder = skwir_core::xdg::runtime_dir();
                    let folder = folder.ok_or_else(|| anyhow::anyhow!("no runtime folder"))?;
                    Connection::from_socket(UnixStream::connect(folder.join(display))?)?
                }
                None => Connection::connect_to_env()?,
            };
            let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
            let handle = queue.handle();
            let notifier: ext_idle_notifier_v1::ExtIdleNotifierV1 =
                globals.bind(&handle, 1..=1, ())?;
            let seat: wl_seat::WlSeat = globals.bind(&handle, 1..=1, ())?;
            let timeout = u32::try_from(after.as_millis()).unwrap_or(u32::MAX);
            let notification = notifier.get_idle_notification(timeout, &seat, &handle, ());
            let mut state = State { idle: false };
            queue.roundtrip(&mut state)?;
            Ok(Notice {
                queue,
                state,
                _notification: notification,
            })
        }

        /// Whether the compositor says the seat is idle, from what it sent
        /// so far; `None` once the connection is lost.
        pub(super) fn idle(&mut self) -> Option<bool> {
            self.queue.dispatch_pending(&mut self.state).ok()?;
            match self.queue.flush() {
                Ok(()) => {}
                Err(WaylandError::Io(error)) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => return None,
            }
            if let Some(guard) = self.queue.prepare_read() {
                match guard.read() {
                    Ok(_) => {}
                    Err(WaylandError::Io(error))
                        if error.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => return None,
                }
            }
            self.queue.dispatch_pending(&mut self.state).ok()?;
            Some(self.state.idle)
        }
    }

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
        fn event(
            _: &mut State,
            _: &wl_registry::WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<State>,
        ) {
        }
    }

    impl Dispatch<ext_idle_notification_v1::ExtIdleNotificationV1, ()> for State {
        fn event(
            state: &mut State,
            _: &ext_idle_notification_v1::ExtIdleNotificationV1,
            event: ext_idle_notification_v1::Event,
            (): &(),
            _: &Connection,
            _: &QueueHandle<State>,
        ) {
            match event {
                ext_idle_notification_v1::Event::Idled => state.idle = true,
                ext_idle_notification_v1::Event::Resumed => state.idle = false,
                _ => {}
            }
        }
    }

    wayland_client::delegate_noop!(State: ignore wl_seat::WlSeat);
    wayland_client::delegate_noop!(State: ext_idle_notifier_v1::ExtIdleNotifierV1);
}

/// X11's screen saver extension.
#[cfg(target_os = "linux")]
mod x11 {
    use std::time::Duration;

    use x11rb::connection::{Connection as _, RequestConnection as _};
    use x11rb::protocol::screensaver::{self, ConnectionExt as _};
    use x11rb::rust_connection::RustConnection;

    pub(super) struct Saver {
        connection: RustConnection,
        root: u32,
    }

    impl Saver {
        /// The X server the environment names, where it has the extension.
        pub(super) fn open() -> anyhow::Result<Saver> {
            let (connection, screen) = x11rb::connect(None)?;
            anyhow::ensure!(
                connection
                    .extension_information(screensaver::X11_EXTENSION_NAME)?
                    .is_some(),
                "the X server has no screen saver extension"
            );
            let root = connection
                .setup()
                .roots
                .get(screen)
                .ok_or_else(|| anyhow::anyhow!("the X server has no screen {screen}"))?
                .root;
            Ok(Saver { connection, root })
        }

        /// The time since the last input the server heard; `None` once it
        /// cannot be asked.
        pub(super) fn since_input(&self) -> Option<Duration> {
            let reply = self
                .connection
                .screensaver_query_info(self.root)
                .ok()?
                .reply()
                .ok()?;
            Some(Duration::from_millis(u64::from(reply.ms_since_user_input)))
        }
    }
}

/// logind's idle hint of the user's graphical session.
#[cfg(target_os = "linux")]
mod logind {
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::OwnedObjectPath;

    pub(super) struct Hint {
        session: Proxy<'static>,
    }

    impl Hint {
        /// The user's graphical session, where its desktop set its hint in
        /// this session: a hint never set (Hyprland, sway) is no signal.
        pub(super) fn open() -> anyhow::Result<Hint> {
            let bus = Connection::system()?;
            let user = Proxy::new(
                &bus,
                "org.freedesktop.login1",
                "/org/freedesktop/login1/user/self",
                "org.freedesktop.login1.User",
            )?;
            let (_, session): (String, OwnedObjectPath) = user.get_property("Display")?;
            anyhow::ensure!(session.as_str() != "/", "no graphical session");
            let session = Proxy::new(
                &bus,
                "org.freedesktop.login1",
                session,
                "org.freedesktop.login1.Session",
            )?;
            let idle: bool = session.get_property("IdleHint")?;
            let since: u64 = session.get_property("IdleSinceHint")?;
            anyhow::ensure!(
                idle || since != 0,
                "the desktop has not set logind's idle hint"
            );
            Ok(Hint { session })
        }

        pub(super) fn idle(&self) -> Option<bool> {
            self.session.get_property("IdleHint").ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compositor_answers_first_and_x_never_under_wayland() {
        use Source::{Compositor, Logind, ScreenSaver};
        assert_eq!(tried(true, true, Some("wayland")), [Compositor, Logind]);
        // Xwayland's DISPLAY beside a compositor whose name is missing.
        assert_eq!(tried(false, true, Some("wayland")), [Logind]);
        assert_eq!(tried(false, true, Some("x11")), [ScreenSaver, Logind]);
        assert_eq!(tried(false, true, None), [ScreenSaver, Logind]);
        // A compositor named beside its Xwayland: X is not asked.
        assert_eq!(tried(true, true, None), [Compositor, Logind]);
        assert_eq!(tried(false, false, None), [Logind]);
    }
}
