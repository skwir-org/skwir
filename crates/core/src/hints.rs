//! Hints: where files that may match a search are, from an index that
//! answers faster than a walk (ADR-026). The system's (Baloo) or one a
//! plugin keeps in the cache.
//!
//! A hint is never the result. A search considers the files hinted first,
//! each checked against the file as any other is, then walks as it would
//! have, skipping those it already considered: an index that is out of
//! date costs a few checks, never a wrong or a missing answer, and no
//! search waits for one to be built.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::registry::{Contributions, OwnerGate};

use crate::cancel::CancelToken;

/// The key of what files hold as text (`content:`), which a hint's value
/// is a regular expression for (the `regex` crate's syntax, `(?i)` where
/// case does not count): what an index of contents names is every file
/// whose text may match it (ADR-090).
pub const CONTENT: &str = "content";

/// The key of what a file is named: a hint's value is a part of the name
/// every match holds, as typed (a name term's longest literal run), and an
/// index names the files whose name holds it, case ignored. The system's
/// own index answers it where it says nothing of how far it covers a
/// folder (Windows Search, Spotlight): asked only where no names index
/// answered (`names`) and a provider answers it
/// ([`HintProvider::answers_names`]), beside the walk, which waits for none
/// of it and goes on as it would have.
pub const NAME: &str = "name";

/// The key of what files mean (`about:`, ADR-094): a hint's value is the
/// text asked, and an index by meaning ranks the files it holds by how near
/// their meaning is ([`HintProvider::scored`]), never naming every file
/// that may match: a search by meaning shows its ranking, and never walks.
pub const MEANING: &str = "meaning";

/// The key of the files nearest a file in meaning (`like:`, ADR-094, 5): a
/// hint's value is the file's absolute path as the indexes know it (its
/// links resolved), and an index by meaning ranks the files it holds by how
/// near their meaning is to that file's ([`HintProvider::scored`]), the
/// file itself never among them. How far its answer can be trusted is
/// [`MEANING`]'s coverage: the same index answers both.
pub const LIKE: &str = "like";

/// Answers, from an index, which files may have a value in a field.
pub trait HintProvider: Send + Sync {
    fn id(&self) -> &'static str;
    /// Files under `root` that may have `value` among the values of the
    /// field `key` (`entry::keys::TAGS`), or `None` when it has nothing to
    /// say for them. Blocking: asked on the search's worker, which can
    /// cancel.
    fn candidates(
        &self,
        key: &str,
        value: &str,
        root: &Path,
        cancel: &CancelToken,
    ) -> Option<Vec<PathBuf>>;

    /// How far `candidates` names every file under `root` with a value of
    /// `key` (ADR-150, 1: the names indexes' words): as of when this index
    /// last looked over all of `root`, kept since by what Skwir learned,
    /// never overstated (`docs/invariants/indexes.md`). Only what asks
    /// whether anything is there at all reads it (a lens's folders, and
    /// not when a change or F5 asks again: the index learns of a plan's
    /// changes after it); a search walks. `None` (the default): it never
    /// looked over all of it.
    fn coverage(&self, _key: &str, _root: &Path) -> Option<crate::coverage::Coverage> {
        None
    }

    /// Whether it answers [`NAME`]: a search asks for names on a thread of
    /// its own, beside its walk, only where one does. `false` (the
    /// default).
    fn answers_names(&self) -> bool {
        false
    }

    /// How many files of what its coverage of `root` holds it could not
    /// read the values of `key` of (a file too large, a read that failed),
    /// which a search resting on that coverage does not look into, and
    /// says. 0 (the default): it read every one, or names those it could
    /// not among its candidates, which the search reads itself (the index
    /// of contents: the search then says what it could not read).
    fn unread(&self, _key: &str, _root: &Path) -> u64 {
        0
    }

