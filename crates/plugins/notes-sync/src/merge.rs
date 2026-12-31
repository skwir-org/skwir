//! The merge of one file's notes (ADR-181, 4): what the file holds here,
//! what the machines' notes files say (`there`), and what this machine
//! last knew of it (the base). What differs here from the base was changed
//! here since, and stands beside when; of two changes the later stands, on
//! every machine alike. So a notes file that says less than the base (an
//! older copy, a file emptied) takes nothing away: only a removal written
//! as one does.

use std::collections::{BTreeMap, BTreeSet};

use skwir_core::metadata::exclusive_category;

use crate::file::{Line, Stamped, Tag, Values, folded};

/// What was offered a file here and it does not hold: a step left out of
/// the review, one that failed, one undone. It is not given again by
/// itself while both sides stay as they were.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Refused {
    /// What was offered.
    pub line: Line,
    /// What the file held then.
    pub here: Values,
}

/// How a file's notes are merged.
#[derive(Clone, Copy)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is one thing known of the file, none a state of another"
)]
pub(crate) struct How<'a> {
    /// When what differs here from the base was changed, as far as is
    /// known.
    pub at: u64,
    /// Nothing is known of the folder: its first sync here.
    pub first: bool,
    /// Its notes are as Skwir last wrote them: what is missing was removed
    /// in Skwir.
    pub ours: bool,
    /// The file came here since, with notes of its own (an old copy put
    /// back, one downloaded again): when they were given is not known, and
    /// what the machines said of it stands.
    pub foreign: bool,
    /// Nobody looks over what is done: what went missing outside Skwir
    /// waits, and what was refused is not offered again.
    pub by_itself: bool,
    pub refused: Option<&'a Refused>,
}

/// What a merge decided.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Merged {
    /// What every machine is told of the file.
    pub line: Line,
    /// The notes the file is to have here.
    pub want: Values,
    /// Notes missing here though nobody removed them in Skwir, told as
    /// removed: only once looked over. `line` says them as they were.
    pub removed: Line,
    /// The same, left waiting to be looked over.
    pub waits: bool,
    /// The rating or the comment was changed here and elsewhere since the
    /// base, to different values: the later stands.
    pub decided: bool,
}

/// Merge `here` (the file's notes on this machine) with `there` (what the
/// notes files say of it), against `base` (empty where nothing is known).
pub(crate) fn merge(base: &Line, here: &Values, there: &Line, how: &How<'_>) -> Merged {
    let mut merged = Merged {
        line: Line {
            rest: there.rest.clone(),
            ..Line::default()
        },
        ..Merged::default()
    };
    let folded_here: Vec<(String, &String)> = here.tags.iter().map(|t| (folded(t), t)).collect();
    let keys: BTreeSet<&String> = folded_here
        .iter()
        .map(|(key, _)| key)
        .chain(base.tags.keys())
        .chain(there.tags.keys())
        .collect();
    let never = Tag::default();
    for key in keys {
        let spelled = folded_here.iter().find(|(k, _)| k == key).map(|(_, t)| *t);
        let (b, t) = (base.tags.get(key), there.tags.get(key));
        let refused = how.refused.map(|refused| {
            let line = refused.line.tags.get(key).unwrap_or(&never);
            (&line.given, refused.here.has(key).then_some(()))
        });
        let one = settled(
            &b.unwrap_or(&never).given,
            spelled.map(|_| &()),
            &t.unwrap_or(&never).given,
            refused,
            how,
        );
        // One spelling, the notes files': two machines writing it each its
        // own way would never agree.
        let name = t.or(b).map(|tag| &tag.name).or(spelled);
        let name = name.unwrap_or(key).clone();
        if one.want.is_some() {
            merged.want.tags.push(name.clone());
        }
        if let Some(given) = one.removed {
            let name = name.clone();
            merged.removed.tags.insert(key.clone(), Tag { name, given });
        }
        merged.waits |= one.waits;
        merged.line.tags.insert(
            key.clone(),
            Tag {
                name,
                given: one.told,
            },
        );
    }
    let refused = how.refused.map(|r| (&r.line.rating, r.here.rating));
    let held_rounded = (how.refused).is_some_and(|r| rounded(r.line.rating.value, r.here.rating));
    let how_rated = How {
        by_itself: how.by_itself || held_rounded,
        ..*how
    };
    let rating = settled(
        &base.rating,
        here.rating.as_ref(),
        &there.rating,
        refused,
        &how_rated,
    );
    let refused = (how.refused).map(|r| (&r.line.comment, r.here.comment.clone()));
    let comment = settled(
        &base.comment,
        here.comment.as_ref(),
        &there.comment,
        refused,
        how,
    );
    merged.decided = rating.decided || comment.decided;
    merged.waits |= rating.waits || comment.waits;
    merged.line.rating = rating.told;
    merged.want.rating = rating.want;
    merged.removed.rating = rating.removed.unwrap_or_default();
    merged.line.comment = comment.told;
    merged.want.comment = comment.want;
    merged.removed.comment = comment.removed.unwrap_or_default();
    merged
}

