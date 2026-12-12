//! What the machine says of work that can wait (the index's "While idle"
//! pace, ADR-092, 2): whether it is busy, on battery, short of memory.
//! Each system's own signal:
//!
//! - Linux: the last minute's load (`/proc/loadavg`), the power supplies
//!   (`/sys/class/power_supply`), memory pressure (`/proc/pressure/memory`).
//! - macOS: the load (`getloadavg`), the power source `IOKit` names
//!   (`IOPSGetTimeRemainingEstimate`: unlimited on a charger), the kernel's
//!   memory pressure level (`kern.memorystatus_vm_pressure_level`).
//! - Windows: the processors' time busy over about a minute
//!   (`GetSystemTimes`, as no load is kept), the power line
//!   (`GetSystemPowerStatus`), the system's own low memory signal
//!   (`CreateMemoryResourceNotification`).
//!
//! Each is cheap and asked often: a few system calls, no file opened but
//! Linux's.

/// Whether the machine is busy: the last minute's load at or above the
/// processors the program may use (Linux, macOS), or the processors busy
/// nine tenths of the last minute (Windows).
pub fn busy() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/loadavg")
            .ok()
            .and_then(|text| text.split_whitespace().next()?.parse::<f64>().ok())
            .is_some_and(loaded)
    }
    #[cfg(target_os = "macos")]
    {
        let mut loads = [0f64; 3];
        // SAFETY: room for the one load asked.
        #[allow(unsafe_code)] // The system's load average.
        let read = unsafe { libc::getloadavg(loads.as_mut_ptr(), 1) };
        read == 1 && loaded(loads[0])
    }
    #[cfg(windows)]
    {
        windows::busy()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        false
    }
}

/// Whether `load` fills the processors the program may use.
#[cfg(unix)]
fn loaded(load: f64) -> bool {
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    load >= f64::from(u32::try_from(cores).unwrap_or(u32::MAX))
}

/// Whether the machine runs on a battery that discharges.
pub fn on_battery() -> bool {
    #[cfg(target_os = "linux")]
    {
        let Ok(supplies) = std::fs::read_dir("/sys/class/power_supply") else {
            return false;
        };
        supplies.flatten().any(|supply| {
            let read =
                |name: &str| std::fs::read_to_string(supply.path().join(name)).unwrap_or_default();
            read("type").trim() == "Battery" && read("status").trim() == "Discharging"
        })
    }
    #[cfg(target_os = "macos")]
    {
        mac::on_battery()
    }
    #[cfg(windows)]
    {
        windows::on_battery()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        false
    }
}

