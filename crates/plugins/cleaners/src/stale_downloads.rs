//! `cleaners.stale_downloads {older_than_days?}`: files in the user's
//! Downloads folder, and below it, not modified for a while (90 days by
//! default), put in the trash (ADR-095, 7).
//!
//! A day here is 24 hours: what is asked is how long a file has lain
//! there, which a calendar's day of 23 or 25 hours (a clock change)
//! changes nothing of, so the age is a duration from now, not a count of
//! the calendar's days (ADR-017 is for dates the user reads). A file being
//! written (`keys::WRITING`: a download under way) is never taken, nor one
//! modified in the future (a clock set wrong), which no age measures.
//! Links and folders stay: only files are taken.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::Topic;
use skwir_core::entry::{Value, keys};
use skwir_core::op::{AsSeen, EntryRef, Look, Operation, Plan, Seen, Trash};
use skwir_core::words;
use skwir_core::words::{Name, Words};

use crate::walk::{self, Met, Scope, Stats};

/// Days a download lies untouched before it is taken, unless asked.
pub const DAYS: u32 = 90;

/// A day, as an age counts it.
const DAY: Duration = Duration::from_hours(24);

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Args {
    /// How many days (of 24 hours) a file must have gone unmodified to be
    /// taken, at least 1; 90 when omitted.
    #[serde(default)]
    older_than_days: Option<u32>,
}

pub(crate) fn register(app: &App, lifetime: &CancelToken) {
    let lifetime = lifetime.clone();
    app.commands
        .register::<Args, _>(
            crate::ID,
            Topic::Files,
            "cleaners.stale_downloads",
            words!(
                cleaners_stale_downloads = "Find old downloads to trash",
                note = "A command's title (the palette, F1's list): look in the Downloads folder for files not modified for a long while, and offer to put them in the trash."
            ),
            words!(
                cleaners_stale_downloads_description = "Files in your Downloads folder, and below it, not modified for 90 days (or the days given, 24 hours each), put in the trash (plan, reviewed). A download still being written is never taken",
                note = "What the command Find old downloads to trash does, read by agents and in F1's list of actions."
            ),
            move |args, app| {
                let days = args.older_than_days.unwrap_or(DAYS);
                anyhow::ensure!(
                    days > 0,
                    words!(
                        cleaners_stale_no_days = "older_than_days is at least 1",
                        note = "An error said to an agent or a script that asked for old downloads with an age of 0 days: older_than_days is the argument's name, as written."
                    )
                );
                let scope = Scope {
                    left_out: app.left_out(),
                    privacy: app.privacy(),
                };
                crate::planned(
                    app,
                    &lifetime,
                    crate::Cleaner {
                        folder: Box::new(downloads),
                        title: working,
                        make: Box::new(move |downloads, task| {
                            plan(
                                &scope,
                                downloads,
                                days,
                                SystemTime::now(),
                                task.cancel_token(),
                            )
                        }),
                    },
                )
            },
        )
        .plans();
}

/// The user's Downloads folder (XDG's `download`, the system's own
/// elsewhere).
///
/// # Errors
/// When there is none.
fn downloads() -> anyhow::Result<PathBuf> {
    skwir_platform::places::user_dirs()
        .into_iter()
        .find(|dir| dir.kind == "download")
        .map(|dir| dir.path)
        .ok_or_else(|| {
            words!(
                cleaners_no_downloads = "there is no Downloads folder",
                note = "An error: old downloads were asked for, and the desktop names no Downloads folder, or it is not there."
            )
            .into()
        })
}

/// What becomes of a file modified at `modified` as of `now`, taken once
/// it lay there for more than `older`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Age {
    Taken,
    Young,
    /// Modified after `now`, or being written: never taken.
    Unsure,
}

pub(crate) fn age(modified: SystemTime, writing: bool, now: SystemTime, older: Duration) -> Age {
    if writing {
        return Age::Unsure;
    }
    match now.duration_since(modified) {
        Err(_) => Age::Unsure,
        Ok(lain) if lain > older => Age::Taken,
        Ok(_) => Age::Young,
    }
}

