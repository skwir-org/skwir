//! The merge of one file's notes (ADR-181, 4): what the file holds here,
//! what the notes file says, and what this machine last knew of it (the
//! base). What differs here from the base was changed here since, and is
//! counted one change more than either side knew: it stands. The rest is
//! the later of the base and the notes file. So a notes file that says
//! less than the base (another machine's write over ours, an older copy, a
//! file emptied) takes nothing away: only a removal written as one does.

use std::collections::BTreeSet;

use crate::file::{Counted, Line, Tag, Values, folded};

/// What a merge decided.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Merged {
    pub line: Line,
    /// The rating or the comment was changed here and in the notes file
    /// since the base, to different values: this machine's was kept.
    pub decided_here: bool,
}

/// Merge `here` (the file's notes on this machine) with `there` (the notes
/// file's line), against `base` (empty where nothing is known: what one
/// side alone holds is kept, and what differs is this machine's).
pub(crate) fn merge(base: &Line, here: &Values, there: &Line) -> Merged {
    let mut line = Line {
        rest: there.rest.clone(),
        ..Line::default()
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
        let (given, _) = settled(
            &b.unwrap_or(&never).given,
            spelled.map(|_| &()),
            &t.unwrap_or(&never).given,
        );
        // One spelling, the notes file's: two machines writing it each its
        // own way would never agree.
        let name = t.or(b).map(|tag| &tag.name).or(spelled);
        let name = name.unwrap_or(key).clone();
        line.tags.insert(key.clone(), Tag { name, given });
    }
    let (rating, one) = settled(&base.rating, here.rating.as_ref(), &there.rating);
    let (comment, other) = settled(&base.comment, here.comment.as_ref(), &there.comment);
    line.rating = rating;
    line.comment = comment;
    Merged {
        line,
        decided_here: one || other,
    }
}

/// One note merged, and whether both sides had changed it to different
/// values.
fn settled<T: Clone + Ord>(
    base: &Counted<T>,
    here: Option<&T>,
    there: &Counted<T>,
) -> (Counted<T>, bool) {
    // Not changed here since: the later of the two. Changed as often on
    // two machines that did not meet, neither is: this machine's is kept,
    // told as changed once more, so that the others take it.
    if here == base.value.as_ref() {
        let apart = base.changes == there.changes && base.value != there.value;
        let later = match base.changes.cmp(&there.changes) {
            _ if apart => Counted::changed(base.value.clone(), [base.changes; 2]),
            std::cmp::Ordering::Less => there.clone(),
            _ => base.clone(),
        };
        return (later, apart);
    }
    let there_too = there.changes > base.changes;
    let apart = there.changes == base.changes && base.value != there.value;
    // Changed alike there, or already told there by a sync that did not
    // end.
    if there_too && here == there.value.as_ref() {
        return (there.clone(), false);
    }
    let changes = [base.changes, there.changes];
    let decided = there_too || (apart && here != there.value.as_ref());
    (Counted::changed(here.cloned(), changes), decided)
}

/// `base` with what a sync's plan gave the file from the notes file's line
/// (`offered`) and the base was not told of, its last step never run
/// (cancelled, left out, another machine's write come first): a note here
/// that is no more the base's but the offered one was given, not changed
/// here.
pub(crate) fn given(base: &Line, offered: &Line, here: &Values) -> Line {
    let mut line = base.clone();
    for (key, tag) in &offered.tags {
        let known = base.tags.get(key).map(|tag| &tag.given);
        let has = here.has(key);
        let new = known
            .is_none_or(|known| known.value.is_some() != has && known.changes < tag.given.changes);
        if new && has == tag.given.value.is_some() {
            line.tags.insert(key.clone(), tag.clone());
        }
    }
    let changed = |known: u64, offered: u64| known < offered;
    if here.rating != base.rating.value
        && here.rating == offered.rating.value
        && changed(base.rating.changes, offered.rating.changes)
    {
        line.rating = offered.rating.clone();
    }
    if here.comment != base.comment.value
        && here.comment == offered.comment.value
        && changed(base.comment.changes, offered.comment.changes)
    {
        line.comment = offered.comment.clone();
    }
    line
}

