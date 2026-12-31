//! The tags the user has: those seen on files as folders were listed, and
//! those given, with when each was last used. It only suggests (the tag
//! editor offers the tags used last first), so it lives in the deletable
//! cache: deleting it forgets suggestions, never a tag, which stays on the
//! files. It is bounded, a tag only ever seen forgotten before any the
//! user gave, and writes only when a tag is used or a new one is seen, on
//! a worker.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use skwir_core::app::App;
use skwir_core::cache::CacheSlot;
use skwir_core::cancel::CancelToken;
use skwir_core::scheduler::Priority;

/// Tags remembered at most; past this, some are forgotten, down to
/// [`KEPT`]: those only ever seen first, the least recently seen first,
/// and the tags the user gave only once those alone pass it, the least
/// recently used first. A walk through a library of many tags forgot the
/// user's own.
const AT_MOST: usize = 2_000;
/// What is kept once the bound is passed: forgetting a tenth at a time,
/// not one, a library of more tags than the bound did not sort them all
/// for every new one a listing showed.
const KEPT: usize = AT_MOST - AT_MOST / 10;
const KEY: &[u8] = b"vocabulary";

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Known {
    /// As first spelled.
    name: String,
    /// When the user last gave it, in seconds; 0 if only ever seen.
    #[serde(default)]
    used: u64,
    /// When a listing last showed it on a file, in seconds.
    #[serde(default)]
    seen: u64,
    /// The color a file last gave it (a Mac's Finder tag's), by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    given: Option<String>,
    /// Seen or given on encrypted volumes alone (ADR-172, 15): never
    /// written, and forgotten as a volume goes.
    #[serde(skip)]
    apart: bool,
}

impl Known {
    fn last(&self) -> u64 {
        self.used.max(self.seen)
    }
}

#[derive(Default)]
struct Inner {
    /// By the tag's lowercase form: tags ignore case.
    known: HashMap<String, Known>,
    loaded: bool,
    /// Forgotten before the cache answered: not taken from it.
    forgotten: HashSet<String>,
    /// Moves whenever what [`Vocabulary::known`] answers may have: a
    /// caller keeping what it made of it keys on it.
    generation: u64,
}

