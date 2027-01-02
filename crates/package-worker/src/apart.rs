//! What sets this program, and the manager it starts, apart from the user
//! who asked: `pkexec` cleans the environment, and leaves it the limits
//! and the session of the program it was asked by.

use std::path::Path;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use rustix::process::{Resource, Rlimit, setpriority_process, setrlimit};

use crate::manager::command;

/// How long systemd may take to move this program.
const MOVES: Duration = Duration::from_secs(5);
/// A system that systemd runs has it.
const SYSTEMD: &str = "/run/systemd/system";

/// Run as what the system starts does, whatever the caller was held to: a
/// limit on the size of a file, or on the time it runs, ends the manager
/// halfway, and the program to be ended first where memory is short is
/// none that changes the system. A limit on processes does not hold root,
/// but what a package's script runs as another user. The values are those
/// systemd gives a service, or none; one that cannot be set stays (root in
/// a container may not raise it).
pub fn lift_limits() {
    let any = Rlimit {
        current: None,
        maximum: None,
    };
    let stack = Rlimit {
        current: Some(8 << 20),
        maximum: None,
    };
    let files = Rlimit {
        current: Some(1024),
        maximum: Some(512 << 10),
    };
    let locked = Rlimit {
        current: Some(8 << 20),
        maximum: Some(8 << 20),
    };
    for (resource, limit) in [
        (Resource::Fsize, any),
        (Resource::Cpu, any),
        (Resource::As, any),
        (Resource::Data, any),
        (Resource::Stack, stack),
        (Resource::Nofile, files),
        (Resource::Nproc, any),
        (Resource::Sigpending, any),
        (Resource::Memlock, locked),
    ] {
        let _ = setrlimit(resource, limit);
    }
    let _ = std::fs::write("/proc/self/oom_score_adj", "0");
    let _ = setpriority_process(None, 0);
}

/// Leave the session of the user who asked for a scope of the system's own,
/// and with this program all it starts from here on: logging out ends what
/// is in the session, and a manager ended halfway leaves its package half
/// installed. Where systemd does not run the system, or does not do it,
/// this goes on where it is.
pub fn leave_the_session() {
    if !Path::new(SYSTEMD).is_dir() {
        return;
    }
    let own = std::process::id().to_string();
    let scope = format!("skwir-package-{own}.scope");
    let asked = systemd(&[
        "StartTransientUnit",
        "ssa(sv)a(sa(sv))",
        &scope,
        "fail",
        "4",
        "Description",
        "s",
        "A package installed or removed by skwir",
        "PIDs",
        "au",
        "1",
        &own,
        "Slice",
        "s",
        "system.slice",
        "CollectMode",
        "s",
        "inactive-or-failed",
        "0",
    ]);
    if !asked {
        return;
    }
    // It answers that it will, and does so a moment later.
    let begun = Instant::now();
    while begun.elapsed() < MOVES {
        if std::fs::read_to_string("/proc/self/cgroup").is_ok_and(|all| is_in(&all, &scope)) {
            // Else, where memory is short and one program of a package's
            // script is ended for it, systemd ends all the others.
            // `OOMPolicy=continue` says so too, but not before version 253.
            systemd(&["AbandonScope", "s", &scope]);
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether systemd did what `asks` is, a call of its manager's.
fn systemd(asks: &[&str]) -> bool {
    command("busctl").is_ok_and(|mut command| {
        command
            .args(["--system", "--timeout=5", "call"])
            .args(["org.freedesktop.systemd1", "/org/freedesktop/systemd1"])
            .arg("org.freedesktop.systemd1.Manager")
            .args(asks)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    })
}

/// Whether a process whose `/proc/self/cgroup` reads `all` is in `scope`.
fn is_in(all: &str, scope: &str) -> bool {
    all.lines()
        .any(|line| line.rsplit_once('/').is_some_and(|(_, last)| last == scope))
}

/// The computer is not shut down while this is held: apt and dnf ask that
/// themselves, and dpkg, rpm and pacman do not. Systemd's own program holds
/// it as long as it reads from this one, so it is let go of however this
/// ends.
pub struct StaysUp(Option<Child>);

impl StaysUp {
    pub fn ask() -> Self {
        let held = || {
            command("systemd-inhibit")
                .ok()?
                .args(["--what=shutdown", "--mode=block", "--who=skwir"])
                .args(["--why=A package is being installed or removed", "cat"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()
        };
        StaysUp(Path::new(SYSTEMD).is_dir().then(held).flatten())
    }
}

impl Drop for StaysUp {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `/proc/self/cgroup` says it, in a session and out of it.
    #[test]
    fn a_program_is_known_to_have_left_the_session() {
        let scope = "skwir-package-7.scope";
        assert!(is_in("0::/system.slice/skwir-package-7.scope\n", scope));
        let session = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/skwir.scope\n";
        assert!(!is_in(session, scope));
        assert!(!is_in("0::/system.slice/skwir-package-77.scope\n", scope));
        assert!(!is_in("", scope));
    }

    /// What only root may raise again (a hard limit, the niceness, the
    /// place where memory is short) no container lets its root raise: it
    /// was tried in a virtual machine (ADR-183, `docs/STATUS-LOG.md`).
    #[test]
    fn a_limit_of_the_caller_s_is_lifted() {
        let was = rustix::process::getrlimit(Resource::Fsize);
        let short = Rlimit {
            current: Some(4096),
            ..was
        };
        setrlimit(Resource::Fsize, short).unwrap();
        lift_limits();
        let now = rustix::process::getrlimit(Resource::Fsize);
        // A hard limit set on the tests themselves stays.
        assert!(now.current.is_none() || was.maximum.is_some(), "{now:?}");
    }
}
