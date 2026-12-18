//! Indexing while Skwir is closed (ADR-089, 3 and 4): a switch on the
//! Index page that writes an entry for the user's own service manager
//! (`skwir_platform::service_entry`: a systemd user service and its timer,
//! a launch agent, a Task Scheduler task), which runs `skwir index` a few
//! minutes after login, then hourly. Turned off, the entry is stopped,
//! then removed; where the manager fails, the switch goes back off and
//! says why. Turning the plugin off removes it; turning it on again with
//! the switch on writes it again. Nothing else writes it.

use std::path::PathBuf;
use std::time::Duration;

use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::scheduler::Priority;
use skwir_core::settings::{SettingSpec, page, section};
use skwir_core::words;
use skwir_platform::service_entry::{Entry, Manager, Schedule};

pub(crate) const WHILE_CLOSED: &str = "index.while_closed";
/// The entry's kind: its unit is `skwir-index`.
const KIND: &str = "index";

/// The switch, on the Index page.
pub(crate) fn declare(app: &App) {
    app.settings.declare(
        SettingSpec::toggle(
            WHILE_CLOSED,
            words!(
                index_while_closed = "Also while Skwir is closed",
                note = "A setting's title on the Index page: whether the indexed folders are read when no window of Skwir is open."
            ),
            (
                words!(
                    index_while_closed_description = "Reads the indexed folders a few minutes after you log in, then every hour, while your session is idle.",
                    note = "What the switch indexing while Skwir is closed says."
                ),
                words!(
                    index_while_closed_description_more = "It adds an entry to your system's service manager, taken away when turned off. Where the desktop does not say when you are away, nothing is read.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            false,
        )
        .page(page::INDEX)
        .section(section::CONTENTS_INDEX)
        // It changes what the system runs (ADR-089, 3).
        .essential(),
    );
}

/// Make the manager's entry what the switch says, on a worker: written
/// where it is on, taken away where it is off and there.
pub(crate) fn follow(app: &App) {
    let on = app.settings.get::<bool>(WHILE_CLOSED).unwrap_or(false);
    let weak = app.weak();
    app.scheduler.spawn(
        Priority::Background,
        "index.while_closed",
        app.lifetime().child(),
        move || {
            let Some(app) = weak.upgrade() else {
                return;
            };
            if let Err(error) = set(on, &app.lifetime().child()) {
                if on {
                    // Back off, saying why (ADR-087's way).
                    app.settings.set(WHILE_CLOSED, toml::Value::Boolean(false));
                    app.notify(
                        NotifyLevel::Error,
                        words!(
                            index_while_closed_failed =
                                "Indexing while Skwir is closed could not be turned on: { $error }",
                            error = error,
                            note = "error: what the system's service manager said."
                        ),
                    );
                } else {
                    tracing::warn!(%error, "the index's entry was not taken away");
                }
            }
        },
    );
}

/// Take the entry away where it is there: the plugin turned off.
pub(crate) fn take_away(app: &App) {
    app.scheduler.spawn(
        Priority::Background,
        "index.while_closed",
        CancelToken::new(),
        move || {
            if let Err(error) = set(false, &CancelToken::new()) {
                tracing::warn!(%error, "the index's entry was not taken away");
            }
        },
    );
}

/// Write the entry, or take it away, with the user's manager.
fn set(on: bool, cancel: &CancelToken) -> anyhow::Result<()> {
    let manager = Manager::user()?;
    if on {
        set_with(&manager, true, program()?, cancel)
    } else {
        set_with(&manager, false, PathBuf::new(), cancel)
    }
}

/// Write the entry `program` runs, or take it away, with `manager`.
fn set_with(
    manager: &Manager,
    on: bool,
    program: PathBuf,
    cancel: &CancelToken,
) -> anyhow::Result<()> {
    if on {
        let entry = entry(program);
        // Set up as it would be written: nothing written, nothing asked
        // of the manager, nothing that runs restarted.
        if manager.holds(&entry) {
            return Ok(());
        }
        manager.install(&entry, true, cancel)
    } else if manager.installed(KIND, "") {
        manager.uninstall(KIND, "", true, cancel)
    } else {
        Ok(())
    }
}

/// What the manager runs: `program index`.
fn entry(program: PathBuf) -> Entry {
    Entry {
        kind: KIND,
        description: "Skwir reads the indexed folders for searches by content".into(),
        comment: "Written by Skwir's Settings, Index, Also while Skwir is closed".into(),
        program,
        args: vec!["index".into()],
        schedule: Schedule::Periodic {
            after_login: Duration::from_mins(5),
            every: Duration::from_hours(1),
        },
        ..Entry::default()
    }
}

/// This program, as the manager is to start it: its own `AppImage`'s
/// image, not the folder it is mounted on while it runs, and never another
/// image whose variables it inherited (`channel::own_appimage`); else the
/// program beside which its package is (`folders::program`).
fn program() -> anyhow::Result<PathBuf> {
    if let Some(image) = skwir_platform::channel::own_appimage() {
        return Ok(image);
    }
    let name = if cfg!(windows) { "skwir.exe" } else { "skwir" };
    skwir_core::folders::program()
        .map(|folder| folder.join(name))
        .filter(|program| program.is_file())
        .ok_or_else(|| anyhow::anyhow!("skwir's own program is not found"))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// A manager in folders of the test's own, its `systemctl` a script
    /// that logs what it is asked and fails where `fails` says.
    fn stand_in(tmp: &std::path::Path, fails: bool) -> (Manager, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let log = tmp.join("systemctl.log");
        let script = tmp.join("systemctl");
        let folder = tmp.join("systemd").join("user");
        let wants = folder.join("timers.target.wants");
        let fail = if fails {
            "case \"$*\" in *enable*|*start*) exit 1;; esac\n"
        } else {
            ""
        };
        // As systemd does: enabling links the timer where its target wants
        // it, disabling takes the link away.
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"$*\" >> '{log}'\n{fail}for a in \"$@\"; do last=\"$a\"; done\n\
                 case \"$*\" in\n*disable*) rm -f '{wants}'/\"$last\";;\n\
                 *enable*) mkdir -p '{wants}' && ln -sf ../\"$last\" '{wants}'/\"$last\";;\nesac\nexit 0\n",
                log = log.display(),
                wants = wants.display(),
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        (
            Manager {
                folder,
                program: script,
                runtime: None,
            },
            log,
        )
    }

    #[test]
    fn the_switch_writes_its_timer_and_takes_it_away_stopped_first() {
        let tmp = tempfile::tempdir().unwrap();
        let (manager, log) = stand_in(tmp.path(), false);
        let skwir = tmp.path().join("l'été \"bin\"").join("skwir");
        let cancel = CancelToken::new();
        set_with(&manager, true, skwir.clone(), &cancel).unwrap();
        let service = std::fs::read_to_string(manager.folder.join("skwir-index.service")).unwrap();
        let timer = std::fs::read_to_string(manager.folder.join("skwir-index.timer")).unwrap();
        assert!(service.contains("index"), "{service}");
        assert!(timer.contains("OnUnitActiveSec"), "{timer}");
        assert!(manager.installed(KIND, ""));
        let asked = std::fs::read_to_string(&log).unwrap();
        assert!(asked.contains("skwir-index.timer"), "{asked}");
        // Off: stopped, then its files gone.
        set_with(&manager, false, PathBuf::new(), &cancel).unwrap();
        assert!(!manager.folder.join("skwir-index.timer").exists());
        assert!(!manager.folder.join("skwir-index.service").exists());
        let asked = std::fs::read_to_string(&log).unwrap();
        let stopped = asked
            .rfind("disable")
            .or_else(|| asked.rfind("stop"))
            .unwrap();
        let reloaded = asked.rfind("daemon-reload").unwrap();
        assert!(stopped < reloaded, "{asked}");
        // Off again: nothing there, nothing asked.
        let before = std::fs::read_to_string(&log).unwrap();
        set_with(&manager, false, PathBuf::new(), &cancel).unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), before);
    }

    /// The switch applied again (a window's start, IX-5) writes nothing
    /// and asks nothing of the manager while its entry is as it would be
    /// written; a program that moved is written again.
    #[test]
    fn the_switch_applied_again_changes_nothing_that_holds() {
        let tmp = tempfile::tempdir().unwrap();
        let (manager, log) = stand_in(tmp.path(), false);
        let skwir = tmp.path().join("bin").join("skwir");
        let cancel = CancelToken::new();
        set_with(&manager, true, skwir.clone(), &cancel).unwrap();
        let asked = std::fs::read_to_string(&log).unwrap();
        let service = manager.folder.join("skwir-index.service");
        let written = std::fs::metadata(&service).unwrap().modified().unwrap();
        set_with(&manager, true, skwir, &cancel).unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), asked);
        assert_eq!(
            std::fs::metadata(&service).unwrap().modified().unwrap(),
            written
        );
        let moved = tmp.path().join("bin 0.9").join("skwir");
        set_with(&manager, true, moved, &cancel).unwrap();
        assert!(std::fs::read_to_string(&log).unwrap().len() > asked.len());
        assert!(
            std::fs::read_to_string(&service)
                .unwrap()
                .contains("bin 0.9")
        );
    }

    #[test]
    fn a_manager_that_fails_leaves_nothing_set_up() {
        let tmp = tempfile::tempdir().unwrap();
        let (manager, _) = stand_in(tmp.path(), true);
        let skwir = tmp.path().join("skwir");
        assert!(set_with(&manager, true, skwir, &CancelToken::new()).is_err());
        assert!(!manager.installed(KIND, ""));
        assert!(!manager.folder.join("skwir-index.timer").exists());
    }
}
