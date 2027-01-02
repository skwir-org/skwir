//! The applications installed on this computer, as a place: opened from
//! there, uninstalled from there, and on Linux installed by dropping or
//! pasting their file there (ADR-183). What is for the user alone is
//! Skwir's own to put in place and take away, or Flatpak's; a package of
//! the system's is its manager's, run as root by a helper that believes
//! nothing it is told (`system`, `crates/package-worker`). Where the
//! desktop has an installer of its own, any other file is handed to it,
//! and what each installed the other lists and uninstalls
//! (`handoff`, `record`).

mod catalog;
mod place;
mod uninstall;

// What installs, on Linux alone so far.
#[cfg(target_os = "linux")]
mod appimage;
#[cfg(target_os = "linux")]
mod archive_app;
#[cfg(target_os = "linux")]
mod desktop_entry;
#[cfg(target_os = "linux")]
mod digest;
#[cfg(all(test, target_os = "linux"))]
mod fixtures;
#[cfg(target_os = "linux")]
mod flatpak;
#[cfg(target_os = "linux")]
mod format;
#[cfg(target_os = "linux")]
mod handoff;
#[cfg(target_os = "linux")]
mod icon;
#[cfg(target_os = "linux")]
mod install;
#[cfg(target_os = "linux")]
mod package;
#[cfg(target_os = "linux")]
mod record;
#[cfg(target_os = "linux")]
mod refusal;
#[cfg(target_os = "linux")]
mod squashfs;
#[cfg(target_os = "linux")]
mod steps;
#[cfg(target_os = "linux")]
mod subject;
#[cfg(target_os = "linux")]
mod system;
#[cfg(all(test, target_os = "linux"))]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::{NotifyLevel, PaneArg};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, NothingSelected, Outcome, Topic};
use skwir_core::entry::EntryId;
use skwir_core::op::{EntryArg, Plan};
use skwir_core::os_path::PathArg;
use skwir_core::plugin::{AppRef, Group, Plugin};
use skwir_core::registry::{MenuItem, MenuSource, Place, menu_answer};
use skwir_core::scheduler::{self, Priority};
use skwir_core::words;
use skwir_core::words::Words;
use skwir_core::workspace::PaneId;
use skwir_core::{App, command::NoArgs};

use catalog::{Applications, Installed};
use place::Shown;

pub const ID: &str = "applications";

#[derive(Debug, Default, Deserialize, JsonSchema)]
struct AppArgs {
    /// The pane that shows the applications; the active one when omitted.
    #[serde(default)]
    pane: Option<PaneId>,
    /// The entries of that pane to act on; its selection when omitted.
    #[serde(default)]
    ids: Vec<EntryId>,
    /// The application, by its identifier as `applications.list` answers
    /// it, instead of a pane's entries.
    #[serde(default)]
    app: Option<String>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
struct InstallArgs {
    /// The files to install, by absolute path; the pane's selection when
    /// omitted.
    #[serde(default)]
    entries: Vec<EntryArg>,
    /// The pane whose selection, the active pane's when omitted.
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Default)]
pub struct ApplicationsPlugin {
    shown: Arc<Shown>,
    /// What the menu of a file says of it.
    #[cfg(target_os = "linux")]
    told: Arc<install::Told>,
    /// The app, for Flatpak's step and a package's.
    held: AppRef,
    /// What stops its work when it is turned off.
    lifetime: Mutex<Option<CancelToken>>,
}