/// One note merged.
struct Settled<T> {
    told: Stamped<T>,
    want: Option<T>,
    removed: Option<Stamped<T>>,
    waits: bool,
    decided: bool,
}

impl<T: Clone> Settled<T> {
    /// Told as `told`, and held here so.
    fn as_told(told: Stamped<T>) -> Self {
        Settled {
            want: told.value.clone(),
            told,
            removed: None,
            waits: false,
            decided: false,
        }
    }
}

fn settled<T: Clone + Ord>(
    base: &Stamped<T>,
    here: Option<&T>,
    there: &Stamped<T>,
    refused: Option<(&Stamped<T>, Option<T>)>,
    how: &How<'_>,
) -> Settled<T> {
    // Refused, and neither side changed it since.
    if how.by_itself
        && let Some((offered, held)) = refused
        && offered.at > 0
        && offered == there
        && held.as_ref() == here
    {
        return Settled {
            want: held,
            ..Settled::as_told(there.clone())
        };
    }
    // Not changed here since: the later of the two.
    if here == base.value.as_ref() {
        return Settled::as_told(base.max(there).clone());
    }
    let news = there > base;
    // Changed alike there, or already told there by a sync that did not
    // end.
    if news && here == there.value.as_ref() {
        return Settled::as_told(there.clone());
    }
    if here.is_none() && !how.ours {
        // Missing, removed by nobody Skwir knows of. What another machine
        // says since is later than what is known here.
        if news {
            return Settled::as_told(there.clone());
        }
        return Settled {
            told: base.clone(),
            want: None,
            removed: (!how.by_itself).then(|| Stamped::changed(None, how.at, base.at)),
            waits: how.by_itself,
            decided: false,
        };
    }
    if how.foreign && base.at.max(there.at) > 0 {
        return Settled {
            decided: true,
            ..Settled::as_told(base.max(there).clone())
        };
    }
    if how.first && there.at > 0 {
        // When it was noted here is not known, a copy of a library made
        // today holding last year's ratings: the machines that met keep
        // theirs. What they removed and is here is given again: a first
        // sync drops nothing.
        return if there.value.is_some() {
            Settled {
                decided: true,
                ..Settled::as_told(there.clone())
            }
        } else {
            Settled::as_told(Stamped::changed(here.cloned(), how.at, there.at))
        };
    }
    let mine = Stamped::changed(here.cloned(), how.at, base.at);
    Settled {
        decided: news,
        ..Settled::as_told(if news && *there > mine {
            there.clone()
        } else {
            mine
        })
    }
}

/// Of the tags given apart on two machines in one of the categories
/// holding one tag at a time (`single`), the latest stands and the others
/// are removed: said alike by every machine that knows both. A file that
/// held several already, here or as the machines say, keeps them.
pub(crate) fn one_of_each(merged: &mut Merged, here: &Values, there: &Line, single: &[String]) {
    let category = |tag: &str| exclusive_category(tag, single).map(folded);
    let several = |tags: &[String], of: &str| {
        let within = tags
            .iter()
            .filter(|tag| category(tag).as_deref() == Some(of));
        within.count() > 1
    };
    let mut held: BTreeMap<String, Vec<(Stamped<()>, String)>> = BTreeMap::new();
    for (key, tag) in &merged.line.tags {
        if tag.given.value.is_some()
            && merged.want.has(key)
            && let Some(of) = category(&tag.name)
        {
            held.entry(of)
                .or_default()
                .push((tag.given.clone(), key.clone()));
        }
    }
    let said = there.values().tags;
    for (of, mut tags) in held {
        if tags.len() < 2 || several(&here.tags, &of) || several(&said, &of) {
            continue;
        }
        tags.sort();
        let Some((latest, _)) = tags.pop() else {
            continue;
        };
        for (given, key) in tags {
            if let Some(tag) = merged.line.tags.get_mut(&key) {
                tag.given = Stamped::changed(None, latest.at, given.at);
            }
            merged.want.tags.retain(|tag| folded(tag) != key);
        }
    }
}

