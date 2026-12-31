//! The merge of one file's notes (ADR-181, 4): what the file holds here,
//! what the machines' notes files say (`there`), and what this machine
//! last knew of it (the base). What differs here from the base was changed
//! here since, and stands beside when; of two changes the later stands, on
//! every machine alike. So a notes file that says less than the base (an
//! older copy, a file emptied) takes nothing away: only a removal written
//! as one does.

use std::collections::{BTreeMap, BTreeSet};

use skwir_core::metadata::exclusive_category;

use crate::edits::Edits;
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

/// How the file came to hold what it holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Came {
    /// It is the one the base knew, read from the same places.
    #[default]
    Known,
    /// It is, read from other places: what is missing was lost with them.
    Elsewhere,
    /// It came since, with what notes it has (an old copy put back, one
    /// downloaded again, saved anew): what is missing was lost with the
    /// one it replaced, and when the others were given is not known.
    Since,
    /// Skwir moved it here, its notes with it, from a name its volume does
    /// not tell: what it holds is as it was there.
    Moved,
    /// The one known under this name went to another, its notes with it:
    /// this one never had them.
    InPlace,
}

/// How a file's notes are merged.
#[derive(Clone, Copy)]
pub(crate) struct How<'a> {
    /// When what differs here from the base was changed, as far as is
    /// known, but for what Skwir's own edits changed.
    pub at: u64,
    /// Nothing is known of the folder: its first sync here.
    pub first: bool,
    pub came: Came,
    /// What the user's edits in Skwir made of its notes and no machine was
    /// told yet: what they removed is no loss, whatever became of the file.
    pub edits: &'a Edits,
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
    /// A note missing, or one of a file come since that says otherwise
    /// than the machines, left waiting to be looked over.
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
            (how.edits.tags.get(key))
                .filter(|(has, _)| *has == spelled.is_some())
                .map(|(_, at)| *at),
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
    let edited = how.edits.rating.as_ref();
    let edited = edited.filter(|(value, _)| *value == here.rating);
    let rating = settled(
        &base.rating,
        here.rating.as_ref(),
        &there.rating,
        refused,
        edited.map(|(_, at)| *at),
        how,
    );
    let refused = (how.refused).map(|r| (&r.line.comment, r.here.comment.clone()));
    let edited = how.edits.comment.as_ref();
    let edited = edited.filter(|(text, _)| crate::walk::comment(text.as_deref()) == here.comment);
    let comment = settled(
        &base.comment,
        here.comment.as_ref(),
        &there.comment,
        refused,
        edited.map(|(_, at)| *at),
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

/// `edited`: when the user's edit in Skwir, not told yet, left the note as
/// it is here.
fn settled<T: Clone + Ord>(
    base: &Stamped<T>,
    here: Option<&T>,
    there: &Stamped<T>,
    refused: Option<(&Stamped<T>, Option<T>)>,
    edited: Option<u64>,
    how: &How<'_>,
) -> Settled<T> {
    let later = base.max(there);
    // Refused, and neither side changed it since.
    if edited.is_none()
        && let Some((offered, held)) = refused
        && offered.at > 0
        && offered == later
        && held.as_ref() == here
    {
        let offered = Settled::as_told(later.clone());
        return if how.by_itself {
            Settled {
                want: held,
                ..offered
            }
        } else {
            // Offered again: what is here is no change to tell.
            Settled {
                decided: true,
                ..offered
            }
        };
    }
    // Not changed here since: the later of the two.
    if here == base.value.as_ref() {
        return Settled::as_told(later.clone());
    }
    let news = there > base;
    // Changed alike there, or already told there by a sync that did not
    // end.
    if news && here == there.value.as_ref() {
        return Settled::as_told(there.clone());
    }
    if how.first && here.is_some() && there.at > 0 {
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
    let latest = |at| {
        let mine = Stamped::changed(here.cloned(), at, base.at);
        Settled {
            decided: news,
            ..Settled::as_told(if news && *there > mine {
                there.clone()
            } else {
                mine
            })
        }
    };
    // The user's own change, made in Skwir.
    if let Some(at) = edited {
        return latest(at);
    }
    if how.came == Came::Moved {
        // What was said since of the file of this name may already be of
        // this one.
        return if news {
            Settled::as_told(there.clone())
        } else {
            latest(how.at)
        };
    }
    if here.is_none() {
        // Missing, and removed by no edit of Skwir's. What another machine
        // says since is later than what is known here.
        if news {
            return Settled::as_told(there.clone());
        }
        let silent = Settled {
            want: None,
            ..Settled::as_told(base.clone())
        };
        return match how.came {
            Came::InPlace => silent,
            Came::Elsewhere | Came::Since => Settled::as_told(base.clone()),
            _ if how.by_itself => Settled {
                waits: true,
                ..silent
            },
            _ => Settled {
                removed: Some(Stamped::changed(None, how.at, base.at)),
                ..silent
            },
        };
    }
    if how.came == Came::Since && later.at > 0 {
        return if how.by_itself {
            Settled {
                want: here.cloned(),
                waits: true,
                ..Settled::as_told(later.clone())
            }
        } else {
            Settled {
                decided: true,
                ..Settled::as_told(later.clone())
            }
        };
    }
    latest(how.at)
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

/// `line` without the notes that `want` does not hold as it says them:
/// those left waiting, or told by a step of their own, are not given.
pub(crate) fn as_given(line: &Line, want: &Values) -> Line {
    let mut line = line.clone();
    line.tags
        .retain(|key, tag| tag.given.value.is_some() == want.has(key));
    if line.rating.value != want.rating {
        line.rating = Stamped::default();
    }
    if line.comment.value != want.comment {
        line.comment = Stamped::default();
    }
    line
}

/// Whether `now` holds every note `line` says, as it says it.
pub(crate) fn holds(now: &Values, line: &Line) -> bool {
    let tags = &mut line.tags.iter();
    tags.all(|(key, tag)| now.has(key) == tag.given.value.is_some())
        && (line.rating.at == 0 || now.rating == line.rating.value)
        && (line.comment.at == 0 || now.comment == line.comment.value)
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

/// `held` with its rating as it was given, where that is one of `told`: a
/// store of whole stars alone (an XMP sidecar) gives half a star back as a
/// whole one, which nobody changed. `read` says what the stores saying its
/// rating read back for one: one keeping halves too says otherwise only
/// where someone did change it.
pub(crate) fn as_told(
    held: &Values,
    told: impl IntoIterator<Item = Option<u64>>,
    read: impl Fn(u64) -> Option<u64>,
) -> Values {
    let told = told.into_iter().flatten();
    let rounded = |told: &u64| Some(*told) != held.rating && read(*told) == held.rating;
    let told = (held.rating).and_then(|_| told.into_iter().find(rounded));
    Values {
        rating: told.or(held.rating),
        ..held.clone()
    }
}

/// What is known of a file found under a name it did not have, where
/// another was known as `there` (nothing, where none was): its own notes
/// (`own`), with the times they have, said later than that other's. So
/// every machine it is renamed on says the same of it, whichever is first,
/// and a note changed elsewhere since is later than one brought along.
pub(crate) fn brought(own: &Line, there: &Line) -> Line {
    fn over<T: Clone + Ord>(own: &Stamped<T>, there: &Stamped<T>) -> Stamped<T> {
        if there.at == 0 {
            own.clone()
        } else if own.value == there.value {
            own.max(there).clone()
        } else {
            Stamped::changed(own.value.clone(), own.at, there.at)
        }
    }
    let never = Tag::default();
    let mut line = Line {
        rating: over(&own.rating, &there.rating),
        comment: over(&own.comment, &there.comment),
        ..own.clone()
    };
    for (key, tag) in &there.tags {
        let mine = own.tags.get(key).unwrap_or(&never);
        let given = over(&mine.given, &tag.given);
        let name = own.tags.get(key).map_or(&tag.name, |tag| &tag.name).clone();
        line.tags.insert(key.clone(), Tag { name, given });
    }
    line
}

/// Of `here`, a file's notes, those that are not `given`, and those `known`
/// of another: what a file whose notes were given to its former name brings
/// under the name of that other, whatever is said of which stands.
pub(crate) fn apart(here: &Values, given: &Line, known: &Line) -> Values {
    let (given, mut notes) = (given.values(), known.values());
    let own = here.tags.iter().filter(|tag| {
        let tag = folded(tag);
        !given.has(&tag) && !notes.has(&tag)
    });
    let own: Vec<String> = own.cloned().collect();
    notes.tags.extend(own);
    if here.rating != given.rating {
        notes.rating = here.rating;
    }
    if here.comment != given.comment {
        notes.comment.clone_from(&here.comment);
    }
    notes
}

/// Whether two files' notes are the same: the same tags (case aside, in
/// any order), rating and comment.
pub(crate) fn same(a: &Values, b: &Values) -> bool {
    let set = |v: &Values| v.tags.iter().map(|t| folded(t)).collect::<BTreeSet<_>>();
    a.rating == b.rating && a.comment == b.comment && set(a) == set(b)
}
