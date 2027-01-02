//! Which page of an archive has the tags it was found by (ADR-186): a hit
//! of `#beach` is found by its own tags, and where it is an archive whose
//! pages keep theirs, its row then says the first page that has them
//! (`keys::MATCHED`), as a `page:` or a `content:` term notes while it
//! decides. Read once the hit is told, never holding the walk: only the
//! archives found, a few at a time, in the background, none on a server
//! (nobody asked for its pages); what was read is kept (`Fields`).
use super::{
    Arc, CancelToken, Entry, EntryId, EntryKind, HashSet, ListingEvent, Mutex, Path, PathBuf,
    Priority, Query, Shared, VecDeque, reach,
};
use skwir_core::entry::{Value, keys};
use skwir_core::fields::{Matched, Part};

use crate::lang::{self, Expr};

/// The archives read at once at most: each by a helper of its own, on a
/// worker of its own, one always left to others.
const AT_ONCE: usize = 2;

/// What the pages of one run's hits are asked, and the hits to ask still.
pub(super) struct Pages {
    asked: Expr,
    /// The run's token: a walk again asks its own.
    cancel: CancelToken,
    waiting: Mutex<Waiting>,
}

/// The archives to read: what is kept of their pages is looked up first.
#[derive(Default)]
struct Waiting {
    hits: VecDeque<Hit>,
    /// The jobs taking them, each one archive before it goes back to the
    /// scheduler for the next: what the window waits for goes in between.
    reading: usize,
}

/// The hits of a batch whose pages are to be asked ([`Shared::hits_with_pages`]).
pub(super) struct Asked {
    pages: Arc<Pages>,
    hits: Vec<Hit>,
    ids: HashSet<EntryId>,
}

impl Asked {
    /// Whether `id`'s pages are asked: what they said last of it stands
    /// until they are read.
    pub(super) fn has(&self, id: EntryId) -> bool {
        self.ids.contains(&id)
    }
}

/// An archive found, where it is, and what its parts are.
pub(super) struct Hit {
    id: EntryId,
    path: PathBuf,
    kind: Part,
}

impl Pages {
    /// What the pages of the hits of `query`, run under `cancel`, are asked:
    /// nothing where it was not found by tags ([`Query::tags_of_a_page`]).
    pub(super) fn of(query: &Query, cancel: &CancelToken) -> Option<Arc<Pages>> {
        Some(Arc::new(Pages {
            asked: query.tags_of_a_page()?,
            cancel: cancel.clone(),
            waiting: Mutex::default(),
        }))
    }

    /// What `tags`, its pages' (`keys::PART_TAGS`), say of `hit`.
    fn said(&self, hit: Hit, tags: Option<Value>) -> (Hit, Option<Matched>) {
        let matched = tags.and_then(|tags| lang::page_of(&tags, hit.kind, &self.asked));
        (hit, matched)
    }

    /// The next hit to read, or none: its job ends.
    fn next(&self) -> Option<Hit> {
        let mut waiting = self.waiting.lock();
        let hit = waiting.hits.pop_front();
        if hit.is_none() {
            waiting.reading -= 1;
        }
        hit
    }
}

impl Shared {
    /// The hits among `told` whose pages are to be asked: archives of this
    /// machine whose pages' tags something reads. On a worker, no lock held:
    /// their names are typed.
    pub(super) fn hits_with_pages<'a>(
        &self,
        told: impl IntoIterator<Item = (&'a Entry, &'a Path)>,
    ) -> Option<Asked> {
        let pages = self.pages.lock().clone()?;
        let fields = &self.ctx.fields;
        // Each folder on the way named once, whatever it holds.
        let met = reach::Met::default();
        let hits: Vec<Hit> = told
            .into_iter()
            .filter(|(entry, _)| entry.opens() == EntryKind::File)
            .filter_map(|(entry, path)| {
                let kind = fields.parts(keys::PART_TAGS, entry.type_name())?;
                let reads = reach::Reads::entry(entry, path);
                let remote = reads
                    .on_remote()
                    .unwrap_or_else(|| reads.remote_in(&met).is_some());
                (!remote).then(|| Hit {
                    id: entry.id,
                    path: path.to_path_buf(),
                    kind,
                })
            })
            .collect();
        (!hits.is_empty()).then(|| Asked {
            ids: hits.iter().map(|hit| hit.id).collect(),
            pages,
            hits,
        })
    }

    /// Ask the pages of the hits `asked`, told to the pane already: those
    /// known are told together, then each archive to read on its own.
    pub(super) fn ask_pages(&self, asked: Option<Asked>) {
        let (Some(Asked { pages, hits, .. }), Some(this)) = (asked, self.me.upgrade()) else {
            return;
        };
        let cancel = pages.cancel.clone();
        self.ctx
            .scheduler
            .spawn(Priority::Background, "query.pages", cancel, move || {
                let mut found = Vec::new();
                let mut unread = Vec::new();
                for hit in hits {
                    if pages.cancel.is_cancelled() {
                        return;
                    }
                    let kept = this
                        .ctx
                        .fields
                        .kept(keys::PART_TAGS, &hit.path, &pages.cancel);
                    match kept {
                        Some(tags) => found.push(pages.said(hit, tags)),
                        None => unread.push(hit),
                    }
                }
                this.tell_pages(&pages, found);
                let start = {
                    let most = AT_ONCE.min(this.ctx.scheduler.workers().saturating_sub(1).max(1));
                    let mut waiting = pages.waiting.lock();
                    waiting.hits.extend(unread);
                    let start = most.saturating_sub(waiting.reading).min(waiting.hits.len());
                    waiting.reading += start;
                    start
                };
                for _ in 0..start {
                    Shared::read_next(&this, &pages);
                }
            });
    }

    /// Read the pages of the next archive waiting, in a job of its own that
    /// asks for the one after it; what it says is told at once.
    fn read_next(this: &Arc<Self>, pages: &Arc<Pages>) {
        let (shared, pages) = (Arc::clone(this), Arc::clone(pages));
        this.ctx.scheduler.spawn(
            Priority::Background,
            "query.pages",
            pages.cancel.clone(),
            move || {
                let Some(hit) = pages.next() else {
                    return;
                };
                let tags = shared
                    .ctx
                    .fields
                    .get(keys::PART_TAGS, &hit.path, &pages.cancel);
                if pages.cancel.is_cancelled() {
                    return;
                }
                shared.tell_pages(&pages, vec![pages.said(hit, tags)]);
                Shared::read_next(&shared, &pages);
            },
        );
    }

    /// Keep what the pages of `found` said and read again the rows it
    /// changes: read again, a row is told with what is kept of it
    /// (`Results::noted`), under the rule of every read of one.
    fn tell_pages(&self, pages: &Pages, found: Vec<(Hit, Option<Matched>)>) {
        if found.is_empty() {
            return;
        }
        let mut changed = Vec::new();
        {
            let _walk = self.walk.lock();
            if pages.cancel.is_cancelled() {
                return;
            }
            let mut results = self.results.lock();
            for (hit, matched) in found {
                if !results.holds(hit.id, &hit.path)
                    || results.matched.get(&hit.id) == matched.as_ref()
                {
                    continue;
                }
                match matched {
                    Some(matched) => {
                        results.matched.insert(hit.id, matched);
                    }
                    None => {
                        results.matched.remove(&hit.id);
                    }
                }
                changed.push((hit.id, Priority::Normal));
            }
            if !results.matched.is_empty() && !changed.is_empty() {
                self.tx.send(ListingEvent::SaysMatches);
            }
        }
        self.read_again(changed);
    }
}