impl Plugin for ApplicationsPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> Words {
        words!(
            applications_plugin_title = "Applications",
            note = "A plugin's name on the Plugins page: the place that lists the applications installed."
        )
    }

    fn description(&self) -> Words {
        words!(
            applications_plugin_description = "Lists the applications on this computer: open one, uninstall one, and on Linux drop an AppImage, an archive, a Flatpak or a package there to install it, once you have seen what that does",
            note = "What the Applications plugin does, under its name on the Plugins page."
        )
    }

    fn group(&self) -> Option<Group> {
        Some(Group::Tools)
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::{Capabilities, Capability};
        Capabilities::of(&[Capability::Read, Capability::Write, Capability::Programs])
    }

    fn requirements(&self) -> Vec<skwir_core::plugin::Requirement> {
        #[cfg(target_os = "linux")]
        let needs = {
            let mut needs = vec![skwir_platform::archive::WORKER.requirement(words!(
                applications_requirement = "Installing applications that come in an archive",
                note =
                    "What stops working without the archive helper program, on the Plugins page."
            ))];
            needs.extend(system::requirements());
            needs
        };
        #[cfg(not(target_os = "linux"))]
        let needs = Vec::new();
        needs
    }

    fn register(&self, app: &App) {
        let lifetime = app.lifetime().child();
        if let Some(before) = self.lifetime.lock().replace(lifetime.clone()) {
            before.cancel();
        }
        self.held.hold(app);
        #[cfg(target_os = "linux")]
        steps::register(app, ID, &self.held);
        app.register_provider(
            ID,
            Arc::new(place::Provider {
                shown: Arc::clone(&self.shown),
            }),
        );
        app.registry.places.add(
            ID,
            Place::new(
                skwir_core::registry::groups::PLACES.id,
                place::title(),
                "view-app-grid-symbolic",
                place::location(),
            ),
        );
        self.register_commands(app, &lifetime);
        self.register_menus(app, &lifetime);
    }

    fn on_disable(&self, _app: &App) {
        if let Some(lifetime) = self.lifetime.lock().take() {
            lifetime.cancel();
        }
        // A step of a plan made before is refused from here on.
        self.held.release();
    }
}

impl ApplicationsPlugin {
    fn register_commands(&self, app: &App, lifetime: &CancelToken) {
        app.commands
            .register::<PaneArg, _>(
                ID,
                Topic::Go,
                "applications.show",
                words!(
                    applications_show = "Go to applications",
                    note = "An action's name: show the Applications place."
                ),
                words!(
                    applications_show_description =
                        "Show the applications installed on this computer in the pane"
                ),
                |a, app| {
                    app.navigate(app.pane_or_active(a.pane), &place::location())?;
                    Ok(Outcome::Done)
                },
            )
            .shows();
        let shown = Arc::clone(&self.shown);
        app.commands
            .register::<NoArgs, _>(
                ID,
                Topic::Files,
                "applications.list",
                words!(applications_list_all = "List applications"),
                words!(applications_list_all_description = "Return the applications installed on this computer: the identifier, the name and the file of each, and whether it is uninstalled from here"),
                move |_, _| {
                    let list = shown.or_read();
                    let apps: Vec<_> = list
                        .all
                        .iter()
                        .map(|one| {
                            serde_json::json!({
                                "app": one.app.id,
                                "name": one.app.name,
                                "file": PathArg::from(one.file().to_owned()),
                                "uninstalls": uninstall::uninstalls(one),
                            })
                        })
                        .collect();
                    Ok(Outcome::Value(serde_json::json!({ "applications": apps })))
                },
            )
            .data();
        let shown = Arc::clone(&self.shown);
        app.commands
            .register::<AppArgs, _>(
                ID,
                Topic::Files,
                "applications.open",
                words!(
                    applications_open = "Open application",
                    note = "An action's name: start the application selected in the Applications place."
                ),
                words!(applications_open_description = "Start the applications selected in the Applications place, or the one named"),
                move |a, app| open(&a, &shown, app),
            )
            .opens_elsewhere();
        let shown = Arc::clone(&self.shown);
        let (work, held) = (lifetime.clone(), self.held.clone());
        app.commands
            .register::<AppArgs, _>(
                ID,
                Topic::Files,
                "applications.uninstall",
                words!(
                    applications_uninstall = "Uninstall application",
                    note = "An action's name: uninstall the application selected in the Applications place."
                ),
                words!(applications_uninstall_description = "Uninstall the applications selected in the Applications place, or the one named (plan): what was installed for you alone goes to the trash, or is removed by Flatpak; a package of the system's is removed for everyone by its manager, with an administrator's password"),
                move |a, app| {
                    let asked = Asked::of(a, app)?;
                    let (shown, held) = (Arc::clone(&shown), held.clone());
                    let title = words!(
                        applications_task_uninstall = "Look at what is installed",
                        note = "What Activity says while an uninstall is prepared."
                    );
                    planned(app, &work, title, move |_, _| {
                        let list = shown.or_read();
                        Ok(Some(uninstall::plan(&asked.find(&list)?, &held)?))
                    })
                },
            )
            .plans();
        #[cfg(target_os = "linux")]
        let (work, held) = (lifetime.clone(), self.held.clone());
        app.commands
            .register::<InstallArgs, _>(
                ID,
                Topic::Files,
                "applications.install",
                words!(
                    applications_install = "Install application",
                    note = "An action's name: install the application whose file is selected."
                ),
                words!(applications_install_description = "Install the applications the selected files hold (plan), on Linux: an AppImage, an archive or a Flatpak for you alone, a package of the system's for everyone, with an administrator's password. Nothing is run to look at them"),
                move |a, app| {
                    let files = app.targets(a.pane, a.entries)?.into_iter();
                    let paths: Vec<PathBuf> = files.map(|entry| entry.path).collect();
                    #[cfg(target_os = "linux")]
                    let outcome = install::install(paths, &held, &work, app);
                    #[cfg(not(target_os = "linux"))]
                    let outcome = Err(not_here(&paths));
                    outcome
                },
            )
            .plans();
    }