/// The plan of what lay in `folder` for more than `days` days as of
/// `now`. In `folder`'s lane.
///
/// # Errors
/// When the walk fails, or nothing is that old.
pub(crate) fn plan(
    scope: &Scope,
    folder: &Path,
    days: u32,
    now: SystemTime,
    cancel: &CancelToken,
) -> anyhow::Result<Plan> {
    let older = DAY * days;
    // Each taken as it was seen: one written to since (a download
    // resumed) is left out as the plan applies (`op::seen`).
    let mut taken: Vec<(EntryRef, Seen)> = Vec::new();
    let mut unsure = 0;
    let stats = Stats {
        files: true,
        folders: false,
    };
    walk::walk(scope, folder, stats, cancel, &mut |met| {
        let Met::File { path, entry } = met else {
            return;
        };
        let Some(modified) = entry
            .metadata
            .value(keys::MODIFIED)
            .and_then(Value::as_time)
        else {
            return;
        };
        let writing = entry.metadata.value(keys::WRITING) == Some(&Value::Bool(true));
        match age(modified, writing, now, older) {
            Age::Taken => {
                let Some(look) = Look::of(&entry) else {
                    return;
                };
                let seen = Seen::new().with(path.clone(), look);
                let entry = EntryRef::new(entry.file(), path).with_only_name(entry.is_only_name());
                taken.push((entry, seen));
            }
            Age::Unsure => unsure += 1,
            Age::Young => {}
        }
    })?;
    anyhow::ensure!(
        !taken.is_empty(),
        words!(
            cleaners_stale_none = "{ $days ->
                [one] nothing in { $folder } is older than a day
               *[other] nothing in { $folder } is older than { $days } days
            }",
            days = days,
            folder = folder,
            note = "An error: a search for old downloads found none. days: the age asked, in days of 24 hours; folder: the Downloads folder's path."
        )
    );
    taken.sort_unstable_by(|a, b| a.0.path.cmp(&b.0.path));
    let mut sentences = vec![words!(
        cleaners_stale_note = "{ $days ->
            [one] Files in { $folder } not modified for more than a day, of 24 hours.
           *[other] Files in { $folder } not modified for more than { $days } days, of 24 hours each.
        }",
        days = days,
        folder = folder,
        note = "Said in the review of a plan putting old downloads in the trash: which files it takes. days: the age asked; folder: the Downloads folder's path."
    )];
    if unsure > 0 {
        sentences.push(words!(
            cleaners_stale_unsure = "{ $count ->
                [one] { $count } file being written, or dated in the future, is left out.
               *[other] { $count } files being written, or dated in the future, are left out.
            }",
            count = unsure,
            note = "Said in the review of a plan putting old downloads in the trash: files never taken, since a download under way or a clock set wrong says nothing of their age."
        ));
    }
    let steps: Vec<Box<dyn Operation>> = taken
        .into_iter()
        .map(|(entry, seen)| Box::new(AsSeen::new(Trash { entry }, seen)) as Box<dyn Operation>)
        .collect();
    let plan = Plan::with_steps(title(steps.len()), steps);
    Ok(match crate::note_of(sentences) {
        Some(note) => plan.with_note(note),
        None => plan,
    })
}

fn title(count: usize) -> Words {
    words!(
        cleaners_stale_title = "{ $count ->
            [one] move { $count } old download to the trash
           *[other] move { $count } old downloads to the trash
        }",
        count = count,
        note = "An action's title: putting files of the Downloads folder not modified for a long while in the trash. Begins in lower case: said inside other words too (undo move 3 old downloads to the trash)."
    )
}

/// What Activity says while old downloads are looked for in `folder`.
fn working(folder: &Path) -> Words {
    words!(
        cleaners_stale_downloads_working = "Find old downloads in { $folder }",
        folder = Name::of(folder),
        note = "What the window's Activity panel says while files not modified for a long while are looked for in the Downloads folder: folder is its name."
    )
}
