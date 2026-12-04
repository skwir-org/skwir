//! `cleaners.stale_downloads {older_than_days?}`: files in the user's
//! Downloads folder, and below it, untouched for a while (90 days by
//! default), put in the trash (ADR-095, 7).
//!
//! What is asked is how long a file has lain there untouched: from the
//! later of its modification and its last change (`keys::CHANGED`: its
//! inode's change time, set as it is made, renamed or moved there, which
//! no program sets back; where a system keeps none, its creation). A
//! file's modification time alone may be older than its arrival: an
//! archive extracted there keeps the archive's dates, `wget` gives what
//! it downloads the server's, `mv` and `cp -p` keep theirs. A day here is
//! 24 hours, which a calendar's day of 23 or 25 hours (a clock change)
//! changes nothing of, so the age is a duration from now, not a count of
//! the calendar's days (ADR-017 is for dates the user reads). A download
//! under way changes as it is written, within `watch::QUIET` of now, and
//! the least age asked is a day: it is never taken. Nor is a file dated in
//! the future (a clock set wrong), which no age measures. Links and
//! folders stay: only files are taken.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use skwir_core::fs::watch;

use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::Topic;
use skwir_core::entry::{Entry, Value, keys};
use skwir_core::op::{AsSeen, EntryRef, Look, Operation, Plan, Seen, StepMark, Trash};
use skwir_core::words;
use skwir_core::words::{Name, Words};

use crate::walk::{self, Met, Scope, Stats};

/// Days a download lies untouched before it is taken, unless asked.
pub const DAYS: u32 = 90;

/// A day, as an age counts it.
const DAY: Duration = Duration::from_hours(24);

// What is being written now is younger than the least age asked.
const _: () = assert!(DAY.as_secs() > watch::QUIET.as_secs());

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Args {
    /// How many days (of 24 hours) a file must have lain untouched (not
    /// modified, made, renamed nor moved there) to be taken, at least 1;
    /// 90 when omitted.
    #[serde(default)]
    older_than_days: Option<u32>,
}

/// The command's name.
const NAME: &str = "cleaners.stale_downloads";

