//! The three-way merge of one file's notes (ADR-181, 4): what the file
//! holds here, what the notes file holds, and what both held at this
//! machine's last sync (the base). A tag added or removed on one side
//! since is added or removed, case aside; a rating or a comment changed
//! on one side takes that side's, and changed on both to different values,
//! this machine's, said. With no base at all, tags are the union and what
//! differs is this machine's, unless it has none: nothing is dropped.

use std::collections::HashSet;

use crate::file::Line;

/// What a merge decided.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Merged {
    pub line: Line,
    /// Both sides changed a rating or a comment since the base, to
    /// different values: this machine's was kept.
    pub decided_here: bool,
}

/// The base of a file: what both sides held at the last sync, or nothing
/// known at all (never synced, or the cache deleted).
#[derive(Clone, Copy)]
pub(crate) enum Base<'a> {
    Unknown,
    /// Known: `None` where the file had no notes then.
    Known(Option<&'a Line>),
}

/// Merge `here` (the file's notes on this machine, `None` for none) with
/// `there` (the notes file's line, `None` for none), against `base`. What
/// `there` wrote that Skwir does not know is kept.
pub(crate) fn merge(base: Base<'_>, here: Option<&Line>, there: Option<&Line>) -> Merged {
    let empty = Line::default();
    let (h, t) = (here.unwrap_or(&empty), there.unwrap_or(&empty));
    let b = match base {
        Base::Unknown => None,
        Base::Known(line) => Some(line.unwrap_or(&empty)),
    };
    let tags = tags(b.map(|b| b.tags.as_slice()), &h.tags, &t.tags);
    let mut decided_here = false;
    let rating = scalar((b, h, t), |l| l.rating.as_ref(), &mut decided_here);
    let comment = scalar((b, h, t), |l| l.comment.as_ref(), &mut decided_here);
    Merged {
        line: Line {
            tags,
            rating,
            comment,
            rest: t.rest.clone(),
        },
        decided_here,
    }
}

/// A tag as tags are compared: case aside.
fn folded(tag: &str) -> String {
    tag.to_lowercase()
}

/// The tags kept: those both sides hold, and those one side added since
/// the base (any one side holds, with no base); here's first, in here's
/// order and spelling, then there's.
fn tags(base: Option<&[String]>, here: &[String], there: &[String]) -> Vec<String> {
    let set = |tags: &[String]| tags.iter().map(|t| folded(t)).collect::<HashSet<String>>();
    let (h, t) = (set(here), set(there));
    let b = base.map(set);
    let kept = |tag: &String| {
        let tag = folded(tag);
        match &b {
            None => true,
            // Held by both, or added by the one that holds it.
            Some(b) => (h.contains(&tag) && t.contains(&tag)) || !b.contains(&tag),
        }
    };
    let mut seen = HashSet::new();
    here.iter()
        .chain(there)
        .filter(|tag| kept(tag) && seen.insert(folded(tag)))
        .cloned()
        .collect()
}

/// A rating or a comment: the side that changed it since the base, or
/// here's where both did (`decided_here` set) or no base says which.
fn scalar<T: Clone + PartialEq>(
    sides: (Option<&Line>, &Line, &Line),
    field: impl Fn(&Line) -> Option<&T>,
    decided_here: &mut bool,
) -> Option<T> {
    let (base, here, there) = (sides.0.map(&field), field(sides.1), field(sides.2));
    let kept = if here == there {
        here
    } else {
        match base {
            Some(base) if base == here => there,
            Some(base) if base == there => here,
            Some(_) => {
                *decided_here = true;
                here
            }
            // Nothing known: what one side alone holds is kept.
            None if here.is_none() => there,
            None => here,
        }
    };
    kept.cloned()
}

/// Whether two lines say the same of a file: the same tags (case aside,
/// in any order), rating and comment.
pub(crate) fn same(a: Option<&Line>, b: Option<&Line>) -> bool {
    let empty = Line::default();
    let (a, b) = (a.unwrap_or(&empty), b.unwrap_or(&empty));
    let set = |tags: &[String]| tags.iter().map(|t| folded(t)).collect::<HashSet<String>>();
    a.rating == b.rating
        && a.comment == b.comment
        && a.tags.len() == b.tags.len()
        && set(&a.tags) == set(&b.tags)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(tags: &[&str], rating: Option<u64>, comment: Option<&str>) -> Line {
        Line {
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            rating,
            comment: comment.map(str::to_owned),
            rest: serde_json::Map::new(),
        }
    }

    #[test]
    fn a_tag_added_or_removed_on_either_side_is_added_or_removed() {
        let base = line(&["a", "b", "c"], None, None);
        let here = line(&["a", "b", "here"], None, None);
        let there = line(&["A", "c", "there"], None, None);
        let merged = merge(Base::Known(Some(&base)), Some(&here), Some(&there));
        // b removed there, c removed here; a kept in here's spelling.
        assert_eq!(merged.line.tags, ["a", "here", "there"]);
        assert!(!merged.decided_here);
    }

    #[test]
    fn with_no_base_nothing_is_dropped() {
        let here = line(&["a"], Some(6), None);
        let there = line(&["b"], Some(8), Some("from there"));
        let merged = merge(Base::Unknown, Some(&here), Some(&there));
        assert_eq!(merged.line.tags, ["a", "b"]);
        assert_eq!(merged.line.rating, Some(6));
        assert_eq!(merged.line.comment.as_deref(), Some("from there"));
    }

    #[test]
    fn a_file_with_no_notes_at_the_base_takes_both_sides_additions() {
        let merged = merge(
            Base::Known(None),
            Some(&line(&["x"], None, None)),
            Some(&line(&["y"], Some(4), None)),
        );
        assert_eq!(merged.line.tags, ["x", "y"]);
        assert_eq!(merged.line.rating, Some(4));
    }

    #[test]
    fn a_rating_changed_on_one_side_wins_and_on_both_here_s_is_said() {
        let base = line(&[], Some(4), Some("old"));
        let one = merge(
            Base::Known(Some(&base)),
            Some(&line(&[], Some(4), Some("new here"))),
            Some(&line(&[], Some(10), Some("old"))),
        );
        assert_eq!(one.line.rating, Some(10));
        assert_eq!(one.line.comment.as_deref(), Some("new here"));
        assert!(!one.decided_here);
        let both = merge(
            Base::Known(Some(&base)),
            Some(&line(&[], Some(6), None)),
            Some(&line(&[], Some(8), None)),
        );
        assert_eq!(both.line.rating, Some(6));
        assert_eq!(both.line.comment, None);
        assert!(both.decided_here);
    }

    #[test]
    fn notes_removed_everywhere_here_leave_the_file_empty() {
        let base = line(&["a"], Some(2), None);
        let merged = merge(Base::Known(Some(&base)), None, Some(&base));
        assert!(merged.line.is_empty());
    }

    #[test]
    fn what_another_version_wrote_is_kept() {
        let mut there = line(&["a"], None, None);
        there.rest.insert("later".into(), serde_json::json!(1));
        let merged = merge(Base::Unknown, None, Some(&there));
        assert_eq!(merged.line.rest["later"], 1);
    }

    #[test]
    fn same_is_case_aside_and_in_any_order() {
        assert!(same(
            Some(&line(&["A", "b"], Some(2), None)),
            Some(&line(&["B", "a"], Some(2), None))
        ));
        assert!(same(None, Some(&Line::default())));
        assert!(!same(None, Some(&line(&["a"], None, None))));
    }
}
