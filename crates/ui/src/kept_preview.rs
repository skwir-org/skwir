//! Previews shown before, kept as they were shown (ADR-163, 5; the user's
//! choice of 2026-12-06): four at most, of any kind, each let go sixty
//! seconds unseen, so that Back and Forward, or a step back to a file just
//! left, show its preview at once, in the frame the files change in,
//! nothing read again.
//!
//! What a preview is and how it rests while kept is the preview's
//! (`preview::Kept`, `Shell::rest_shown`); this is the keeping alone: which
//! are kept, in which order, how long, and how much they hold together;
//! and, while the window's frames are traced, how the last files left were
//! left (`Leaving`), for the frames to say why one come back to is read
//! again (`frames::again`).
//! Time is given, never read here, so the order and the sixty seconds are
//! checked with a clock a test sets.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How many previews are kept, whatever their kind.
pub(crate) const COUNT: usize = 4;
/// How long a preview is kept unseen.
pub(crate) const FOR: Duration = Duration::from_secs(60);
/// What the previews kept hold together at most, as counted where each is
/// kept (the pixels of its pictures and pages, an inspection's text and
/// meshes, `PreviewState::weight`): past it the oldest go, and one that
/// holds more alone is not kept. A document's helper and the GPU's copies
/// are not counted (neither is the window's to measure), nor the chunks a
/// long text has read where it is shown (`TextView`, bounded by its own
/// window of chunks).
pub(crate) const BYTES: usize = 128 << 20;

/// One preview kept: what it is kept by, since when, and what it holds.
struct Item<K, T> {
    key: K,
    since: Instant,
    bytes: usize,
    kept: T,
}

/// The previews kept, the last kept first.
pub(crate) struct Recent<K, T> {
    items: VecDeque<Item<K, T>>,
}

impl<K, T> Default for Recent<K, T> {
    fn default() -> Self {
        Recent {
            items: VecDeque::new(),
        }
    }
}

impl<K: PartialEq, T> Recent<K, T> {
    /// Keep `kept`, the preview of `key`, holding `bytes`, at `now`: the
    /// last kept. What goes is handed back, for the caller to let go where
    /// it lets go of what it holds: past `FOR` unseen, the one kept before
    /// for the same key, and the oldest past `COUNT` or `BYTES`; `kept`
    /// itself where it alone holds more than `BYTES`.
    pub(crate) fn keep(&mut self, key: K, bytes: usize, kept: T, now: Instant) -> Vec<T> {
        let mut gone = self.expire(now);
        if let Some(at) = self.items.iter().position(|item| item.key == key)
            && let Some(item) = self.items.remove(at)
        {
            gone.push(item.kept);
        }
        if bytes > BYTES {
            gone.push(kept);
            return gone;
        }
        self.items.push_front(Item {
            key,
            since: now,
            bytes,
            kept,
        });
        while self.items.len() > COUNT || self.bytes() > BYTES {
            let Some(item) = self.items.pop_back() else {
                break;
            };
            gone.push(item.kept);
        }
        gone
    }

    /// The preview kept for `key`, taken to be shown again, and what went
    /// meanwhile, `FOR` unseen.
    pub(crate) fn take(&mut self, key: &K, now: Instant) -> (Option<T>, Vec<T>) {
        let gone = self.expire(now);
        let taken = self
            .items
            .iter()
            .position(|item| item.key == *key)
            .and_then(|at| self.items.remove(at))
            .map(|item| item.kept);
        (taken, gone)
    }

    /// What has been kept `FOR` unseen at `now`, taken out.
    pub(crate) fn expire(&mut self, now: Instant) -> Vec<T> {
        let mut gone = Vec::new();
        // The oldest are last: what is due is a tail.
        while self
            .items
            .back()
            .is_some_and(|item| now.saturating_duration_since(item.since) >= FOR)
        {
            if let Some(item) = self.items.pop_back() {
                gone.push(item.kept);
            }
        }
        gone
    }

    /// Every one kept, taken out: the panel closed, or nothing is read for
    /// a preview.
    pub(crate) fn clear(&mut self) -> Vec<T> {
        self.items.drain(..).map(|item| item.kept).collect()
    }