/// `base` with what a sync's plan gave the file from the notes files' line
/// (`offered`) and the base was not told of, its last step never run
/// (cancelled, left out): a note here that is no more the base's but the
/// offered one was given, not changed here.
pub(crate) fn given(base: &Line, offered: &Line, here: &Values) -> Line {
    let mut line = base.clone();
    for (key, tag) in &offered.tags {
        let known = base.tags.get(key).map(|tag| &tag.given);
        let has = here.has(key);
        let new = known.is_none_or(|known| known.value.is_some() != has && known.at < tag.given.at);
        if new && has == tag.given.value.is_some() {
            line.tags.insert(key.clone(), tag.clone());
        }
    }
    if here.rating != base.rating.value
        && here.rating == offered.rating.value
        && base.rating.at < offered.rating.at
    {
        line.rating = offered.rating.clone();
    }
    if here.comment != base.comment.value
        && here.comment == offered.comment.value
        && base.comment.at < offered.comment.at
    {
        line.comment = offered.comment.clone();
    }
    line
}

/// Whether `offered` says a note later than `base` knows it.
pub(crate) fn is_later(offered: &Line, base: &Line) -> bool {
    let known = |key| base.tags.get(key).map_or(0, |tag| tag.given.at);
    offered
        .tags
        .iter()
        .any(|(key, tag)| tag.given.at > known(key))
        || offered.rating.at > base.rating.at
        || offered.comment.at > base.comment.at
}

/// Whether `here` lacks, or holds otherwise, a note `base` says the file
/// had.
pub(crate) fn lacks(here: &Values, base: &Line) -> bool {
    let known = base.values();
    known.tags.iter().any(|tag| !here.has(&folded(tag)))
        || (known.rating.is_some() && here.rating != known.rating)
        || (known.comment.is_some() && here.comment != known.comment)
}

/// `here` with what `base` holds that it lacks: a file whose notes were
/// lost rather than removed (copied without them, read from fewer places)
/// takes them back.
pub(crate) fn with_lost(here: &Values, base: &Line) -> Values {
    let known = base.values();
    let mut all = here.clone();
    for tag in known.tags {
        if !all.has(&folded(&tag)) {
            all.tags.push(tag);
        }
    }
    all.rating = all.rating.or(known.rating);
    all.comment = all.comment.or(known.comment);
    all
}

/// `base` moved to `merged` for each note the file has now as merged
/// (`now`): one it does not (a step left out, or that failed) is merged
/// again at the next sync, never taken for a change made here.
pub(crate) fn moved(base: &Line, merged: &Line, now: &Values) -> Line {
    let mut line = base.clone();
    for (key, tag) in &merged.tags {
        let known = line.tags.get(key).map_or(0, |tag| tag.given.at);
        if now.has(key) == tag.given.value.is_some() && tag.given.at > known {
            line.tags.insert(key.clone(), tag.clone());
        }
    }
    if now.rating == merged.rating.value && merged.rating.at > line.rating.at {
        line.rating = merged.rating.clone();
    }
    if now.comment == merged.comment.value && merged.comment.at > line.comment.at {
        line.comment = merged.comment.clone();
    }
    line
}

/// Whether `held` is the rating `told` as a store of whole stars alone (an
/// XMP sidecar) gives it back.
pub(crate) fn rounded(told: Option<u64>, held: Option<u64>) -> bool {
    told.is_some_and(|told| told % 2 == 1 && held == Some(told + 1))
}

/// Whether two files' notes are the same: the same tags (case aside, in
/// any order), rating and comment.
pub(crate) fn same(a: &Values, b: &Values) -> bool {
    let set = |v: &Values| v.tags.iter().map(|t| folded(t)).collect::<BTreeSet<_>>();
    a.rating == b.rating && a.comment == b.comment && set(a) == set(b)
}