pub(crate) fn register(app: &App, lifetime: &CancelToken, scans: &crate::Scans) {
    let (lifetime, scans) = (lifetime.clone(), scans.clone());
    app.commands
        .register::<Args, _>(
            crate::ID,
            Topic::Files,
            NAME,
            words!(
                cleaners_stale_downloads = "Find old downloads to trash",
                note = "A command's title (the palette, F1's list): look in the Downloads folder for files untouched for a long while, and offer to put them in the trash."
            ),
            words!(
                cleaners_stale_downloads_description = "Files in your Downloads folder, and below it, untouched for 90 days (or the days given, 24 hours each): neither modified nor made, renamed or moved there since, whatever date they carry, put in the trash (plan, reviewed). A download still being written is never taken",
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
                    &scans,
                    crate::Cleaner {
                        command: NAME,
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

/// What becomes of a file last touched at `touched` as of `now`, taken
/// once it lay there untouched for more than `older`.
#[derive(Debug, PartialEq, Eq)]
enum Age {
    Taken,
    Young,
    /// Touched after `now`: never taken.
    Unsure,
}

fn age(touched: SystemTime, now: SystemTime, older: Duration) -> Age {
    match now.duration_since(touched) {
        Err(_) => Age::Unsure,
        Ok(lain) if lain > older => Age::Taken,
        Ok(_) => Age::Young,
    }
}

/// When the file `entry` stat-ed was last touched: the later of its
/// modification and its last change, its creation where its system keeps
/// no change time. `None` where it says neither.
fn touched(entry: &Entry) -> Option<SystemTime> {
    let time = |key| entry.metadata.value(key).and_then(Value::as_time);
    let changed = time(keys::CHANGED).or_else(|| time(keys::CREATED));
    match (time(keys::MODIFIED), changed) {
        (Some(modified), Some(changed)) => Some(modified.max(changed)),
        (modified, changed) => modified.or(changed),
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
    // resumed) is left out as the plan applies (`op::seen`). Each marked
    // by how long it went unused (`mark_of`).
    let mut taken: Vec<(EntryRef, Seen, StepMark)> = Vec::new();
    let mut unsure = 0;
    let stats = Stats {
        files: true,
        folders: false,
    };
    walk::walk(scope, folder, stats, cancel, &mut |met| {
        let Met::File { path, entry } = met else {
            return;
        };
        let Some(touched) = touched(&entry) else {
            return;
        };
        match age(touched, now, older) {
            Age::Taken => {
                let Some(look) = Look::of(&entry) else {
                    return;
                };
                let seen = Seen::new().with(path.clone(), look);
                let mark = mark_of(&entry, touched, now, older);
                let entry = EntryRef::new(entry.file(), path).with_only_name(entry.is_only_name());
                taken.push((entry, seen, mark));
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
            [one] Files in { $folder } untouched for more than a day, of 24 hours: neither modified nor made, renamed or moved there since, whatever date they carry.
           *[other] Files in { $folder } untouched for more than { $days } days, of 24 hours each: neither modified nor made, renamed or moved there since, whatever date they carry.
        }",
        days = days,
        folder = folder,
        note = "Said in the review of a plan putting old downloads in the trash: which files it takes. days: the age asked; folder: the Downloads folder's path."
    )];
    if unsure > 0 {
        sentences.push(words!(
            cleaners_stale_unsure = "{ $count ->
                [one] { $count } file dated in the future is left out.
               *[other] { $count } files dated in the future are left out.
            }",
            count = unsure,
            note = "Said in the review of a plan putting old downloads in the trash: files never taken, since a clock set wrong says nothing of their age."
        ));
    }
    let steps: Vec<Box<dyn Operation>> = taken
        .into_iter()
        .map(|(entry, seen, mark)| {
            Box::new(AsSeen::new(Trash { entry }, seen).marked(mark)) as Box<dyn Operation>
        })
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
        note = "An action's title: putting files of the Downloads folder untouched for a long while in the trash. Begins in lower case: said inside other words too (undo move 3 old downloads to the trash)."
    )
}

/// How sure it is that the file `entry`, untouched since `touched`, is an
/// old download as of `now`, taken past `older`, and why: by how long it
/// went unused, neither touched nor opened since (its last access, where
/// its disk keeps it later than its last touch: a disk mounted `noatime`
/// keeps none), sure from twice the age asked. Unsure, under half (what
/// "Leave out the unsure" unchecks), is one opened within the age asked.
fn mark_of(entry: &Entry, touched: SystemTime, now: SystemTime, older: Duration) -> StepMark {
    let days = |since: SystemTime| {
        now.duration_since(since)
            .map_or(0, |lain| lain.as_secs() / DAY.as_secs())
    };
    let opened = entry
        .metadata
        .value(keys::ACCESSED)
        .and_then(Value::as_time)
        .filter(|opened| *opened > touched)
        .map(|opened| opened.min(now));
    let unused = now
        .duration_since(opened.unwrap_or(touched))
        .unwrap_or_default();
    #[allow(clippy::cast_possible_truncation)] // A fraction, kept within 0 and 1.
    let confidence = (unused.as_secs_f64() / (2.0 * older.as_secs_f64())) as f32;
    let reason = match opened {
        Some(opened) => words!(
            cleaners_stale_mark_opened = "{ $days ->
                [one] Untouched for { $days } day
               *[other] Untouched for { $days } days
            }, last opened { $opened ->
                [one] { $opened } day ago
               *[other] { $opened } days ago
            }",
            days = days(touched),
            opened = days(opened),
            note = "Said under a step of the review of a plan putting old downloads in the trash: why this file goes. days: how many days (of 24 hours) since it was last modified, made, renamed or moved there; opened: since it was last opened."
        ),
        None => words!(
            cleaners_stale_mark = "{ $days ->
                [one] Untouched for { $days } day, and not opened since as far as its disk keeps it
               *[other] Untouched for { $days } days, and not opened since as far as its disk keeps it
            }",
            days = days(touched),
            note = "Said under a step of the review of a plan putting old downloads in the trash: why this file goes. days: how many days (of 24 hours) since it was last modified, made, renamed or moved there. Some disks do not keep when a file was opened."
        ),
    };
    StepMark::new(confidence, reason)
}

/// What Activity says while old downloads are looked for in `folder`.
fn working(folder: &Path) -> Words {
    words!(
        cleaners_stale_downloads_working = "Find old downloads in { $folder }",
        folder = Name::of(folder),
        note = "What the window's Activity panel says while files untouched for a long while are looked for in the Downloads folder: folder is its name."
    )
}
