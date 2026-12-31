//! A sync of one folder (ADR-181, 4 and 5): what its files hold here
//! merged with what the machines' notes files say, against what this
//! machine last knew, and the steps that come of it.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::notes::{Over, SetNotes};
use skwir_core::op::{EntryRef, Operation, Tenses};
use skwir_core::words;
use skwir_core::words::{Name, Words};

use crate::base::Learned;
use crate::file::{self, Line};
use crate::merge::{self, How};
use crate::step::{self, Held, Of, Settle, Tell};
use crate::walk;

/// What a sync of one folder found.
#[derive(Default)]
pub(crate) struct Found {
    pub steps: Vec<Box<dyn Operation>>,
    pub left: Left,
}

/// What a sync decided or left, for its review to say.
#[derive(Default)]
pub(crate) struct Left {
    /// Files whose rating or comment was changed on both sides.
    pub decided: usize,
    pub unnamed: usize,
    pub unread: usize,
    /// Why some machines' files were not read.
    pub wrong: Vec<Words>,
}

/// What tells a run of a sync from another, its steps read back from data
/// in another Skwir too: when it was made, the runs of one instant one
/// after the other.
fn run() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = walk::now();
    let last = LAST
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |last| {
            Some(now.max(last + 1))
        })
        .unwrap_or_default();
    now.max(last + 1)
}

/// Merge the folder `of` with the machines' notes files.
///
/// # Errors
/// The shared folder gone or not read, a folder that cannot be read, or a
/// sync stopped.
pub(crate) fn one(app: &App, held: &Held, cancel: &CancelToken, of: &Of) -> anyhow::Result<Found> {
    let place = of.place();
    let there = place.read()?;
    let mut base = held.bases.get(&of.id, &of.folder);
    // Written there before and not there now: a server not mounted, a
    // drive not plugged in, rather than a file to start anew.
    let own = place.own();
    anyhow::ensure!(
        there.own.is_some()
            || base.place.as_ref() != Some(&of.place)
            || std::fs::symlink_metadata(&own).is_ok(),
        words!(
            notes_sync_file_gone = "{ $file } is not there, though this folder was synced with it: connect its server or plug in its drive. To start it anew, take the folder off the list and add it again.",
            file = own.as_path(),
            note = "An error: a sync found this machine's notes file gone from the sync folder. file: its path."
        )
    );
    let first = base.synced == 0 && there.own.is_none();
    if base.synced == 0
        && let Some(own) = &there.own
    {
        // The cache was deleted: this machine's file says what it knew.
        base.lines.clone_from(&own.lines);
    }
    let begun = walk::now();
    let policy = app.notes.policy();
    let here = walk::here(app, &of.folder, &policy, cancel)?;
    let never = Line::default();
    let mut learned = Learned {
        synced: begun,
        ..Learned::default()
    };
    let mut left = Left {
        unnamed: here.unnamed,
        unread: here.unread,
        wrong: there.wrong.into_iter().map(Words::of_error).collect(),
        ..Left::default()
    };
    let run = run();
    let mut steps: Vec<Box<dyn Operation>> = Vec::new();
    let mut tells: Vec<Box<dyn Operation>> = Vec::new();
    let mut changed: Vec<step::Changed> = Vec::new();
    let mut told: BTreeMap<String, Line> = BTreeMap::new();
    // Whether this machine has something to say.
    let mut news = there.own.is_none() && first;
    for (key, found) in &here.files {
        let said = there.lines.get(key).unwrap_or(&never);
        let before = base.lines.get(key).unwrap_or(&never);
        let offered = base.offered.get(key).into_iter().flatten();
        let known = offered.fold(before.clone(), |known, offered| {
            merge::given(&known, offered, &found.notes)
        });
        if known.is_empty() && said.is_empty() && found.notes.is_empty() {
            continue;
        }
        // Before a note missing here is taken for one removed: could all be
        // read, and is it the same file, read from the same places?
        let mut whole = found.notes.clone();
        let mut ours = false;
        if merge::lacks(&found.notes, before) || merge::lacks(&found.notes, &known) {
            // Read again once all can be read: what was half written as the
            // folder was read says more now.
            let again = app.notes.read_path(&found.path, &policy);
            if !app.notes.all_said(&found.path, &policy)
                || !merge::same(&walk::values_of(&again), &found.notes)
            {
                left.unread += 1;
                continue;
            }
            if base.seen.get(key) == Some(&found.seen) {
                ours = EntryRef::from_path(&found.path)
                    .is_some_and(|file| app.notes.as_written(file.id, &found.path, &again));
            } else {
                whole = merge::with_lost(&found.notes, &known);
            }
        }
        // A change found here was made as the file last changed, or since
        // the last sync at the latest where that says nothing (its notes
        // kept where no time was read).
        let at = if merge::same(&found.notes, &known.values()) {
            begun
        } else {
            let noted = found.noted(app);
            if noted > base.synced {
                noted.min(begun)
            } else {
                begun
            }
        };
        let how = How {
            at,
            first,
            ours,
            by_itself: false,
            refused: base.refused.get(key),
        };
        let result = merge::merge(&known, &whole, said, &how);
        left.decided += usize::from(result.decided);
        let now = merge::moved(&known, &result.line, &found.notes);
        news |= merge::is_later(&now, said);
        if now != *before || base.seen.get(key) != Some(&found.seen) {
            learned.know(key, now, &found.notes, &found.seen);
        }
        if !result.removed.is_empty() {
            tells.push(Box::new(Tell {
                of: of.clone(),
                run,
                path: found.path.clone(),
                removed: BTreeMap::from([(key.clone(), result.removed)]),
                held: Some(held.clone()),
            }));
        }
        if merge::same(&found.notes, &result.want) {
            continue;
        }
        // Gone since the walk, it is left.
        let Some(entry) = EntryRef::from_path(&found.path) else {
            continue;
        };
        steps.push(Box::new(edit(
            app,
            entry,
            &policy,
            &found.notes,
            &result.want,
        )));
        changed.push(step::Changed {
            key: key.clone(),
            path: found.path.clone(),
            had: found.notes.clone(),
        });
        told.insert(key.clone(), result.line);
    }
    steps.append(&mut tells);
    if steps.is_empty() && !news {
        // All say the same: known, and what the others say of files not
        // here said again.
        of.tell(held, |base| base.learn(&learned))?;
        return Ok(Found { steps, left });
    }
    held.bases.change(&of.id, &of.folder, |base| {
        for (key, line) in &told {
            base.offer(key, line);
        }
    });
    steps.push(Box::new(Settle {
        of: of.clone(),
        run,
        learned,
        changed,
        told,
        policy,
        held: Some(held.clone()),
    }));
    Ok(Found { steps, left })
}