    /// Those `gone` says are to go, taken out (on a volume let go of).
    pub(crate) fn take_if(&mut self, mut gone: impl FnMut(&K, &T) -> bool) -> Vec<T> {
        let mut taken = Vec::new();
        let mut at = 0;
        while at < self.items.len() {
            if gone(&self.items[at].key, &self.items[at].kept) {
                if let Some(item) = self.items.remove(at) {
                    taken.push(item.kept);
                }
            } else {
                at += 1;
            }
        }
        taken
    }

    /// When the next one is due to go, unseen `FOR`; `None` with none kept.
    pub(crate) fn due(&self) -> Option<Instant> {
        self.items.back().map(|item| item.since + FOR)
    }

    /// The previews kept, the last kept first.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&K, &T)> {
        self.items.iter().map(|item| (&item.key, &item.kept))
    }

    /// How many are kept.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether none is.
    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// What they hold together, as counted when each was kept.
    pub(crate) fn bytes(&self) -> usize {
        self.items.iter().map(|item| item.bytes).sum()
    }
}

/// How a file was left, or found when come back to: what the window's
/// frames say of a file read again rather than shown as it was
/// (`frames::again`), for `just frames-check` to tell why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Left {
    /// Kept: read again, it was let go of since (a minute unseen, past
    /// `COUNT` or `BYTES`, its volume let go of, the panel closed).
    Kept,
    /// Still on its way when it was left: nothing whole to keep.
    NotWhole,
    /// Asked for and left before the window drew it: a switch made over
    /// it while it waited, or a step back to the file held.
    NeverDrawn,
    /// Shown whole, but not what is kept (a failure, a member gone into,
    /// the pinned track, a volume being let go of).
    NotKept,
    /// Kept, but the file changed since, or is shown otherwise.
    Changed,
}

impl Left {
    /// What the frames say of a file left so and read again.
    pub(crate) fn why(self) -> &'static str {
        match self {
            Left::Kept => "none kept",
            Left::NotWhole => "left not whole",
            Left::NeverDrawn => "never drawn",
            Left::NotKept => "not kept",
            Left::Changed => "not current",
        }
    }
}

/// How many files left the window remembers how (`Leaving`).
const LEAVING: usize = 16;

/// The last files left and how (`Left`), the last left first, `LEAVING` at
/// most: noted only while the frames are traced (frames-check), each once
/// a switch, never a frame.
pub(crate) struct Leaving<K> {
    items: VecDeque<(K, Left)>,
}

impl<K> Default for Leaving<K> {
    fn default() -> Self {
        Leaving {
            items: VecDeque::new(),
        }
    }
}

impl<K: PartialEq> Leaving<K> {
    /// `key` left `how`: what was noted of it before goes, and the oldest
    /// past `LEAVING`.
    pub(crate) fn note(&mut self, key: K, how: Left) {
        self.items.retain(|(noted, _)| *noted != key);
        self.items.push_front((key, how));
        self.items.truncate(LEAVING);
    }