/// Whether the machine is short of memory: some task stalled on memory a
/// tenth of the last ten seconds (Linux), the kernel's pressure at warning
/// or worse (macOS), the system's low memory signal set (Windows).
pub fn memory_pressed() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/pressure/memory")
            .ok()
            .and_then(|text| {
                let some = text.lines().find(|line| line.starts_with("some"))?;
                let avg = some
                    .split_whitespace()
                    .find_map(|part| part.strip_prefix("avg10="))?;
                avg.parse::<f64>().ok()
            })
            .is_some_and(|share| share >= 10.0)
    }
    #[cfg(target_os = "macos")]
    {
        mac::memory_pressed()
    }
    #[cfg(windows)]
    {
        windows::memory_pressed()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        false
    }
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // IOKit's power sources and the kernel's memory pressure.
mod mac {
    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        /// Seconds of battery left; -1 not known yet, -2 on a charger
        /// (`kIOPSTimeRemainingUnlimited`).
        fn IOPSGetTimeRemainingEstimate() -> f64;
    }

    /// What `IOKit` says while the machine draws from a charger.
    const UNLIMITED: f64 = -2.0;

    pub(super) fn on_battery() -> bool {
        // SAFETY: no argument; a number back.
        let left = unsafe { IOPSGetTimeRemainingEstimate() };
        #[allow(clippy::float_cmp)] // An exact value IOKit gives, never computed.
        let charging = left == UNLIMITED;
        !charging
    }

    /// The kernel's memory pressure: 1 normal, 2 warning, 4 critical.
    pub(super) fn memory_pressed() -> bool {
        let mut level: libc::c_int = 0;
        let mut size = std::mem::size_of::<libc::c_int>();
        // SAFETY: a NUL-terminated name, a number of the size said; no new
        // value.
        let read = unsafe {
            libc::sysctlbyname(
                c"kern.memorystatus_vm_pressure_level".as_ptr(),
                (&raw mut level).cast(),
                &raw mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        read == 0 && level >= 2
    }
}

#[cfg(windows)]
#[allow(unsafe_code)] // The system's times, power and memory signal.
mod windows {
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;

    use ::windows::Win32::Foundation::{FILETIME, HANDLE};
    use ::windows::Win32::System::Memory::{
        CreateMemoryResourceNotification, LowMemoryResourceNotification,
        QueryMemoryResourceNotification,
    };
    use ::windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use ::windows::Win32::System::Threading::GetSystemTimes;

    use super::Smoothed;

    /// The processors' time as last read, and how busy they were since.
    static BUSY: Mutex<Option<(Instant, Times, Smoothed)>> = Mutex::new(None);

    /// The processors' idle time and their whole time (kernel's, which
    /// counts the idle's, and users'), in hundreds of nanoseconds.
    #[derive(Clone, Copy)]
    struct Times {
        idle: u64,
        all: u64,
    }

    fn times() -> Option<Times> {
        let (mut idle, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        // SAFETY: three times to fill, each outliving the call.
        unsafe {
            GetSystemTimes(
                Some(&raw mut idle),
                Some(&raw mut kernel),
                Some(&raw mut user),
            )
        }
        .ok()?;
        let value =
            |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        Some(Times {
            idle: value(idle),
            all: value(kernel) + value(user),
        })
    }

    pub(super) fn busy() -> bool {
        let Some(now) = times() else {
            return false;
        };
        let at = Instant::now();
        let mut kept = BUSY
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match kept.as_mut() {
            None => {
                *kept = Some((at, now, Smoothed::default()));
                false
            }
            Some((then, was, smoothed)) => {
                let spent = now.all.saturating_sub(was.all);
                // Asked again within a moment: what was said stands.
                if spent == 0 || at.duration_since(*then).as_secs_f64() < 1.0 {
                    return smoothed.busy();
                }
                let idle = now.idle.saturating_sub(was.idle).min(spent);
                #[allow(clippy::cast_precision_loss)] // A share: precision enough.
                let share = 1.0 - idle as f64 / spent as f64;
                smoothed.add(share, at.duration_since(*then));
                *then = at;
                *was = now;
                smoothed.busy()
            }
        }
    }

    pub(super) fn on_battery() -> bool {
        let mut status = SYSTEM_POWER_STATUS::default();
        // SAFETY: a structure to fill, outliving the call.
        if unsafe { GetSystemPowerStatus(&raw mut status) }.is_err() {
            return false;
        }
        // Off the power line (0), with a battery (128: none).
        status.ACLineStatus == 0 && status.BatteryFlag != 128
    }

    pub(super) fn memory_pressed() -> bool {
        // The system's signal, made once and kept for the program's life
        // (its handle as a number: a handle is no thread's).
        static LOW: OnceLock<Option<usize>> = OnceLock::new();
        let Some(low) = *LOW.get_or_init(|| {
            // SAFETY: a notification of the system's; its handle is kept.
            unsafe { CreateMemoryResourceNotification(LowMemoryResourceNotification) }
                .ok()
                .map(|handle| handle.0.expose_provenance())
        }) else {
            return false;
        };
        let mut state = ::windows::core::BOOL::default();
        // SAFETY: the handle made above, never closed; a flag to fill.
        let read = unsafe {
            QueryMemoryResourceNotification(
                HANDLE(std::ptr::with_exposed_provenance_mut(low)),
                &raw mut state,
            )
        };
        read.is_ok() && state.as_bool()
    }
}

/// How busy the processors were over about the last minute, each share
/// read weighed by the time it covers as the kernel weighs a load average
/// (a minute's time constant).
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, Default)]
struct Smoothed {
    share: f64,
    seen: bool,
}

#[cfg(any(windows, test))]
impl Smoothed {
    /// The time constant: a minute, as the load's first average.
    const MINUTE: f64 = 60.0;
    /// Busy from nine tenths of the processors' time.
    const BUSY: f64 = 0.9;

    fn add(&mut self, share: f64, over: std::time::Duration) {
        if !self.seen {
            self.share = share;
            self.seen = true;
            return;
        }
        let kept = (-over.as_secs_f64() / Self::MINUTE).exp();
        self.share = self.share * kept + share * (1.0 - kept);
    }

    fn busy(&self) -> bool {
        self.seen && self.share >= Self::BUSY
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Smoothed;

    /// A moment of the processors full is not busy; a minute of it is; a
    /// minute idle after, no more.
    #[test]
    fn busy_is_a_minute_of_the_processors_full() {
        let mut smoothed = Smoothed::default();
        assert!(!smoothed.busy(), "nothing read yet");
        smoothed.add(0.1, Duration::from_secs(5));
        for _ in 0..2 {
            smoothed.add(1.0, Duration::from_secs(5));
        }
        assert!(!smoothed.busy(), "ten seconds full");
        for _ in 0..30 {
            smoothed.add(1.0, Duration::from_secs(5));
        }
        assert!(smoothed.busy(), "past two minutes full");
        for _ in 0..12 {
            smoothed.add(0.0, Duration::from_secs(5));
        }
        assert!(!smoothed.busy(), "a minute idle after");
    }

    /// Each system answers, whatever the machine; none waits.
    #[test]
    fn the_machine_answers_at_once() {
        let asked = std::time::Instant::now();
        let _ = (super::busy(), super::on_battery(), super::memory_pressed());
        let _ = super::busy();
        assert!(asked.elapsed() < Duration::from_secs(2));
    }
}
