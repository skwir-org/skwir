//! A sync of one folder (ADR-181, 4 and 5): what its files hold here
//! merged with what the machines' notes files say, against what this
//! machine last knew, and the steps that come of it.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::metadata::TAG_EXCLUSIVE_SETTING;
use skwir_core::notes::{Over, SetNotes};
use skwir_core::op::{EntryRef, Operation, Tenses};
use skwir_core::words;
use skwir_core::words::{Name, Words};

use crate::base::{Base, Learned, Waiting};
use crate::edits::{Edits, Untold};
use crate::file::{self, Line};
use crate::merge::{self, Came, How};
use crate::step::{self, Held, Of, Settle, Tell};
use crate::walk::{self, Reading, Seen, Since, These};

/// What a sync of one folder found.
#[derive(Default)]
pub(crate) struct Found {
    pub steps: Vec<Box<dyn Operation>>,
    pub left: Left,
    /// The files the steps give notes.
    pub gives: Vec<String>,
    /// Never synced, and nobody looks over this sync: nothing was done.
    pub first: bool,
}

/// How a sync is asked.
pub(crate) struct Ask<'a> {
    /// Nobody looks over it (ADR-181, 6).
    pub by_itself: bool,
    pub reading: Asked,
    /// Set once every file was looked at, whatever fails after.
    pub walked: &'a Cell<bool>,
}

/// Which files are looked at.
#[derive(Clone)]
pub(crate) enum Asked {
    Whole,
    /// Those whose change times moved, and these.
    Changed(These),
    /// These alone, and those another machine said something new of.
    These(These),
}