    #[cfg_attr(
        not(target_os = "linux"),
        expect(unused_variables, reason = "what ends the look at a file to install")
    )]
    fn register_menus(&self, app: &App, lifetime: &CancelToken) {
        let shown = Arc::clone(&self.shown);
        #[cfg(target_os = "linux")]
        let (told, work) = (Arc::clone(&self.told), lifetime.clone());
        app.commands
            .register::<PaneArg, _>(
                ID,
                Topic::Files,
                "applications.menu",
                words!(applications_menu = "An application's menu"),
                words!(applications_menu_description = "The context menu's items for the applications selected, and Install for a file that holds one. Answers from memory"),
                move |a, app| {
                    let pane = app.pane_or_active(a.pane);
                    #[cfg(target_os = "linux")]
                    if !shows_applications(pane, app) {
                        let items = install::file_items(pane, &told, app, &work);
                        return Ok(Outcome::Value(menu_answer(&items)));
                    }
                    Ok(Outcome::Value(menu_answer(&app_items(pane, &shown, app))))
                },
            )
            .data();
        let source = |when| {
            MenuSource::new(
                "context",
                Some(when),
                Invocation::new("applications.menu"),
                Vec::new(),
            )
        };
        app.registry.menu_sources.add(ID, source("selection place"));
        #[cfg(target_os = "linux")]
        app.registry.menu_sources.add(
            ID,
            source("selection file !place").moved_by(&self.told.revision),
        );
    }
}

/// Whether `pane` shows the applications.
fn shows_applications(pane: PaneId, app: &App) -> bool {
    app.pane_location(pane)
        .is_some_and(|at| *at.scheme == *place::SCHEME)
}

/// Why the files at `paths`, dropped on the applications, are not installed
/// on this system.
#[cfg(not(target_os = "linux"))]
fn not_here(paths: &[PathBuf]) -> anyhow::Error {
    skwir_core::system::not_yet_words(words!(
        applications_not_yet = "installing { $name } from here is not available on { $system } yet: open the file instead",
        name = skwir_core::words::Name::of(paths.first().map_or(std::path::Path::new(""), PathBuf::as_path)),
        system = skwir_core::system::named(),
        note = "Why a file dropped on Applications is not installed. name: the file's; system: macOS or Windows."
    ))
    .into()
}

/// The applications a command is asked of.
enum Asked {
    Named(String),
    Entries(Vec<EntryId>),
}

impl Asked {
    /// # Errors
    /// None named, and none selected in a pane that shows applications.
    fn of(args: AppArgs, app: &App) -> anyhow::Result<Self> {
        if let Some(named) = args.app {
            return Ok(Asked::Named(named));
        }
        let pane = app.pane_or_active(args.pane);
        let ids = if args.ids.is_empty() {
            let ws = app.workspace.read();
            ws.pane(pane)
                .map(|pane| skwir_core::app::chosen(pane).iter().collect())
                .unwrap_or_default()
        } else {
            args.ids
        };
        if !shows_applications(pane, app) || ids.is_empty() {
            return Err(NothingSelected.into());
        }
        Ok(Asked::Entries(ids))
    }

    fn find<'a>(&self, list: &'a Applications) -> anyhow::Result<Vec<&'a Installed>> {
        let found: Vec<_> = match self {
            Asked::Named(id) => list.named(id).into_iter().collect(),
            Asked::Entries(ids) => ids.iter().filter_map(|id| list.get(*id)).collect(),
        };
        anyhow::ensure!(
            !found.is_empty(),
            words!(
                applications_unknown = "no such application is installed",
                note = "An error: an application named or selected is not installed, or no more."
            )
        );
        Ok(found)
    }
}