    /// How `key` was last left, taken out: it is shown again.
    pub(crate) fn take(&mut self, key: &K) -> Option<Left> {
        let at = self.items.iter().position(|(noted, _)| noted == key)?;
        self.items.remove(at).map(|(_, how)| how)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_a_file_was_left_is_said_once_the_last_noted() {
        let mut leaving = Leaving::default();
        leaving.note("a", Left::NotWhole);
        leaving.note("b", Left::Kept);
        leaving.note("a", Left::NeverDrawn);
        assert_eq!(leaving.take(&"a"), Some(Left::NeverDrawn), "the last noted");
        assert_eq!(leaving.take(&"a"), None, "taken once");
        assert_eq!(leaving.take(&"b").map(Left::why), Some("none kept"));
        assert_eq!(leaving.take(&"c"), None, "never left");
    }

    #[test]
    fn so_many_files_left_are_remembered() {
        let mut leaving = Leaving::default();
        for n in 0..=LEAVING {
            leaving.note(n, Left::Kept);
        }
        assert_eq!(leaving.take(&0), None, "the oldest went");
        assert_eq!(leaving.take(&1), Some(Left::Kept));
        assert_eq!(leaving.take(&LEAVING), Some(Left::Kept));
    }

    fn keys(recent: &Recent<&'static str, u32>) -> Vec<&'static str> {
        recent.iter().map(|(key, _)| *key).collect()
    }

    #[test]
    fn a_preview_kept_is_taken_back_once_by_its_key() {
        let now = Instant::now();
        let mut recent = Recent::default();
        assert!(recent.keep("a", 10, 1, now).is_empty());
        assert!(recent.keep("b", 10, 2, now).is_empty());
        let (taken, gone) = recent.take(&"a", now);
        assert_eq!(taken, Some(1));
        assert!(gone.is_empty());
        assert_eq!(recent.take(&"a", now).0, None, "taken once");
        assert_eq!(keys(&recent), ["b"]);
        assert_eq!(recent.take(&"c", now).0, None, "never kept");
    }

    #[test]
    fn four_of_any_kind_are_kept_the_oldest_going_first() {
        let now = Instant::now();
        let mut recent = Recent::default();
        for (n, key) in ["a", "b", "c", "d"].into_iter().enumerate() {
            assert!(recent.keep(key, 1, n as u32, now).is_empty());
        }
        assert_eq!(keys(&recent), ["d", "c", "b", "a"], "the last kept first");
        assert_eq!(
            recent.keep("e", 1, 4, now),
            [0],
            "the fifth lets the oldest go"
        );
        assert_eq!(keys(&recent), ["e", "d", "c", "b"]);
        assert_eq!(recent.len(), COUNT);
        // Kept again, it is the last kept: the one kept before it goes.
        assert_eq!(recent.keep("b", 1, 5, now), [1]);
        assert_eq!(keys(&recent), ["b", "e", "d", "c"]);
        assert_eq!(recent.take(&"b", now).0, Some(5), "the one kept last");
    }

    #[test]
    fn each_goes_sixty_seconds_unseen() {
        let start = Instant::now();
        let mut recent = Recent::default();
        recent.keep("a", 1, 1, start);
        recent.keep("b", 1, 2, start + Duration::from_secs(30));
        assert_eq!(recent.due(), Some(start + FOR));
        let before = start + Duration::from_millis(59_999);
        assert!(recent.expire(before).is_empty(), "not a moment early");
        assert_eq!(recent.expire(start + FOR), [1]);
        assert_eq!(keys(&recent), ["b"]);
        assert_eq!(recent.due(), Some(start + Duration::from_secs(30) + FOR));
        // Asked for past its time, it is not there to take.
        let (taken, gone) = recent.take(&"b", start + Duration::from_secs(91));
        assert_eq!((taken, gone), (None, vec![2]));
        assert_eq!(recent.due(), None);
        // Taken and kept again, its sixty seconds start again.
        let later = start + Duration::from_secs(200);
        recent.keep("c", 1, 3, later);
        let (taken, _) = recent.take(&"c", later + Duration::from_secs(59));
        assert_eq!(taken, Some(3));
        recent.keep("c", 1, 3, later + Duration::from_secs(59));
        assert!(recent.expire(later + Duration::from_secs(61)).is_empty());
    }

    #[test]
    fn what_they_hold_together_is_bounded() {
        let now = Instant::now();
        let mut recent = Recent::default();
        assert!(recent.keep("a", BYTES / 2, 1, now).is_empty());
        assert!(recent.keep("b", BYTES / 2, 2, now).is_empty());
        assert_eq!(recent.bytes(), BYTES);
        assert_eq!(
            recent.keep("c", 1, 3, now),
            [1],
            "past the bound, the oldest go"
        );
        assert_eq!(keys(&recent), ["c", "b"]);
        assert_eq!(
            recent.keep("d", BYTES + 1, 4, now),
            [4],
            "too large alone: not kept"
        );
        assert_eq!(keys(&recent), ["c", "b"]);
    }

    #[test]
    fn those_on_a_volume_let_go_of_are_taken_out() {
        let now = Instant::now();
        let mut recent = Recent::default();
        for (n, key) in ["a", "b", "c"].into_iter().enumerate() {
            recent.keep(key, 1, n as u32, now);
        }
        assert_eq!(recent.take_if(|key, _| *key != "b"), [2, 0]);
        assert_eq!(keys(&recent), ["b"]);
        assert_eq!(recent.clear(), [1]);
        assert_eq!(recent.len(), 0);
    }
}