/// What a sync decided or left, for its review to say.
#[derive(Default)]
pub(crate) struct Left {
    /// Files whose rating or comment was changed on both sides.
    pub decided: usize,
    pub unnamed: usize,
    pub unread: usize,
    /// Files whose notes went missing here, left to be looked over.
    pub waits: usize,
    /// The other machines whose files were read.
    pub others: usize,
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

/// Merge the folder `of` with the machines' notes files; again where a
/// place notes are kept in came, or went, while they were read (a plugin
/// turned off): what could no more be read there is not gone.
///
/// # Errors
/// The shared folder gone or not read, a folder that cannot be read, or a
/// sync stopped.
pub(crate) fn one(
    app: &App,
    held: &Held,
    cancel: &CancelToken,
    of: &Of,
    ask: &Ask<'_>,
) -> anyhow::Result<Found> {
    loop {
        if let Some(found) = merged(app, held, cancel, of, ask)? {
            return Ok(found);
        }
        anyhow::ensure!(!cancel.is_cancelled(), walk::cancelled());
    }
}

/// `None` where what is read changed under it.
fn merged(
    app: &App,
    held: &Held,
    cancel: &CancelToken,
    of: &Of,
    ask: &Ask<'_>,
) -> anyhow::Result<Option<Found>> {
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
    if first && ask.by_itself {
        return Ok(Some(Found {
            first,
            ..Found::default()
        }));
    }
    if base.synced == 0
        && let Some(own) = &there.own
    {
        // The cache was deleted: this machine's file says what it knew.
        base.lines.clone_from(&own.lines);
    }
    let begun = walk::now();
    let stores = app.notes.revision();
    let policy = app.notes.policy();
    let untold = held.bases.edits(&of.id, &of.folder);
    let reading = reading(ask.reading.clone(), &base, &there.lines, &untold, begun);
    let here = walk::here(app, &of.folder, &policy, cancel, &reading)?;
    // Those made as the files were read too.
    let mut untold = held.bases.edits(&of.id, &of.folder);
    let whole = !matches!(reading, Reading::These(_));
    ask.walked.set(whole);
    let came = Moves::among(&base, &here, reading.these(), &of.folder);
    let never = Line::default();
    let mut learned = Learned::default();
    if whole {
        learned.synced = begun;
        learned.folders.clone_from(&here.folders);
    }
    let mut waiting = Waiting::default();
    let mut left = Left {
        unnamed: here.unnamed,
        unread: here.unread.len(),
        others: there.others.len(),
        wrong: there.wrong.into_iter().map(Words::of_error).collect(),
        ..Left::default()
    };
    let single: Vec<String> = app.settings.get(TAG_EXCLUSIVE_SETTING).unwrap_or_default();
    let run = run();
    let mut steps: Vec<Box<dyn Operation>> = Vec::new();
    let mut tells: Vec<Box<dyn Operation>> = Vec::new();
    let mut changed: Vec<step::Changed> = Vec::new();
    let mut told: BTreeMap<String, Line> = BTreeMap::new();
    // Whether this machine has something to say.
    let mut news = there.own.is_none() && first;
    for (key, found) in &here.files {
        let said = there.lines.get(key).unwrap_or(&never);
        let from = came.from.get(key.as_str()).copied();
        let mut edits = untold.remove(key).unwrap_or_default();
        if let Some(from) = from
            && let Some(made) = untold.remove(from)
        {
            learned.edits.insert(from.to_owned(), begun);
            edits.take(made);
        }
        let known = base.lines.get(key).unwrap_or(&never);
        // Its notes were said of its former name, and something is of the
        // present one, where nothing here had it: that stands.
        let free = base.seen.get(key).is_none_or(Seen::is_gone);
        let given =
            from.filter(|from| base.given.contains(*from) && free && merge::is_later(said, known));
        let given = given.and_then(|from| base.lines.get(from));
        // Found under another name, its notes are those it had there.
        let brought = from.filter(|_| given.is_none()).map(|from| {
            let other = base.seen.contains_key(key).then_some(known);
            let own = base.lines.get(from).unwrap_or(&never);
            merge::brought(own, other.unwrap_or(&never))
        });
        let before = brought.as_ref().unwrap_or(known);
        if edits != Edits::default() {
            // One made since is told by the next sync too.
            learned.edits.insert(key.clone(), begun);
        }
        if before.is_empty() && said.is_empty() && found.notes.is_empty() {
            continue;
        }
        let was = from.unwrap_or(key);
        let refused = base.refused.get(was);
        let offered = base.offered.get(was).into_iter().flatten();
        let own = edits.rating.map(|(rating, _)| rating);
        let notes = if own == Some(found.notes.rating) {
            found.notes.clone()
        } else {
            let refused = refused.map(|refused| refused.line.rating.value);
            // Not as known, what the machines say now may be what it was
            // given, by a plan stopped since.
            let new = found.notes.rating != before.rating.value;
            let said = new.then_some(said.rating.value).flatten();
            let told = [own.flatten(), before.rating.value, refused.flatten()];
            let told = told
                .into_iter()
                .chain(offered.clone().map(|line| line.rating.value));
            merge::as_told(&found.notes, told.chain([said]), |rating| {
                app.notes.rating_read(&found.raters, rating)
            })
        };
        let known = offered.fold(before.clone(), |known, offered| {
            merge::given(&known, offered, &notes)
        });
        // Before a note missing here is taken for one removed: could all be
        // read?
        if merge::lacks(&notes, before) || merge::lacks(&notes, &known) {
            // Read again once all can be read: what was half written as the
            // folder was read says more now.
            let again = app.notes.read_path(&found.path, &policy);
            if !app.notes.all_said(&found.path, &policy)
                || !merge::same(&walk::values_of(&again), &found.notes)
            {
                left.unread += 1;
                waiting.unread.insert(key.clone());
                learned.edits.remove(key);
                learned.edits.remove(was);
                continue;
            }
        }
        // A change found here was made as the file last changed, or since
        // the last sync at the latest where that says nothing (its notes
        // kept where no time was read).
        let at = if merge::same(&notes, &known.values()) {
            begun
        } else {
            let changed_at = found.noted(app, base.synced);
            changed_at.map_or(begun, |at| at.min(begun))
        };
        let how = How {
            at,
            first,
            came: came.of(&base, key, found, said),
            edits: &edits,
            by_itself: ask.by_itself,
            refused,
        };
        let apart = given.map(|given| merge::apart(&notes, given, &known));
        let held_here = apart.as_ref().unwrap_or(&notes);
        let mut result = merge::merge(&known, held_here, said, &how);
        merge::one_of_each(&mut result, held_here, said, &single);
        left.decided += usize::from(result.decided);
        if result.waits {
            waiting.waiting.insert(key.clone());
        }
        let now = merge::moved(&known, &result.line, &notes);
        if merge::is_later(&now, said) {
            news = true;
            learned.ours.insert(key.clone());
        }
        if base.lines.get(key) != Some(&now) || base.seen.get(key) != Some(&found.seen) {
            learned.know(key, now, &notes, &found.seen);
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
        if merge::same(&notes, &result.want) {
            continue;
        }
        // Gone since the walk, it is left.
        let Some(entry) = EntryRef::from_path(&found.path) else {
            continue;
        };
        let told_here = merge::as_given(&result.line, &result.want);
        if result.want.rating == notes.rating {
            result.want.rating = found.notes.rating;
        }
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
            had: notes,
        });
        told.insert(key.clone(), told_here);
    }
    if whole {
        // Of files no more there.
        untold.retain(|key, _| !here.unread.contains(key));
        let gone = untold.into_keys().map(|key| (key, begun));
        learned.edits.extend(gone);
    }
    let moved = came.from.iter();
    learned.moved = moved
        .map(|(to, from)| ((*to).to_owned(), (*from).to_owned()))
        .collect();
    for key in came.gone {
        learned.seen.insert(key, Seen::gone());
    }
    anyhow::ensure!(!cancel.is_cancelled(), walk::cancelled());
    if app.notes.revision() != stores {
        return Ok(None);
    }
    steps.append(&mut tells);
    left.waits = waiting.waiting.len();
    waiting.unread.extend(here.unread);
    learned.left = Some(waiting);
    if steps.is_empty() && !news {
        // All say the same: known, and what the others say of files not
        // here said again.
        of.learn(held, &learned, |_| {})?;
        return Ok(Some(Found {
            left,
            first,
            ..Found::default()
        }));
    }
    let offer = |base: &mut Base| {
        for (key, line) in &told {
            base.offer(key, line);
        }
    };
    if ask.by_itself {
        // What is new here is told now, whatever becomes of the steps that
        // change the files here; with none, no plan is made of it.
        of.learn(held, &learned, offer)?;
        learned = Learned::default();
        if steps.is_empty() {
            return Ok(Some(Found {
                left,
                first,
                ..Found::default()
            }));
        }
    } else {
        held.bases.change(&of.id, &of.folder, offer);
    }
    let gives = told.keys().cloned().collect();
    steps.push(Box::new(Settle {
        of: of.clone(),
        run,
        learned,
        changed,
        told,
        policy,
        held: Some(held.clone()),
    }));
    Ok(Some(Found {
        steps,
        left,
        gives,
        first,
    }))
}