    /// The files under `root` it ranks best for `value` of the field `key`
    /// ([`MEANING`]), at most `limit`, best first, each with its score
    /// (higher is nearer; compared only with its own others), or `None`
    /// when it has nothing to say for them. A ranking, not every file with
    /// the value as [`candidates`](Self::candidates) names: a search shows
    /// it by its score (`entry::keys::SCORE`), as far as its coverage says.
    /// Blocking: asked on the search's worker, which can cancel.
    fn scored(
        &self,
        _key: &str,
        _value: &str,
        _root: &Path,
        _limit: usize,
        _cancel: &CancelToken,
    ) -> Option<Vec<(PathBuf, f32)>> {
        None
    }
}

/// The registered hint providers, in registration order.
#[derive(Default)]
pub struct Hints {
    list: Contributions<Arc<dyn HintProvider>>,
}

impl Hints {
    pub fn gated(gate: Arc<OwnerGate>) -> Self {
        Hints {
            list: Contributions::gated(gate),
        }
    }

    pub fn register(&self, owner: &str, provider: Arc<dyn HintProvider>) {
        self.list.add(owner, provider);
    }

    pub fn unregister_owner(&self, owner: &str) {
        self.list.remove_owner(owner);
    }

    pub fn ids(&self) -> Vec<&'static str> {
        self.list.all().iter().map(|p| p.id()).collect()
    }

    /// Whether a provider answers [`NAME`] (`HintProvider::answers_names`).
    pub fn any_answers_names(&self) -> bool {
        self.list.all().iter().any(|p| p.answers_names())
    }

    /// Whether an index looked over all of `root` for `key`, by what it
    /// says of it (`HintProvider::coverage`).
    pub fn covers(&self, key: &str, root: &Path) -> bool {
        self.list
            .all()
            .iter()
            .any(|p| p.coverage(key, root).is_some_and(|c| c.names.answers()))
    }

    /// The strongest coverage an index says of all of `root` for `key`,
    /// where it proves it (live or checked, `Proof::proves`): a search
    /// there considers what the index names and walks only its holes.
    pub fn proven(&self, key: &str, root: &Path) -> Option<crate::coverage::Coverage> {
        self.list
            .all()
            .iter()
            .filter_map(|p| p.coverage(key, root))
            .filter(|c| c.names.proves())
            .max_by_key(|c| c.names.strength())
    }

    /// The strongest coverage an index says of all of `root` for `key`
    /// where it answers at all (`Proof::answers`: live, checked, or as of a
    /// time), with the files that index could not read
    /// ([`HintProvider::unread`]), both of the one provider. What a search
    /// with no walk to fall back on rests on, and says: one by meaning
    /// (ADR-094, 5) shows the ranking an index as of 14:02 gives, never
    /// more. A search that walks what an index does not prove asks
    /// [`Hints::proven`]. Where none answers, why one does not, as it says
    /// it (`NotCovered`: not read yet, say, a reason before "outside", with
    /// nothing unread): an index that covers the root and cannot answer yet
    /// is not said to be outside it.
    pub fn coverage(&self, key: &str, root: &Path) -> Option<(crate::coverage::Coverage, u64)> {
        use crate::coverage::{Proof, Why};
        let all = self.list.all();
        let said: Vec<_> = all
            .iter()
            .filter_map(|p| Some((p.coverage(key, root)?, p)))
            .collect();
        if let Some((coverage, p)) = said
            .iter()
            .filter(|(coverage, _)| coverage.names.answers())
            .max_by_key(|(coverage, _)| coverage.names.strength())
        {
            return Some((coverage.clone(), p.unread(key, root)));
        }
        said.into_iter()
            .map(|(coverage, _)| coverage)
            .max_by_key(|coverage| coverage.names != Proof::NotCovered(Why::Outside))
            .map(|coverage| (coverage, 0))
    }

    /// The files the provider whose coverage [`Hints::proven`] gives could
    /// not read ([`HintProvider::unread`]).
    pub fn unread(&self, key: &str, root: &Path) -> u64 {
        self.list
            .all()
            .iter()
            .filter_map(|p| {
                let coverage = p.coverage(key, root).filter(|c| c.names.proves())?;
                Some((coverage.names.strength(), p.unread(key, root)))
            })
            .max_by_key(|(strength, _)| *strength)
            .map_or(0, |(_, unread)| unread)
    }

    /// Every provider's ranking for `value` ([`HintProvider::scored`]),
    /// each file once at its best score, only those under `root`, best
    /// first, at most `limit`; `None` when no provider had anything to
    /// say. One provider ranks a key as a rule (the `semantic` plugin's);
    /// scores of two are compared as they are.
    pub fn scored(
        &self,
        key: &str,
        value: &str,
        root: &Path,
        limit: usize,
        cancel: &CancelToken,
    ) -> Option<Vec<(PathBuf, f32)>> {
        let mut said = false;
        let mut best: std::collections::HashMap<PathBuf, f32> = std::collections::HashMap::new();
        for p in self.list.all() {
            if cancel.is_cancelled() {
                return None;
            }
            let Some(ranked) = p.scored(key, value, root, limit, cancel) else {
                continue;
            };
            said = true;
            for (path, score) in ranked {
                if path.starts_with(root) && path != root {
                    let kept = best.entry(path).or_insert(score);
                    *kept = kept.max(score);
                }
            }
        }
        if !said {
            return None;
        }
        let mut out: Vec<(PathBuf, f32)> = best.into_iter().collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out.truncate(limit);
        Some(out)
    }

    /// Every provider's candidates, once each, only those under `root`;
    /// `None` when no provider had anything to say.
    pub fn candidates(
        &self,
        key: &str,
        value: &str,
        root: &Path,
        cancel: &CancelToken,
    ) -> Option<Vec<PathBuf>> {
        let providers = self.list.all();
        let mut said = false;
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for p in providers {
            if cancel.is_cancelled() {
                return None;
            }
            let Some(paths) = p.candidates(key, value, root, cancel) else {
                continue;
            };
            said = true;
            for path in paths {
                if path.starts_with(root) && path != root && seen.insert(path.clone()) {
                    out.push(path);
                }
            }
        }
        said.then_some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(Option<Vec<&'static str>>);

    impl HintProvider for Fixed {
        fn id(&self) -> &'static str {
            "fixed"
        }
        fn candidates(&self, _: &str, _: &str, _: &Path, _: &CancelToken) -> Option<Vec<PathBuf>> {
            self.0
                .as_ref()
                .map(|paths| paths.iter().map(PathBuf::from).collect())
        }
    }

    /// Ranks fixed files.
    struct Ranked(Vec<(&'static str, f32)>);

    impl HintProvider for Ranked {
        fn id(&self) -> &'static str {
            "ranked"
        }
        fn candidates(&self, _: &str, _: &str, _: &Path, _: &CancelToken) -> Option<Vec<PathBuf>> {
            None
        }
        fn scored(
            &self,
            _: &str,
            _: &str,
            _: &Path,
            limit: usize,
            _: &CancelToken,
        ) -> Option<Vec<(PathBuf, f32)>> {
            Some(
                self.0
                    .iter()
                    .take(limit)
                    .map(|(path, score)| (PathBuf::from(path), *score))
                    .collect(),
            )
        }
    }

    /// Rankings are merged best first, each file once at its best score,
    /// under the root, cut at the limit; none said, none merged.
    #[test]
    fn rankings_are_merged_best_first_and_cut_at_the_limit() {
        let hints = Hints::default();
        let cancel = CancelToken::new();
        let root = Path::new("/r");
        assert_eq!(hints.scored(MEANING, "bills", root, 3, &cancel), None);
        hints.register("a", Arc::new(Fixed(Some(vec!["/r/named"]))));
        assert_eq!(hints.scored(MEANING, "bills", root, 3, &cancel), None);
        hints.register(
            "b",
            Arc::new(Ranked(vec![
                ("/r/l'été.pdf", 0.9),
                ("/elsewhere/x", 0.95),
                ("/r/b", 0.4),
            ])),
        );
        hints.register(
            "c",
            Arc::new(Ranked(vec![("/r/b", 0.7), ("/r/c", 0.5), ("/r", 1.0)])),
        );
        let ranked = hints.scored(MEANING, "bills", root, 3, &cancel).unwrap();
        assert_eq!(
            ranked,
            [
                (PathBuf::from("/r/l'été.pdf"), 0.9),
                (PathBuf::from("/r/b"), 0.7),
                (PathBuf::from("/r/c"), 0.5),
            ]
        );
        assert_eq!(
            hints
                .scored(MEANING, "bills", root, 1, &cancel)
                .unwrap()
                .len(),
            1
        );
    }

    /// Says a coverage of every root, and how many files it could not read.
    struct Covering(crate::coverage::Proof, u64);

    impl HintProvider for Covering {
        fn id(&self) -> &'static str {
            "covering"
        }
        fn candidates(&self, _: &str, _: &str, _: &Path, _: &CancelToken) -> Option<Vec<PathBuf>> {
            None
        }
        fn coverage(&self, _: &str, _: &Path) -> Option<crate::coverage::Coverage> {
            Some(crate::coverage::Coverage {
                names: self.0,
                attrs: self.0,
                holes: Vec::new(),
            })
        }
        fn unread(&self, _: &str, _: &Path) -> u64 {
            self.1
        }
    }

    /// A coverage as of a time answers, which `proven` leaves out; of two,
    /// the stronger, with what that one could not read; where none
    /// answers, why, a reason before "outside", with nothing unread.
    #[test]
    fn the_strongest_coverage_that_answers_is_said_with_its_unread() {
        use crate::coverage::{Proof, Why};
        let at = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_007);
        let hints = Hints::default();
        let root = Path::new("/r");
        let names = |hints: &Hints| {
            hints
                .coverage(MEANING, root)
                .map(|(c, unread)| (c.names, unread))
        };
        assert_eq!(names(&hints), None, "nobody to ask");
        hints.register("a", Arc::new(Covering(Proof::NotCovered(Why::Outside), 9)));
        assert_eq!(
            names(&hints),
            Some((Proof::NotCovered(Why::Outside), 0)),
            "outside"
        );
        hints.register("u", Arc::new(Covering(Proof::NotCovered(Why::Unread), 9)));
        assert_eq!(
            names(&hints),
            Some((Proof::NotCovered(Why::Unread), 0)),
            "one covering it, not read yet, says so before one outside it"
        );
        hints.register("b", Arc::new(Covering(Proof::AsOf { at: Some(at) }, 1204)));
        let (coverage, unread) = hints.coverage(MEANING, root).unwrap();
        assert_eq!(
            (coverage.names, unread),
            (Proof::AsOf { at: Some(at) }, 1204)
        );
        assert_eq!(hints.proven(MEANING, root), None, "as of proves nothing");
        hints.register("c", Arc::new(Covering(Proof::Checked { at }, 3)));
        let (coverage, unread) = hints.coverage(MEANING, root).unwrap();
        assert_eq!((coverage.names, unread), (Proof::Checked { at }, 3));
    }

    #[test]
    fn answers_are_merged_once_each_and_kept_under_the_root() {
        let hints = Hints::default();
        let cancel = CancelToken::new();
        let ask = |hints: &Hints| hints.candidates("tags", "x", Path::new("/r"), &cancel);
        assert_eq!(ask(&hints), None, "nobody to ask");
        hints.register("a", Arc::new(Fixed(None)));
        assert_eq!(ask(&hints), None, "nobody had anything to say");
        hints.register(
            "b",
            Arc::new(Fixed(Some(vec!["/r/1", "/elsewhere/2", "/r"]))),
        );
        hints.register("c", Arc::new(Fixed(Some(vec!["/r/it's 3", "/r/1"]))));
        assert_eq!(
            ask(&hints).unwrap(),
            [PathBuf::from("/r/1"), PathBuf::from("/r/it's 3")]
        );
        hints.unregister_owner("b");
        hints.unregister_owner("c");
        assert_eq!(ask(&hints), None);
        hints.register("d", Arc::new(Fixed(Some(Vec::new()))));
        assert_eq!(ask(&hints), Some(Vec::new()), "an index that knows of none");
    }
}
