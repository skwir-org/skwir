//! Installing: the files given looked at, on a worker, and the plan that
//! installs what they hold, for the user's review.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::Context as _;
use parking_lot::Mutex;
use skwir_core::App;
use skwir_core::app::NotifyLevel;
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, Outcome};
use skwir_core::op::{EntryRef, Operation, Plan};
use skwir_core::plugin::AppRef;
use skwir_core::registry::MenuItem;
use skwir_core::scheduler::Priority;
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;

use crate::desktop_entry::name_and_version;
use crate::flatpak::{self, Flatpak};
use crate::format::{self, Format};
use crate::record::{Home, Whose};
use crate::steps::Install;
use crate::subject::{self, AsRead, Subject, Way};
use crate::system::{self, Package};
use crate::{archive_app, asked_in_window, handoff, planned};

/// Install the files at `paths`: given to the desktop's installer where a
/// person asked and it is there, else a plan of Skwir's own.
pub fn install(
    paths: Vec<PathBuf>,
    held: &AppRef,
    lifetime: &CancelToken,
    app: &App,
) -> anyhow::Result<Outcome> {
    let title = match paths.as_slice() {
        [one] => words!(
            applications_task_look = "Look at { $name }",
            name = Name::of(one),
            note = "What Activity says while a file to install is looked at. name: the file's."
        ),
        several => words!(
            applications_task_look_several = "Look at { $count ->
                [one] { $count } file
               *[other] { $count } files
            }",
            count = several.len(),
            note = "What Activity says while files to install are looked at."
        ),
    };
    let held = held.clone();
    let person = asked_in_window() && skwir_core::permissions::agent_call().is_none();
    planned(app, lifetime, title, move |app, cancel| {
        let mut paths = paths;
        if person {
            paths = hand_over(paths, app, cancel)?;
            if paths.is_empty() {
                return Ok(None);
            }
        }
        let (subjects, mut refused) = look(&paths, cancel);
        if (subjects.is_empty() || !person) && !refused.is_empty() {
            return Err(refused.remove(0));
        }
        // The others are installed all the same, each refused said.
        for error in refused {
            app.notify(NotifyLevel::Error, Words::of_error(error));
        }
        Ok(Some(plan(&subjects, &held)?))
    })
}

/// Give `paths` to the desktop's installer, all it can have in one
/// request; those it was not given are answered. One that Skwir would not
/// install itself (another system's, a package of the system's), over an
/// application Skwir keeps the record of, or whose path is no text is
/// Skwir's to answer, whatever becomes of the others.
fn hand_over(paths: Vec<PathBuf>, app: &App, cancel: &CancelToken) -> anyhow::Result<Vec<PathBuf>> {
    if !handoff::is_there() {
        return Ok(paths);
    }
    let own = Home::of(Whose::Own).and_then(|home| home.read().ok());
    let keeps_own = own.is_some_and(|apps| !apps.is_empty());
    let (mut its, mut left) = (Vec::new(), Vec::new());
    for path in paths {
        anyhow::ensure!(!cancel.is_cancelled(), skwir_core::op::Cancelled);
        let given = path.to_str().is_some() && Format::of(&path).is_ok_and(Format::installs);
        let updates_own = keeps_own
            && given
            && subject::look(&path, cancel).is_ok_and(|one| {
                matches!(
                    one.way,
                    Way::Files {
                        whose: Whose::Own,
                        replaces: Some(_),
                        ..
                    }
                )
            });
        if given && !updates_own {
            its.push(path);
        } else {
            left.push(path);
        }
    }
    if its.is_empty() {
        return Ok(left);
    }
    match handoff::give(&its, cancel) {
        handoff::Answer::Taken => {}
        handoff::Answer::Silent => {
            for path in &its {
                app.notify(
                    NotifyLevel::Info,
                    words!(
                        applications_installer_silent = "{ $name } was given to the desktop's installer, which has not answered yet",
                        name = Name::of(path),
                        note = "Said where the desktop's own installer was handed a file and does not say whether it took it. name: the file's."
                    ),
                );
            }
        }
        handoff::Answer::None => left.append(&mut its),
    }
    Ok(left)
}

/// The files at `paths` looked at, and why each other is not installed.
/// Two files of one application are never installed at once.
pub fn look(paths: &[PathBuf], cancel: &CancelToken) -> (Vec<Subject>, Vec<anyhow::Error>) {
    let mut subjects = Vec::new();
    let mut refused = Vec::new();
    let mut taken = HashSet::new();
    for path in paths {
        match subject::look(path, cancel) {
            Ok(subject) if taken.insert(known_as(&subject)) => subjects.push(subject),
            Ok(subject) => refused.push(
                words!(
                    applications_twice = "{ $name } is given twice: install one file of it at a time",
                    name = Name(subject.name().to_owned()),
                    note = "Why a file dropped on Applications is not installed: another dropped with it is the same application. name: the application's."
                )
                .into(),
            ),
            Err(error) => refused.push(error),
        }
    }
    (subjects, refused)
}

/// What tells the application of `subject` from others installed with it.
fn known_as(subject: &Subject) -> String {
    match &subject.way {
        Way::Files { id, .. } => id.clone(),
        Way::Flatpak(said) => format!("flatpak:{}", said.id),
        Way::Package { said, .. } => format!("package:{}", said.name),
    }
}