/// The files known here that changed names, their notes with them.
struct Moves<'a> {
    /// Those found under a name where another was known, or none, and not
    /// under their own any more: that one, by the name each has now. One
    /// found under a second name (a hard link) did not move.
    from: BTreeMap<&'a str, &'a str>,
    /// The names of files that hold notes, left with nothing there.
    gone: Vec<String>,
    /// What Skwir itself moved.
    these: Option<&'a These>,
}

impl<'a> Moves<'a> {
    fn among(
        base: &'a Base,
        here: &'a walk::Here,
        these: Option<&'a These>,
        root: &Path,
    ) -> Moves<'a> {
        let known_at =
            |key: &str, seen: &Seen| base.seen.get(key).is_some_and(|k| k.same_file(seen));
        let mut newly: HashMap<&str, (&str, &Path)> = (here.files.iter())
            .filter(|(key, found)| !known_at(key, &found.seen))
            .filter_map(|(key, found)| {
                Some((found.seen.lasting()?, (key.as_str(), found.path.as_path())))
            })
            .collect();
        let mut moves = Moves {
            from: BTreeMap::new(),
            gone: Vec::new(),
            these,
        };
        let id = |path: &Path| EntryRef::from_path(path).map(|entry| entry.id);
        for (key, seen) in &base.seen {
            let found = seen.lasting().and_then(|file| newly.get(file).copied());
            let left = these.is_some_and(|these| walk::is_below(&these.left, key));
            if found.is_none() && !left {
                continue;
            }
            let now = id(&root.join(key));
            if let Some((to, path)) = found {
                if now.is_some() && now == id(path) {
                    newly.remove(seen.lasting().unwrap_or_default());
                    continue;
                }
                moves.from.insert(to, key);
            }
            if now.is_none() {
                moves.gone.push(key.clone());
            }
        }
        moves
    }

    /// How the file `found` came to hold what it holds, at `key`.
    fn of(&self, base: &Base, key: &str, found: &walk::Found, said: &Line) -> Came {
        if let Some(from) = self.from.get(key) {
            // What it lacks of its own notes was lost on the way.
            return if base.seen.get(*from) == Some(&found.seen) {
                Came::Known
            } else {
                Came::Elsewhere
            };
        }
        let these = |of: fn(&These) -> &BTreeSet<String>| {
            (self.these).is_some_and(|these| walk::is_below(of(these), key))
        };
        let (left, put) = (these(|these| &these.left), these(|these| &these.below));
        if left && put {
            return Came::Moved;
        }
        let seen = base.seen.get(key);
        let Some(seen) = seen else {
            // Not known by a sync that would have known it, or born since.
            let met = base.lines.contains_key(key)
                || base.refused.contains_key(key)
                || base.offered.contains_key(key);
            // One born before it was there, without notes.
            let old = (1..=base.synced).contains(&found.born);
            let missed = !said.is_empty() && said.latest() <= base.synced && !old;
            let since = base.synced > 0 && !met && (missed || found.born > base.synced);
            return match (since, met) {
                (true, _) => Came::Since,
                // Its notes were never all read as known: what is missing
                // was lost.
                (false, true) => Came::Elsewhere,
                (false, false) => Came::Known,
            };
        };
        if seen.is_gone() || left {
            Came::InPlace
        } else if !seen.same_file(&found.seen) {
            Came::Since
        } else if *seen != found.seen {
            Came::Elsewhere
        } else {
            Came::Known
        }
    }
}