/// Start the applications asked: on a worker, a window waiting for none.
fn open(args: &AppArgs, shown: &Arc<Shown>, app: &App) -> anyhow::Result<Outcome> {
    let asked = Asked::of(
        AppArgs {
            pane: args.pane,
            ids: args.ids.clone(),
            app: args.app.clone(),
        },
        app,
    )?;
    let start = {
        let shown = Arc::clone(shown);
        let weak = app.weak();
        move || -> anyhow::Result<()> {
            let list = shown.or_read();
            for one in asked.find(&list)? {
                let weak = weak.clone();
                let ended: skwir_platform::apps::Ended = Arc::new(move |why| {
                    if let Some(app) = weak.upgrade() {
                        app.notify_from(ID, NotifyLevel::Error, why, Vec::new());
                    }
                });
                match &one.opens {
                    Some(file) => skwir_platform::open::open_path(file)?,
                    None => one.app.launch(&[], &ended)?,
                }
            }
            Ok(())
        }
    };
    if !scheduler::on_window_thread() {
        start()?;
        return Ok(Outcome::Done);
    }
    let weak = app.weak();
    app.scheduler.spawn(
        Priority::Normal,
        "applications-open",
        app.lifetime().child(),
        move || {
            if let Err(error) = start()
                && let Some(app) = weak.upgrade()
            {
                app.notify(NotifyLevel::Error, Words::of_error(error));
            }
        },
    );
    Ok(Outcome::Done)
}

/// Whether a person asked in a window, which waits for nothing.
fn asked_in_window() -> bool {
    scheduler::on_window_thread() || skwir_core::app::asking_pane().is_some()
}

/// The plan `make` makes, looking at files and asking package managers:
/// asked in a window, on a thread of its own, shown in Activity with its
/// Cancel, and proposed once made; asked elsewhere, made here. None where
/// nothing is left to plan.
fn planned(
    app: &App,
    lifetime: &CancelToken,
    title: Words,
    make: impl FnOnce(&App, &CancelToken) -> anyhow::Result<Option<Plan>> + Send + 'static,
) -> anyhow::Result<Outcome> {
    if !asked_in_window() {
        let cancel =
            scheduler::job_token().map_or_else(|| lifetime.child(), |job| job.linked(lifetime));
        return Ok(make(app, &cancel)?.map_or(Outcome::Done, Outcome::Plan));
    }
    let cancel = lifetime.child();
    let weak = app.weak();
    let task = app.tasks.start(title, cancel.clone());
    std::thread::Builder::new()
        .name("applications".into())
        .spawn(move || {
            let Some(app) = weak.upgrade() else { return };
            let answer = make(&app, &cancel);
            drop(task);
            if cancel.is_cancelled() {
                return;
            }
            match answer {
                Ok(Some(plan)) => app.propose(plan),
                Ok(None) => {}
                Err(error) => app.notify(NotifyLevel::Error, Words::of_error(error)),
            }
        })?;
    Ok(Outcome::Done)
}

/// The menu of the applications selected in `pane`.
fn app_items(pane: PaneId, shown: &Shown, app: &App) -> Vec<MenuItem> {
    let Some(list) = shown.get() else {
        return Vec::new();
    };
    let ids: Vec<EntryId> = {
        let ws = app.workspace.read();
        let Some(p) = ws.pane(pane) else {
            return Vec::new();
        };
        skwir_core::app::chosen(p).iter().collect()
    };
    let apps: Vec<&Installed> = ids.iter().filter_map(|id| list.get(*id)).collect();
    if apps.is_empty() || apps.len() != ids.len() {
        return Vec::new();
    }
    let mut items = vec![MenuItem::new(
        "context",
        words!(
            applications_menu_open = "Open",
            note = "A menu item of an application: start it."
        ),
        "open",
        0,
        Invocation::new("applications.open").with("pane", pane),
    )];
    if let [one] = apps.as_slice() {
        items.push(MenuItem::new(
            "context",
            words!(
                applications_menu_file = "Show File in Folder",
                note = "A menu item of an application: go to the folder its file is in (a desktop entry, a shortcut, its bundle)."
            ),
            "folder",
            10,
            Invocation::with_args(
                "show_in_folder",
                &serde_json::json!({
                    "pane": pane,
                    "entries": [PathArg::from(one.file().to_owned())],
                }),
            ),
        ));
    }
    if apps.iter().all(|one| uninstall::uninstalls(one)) {
        items.push(MenuItem::new(
            "context",
            place::uninstall_words(),
            "trash",
            290,
            Invocation::new("applications.uninstall").with("pane", pane),
        ));
    }
    items
}