/// The plan that installs `subjects`, each its own step, which says itself
/// what the user should know of it.
///
/// # Errors
/// A file that is no more there.
fn plan(subjects: &[Subject], held: &AppRef) -> anyhow::Result<Plan> {
    let steps = subjects
        .iter()
        .map(|subject| step(subject, held))
        .collect::<anyhow::Result<Vec<_>>>()?;
    let title = match subjects {
        [one] => words!(
            applications_install_plan = "install { $application }",
            application = one.release(),
            note = "A plan's title: an application installed from a file. application: its name and version. Begins in lower case."
        ),
        several => words!(
            applications_install_several = "install { $count ->
                [one] { $count } application
               *[other] { $count } applications
            }",
            count = several.len(),
            note = "A plan's title: applications installed from files. Begins in lower case."
        ),
    };
    Ok(Plan::with_steps(title, steps).asking_review())
}

fn step(subject: &Subject, held: &AppRef) -> anyhow::Result<Box<dyn Operation>> {
    let entry = EntryRef::from_path(&subject.path)
        .with_context(|| format::no_application(&subject.path))?;
    Ok(match &subject.way {
        Way::Files {
            said,
            whose,
            id,
            replaces,
        } => {
            let mut install = Install::of(subject, entry, (said, *whose, id), replaces.as_deref());
            if let Some(app) = held.get() {
                let keeper = app.cache.keeper();
                let private = |path: &Path| keeper.is_private(path);
                install.leaves = private(&subject.path)
                    && !Home::of(*whose).is_some_and(|home| private(&home.data));
            }
            Box::new(install)
        }
        Way::Flatpak(said) => Box::new(Flatpak::install(subject, entry, said, held.clone())?),
        Way::Package { manager, said, had } => Box::new(Package::install(
            subject,
            entry,
            (*manager, said, had.as_ref()),
            held.clone(),
        )),
    })
}

/// Files a menu asked about, and whether each could be installed: found
/// by a worker once a menu opens on one, kept for the next.
#[derive(Default)]
pub struct Told {
    known: Mutex<Vec<(PathBuf, AsRead, bool)>>,
    /// Moved as an answer changes: the menu open on it is made again.
    pub revision: Arc<AtomicU64>,
}

/// How many files are remembered.
const REMEMBERED: usize = 64;

impl Told {
    /// Whether `path` could be installed; false until a worker answers,
    /// which moves the menu's revision where it can and wakes the window.
    fn ask(self: &Arc<Self>, path: PathBuf, app: &App, lifetime: &CancelToken) -> bool {
        let answered = {
            let known = self.known.lock();
            known
                .iter()
                .find(|(p, ..)| *p == path)
                .map(|(.., yes)| *yes)
        };
        let told = Arc::clone(self);
        let cancel = lifetime.child();
        let wake = app.waker_handle();
        app.scheduler.spawn_reading(
            skwir_core::fs::reach::Reads::path(&path),
            Priority::Normal,
            "applications-menu",
            cancel.clone(),
            move || {
                let Ok(read) = AsRead::now(&path) else { return };
                {
                    let known = told.known.lock();
                    if known.iter().any(|(p, r, _)| *p == path && *r == read) {
                        return;
                    }
                }
                let yes = offered(&path, &cancel);
                if cancel.is_cancelled() {
                    return;
                }
                {
                    let mut known = told.known.lock();
                    known.retain(|(p, ..)| *p != path);
                    if known.len() >= REMEMBERED {
                        known.remove(0);
                    }
                    known.push((path, read, yes));
                }
                if yes != answered.unwrap_or(false) {
                    told.revision.fetch_add(1, Ordering::AcqRel);
                    // The menu open on it takes the item in.
                    wake();
                }
            },
        );
        answered.unwrap_or(false)
    }
}

/// Whether `path` could be installed here, for a menu: what a worker
/// finds, which reads it no further than a menu is worth.
fn offered(path: &Path, cancel: &CancelToken) -> bool {
    /// The largest compressed archive listed for a menu: listing one reads
    /// it all.
    const MENU: u64 = 128 * 1024 * 1024;
    let Some(format) = path.file_name().and_then(Format::named) else {
        return false;
    };
    if !format.is_archive() {
        return if format.is_package() {
            system::takes(format)
        } else {
            format.installs() && (!format.is_flatpak() || flatpak::is_here())
        };
    }
    // Listing one on a server downloads it: Install… is on the place.
    if skwir_core::fs::reach::holding(path).is_some() {
        return false;
    }
    let small = std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() <= MENU);
    if format != Format::Zip && !small {
        return false;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let hint = name_and_version(format::stem(&name)).0;
    skwir_platform::archive::list(path, cancel)
        .is_ok_and(|listing| archive_app::is_told(&listing, &hint))
}

/// Install, where every file selected in `pane` holds an application.
pub fn file_items(
    pane: PaneId,
    told: &Arc<Told>,
    app: &App,
    lifetime: &CancelToken,
) -> Vec<MenuItem> {
    /// More files than this selected are no applications to install.
    const MOST: usize = 16;
    let many = {
        let ws = app.workspace.read();
        (ws.pane(pane)).is_none_or(|pane| skwir_core::app::chosen(pane).len() > MOST)
    };
    if many {
        return Vec::new();
    }
    let refs = app.selected_refs(pane);
    let named = |path: &Path| {
        path.file_name()
            .and_then(Format::named)
            .is_some_and(|format| format.installs() || format.is_package())
    };
    if refs.is_empty() || !refs.iter().all(|one| named(&one.path)) {
        return Vec::new();
    }
    // Each is asked, so that all are known the next time.
    let known: Vec<bool> = refs
        .into_iter()
        .map(|one| told.ask(one.path, app, lifetime))
        .collect();
    if known.contains(&false) {
        return Vec::new();
    }
    vec![MenuItem::new(
        "context",
        words!(
            applications_menu_install = "Install…",
            note = "A menu item of a file that holds an application (an AppImage, an archive): the plan to install it is shown first."
        ),
        "applications",
        20,
        Invocation::new("applications.install").with("pane", pane),
    )]
}