/// Whether `offered` says a note later than `base` knows it.
pub(crate) fn is_later(offered: &Line, base: &Line) -> bool {
    let known = |key| base.tags.get(key).map_or(0, |tag| tag.given.changes);
    offered
        .tags
        .iter()
        .any(|(key, tag)| tag.given.changes > known(key))
        || offered.rating.changes > base.rating.changes
        || offered.comment.changes > base.comment.changes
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
        if now.has(key) == tag.given.value.is_some() {
            line.tags.insert(key.clone(), tag.clone());
        }
    }
    if now.rating == merged.rating.value {
        line.rating = merged.rating.clone();
    }
    if now.comment == merged.comment.value {
        line.comment = merged.comment.clone();
    }
    line
}

/// Whether two files' notes are the same: the same tags (case aside, in
/// any order), rating and comment.
pub(crate) fn same(a: &Values, b: &Values) -> bool {
    let set = |v: &Values| v.tags.iter().map(|t| folded(t)).collect::<BTreeSet<_>>();
    a.rating == b.rating && a.comment == b.comment && set(a) == set(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(tags: &[&str], rating: Option<u64>, comment: Option<&str>) -> Values {
        Values {
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            rating,
            comment: comment.map(str::to_owned),
        }
    }

    /// The line a first sync makes of `values`.
    fn line(values: &Values) -> Line {
        merge(&Line::default(), values, &Line::default()).line
    }

    /// The line of a machine that knew `base` and holds `values` now.
    fn since(base: &Line, values: &Values) -> Line {
        merge(base, values, base).line
    }

    fn sorted(line: &Line) -> Vec<String> {
        line.values().tags
    }

    #[test]
    fn a_tag_added_or_removed_on_either_side_is_added_or_removed() {
        let base = line(&values(&["a", "b", "c"], None, None));
        let there = since(&base, &values(&["A", "c", "there"], None, None));
        let merged = merge(&base, &values(&["a", "b", "here"], None, None), &there);
        // b removed there, c removed here.
        assert_eq!(sorted(&merged.line), ["a", "here", "there"]);
        assert!(!merged.decided_here);
    }

    #[test]
    fn with_no_base_nothing_is_dropped() {
        let there = line(&values(&["b"], Some(8), Some("from there")));
        let here = values(&["a"], Some(6), None);
        let merged = merge(&Line::default(), &here, &there);
        assert_eq!(sorted(&merged.line), ["a", "b"]);
        assert_eq!(merged.line.rating.value, Some(6));
        assert!(merged.decided_here);
        assert_eq!(merged.line.comment.value.as_deref(), Some("from there"));
    }

    #[test]
    fn a_rating_changed_on_one_side_wins_and_on_both_here_s_is_said() {
        let base = line(&values(&[], Some(4), Some("old")));
        let there = since(&base, &values(&[], Some(10), Some("old")));
        let one = merge(&base, &values(&[], Some(4), Some("new here")), &there);
        assert_eq!(one.line.values(), values(&[], Some(10), Some("new here")));
        assert!(!one.decided_here);
        let there = since(&base, &values(&[], Some(8), None));
        let both = merge(&base, &values(&[], Some(6), None), &there);
        assert_eq!(both.line.values(), values(&[], Some(6), None));
        assert!(both.decided_here);
        // The other machine takes it: changed once more than its own.
        let back = merge(&there, &values(&[], Some(8), None), &both.line);
        assert_eq!(back.line.rating.value, Some(6));
        assert!(!back.decided_here);
    }

    /// The faults a merge by absence has: a notes file that says less than
    /// this machine knows removes nothing.
    #[test]
    fn a_notes_file_older_than_the_base_takes_nothing_away() {
        let older = line(&values(&["a"], Some(2), None));
        let here = values(&["a", "new"], Some(6), Some("said"));
        let base = since(&older, &here);
        for there in [Line::default(), older] {
            let merged = merge(&base, &here, &there);
            assert_eq!(merged.line, base, "written again as it was");
            assert!(!merged.decided_here);
        }
    }

    #[test]
    fn a_removal_is_kept_as_one_and_a_note_given_again_comes_back() {
        let had = values(&["a"], Some(2), None);
        let base = line(&had);
        let gone = merge(&base, &Values::default(), &base).line;
        assert!(gone.values().is_empty() && !gone.is_empty());
        // The other machine takes it off its file.
        assert!(merge(&base, &had, &gone).line.values().is_empty());
        // Given again there, it comes back here.
        let again = since(&gone, &had);
        let back = merge(&gone, &Values::default(), &again);
        assert!(same(&back.line.values(), &had));
    }

    /// Two machines that changed one note as often without meeting: the
    /// next to sync keeps its own and says so, and the other takes it.
    #[test]
    fn two_machines_apart_settle_on_one_value() {
        let base = line(&values(&[], Some(4), None));
        let (one, other) = (values(&[], Some(2), None), values(&[], Some(9), None));
        let (a, b) = (since(&base, &one), since(&base, &other));
        let first = merge(&a, &one, &b);
        assert_eq!(first.line.rating.value, Some(2));
        assert!(first.decided_here);
        let second = merge(&b, &other, &first.line);
        assert_eq!(second.line, first.line);
        assert!(!second.decided_here);
        // Changed here once more before they met: said all the same.
        let third = merge(&a, &values(&[], Some(6), None), &b);
        assert_eq!(third.line.rating.value, Some(6));
        assert!(third.decided_here);
    }

    /// What a plan gave the file from the notes file is known as given,
    /// what the user changed since as changed.
    #[test]
    fn what_a_plan_gave_is_no_change_made_here() {
        let base = line(&values(&["a"], Some(4), None));
        let offered = since(&base, &values(&["b"], Some(8), Some("c")));
        // Given b and the rating, a not taken off, another comment written.
        let here = values(&["a", "b"], Some(8), Some("mine"));
        let known = given(&base, &offered, &here);
        assert_eq!(known.rating, offered.rating);
        assert_eq!(known.tags["b"], offered.tags["b"]);
        assert_eq!(known.tags["a"], base.tags["a"]);
        assert_eq!(known.comment, base.comment);
        // The other machine's next change comes.
        let there = since(&offered, &values(&[], Some(9), None));
        let merged = merge(&known, &here, &there);
        assert_eq!(merged.line.values(), values(&[], Some(9), Some("mine")));
    }

    #[test]
    fn machines_agree_whatever_the_order_and_case_of_their_tags() {
        let a = values(&["Alps", "b"], None, None);
        let there = line(&a);
        let b = values(&["B", "alps"], None, None);
        let merged = merge(&Line::default(), &b, &there);
        assert!(same(&merged.line.values(), &b));
        let known = merged.line;
        assert_eq!(merge(&there, &a, &known).line, known);
        assert_eq!(merge(&known, &b, &known).line, known);
    }

    #[test]
    fn the_base_moves_only_for_what_the_file_has() {
        let base = line(&values(&["a"], Some(2), None));
        let there = since(&base, &values(&["a", "b"], Some(8), None));
        let merged = merge(&base, &values(&["a"], Some(2), None), &there).line;
        // The tag was given, the rating refused.
        let now = values(&["a", "b"], Some(2), None);
        let known = moved(&base, &merged, &now);
        assert_eq!(known.rating, base.rating);
        let again = merge(&known, &now, &there);
        assert_eq!(again.line.values(), there.values());
        assert!(!again.decided_here);
    }

    #[test]
    fn what_was_lost_is_taken_back() {
        let base = line(&values(&["a", "b"], Some(2), None));
        let here = values(&["B", "c"], None, None);
        let whole = with_lost(&here, &base);
        assert_eq!(whole, values(&["B", "c", "a"], Some(2), None));
    }

    #[test]
    fn what_another_version_wrote_is_kept() {
        let mut there = line(&values(&["a"], None, None));
        there.rest.insert("later".into(), serde_json::json!(1));
        let merged = merge(&Line::default(), &Values::default(), &there);
        assert_eq!(merged.line.rest["later"], 1);
    }
}