/// The step giving `entry` the notes `to`, of which it holds `from`: those
/// that change alone.
fn edit(
    app: &App,
    entry: EntryRef,
    policy: &skwir_core::notes::Policy,
    from: &file::Values,
    to: &file::Values,
) -> SetNotes {
    let path = entry.path.clone();
    let name = || Name::of(&path);
    let tags = file::Values {
        rating: from.rating,
        comment: from.comment.clone(),
        ..to.clone()
    };
    let tags = !merge::same(from, &tags);
    let (rating, comment) = (from.rating != to.rating, from.comment != to.comment);
    let mut step = SetNotes::new(Arc::clone(&app.notes), entry, policy.clone()).over(Over {
        tags: from.tags.clone(),
        rating: from.rating,
        comment: from.comment.clone(),
    });
    if tags {
        step = step.tags(to.tags.clone());
    }
    if rating {
        step = step.rating(to.rating);
    }
    if comment {
        step = step.comment(to.comment.clone());
    }
    // One note alone, the step says what it becomes; a tag taken off, that
    // it is.
    let off: Vec<Name> = (from.tags.iter())
        .filter(|tag| !to.has(&file::folded(tag)))
        .map(|tag| Name(tag.clone()))
        .collect();
    if usize::from(tags) + usize::from(rating) + usize::from(comment) > 1 {
        step = step.saying_tenses(Tenses {
            will: words!(
                notes_sync_set_will = "set the notes of { $name } as synced",
                name = name(),
                note = "A step of a sync: a file is given the notes the merge made: two or three of its tags, rating and comment change. Begins in lower case."
            ),
            did: words!(
                notes_sync_set_did = "set the notes of { $name } as synced",
                name = name(),
                note = "What a step of a sync did, said once its plan ran (the past of notes_sync_set_will). Begins in lower case."
            ),
            already: Some(words!(
                notes_sync_set_already = "{ $name } already had the notes synced",
                name = name(),
                note = "A step of a sync found done already."
            )),
        });
    } else if !off.is_empty() {
        let on: Vec<Name> = (to.tags.iter())
            .filter(|tag| !from.has(&file::folded(tag)))
            .map(|tag| Name(tag.clone()))
            .collect();
        step = step.saying_tenses(retagged(&name, &on, &off));
    }
    step
}

/// What a step taking the tags `off` a file, and giving it those `on`,
/// says.
fn retagged(name: &dyn Fn() -> Name, on: &[Name], off: &[Name]) -> Tenses {
    let list = |tags: &[Name]| words::List::and(tags.iter().map(|tag| Name(tag.0.clone())));
    if on.is_empty() {
        return Tenses {
            will: words!(
                notes_sync_untag_will = "take { $tags } off { $name }",
                tags = list(off),
                name = name(),
                note = "A step of a sync: a file loses tags, removed on another machine. tags: their names, as a list. Begins in lower case."
            ),
            did: words!(
                notes_sync_untag_did = "took { $tags } off { $name }",
                tags = list(off),
                name = name(),
                note = "What a step of a sync did, said once its plan ran. Begins in lower case."
            ),
            already: None,
        };
    }
    Tenses {
        will: words!(
            notes_sync_retag_will = "tag { $name } { $tags }, and take { $gone } off it",
            name = name(),
            tags = list(on),
            gone = list(off),
            note = "A step of a sync: a file is given tags and loses others, as on another machine. tags, gone: their names, as lists. Begins in lower case."
        ),
        did: words!(
            notes_sync_retag_did = "tagged { $name } { $tags }, and took { $gone } off it",
            name = name(),
            tags = list(on),
            gone = list(off),
            note = "What a step of a sync did, said once its plan ran. Begins in lower case."
        ),
        already: None,
    }
}