pub struct Vocabulary {
    inner: Mutex<Inner>,
    slot: Option<CacheSlot>,
    app: Weak<App>,
    lifetime: CancelToken,
    /// A write is on its way: later changes ride along with it.
    writing: AtomicBool,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Vocabulary {
    /// Reads what the cache remembers on a worker; tags seen or used before
    /// it answers are kept.
    pub fn new(slot: Option<CacheSlot>, app: &App, lifetime: CancelToken) -> Arc<Self> {
        let vocabulary = Arc::new(Vocabulary {
            inner: Mutex::default(),
            slot,
            app: app.weak(),
            lifetime,
            writing: AtomicBool::new(false),
        });
        let loading = Arc::clone(&vocabulary);
        app.scheduler.spawn(
            Priority::Background,
            "tags.vocabulary",
            vocabulary.lifetime.child(),
            move || loading.load(),
        );
        vocabulary
    }

    fn load(&self) {
        let stored: Vec<Known> = self
            .slot
            .as_ref()
            .and_then(|slot| slot.ours().get(KEY))
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let mut inner = self.inner.lock();
        let forgotten = std::mem::take(&mut inner.forgotten);
        for k in stored {
            if forgotten.contains(&k.name.to_lowercase()) {
                continue;
            }
            let entry = inner.known.entry(k.name.to_lowercase());
            let known = entry.or_insert_with(|| k.clone());
            known.used = known.used.max(k.used);
            known.seen = known.seen.max(k.seen);
            if known.given.is_none() {
                known.given.clone_from(&k.given);
            }
        }
        inner.loaded = true;
        inner.generation += 1;
    }

    /// Tags a listing showed. Writes only when one is new.
    pub fn saw(self: &Arc<Self>, tags: &[String]) {
        if self.touch(tags, false, false) {
            self.write_soon();
        }
    }

    /// Tags seen (or given, `used`) on an encrypted volume: known while it
    /// is open, never written.
    pub fn met_apart(&self, tags: &[String], used: bool) {
        self.touch(tags, used, true);
    }

    /// An encrypted volume went: the tags only met on them are forgotten,
    /// and met again where another still open shows them.
    pub fn forget_apart(&self) {
        let mut inner = self.inner.lock();
        inner.known.retain(|_, known| !known.apart);
        inner.generation += 1;
    }

    /// Forget `tags`, those of an encrypted volume that was as any folder
    /// until now: offered again as one is met.
    pub fn forget(self: &Arc<Self>, tags: &[String]) {
        self.let_go(tags);
        self.write_soon();
    }

    fn let_go(&self, tags: &[String]) {
        let mut inner = self.inner.lock();
        for tag in tags.iter().map(|tag| tag.to_lowercase()) {
            inner.known.remove(&tag);
            if !inner.loaded {
                inner.forgotten.insert(tag);
            }
        }
        inner.generation += 1;
    }

    /// Tags the user gave.
    pub fn used(self: &Arc<Self>, tags: &[String]) {
        if !tags.is_empty() {
            self.touch(tags, true, false);
            self.write_soon();
        }
    }

    /// Record `tags` now; whether one of them was new.
    fn touch(&self, tags: &[String], used: bool, apart: bool) -> bool {
        let at = now();
        let mut inner = self.inner.lock();
        // When each was last seen or used orders what `known` answers.
        inner.generation += 1;
        let mut new = false;
        for tag in tags {
            let known = inner.known.entry(tag.to_lowercase()).or_insert_with(|| {
                new = true;
                Known {
                    name: tag.clone(),
                    used: 0,
                    seen: 0,
                    given: None,
                    apart,
                }
            });
            // Met elsewhere too: kept as any other.
            if known.apart && !apart {
                known.apart = false;
                new = true;
            }
            if used {
                known.used = at;
            } else {
                known.seen = at;
            }
        }
        if inner.known.len() > AT_MOST {
            // Those only ever seen before those given, each the oldest first.
            let mut by_age: Vec<(bool, u64, String)> = inner
                .known
                .iter()
                .map(|(key, k)| (k.used > 0, k.last(), key.clone()))
                .collect();
            let excess = inner.known.len() - KEPT;
            // The first `excess` first, in no order among themselves.
            by_age.select_nth_unstable(excess - 1);
            for (_, _, key) in by_age.into_iter().take(excess) {
                inner.known.remove(&key);
            }
        }
        new
    }

    /// The colors files gave tags as a listing showed them (a Mac's
    /// Finder tags'), by color name. Writes only when one changed.
    pub fn given(self: &Arc<Self>, colors: &[(String, &str)]) {
        let changed = {
            let mut inner = self.inner.lock();
            let mut changed = false;
            for (tag, color) in colors {
                if let Some(known) = inner.known.get_mut(&tag.to_lowercase())
                    && known.given.as_deref() != Some(*color)
                {
                    known.given = Some((*color).to_owned());
                    changed |= !known.apart;
                }
            }
            changed
        };
        if changed {
            self.write_soon();
        }
    }

    /// `tag` as it is spelled, if it is known.
    pub fn spelled(&self, tag: &str) -> Option<String> {
        let inner = self.inner.lock();
        Some(inner.known.get(&tag.to_lowercase())?.name.clone())
    }

    /// The color a file last gave `tag`, if one did.
    pub fn given_color(&self, tag: &str) -> Option<String> {
        self.inner
            .lock()
            .known
            .get(&tag.to_lowercase())?
            .given
            .clone()
    }

    /// A vocabulary already read, of nothing, kept nowhere: for tests of
    /// what is made of it.
    #[cfg(test)]
    pub(crate) fn empty() -> Arc<Self> {
        Arc::new(Vocabulary {
            inner: Mutex::new(Inner {
                loaded: true,
                forgotten: HashSet::new(),
                ..Inner::default()
            }),
            slot: None,
            app: Weak::new(),
            lifetime: CancelToken::new(),
            writing: AtomicBool::new(false),
        })
    }

    /// How many times what [`Self::known`] answers may have changed.
    pub fn generation(&self) -> u64 {
        self.inner.lock().generation
    }

    /// The tags known, the most recently used first, then those seen.
    pub fn known(&self) -> Vec<String> {
        let inner = self.inner.lock();
        let mut known: Vec<&Known> = inner.known.values().collect();
        // Ties by name, as names are ordered (`collate`): one key a tag.
        known.sort_by_cached_key(|k| {
            (
                std::cmp::Reverse(k.used),
                std::cmp::Reverse(k.seen),
                skwir_core::collate::sort_key(std::ffi::OsStr::new(&k.name)),
            )
        });
        known.into_iter().map(|k| k.name.clone()).collect()
    }

    fn write_soon(self: &Arc<Self>) {
        let Some(app) = self.app.upgrade().filter(|_| self.slot.is_some()) else {
            return;
        };
        if self.writing.swap(true, Ordering::AcqRel) {
            return;
        }
        let this = Arc::clone(self);
        app.scheduler.spawn(
            Priority::Background,
            "tags.vocabulary",
            self.lifetime.child(),
            move || {
                this.writing.store(false, Ordering::Release);
                this.write();
            },
        );
    }

    fn write(&self) {
        let Some(slot) = &self.slot else { return };
        let bytes = {
            let inner = self.inner.lock();
            // Before the cache answered, what it holds would be lost.
            if !inner.loaded {
                return;
            }
            let known: Vec<&Known> = inner.known.values().filter(|k| !k.apart).collect();
            serde_json::to_vec(&known)
        };
        if let Ok(bytes) = bytes
            && let Err(error) = slot.ours().put(KEY, &bytes)
        {
            tracing::debug!(%error, "tags: the vocabulary was not written");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocabulary() -> Vocabulary {
        Vocabulary {
            inner: Mutex::new(Inner {
                loaded: true,
                ..Inner::default()
            }),
            slot: None,
            app: Weak::new(),
            lifetime: CancelToken::new(),
            writing: AtomicBool::new(false),
        }
    }

    #[test]
    fn used_tags_come_first_and_case_does_not_make_a_new_one() {
        let v = vocabulary();
        assert!(v.touch(&["Work".into(), "home".into()], false, false));
        assert!(!v.touch(&["work".into()], false, false), "the same tag");
        v.inner.lock().known.get_mut("home").unwrap().used = 5;
        assert_eq!(v.known(), ["home", "Work"]);
        v.inner.lock().known.get_mut("work").unwrap().used = 9;
        assert_eq!(v.known(), ["Work", "home"], "first spelling kept");
    }

    /// Tags used and seen alike stand as names are ordered (`collate`): an
    /// accented one among its letter's, case aside.
    #[test]
    fn tags_alike_stand_as_names_are_ordered() {
        let v = vocabulary();
        v.touch(
            &["Zeta".into(), "étoile".into(), "alpha".into()],
            false,
            false,
        );
        for known in v.inner.lock().known.values_mut() {
            known.seen = 1;
        }
        assert_eq!(v.known(), ["alpha", "étoile", "Zeta"]);
    }

    #[test]
    fn the_color_a_file_gave_a_tag_is_remembered_with_it() {
        let v = Arc::new(vocabulary());
        v.touch(&["Rouge".into()], false, false);
        v.given(&[("ROUGE".into(), "red"), ("unknown".into(), "blue")]);
        assert_eq!(v.given_color("rouge").as_deref(), Some("red"));
        assert_eq!(v.given_color("unknown"), None, "only for a tag seen");
    }

    #[test]
    fn it_forgets_the_oldest_past_its_bound() {
        let v = vocabulary();
        let tags: Vec<String> = (0..AT_MOST + 5).map(|i| format!("t{i}")).collect();
        v.touch(&tags, false, false);
        assert_eq!(v.inner.lock().known.len(), KEPT);
    }

    /// Past its bound it forgets a tenth at once, the oldest, and the next
    /// tags seen are taken in without forgetting any until the bound is
    /// passed again.
    /// The tags the user gave outlive any number of tags only seen since.
    #[test]
    fn the_tags_given_outlive_those_only_seen() {
        let v = vocabulary();
        {
            let mut inner = v.inner.lock();
            for i in 0..100 {
                inner.known.insert(
                    format!("given{i}"),
                    Known {
                        name: format!("given{i}"),
                        used: i + 1,
                        seen: 0,
                        given: None,
                        apart: false,
                    },
                );
            }
        }
        for i in 0..AT_MOST {
            v.touch(&[format!("seen{i}")], false, false);
        }
        let inner = v.inner.lock();
        assert!(inner.known.len() <= AT_MOST);
        assert!(
            (0..100).all(|i| inner.known.contains_key(&format!("given{i}"))),
            "every tag given kept"
        );
    }

    /// Given tags alone past the bound: those only seen go first, then the
    /// given ones least recently used.
    #[test]
    fn past_the_bound_with_given_tags_alone_the_oldest_given_go() {
        let v = vocabulary();
        {
            let mut inner = v.inner.lock();
            for i in 0..=AT_MOST {
                inner.known.insert(
                    format!("given{i}"),
                    Known {
                        name: format!("given{i}"),
                        used: u64::try_from(i).unwrap() + 1,
                        seen: 0,
                        given: None,
                        apart: false,
                    },
                );
            }
        }
        v.touch(&["only seen".into()], false, false);
        let inner = v.inner.lock();
        assert_eq!(inner.known.len(), KEPT);
        assert!(!inner.known.contains_key("only seen"), "seen alone: first");
        // Of the 2,001 given, those past `KEPT`, the least recently used.
        let gone = AT_MOST + 1 - KEPT;
        assert!((0..gone).all(|i| !inner.known.contains_key(&format!("given{i}"))));
        assert!((gone..=AT_MOST).all(|i| inner.known.contains_key(&format!("given{i}"))));
    }

    #[test]
    fn it_forgets_a_tenth_at_a_time_and_keeps_the_newest() {
        let v = vocabulary();
        {
            let mut inner = v.inner.lock();
            for i in 0..AT_MOST {
                inner.known.insert(
                    format!("old{i}"),
                    Known {
                        name: format!("old{i}"),
                        used: 0,
                        seen: i as u64 + 1,
                        given: None,
                        apart: false,
                    },
                );
            }
        }
        let len = || v.inner.lock().known.len();
        v.touch(&["new0".into()], false, false);
        assert_eq!(len(), KEPT);
        for i in 1..=AT_MOST - KEPT {
            v.touch(&[format!("new{i}")], false, false);
        }
        assert_eq!(len(), AT_MOST, "none forgotten below the bound");
        v.touch(&["new-last".into()], false, false);
        assert_eq!(len(), KEPT);
        let inner = v.inner.lock();
        assert!(inner.known.contains_key("new-last"));
        assert!(
            (0..=AT_MOST - KEPT).all(|i| inner.known.contains_key(&format!("new{i}"))),
            "the tags seen now outlive the old ones"
        );
        assert!(!inner.known.contains_key("old0"), "the oldest forgotten");
    }

    /// A tag met on encrypted volumes alone is offered while one is open,
    /// never written, and forgotten as it goes; met elsewhere, it is a tag
    /// like any other.
    #[test]
    fn a_tag_of_an_encrypted_volume_is_never_written() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = skwir_core::cache::Cache::new(tmp.path().to_path_buf());
        let of = || Vocabulary {
            slot: Some(cache.namespace("tags")),
            ..vocabulary()
        };
        let v = of();
        v.touch(&["work".into()], false, false);
        v.met_apart(&["private".into(), "work".into()], true);
        v.met_apart(&["both".into()], false);
        v.touch(&["both".into()], false, false);
        assert_eq!(v.known().len(), 3);
        v.write();
        let again = of();
        again.load();
        let mut kept = again.known();
        kept.sort();
        assert_eq!(kept, ["both", "work"]);
        v.forget_apart();
        assert_eq!(v.known().len(), 2, "gone with its volume");
        // A volume told apart after its tags were kept as any: forgotten,
        // before what is kept was read as after.
        let again = of();
        again.inner.lock().loaded = false;
        again.let_go(&["Both".into()]);
        again.load();
        assert_eq!(again.known(), ["work"]);
        again.let_go(&["work".into()]);
        again.write();
        let last = of();
        last.load();
        assert!(last.known().is_empty());
    }
}
