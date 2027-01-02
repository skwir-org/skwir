//! Uninstalling: the plan that takes applications away, for the user's
//! review. What is the user's own goes to the trash; what one of the
//! system's packages brought is its manager's to remove.

use anyhow::Context as _;
use skwir_core::op::{
    Change, EntryRef, ItemSaid, ItemSteps, Items, Operation, Plan, Tenses, Trash,
};
use skwir_core::plugin::AppRef;
use skwir_core::words;
use skwir_core::words::{Name, Words};

use crate::catalog::{Installed, Removal};

/// Whether `app` is uninstalled from here, as far as its place says.
pub fn uninstalls(app: &Installed) -> bool {
    !matches!(app.removal, Removal::None)
}

/// The plan that uninstalls `apps`, in the app `held`.
///
/// # Errors
/// One that is not uninstalled from here, said why.
pub fn plan(apps: &[&Installed], held: &AppRef) -> anyhow::Result<Plan> {
    let mut steps: Vec<Box<dyn Operation>> = Vec::new();
    let mut each = Vec::new();
    // One that another of them needs goes after it: refused first, it is
    // looked at again once the others were.
    let mut left = apps.to_vec();
    while !left.is_empty() {
        let (before, mut why) = (left.len(), None);
        left.retain(|app| {
            let start = steps.len();
            let taken = steps_of(app, held, &mut steps);
            if taken.is_ok() {
                let said = ItemSaid::Asked(uninstalled(app));
                each.push(ItemSteps { start, said });
                return false;
            }
            steps.truncate(start);
            why = why.take().or(taken.err());
            true
        });
        if let Some(why) = why.filter(|_| left.len() == before) {
            return Err(why);
        }
    }
    let title = match apps {
        [one] => words!(
            applications_uninstall_plan = "uninstall { $name }",
            name = Name(one.app.name.clone()),
            note = "A plan's title: an application uninstalled. Begins in lower case."
        ),
        several => words!(
            applications_uninstall_several = "uninstall { $count ->
                [one] { $count } application
               *[other] { $count } applications
            }",
            count = several.len(),
            note = "A plan's title: applications uninstalled. Begins in lower case."
        ),
    };
    let mut plan = Plan::with_steps(title, steps).with_note(words!(
        applications_note_uninstall =
            "What it keeps in your home folder, its settings and your documents, stays.",
        note = "A note in the review of an uninstall: only the application's own files go."
    ));
    // Said by application, however many files each is.
    plan.items = apps.first().map(|first| {
        Box::new(Items {
            first: uninstalled(first),
            count: apps.len(),
            placed: Vec::new(),
            steps: each,
        })
    });
    Ok(plan.asking_review())
}

/// The steps that take `app` away, added to `steps`.
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        unused_variables,
        reason = "what Flatpak's step reaches the app through"
    )
)]
fn steps_of(
    app: &Installed,
    held: &AppRef,
    steps: &mut Vec<Box<dyn Operation>>,
) -> anyhow::Result<()> {
    let name = &app.app.name;
    match &app.removal {
        #[cfg(target_os = "linux")]
        Removal::Recorded(whose, entry) => {
            let home = crate::record::Home::of(*whose).context("no home folder")?;
            for path in home.owned(entry)? {
                let entry = EntryRef::from_path(&path).with_context(|| gone(name))?;
                steps.push(Box::new(Trash { entry }));
            }
            steps.push(Box::new(crate::steps::Recorded {
                whose: *whose,
                before: Some((**entry).clone()),
                after: None,
            }));
        }
        #[cfg(target_os = "linux")]
        Removal::Flatpak(id) => {
            let step = crate::flatpak::Flatpak::remove(id, name, held.clone());
            // One may bring several entries.
            let there = steps.iter().any(|one| {
                one.as_any()
                    .and_then(|step| step.downcast_ref::<crate::flatpak::Flatpak>())
                    .is_some_and(|step| step.said.id == *id)
            });
            if !there {
                steps.push(Box::new(step));
            }
        }
        #[cfg(target_os = "linux")]
        Removal::Package => {
            use crate::system::{Manager, Package};
            // Known by its file alone: a question to the manager.
            let (manager, package) =
                Manager::owner(app.file()).with_context(|| not_from_here(name))?;
            // One may bring several applications.
            let gone: Vec<&str> = (steps.iter())
                .filter_map(|one| one.as_any()?.downcast_ref::<Package>())
                .map(Package::name)
                .collect();
            if !gone.contains(&package.as_str()) {
                let step = Package::remove(manager, package, name, &gone, held.clone())?;
                steps.push(Box::new(step));
            }
        }
        #[cfg(not(target_os = "linux"))]
        Removal::Bundle => {
            let entry = EntryRef::from_path(app.file()).with_context(|| gone(name))?;
            steps.push(Box::new(Trash { entry }));
        }
        Removal::None => return Err(not_from_here(name).into()),
    }
    Ok(())
}

/// An application uninstalled, whatever steps it takes.
fn uninstalled(app: &Installed) -> Change {
    let name = || Name(app.app.name.clone());
    Change::Metadata {
        path: app.file().to_owned(),
        field: crate::ID.to_owned(),
        words: Some(Tenses {
            will: words!(
                applications_uninstall_one = "uninstall { $name }",
                name = name(),
                note = "What is done to an application, before it is. Begins in lower case."
            ),
            did: words!(
                applications_uninstalled_one = "uninstalled { $name }",
                name = name(),
                note = "What was done to an application. Begins in lower case."
            ),
            already: None,
        }),
    }
}

fn gone(name: &str) -> Words {
    words!(
        applications_gone = "{ $name } is no longer there",
        name = Name(name.to_owned()),
        note = "Why an application is neither started nor uninstalled."
    )
}

fn not_from_here(name: &str) -> Words {
    if cfg!(windows) {
        return words!(
            applications_in_settings = "{ $name } is uninstalled in Windows' Settings, under Apps",
            name = Name(name.to_owned()),
            note = "Why Uninstall does nothing, on Windows."
        );
    }
    words!(
        applications_not_from_here = "{ $name } cannot be uninstalled from here yet: it came with the system, or was put there by hand",
        name = Name(name.to_owned()),
        note = "Why Uninstall does nothing: the application is not one that Skwir, Flatpak for this user, the system's package manager or a Mac's applications folder has."
    )
}