/// What is read for `asked`: what was left the last time too, what the
/// user edited that was not told (`untold`), and the files another machine's notes file (`said`) says something new of, but
/// for what was refused of it.
fn reading(
    asked: Asked,
    base: &Base,
    said: &BTreeMap<String, Line>,
    untold: &Untold,
    begun: u64,
) -> Reading {
    let never = Line::default();
    let with = |mut these: These| {
        these.keys.extend(base.waiting.iter().cloned());
        these.keys.extend(base.unread.iter().cloned());
        these.keys.extend(untold.keys().cloned());
        for (key, line) in said {
            let known = base.lines.get(key).unwrap_or(&never);
            let refused = base.refused.get(key).map(|refused| &refused.line);
            if merge::is_later(line, known)
                && refused.is_none_or(|refused| merge::is_later(line, refused))
            {
                these.keys.insert(key.clone());
            }
        }
        these
    };
    match asked {
        // Told by times, but for a clock set back since.
        Asked::Changed(these) if (1..=begun).contains(&base.synced) => Reading::Changed(Since {
            at: base.synced,
            folders: base.folders.clone(),
            noted: base.lines.keys().cloned().collect(),
            these: with(these),
        }),
        Asked::Whole | Asked::Changed(_) => Reading::Whole,
        Asked::These(these) => Reading::These(with(these)),
    }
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
    step = step.elsewhere();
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
            will: if to.is_empty() {
                words!(
                    notes_sync_clear_will = "remove the notes of { $name }",
                    name = name(),
                    note = "A step of a sync: a file loses its tags, its rating and its comment, removed on another machine. Begins in lower case."
                )
            } else {
                words!(
                    notes_sync_set_will = "set the notes of { $name }: { $notes }",
                    name = name(),
                    notes = shown(to),
                    note = "A step of a sync: a file is given the notes the merge made: two or three of its tags, rating and comment change. notes: its tags, its rating in stars and its comment, as they will be. Begins in lower case."
                )
            },
            did: if to.is_empty() {
                words!(
                    notes_sync_clear_did = "removed the notes of { $name }",
                    name = name(),
                    note = "What a step of a sync did, said once its plan ran. Begins in lower case."
                )
            } else {
                words!(
                    notes_sync_set_did = "set the notes of { $name }: { $notes }",
                    name = name(),
                    notes = shown(to),
                    note = "What a step of a sync did, said once its plan ran (the past of notes_sync_set_will). Begins in lower case."
                )
            },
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

/// Notes as a review shows them: the tags, the stars, the comment's first
/// line.
fn shown(notes: &file::Values) -> String {
    let stars = notes.rating.filter(|rating| *rating > 0).map(|rating| {
        let half = if rating % 2 == 1 { "½" } else { "" };
        "★".repeat(usize::try_from(rating / 2).unwrap_or(0).min(5)) + half
    });
    let comment = notes.comment.as_deref().and_then(|text| {
        let line = text.lines().find(|line| !line.trim().is_empty())?.trim();
        let cut: String = line.chars().take(60).collect();
        let whole = cut.len() == text.trim().len();
        Some(if whole { cut } else { cut + "…" })
    });
    let tags = (!notes.tags.is_empty()).then(|| notes.tags.join(", "));
    let parts: Vec<String> = [tags, stars, comment].into_iter().flatten().collect();
    parts.join(" · ")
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
