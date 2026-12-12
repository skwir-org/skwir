//! What the system says of its network connection (ADR-142): whether it
//! is metered, so what may wait for another connection (a check for a new
//! version) waits.

/// Whether the connection is metered, as the system says it: Linux's
/// desktop portal (`NetworkMonitor.GetMetered`), asked on a connection of
/// its own given up on after a while, as a portal that hangs would hold a
/// call on the shared one for good (`AGENTS.md`, the session bus);
/// Windows' connection cost (`INetworkCostManager`: a fixed or variable
/// plan, over its limit or roaming); macOS's path (`nw_path_monitor`: an
/// expensive interface, a phone's, or Low Data Mode). `None` where
/// nothing says: no portal, no session bus, a cost unknown. May wait:
/// call it on a worker.
pub fn metered() -> Option<bool> {
    imp::metered()
}

#[cfg(target_os = "linux")]
mod imp {
    use std::time::Duration;

    const DESTINATION: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const MONITOR: &str = "org.freedesktop.portal.NetworkMonitor";
    /// How long the portal may take: it answers from memory once started.
    const PATIENCE: Duration = Duration::from_secs(3);

    pub(super) fn metered() -> Option<bool> {
        let bus = zbus::blocking::connection::Builder::session()
            .map(|builder| builder.method_timeout(PATIENCE))
            .and_then(zbus::blocking::connection::Builder::build)
            .inspect_err(|error| tracing::debug!("whether the network is metered: {error}"))
            .ok()?;
        bus.call_method(Some(DESTINATION), PATH, Some(MONITOR), "GetMetered", &())
            .and_then(|reply| reply.body().deserialize::<bool>())
            .inspect_err(|error| tracing::debug!("whether the network is metered: {error}"))
            .ok()
    }
}

#[cfg(windows)]
#[allow(unsafe_code)] // COM's network list manager.
mod imp {
    use ::windows::Win32::Networking::NetworkListManager::{
        INetworkCostManager, NLM_CONNECTION_COST_FIXED, NLM_CONNECTION_COST_OVERDATALIMIT,
        NLM_CONNECTION_COST_ROAMING, NLM_CONNECTION_COST_VARIABLE, NetworkListManager,
    };
    use ::windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };

    pub(super) fn metered() -> Option<bool> {
        // SAFETY: COM for this thread, as the manager needs it; a thread
        // already in it gets S_FALSE, which is no failure.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // SAFETY: the system's class, asked for the interface it serves.
        let manager: INetworkCostManager =
            unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL) }
                .inspect_err(|error| tracing::debug!("whether the network is metered: {error}"))
                .ok()?;
        let mut cost = 0u32;
        // SAFETY: a cost written where asked; no address: the machine's
        // connection to the internet as a whole.
        unsafe { manager.GetCost(&raw mut cost, std::ptr::null()) }
            .inspect_err(|error| tracing::debug!("whether the network is metered: {error}"))
            .ok()?;
        super::costly(cost)
    }

    // The flags as Windows names them.
    const _: () = assert!(
        super::METERED
            == (NLM_CONNECTION_COST_FIXED.0
                | NLM_CONNECTION_COST_VARIABLE.0
                | NLM_CONNECTION_COST_OVERDATALIMIT.0
                | NLM_CONNECTION_COST_ROAMING.0)
                .cast_unsigned()
    );
}

/// Windows' `NLM_CONNECTION_COST` flags of a metered connection, as its
/// guidance reads them: a plan that is not unrestricted (fixed,
/// variable), one over its limit, or roaming.
#[cfg(any(windows, test))]
const METERED: u32 = 0x2 | 0x4 | 0x1_0000 | 0x4_0000;

/// Whether Windows' `cost` is a metered connection's; `None` unknown.
#[cfg(any(windows, test))]
fn costly(cost: u32) -> Option<bool> {
    (cost != 0).then_some(cost & METERED != 0)
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // Network.framework's path monitor.
mod imp {
    use std::ffi::c_void;
    use std::sync::mpsc;
    use std::time::Duration;

    use block2::RcBlock;

    /// How long the first path may take: it comes at once once started.
    const PATIENCE: Duration = Duration::from_secs(2);

    #[link(name = "Network", kind = "framework")]
    unsafe extern "C" {
        fn nw_path_monitor_create() -> *mut c_void;
        fn nw_path_monitor_set_queue(monitor: *mut c_void, queue: *mut c_void);
        fn nw_path_monitor_set_update_handler(
            monitor: *mut c_void,
            handler: &block2::Block<dyn Fn(*mut c_void)>,
        );
        fn nw_path_monitor_start(monitor: *mut c_void);
        fn nw_path_monitor_cancel(monitor: *mut c_void);
        fn nw_path_is_expensive(path: *mut c_void) -> bool;
        fn nw_path_is_constrained(path: *mut c_void) -> bool;
        fn nw_release(object: *mut c_void);
    }

    unsafe extern "C" {
        fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut c_void;
    }

    pub(super) fn metered() -> Option<bool> {
        let (tx, rx) = mpsc::channel();
        let handler = RcBlock::new(move |path: *mut c_void| {
            // SAFETY: the path the monitor hands its handler, alive
            // while it runs.
            let costly = unsafe { nw_path_is_expensive(path) || nw_path_is_constrained(path) };
            let _ = tx.send(costly);
        });
        // SAFETY: a monitor of every interface, made, handed a queue of
        // the system's and the handler (which it copies), started, then
        // cancelled and released once its first path is read.
        unsafe {
            let monitor = nw_path_monitor_create();
            if monitor.is_null() {
                return None;
            }
            nw_path_monitor_set_queue(monitor, dispatch_get_global_queue(0, 0));
            nw_path_monitor_set_update_handler(monitor, &handler);
            nw_path_monitor_start(monitor);
            let costly = rx.recv_timeout(PATIENCE).ok();
            nw_path_monitor_cancel(monitor);
            nw_release(monitor);
            costly
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod imp {
    pub(super) fn metered() -> Option<bool> {
        None
    }
}

#[cfg(test)]
mod tests {
    /// Windows' costs: unrestricted is no metered connection, even
    /// congested or near its limit; a plan with a limit, over it or
    /// roaming is; nothing known says nothing.
    #[test]
    fn a_connections_cost_says_whether_it_is_metered() {
        use super::costly;
        assert_eq!(costly(0), None);
        assert_eq!(costly(0x1), Some(false));
        assert_eq!(costly(0x1 | 0x2_0000 | 0x8_0000), Some(false));
        assert_eq!(costly(0x2), Some(true));
        assert_eq!(costly(0x4 | 0x8_0000), Some(true));
        assert_eq!(costly(0x1 | 0x1_0000), Some(true));
        assert_eq!(costly(0x1 | 0x4_0000), Some(true));
    }
}
