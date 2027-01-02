//! The `query` location: a parallel walk of the root that streams matches
//! as a virtual listing. Entries are stat-ed only when the query needs it
//! (and always once for their identity when they match).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::ops::Bound;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant, SystemTime};

use crossbeam_channel::Receiver;
use parking_lot::Mutex;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::coverage::{Coverage, Hole, Proof, Why};
use skwir_core::entry::{Entry, EntryId, EntryKind};
use skwir_core::fs::{Dir, Newest, Read, Reading, Statter, Tickets, reach};
use skwir_core::location::{
    EmptyState, EventSink, ListingEvent, Location, LocationProvider, Nearest, OpenContext,
    OpenLocation, RestsOn,
};
use skwir_core::names::Absent;
use skwir_core::op::Change;
use skwir_core::scheduler::{Lane, Priority};
use skwir_core::walks::{Below, LeftOut};
use skwir_core::words;
use skwir_core::words::Words;

use crate::lang::{self, Candidate, Late, Query, Ranking, Verdict};

mod pages;

pub const SCHEME: &str = "query";

/// Provider for `query:<expression>` locations. Every walk and stat it
/// starts ends when the plugin is disabled (`lifetime`), not only when its
/// pane moves on.
#[derive(Debug)]
pub struct QueryProvider {
    lifetime: CancelToken,
    open: Searches,
    /// To name the folder a search looks in as the sidebar does.
    app: Weak<App>,
}

/// The searches open now, to check again what a plan changed.
#[derive(Clone, Default)]
pub struct Searches(Arc<Mutex<Vec<(Location, std::sync::Weak<Shared>)>>>);

impl std::fmt::Debug for Searches {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Searches").finish_non_exhaustive()
    }
}

impl Searches {
    /// What a finished plan changed (`Executor::observe`): each open
    /// search checks again, on a worker, the files it changed under its
    /// root, as the walk would have. A search does not watch the folders
    /// it walked, but what skwir did it sees at once.
    pub fn changed(&self, changes: &[Change]) {
        let open: Vec<(Location, Arc<Shared>)> = {
            let mut open = self.0.lock();
            open.retain(|(_, s)| s.strong_count() > 0);
            open.iter()
                .filter_map(|(l, s)| Some((l.clone(), s.upgrade()?)))
                .collect()
        };
        for (location, shared) in open {
            if !shared.touched_by(changes) {
                continue;
            }
            let changes = changes.to_vec();
            let cancel = shared.walk.lock().clone();
            let s = Arc::clone(&shared);
            shared.ctx.scheduler.spawn_reading(
                shared.reads(),
                Priority::Normal,
                "query.recheck",
                cancel.clone(),
                move || {
                    s.recheck(&location, &changes, &cancel);
                },
            );
        }
    }
}

impl Searches {
    /// `shown` was searched as any search is (Enter, once its words were
    /// typed): a search of it opened as they were typed is one no longer,
    /// and asked again unless an index answered it live.
    pub fn searched(&self, shown: &Location) {
        let open: Vec<Arc<Shared>> = self
            .0
            .lock()
            .iter()
            .filter(|(l, _)| l == shown)
            .filter_map(|(_, s)| s.upgrade())
            .collect();
        for shared in open {
            Shared::searched(&shared, shown);
        }
    }
}

thread_local! {
    /// Whether what opens a search on this thread now opens one shown as
    /// its words are typed (`as_typed`).
    static TYPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run `f`, which shows a search as its words are typed (`query.search`'s
/// `in_place`): the search it opens, on this thread as a pane opens one,
/// is answered as the address field decided it would be
/// ([`answered_at_once`]), never otherwise (ADR-150, 13).
pub fn as_typed<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            TYPED.set(self.0);
        }
    }
    let _restore = Restore(TYPED.replace(true));
    f()
}

/// How a search was asked (ADR-150, 13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Typing {
    /// As any search is: Enter, F5, a script, an agent.
    No,
    /// Shown as its words are typed: asked of the index that answers at
    /// once alone, as it runs now, never synced where that is a check.
    /// Until proven live, Enter asks again as any search does, which may
    /// prove what an index that cannot answered as of (an engine started,
    /// a check).
    Typed,
    /// That, answered as Enter's search would answer it: by an index live,
    /// its sync a barrier, or walked whole, no index asked.
    TypedAnswered,
}

impl QueryProvider {
    pub fn new(lifetime: CancelToken, open: Searches, app: Weak<App>) -> Self {
        QueryProvider {
            lifetime,
            open,
            app,
        }
    }
}

impl LocationProvider for QueryProvider {
    fn scheme(&self) -> &str {
        SCHEME
    }

    fn folded(&self, location: &Location) -> Option<skwir_core::grouping::FoldedGroups> {
        let app = self.app.upgrade()?;
        crate::saved(&app)
            .into_iter()
            .find(|s| s.at.is_none() && s.expr == location.rest)
            .and_then(|s| s.folded)
    }

    /// A search holds a lens in its own terms (ADR-107): one brought in is
    /// added to them (`facets::with_lens`); one typed, kept or shown again
    /// as it was (ADR-109) is as written. What of them the listing can
    /// decide is the lens it then holds. One whose terms take nothing new
    /// is shown as it is written; one that does not read says what is
    /// wrong, and the pane keeps its lens.
    fn lensed(
        &self,
        location: &Location,
        lens: Option<&skwir_core::workspace::Lens>,
        bring: skwir_core::workspace::Bring,
    ) -> Option<(Location, Option<skwir_core::workspace::Lens>)> {
        use skwir_core::workspace::Bring;
        let expr = &location.rest;
        let Ok(as_written) = crate::facets::with_lens(expr, "") else {
            return Some((location.clone(), lens.cloned()));
        };
        let words = lens.map_or("", |lens| &*lens.words);
        let brought = match bring {
            Bring::Nothing => Ok(as_written.clone()),
            Bring::Added => crate::facets::with_lens(expr, words),
        };
        let shown = match brought {
            Ok(brought) if brought != as_written => Location::new(SCHEME, brought),
            _ => location.clone(),
        };
        let own = crate::lens::lens_of(&shown.rest);
        Some((shown, own))
    }

    /// What the search looks for and where, as words a saved one is
    /// named by (`suggested_words`): what it looks for is the query's own,
    /// as written, its place the sidebar's words for it.
    fn title(&self, location: &Location) -> Option<Words> {
        Some(crate::suggested_words(
            self.app.upgrade().as_deref(),
            &location.rest,
        ))
    }

    /// A search is in the folder it looks in, or the place it searches as
    /// it lists (`in:recent:`): Up goes there, and the address shows that
    /// trail, the search as pills after it.
    fn trail(&self, location: &Location) -> Option<skwir_core::location::Trail> {
        let query = lang::parse(&location.rest).ok()?;
        // A content term, a page's, notes where it matched (ADR-178).
        let matches = query.notes_matches();
        let app = self.app.upgrade();
        let own = skwir_core::location::Crumb::new(
            crate::suggested_words(app.as_deref(), &location.rest),
            location.clone(),
        );
        let (base, crumbs) = match query.within {
            Some(place) => {
                let title = app.as_deref().map_or_else(
                    || Words::as_written(place.to_string()),
                    |app| app.location_title(&place),
                );
                (
                    None,
                    vec![skwir_core::location::Crumb::new(title, place), own],
                )
            }
            None => (Some(query.root), vec![own]),
        };
        Some(skwir_core::location::Trail {
            base,
            crumbs,
            filters: Vec::new(),
            toggles: Vec::new(),
            holds_places: false,
            one_folder: false,
            matches,
        })
    }

    fn searches(&self, _location: &Location) -> bool {
        true
    }

    /// A search by meaning (`about:`, `like:`) is shown nearest first, as
    /// its index ranked it (`keys::SCORE`), whatever the pane was sorted
    /// by: any other order of its few files says nothing a ranking does
    /// not.
    fn order(&self, location: &Location) -> Option<skwir_core::orders::Order> {
        lang::parse(&location.rest)
            .ok()?
            .ranking()
            .map(|_| skwir_core::orders::Order {
                key: skwir_core::location::SortKey::Score,
                ascending: false,
                group: skwir_core::grouping::GroupBy::None,
                group_ascending: true,
                folders_first: None,
                hidden_place: None,
            })
    }

    /// The tags its `tag:` terms ask of every match.
    fn tags_shown(&self, location: &Location) -> Vec<String> {
        lang::parse(&location.rest)
            .map(|query| {
                query
                    .required_tags()
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Its root, or what the place it searches within reads (a folder
    /// written `in:path:/…` among them): what an agent's call may open.
    fn folders_read(&self, location: &Location) -> Vec<std::path::PathBuf> {
        match lang::parse(&location.rest) {
            Ok(query) => match query.within {
                Some(place) => self
                    .app
                    .upgrade()
                    .map(|app| app.folders_read(&place))
                    .unwrap_or_default(),
                None => vec![query.root],
            },
            // Refused when opened: nothing is read.
            Err(_) => Vec::new(),
        }
    }

    fn icon(&self, _location: &Location) -> Option<&'static str> {
        Some("search")
    }

    fn empty_state(&self, location: &Location) -> Option<EmptyState> {
        // Nothing that reads the tags of pages is on: no archive was asked.
        let unread = |app: Arc<App>| {
            let query = lang::parse(&location.rest).ok()?;
            let asks = query
                .expr
                .as_ref()?
                .any_term(&|t| matches!(t, lang::Term::Page(_)));
            (asks && (!app.fields.knows(skwir_core::entry::keys::PART_TAGS)
                || app.notes.in_archives().is_empty()))
            .then(|| {
                words!(
                    query_page_tags_unread = "Nothing that reads tags kept inside archives is on. Turn on TagSpaces, and Comics or Archives, in Settings › Plugins, and have TagSpaces read in Settings › Tags and notes.",
                    note = "Under Nothing found, in the pane of a search for archives by the tags of their pages (page:) while the plugins that read such tags are off. TagSpaces, Comics and Archives are plugins, by their titles; Settings › Plugins is the page's place, as the settings window names it, and Settings › Tags and notes the one where each place tags are kept is read or not."
                )
            })
        };
        if let Some(detail) = self.app.upgrade().and_then(unread) {
            return Some(EmptyState::new(nothing_found(), detail));
        }
        let detail = crate::facets::text_of(&location.rest)
            .filter(|text| !text.is_empty())
            .map(|text| {
                words!(
                    query_nothing_found_detail = "No file matches { $text } here. Check the spelling or search a folder higher up.",
                    text = skwir_core::words::Name(text.clone()),
                    note = "Under Nothing found, in a search's pane. text: the words searched for, as typed."
                )
            })
            .unwrap_or_default();
        Some(EmptyState::new(nothing_found(), detail))
    }

    fn follows_hidden(&self, location: &Location) -> bool {
        lang::parse(&location.rest).is_ok_and(|q| q.hidden_asked.is_none() && q.within.is_none())
    }

    fn shows_hidden(&self, location: &Location) -> bool {
        lang::parse(&location.rest).is_ok_and(|q| q.hidden_asked == Some(true))
    }

    fn open(&self, location: &Location, ctx: OpenContext) -> anyhow::Result<Arc<dyn OpenLocation>> {
        let query = asked(location, &ctx).map_err(crate::query_error)?;
        // A search of what a place lists (`in:recent:`), not a walk.
        if let Some(place) = query.within.clone() {
            let app = self
                .app
                .upgrade()
                .ok_or_else(|| anyhow::anyhow!(words!(query_app_ended = "the app has ended")))?;
            return crate::within::open(
                &app,
                location.clone(),
                query,
                &place,
                &ctx,
                &self.lifetime,
            );
        }
        // Whether the root is a folder is I/O (a sleeping disk can block
        // it): the walk checks, and reports a listing error.
        anyhow::ensure!(
            query.root.is_absolute(),
            words!(
                query_root_not_absolute = "query root { $path } is not an absolute path",
                path = query.root.display().to_string(),
                note = "An error of a search whose folder is not written whole (from /). path: the folder, as written."
            )
        );
        let app = self.app.clone();
        let rule: Rule = Arc::new(move || {
            app.upgrade()
                .map_or_else(|| Arc::new(LeftOut::none()), |app| app.left_out())
        });
        let typing = if TYPED.get() {
            Typing::Typed
        } else {
            Typing::No
        };
        let open = QueryLocation::open(location.clone(), query, &ctx, &self.lifetime, rule, typing);
        let mut searches = self.open.0.lock();
        // The searches closed since are let go of here too, not only when
        // a plan runs: each search typed is one.
        searches.retain(|(_, s)| s.strong_count() > 0);
        searches.push((location.clone(), Arc::downgrade(&open.shared)));
        drop(searches);
        Ok(open)
    }
}

/// What the search at `location` asks: hidden files as it says, else as the
/// pane showed them when it opened (`ctx`). Every run of a search and every
/// check of its results asks here: one that read the words alone would take
/// the hidden files out of a search showing them.
fn asked(location: &Location, ctx: &OpenContext) -> Result<Query, lang::ParseError> {
    let mut query = lang::parse(&location.rest)?;
    query.hidden = query.hidden_asked.unwrap_or(ctx.hidden_shown);
    Ok(query)
}

/// What walks leave out now (`App::left_out`), asked when a run starts.
type Rule = Arc<dyn Fn() -> Arc<LeftOut> + Send + Sync>;

/// Whether a folder leads to what a lens keeps
/// (`registry::FilterReader::leads`): what a search of the folder for the
/// lens's words would answer, by that search, ended at its first match. A
/// folder is left out only on the search's own word for it. Ends with the
/// plugin, as a search does. Asked for every folder a lens shows, it asks
/// a names index as a search shown as typed does (`Typing::Typed`): only
/// the one answering at once, which starts nothing and syncs nothing.
pub fn leads_of(app: Weak<App>, lifetime: CancelToken) -> skwir_core::registry::LeadsBelow {
    Arc::new(move |words, dir, ctx| {
        let ctx = OpenContext {
            cancel: ctx.cancel.linked(&lifetime),
            ..ctx.clone()
        };
        let ctx = &ctx;
        let app = app.clone();
        let rule: Rule = Arc::new(move || {
            app.upgrade()
                .map_or_else(|| Arc::new(LeftOut::none()), |app| app.left_out())
        });
        leads(words, dir, ctx, rule)
    })
}

fn leads(words: &str, dir: &Path, ctx: &OpenContext, rule: Rule) -> Option<bool> {
    let mut query = lang::parse(words).ok()?;
    query.root = dir.to_path_buf();
    query.hidden = ctx.hidden_shown;
    let ctx = OpenContext {
        batch_size: 1,
        ..ctx.clone()
    };
    let (tx, rx) = ctx.channel();
    let stop = ctx.cancel.child();
    let shared = Shared {
        me: Weak::new(),
        tx,
        root: dir.to_path_buf(),
        rule,
        lane: Mutex::new(reach::lane_known(dir, None)),
        real_root: Mutex::new(None),
        results: Mutex::default(),
        tickets: Tickets::default(),
        walk: Mutex::new(stop.clone()),
        lifetime: ctx.cancel.clone(),
        first: Some(stop.clone()),
        unlooked: AtomicBool::new(false),
        typing: Mutex::new(Typing::Typed),
        pages: Mutex::default(),
        ctx,
        #[cfg(test)]
        counted: Counted::default(),
    };
    shared.run(&query, &stop);
    if shared.ctx.cancel.is_cancelled() {
        return None;
    }
    let found = rx
        .try_iter()
        .any(|event| matches!(event, ListingEvent::Added(entries) if !entries.is_empty()));
    // Finding nothing where the walk could not look proves nothing: a
    // folder below that could not be read or a mount the walk does not
    // enter, as the folder itself that cannot be read. Exclusions are the
    // search's own word, and stay.
    if !found && (shared.unlooked.load(Ordering::Relaxed) || std::fs::read_dir(dir).is_err()) {
        return None;
    }
    Some(found)
}

pub struct Shared {
    /// Itself, for what it reads again of its own accord (`read_again`):
    /// none where it is asked whether anything is there (`leads_of`), which
    /// no pane asks to read.
    me: Weak<Shared>,
    ctx: OpenContext,
    tx: EventSink,
    root: PathBuf,
    /// What its walks leave out below the root (ADR-125).
    rule: Rule,
    /// Its root's lane, once known: from memory where it can be told so,
    /// else as the walk named it opening the root, a link on the way
    /// followed (`Scheduler::spawn_reading`), refined by the opened
    /// folder's device. Kept for every later read, including hydration.
    lane: Mutex<Option<Lane>>,
    /// The root's real path, as the last walk read it on its worker:
    /// `None` until then, or when it could not be read.
    real_root: Mutex<Option<PathBuf>>,
    results: Mutex<Results>,
    /// Each read of its results takes the next just before it reads (a
    /// walk, its matches sharing one; a recheck's stat; a hydration's).
    tickets: Tickets,
    /// The current walk's token. Results are published while holding it, so
    /// once a refresh has swapped it no batch of the old walk can land, nor
    /// a hydration or a recheck asked before (their tokens its children).
    walk: Mutex<CancelToken>,
    /// The pane's and the plugin's lifetimes together.
    lifetime: CancelToken,
    /// Where it asks whether anything is there at all (`leads_of`): the
    /// walk ends at the first match, and the root itself may be one.
    first: Option<CancelToken>,
    /// Something below the root was not looked at: a folder that could
    /// not be read, a network mount never entered.
    unlooked: AtomicBool,
    /// Whether it was shown as its words were typed (ADR-150, 13).
    typing: Mutex<Typing>,
    /// What the pages of the archives the current run finds are asked,
    /// where it finds files by their tags (ADR-186).
    pages: Mutex<Option<Arc<pages::Pages>>>,
    /// Rechecks run, results they looked at, and folders whose names were
    /// read for the stores: what the tests count.
    #[cfg(test)]
    counted: Counted,
}

#[cfg(test)]
struct Counted {
    rechecks: std::sync::atomic::AtomicUsize,
    /// Told as each recheck ends, however it ends.
    rechecked: (
        crossbeam_channel::Sender<()>,
        crossbeam_channel::Receiver<()>,
    ),
    considered: std::sync::atomic::AtomicUsize,
    names_read: std::sync::atomic::AtomicUsize,
    /// The files a search by meaning read, every round.
    read_by_meaning: std::sync::atomic::AtomicUsize,
    /// The clock the names kept go by: stopped when the search opened, so
    /// what a test counts does not hang on how busy the machine is (the
    /// test of `Named` moves its clock itself).
    clock: Instant,
}

/// Tells a recheck ended as it is dropped, however it ends.
#[cfg(test)]
struct Rechecked<'a>(&'a crossbeam_channel::Sender<()>);

#[cfg(test)]
impl Drop for Rechecked<'_> {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

#[cfg(test)]
impl Default for Counted {
    fn default() -> Self {
        Counted {
            rechecks: std::sync::atomic::AtomicUsize::default(),
            rechecked: crossbeam_channel::unbounded(),
            considered: std::sync::atomic::AtomicUsize::default(),
            names_read: std::sync::atomic::AtomicUsize::default(),
            read_by_meaning: std::sync::atomic::AtomicUsize::default(),
            clock: Instant::now(),
        }
    }
}

/// What a hydration sends at least at a time as it reads folders (as
/// `fs::hydrate_paths` does): a search's results are from many folders, a
/// few each, and an event a folder would wake the window as often.
const SENT_EVERY: usize = 256;

/// The results shown, by id and by path: `path_of` asks by id, and a
/// recheck asks which are at or below each path a plan's changes say (a
/// range of paths in order), not every result for every plan.
///
/// What every read of a result found (the walk's, a recheck's, a
/// hydration's) is applied here, under its lock, and sent under it: of two
/// reads of a path, the one begun later stands, whichever is told last
/// (`Results::stands`, AGENTS.md, "Watchers act on changes"), its ticket
/// taken of the search's `Shared::tickets`.
#[derive(Default)]
struct Results {
    by_id: skwir_core::hashing::Map<EntryId, Arc<Path>>,
    by_path: ByPath,
    /// The results whose rows the metadata providers filled: what a stat
    /// alone told since leaves filled (`Listing::upsert` keeps their
    /// fields).
    filled: skwir_core::hashing::Set<EntryId>,
    /// The rows a pane asked to be read (`OpenLocation::hydrate`): each is
    /// answered by a read begun after what told it last. Told again bare
    /// (a walk again, a stat alone), or its answer left out behind such a
    /// tell, it is read again of its own accord: the pane, which asks once,
    /// may not ask again (it does not when it applies the row taken out and
    /// told back in one sync). Kept while its row goes and comes back (a
    /// refresh, a rename undone); let go of as a walk ends without it.
    asked: HashMap<EntryId, Asked>,
    /// Which read of each path was applied last, while an older read is
    /// under way.
    newest: Newest<PathBuf>,
    /// The folders (or files) a plan's changes replaced or took away, each
    /// with the ticket taken as a recheck learned it: what a read begun
    /// before found below one (a walk's match held in its batch) is left
    /// out, the recheck reading what is there now. Let go of once no read
    /// is under way (`Shared::reading`).
    replaced: BTreeMap<PathBuf, u64>,
    /// The results a recheck moved where a plan put them as it learned the
    /// plan (`Results::follow`), not told yet, each by the ticket the
    /// recheck to tell it learned at: its read where the file went tells
    /// it, renamed where it is another entry there. A hydration asked
    /// meanwhile is not read (`Shared::hydrate`): read where the file went
    /// under the id of the name it had, it would stand over the recheck's
    /// read and keep that id. Read again as asked once told
    /// (`Results::followed`).
    moving: HashMap<EntryId, u64>,
    /// Whether a run is under way: from its start until it says its answer
    /// whole. A search shown again while one runs lets it go on (ADR-166).
    walking: bool,
    /// The results told since the run that searches again in place began
    /// (`Shared::search_again`, ADR-166), by a walk or a recheck: those it
    /// did not tell go once it is whole. `None` in any other run.
    again: Option<skwir_core::hashing::Set<EntryId>>,
    /// A search by meaning's ranking (ADR-094, 5): each file ranked, by
    /// the path the walk would find it at, with its score, held as the run
    /// that asked the index begins to read (`Results::hold_ranking`), then
    /// followed where a plan puts it (`Results::rerank`). By path: another
    /// file put at a ranked one's name (a copy onto it) takes its score.
    /// Grows as the run asks the index for more (`Shared::ranked`, no
    /// deeper than `MEANING_DEEPEST`); what it ranks past the last file its
    /// answer keeps is no part of the answer (`Results::rank_up_to`), and,
    /// once the run is complete, all is let go of but the files shown, the
    /// results a plan took out while it ran (`taken_out`) and the files a
    /// recheck still reads (`rereading`), each let go of once read
    /// (`Results::walked`): a search holds the ranks of about
    /// `MEANING_LIMIT` files for its life (ADR-094, amended 2026-12-09). In path order: a plan's changes
    /// follow only what is at or below the paths they name
    /// (`ranked_under`), as `Results::under` finds the results, never the
    /// whole ranking, which holds every file the index gave below the root
    /// while a run where few pass goes on.
    ranking: BTreeMap<PathBuf, Ranked>,
    /// Where a plan's changes took out a result while a search by
    /// meaning's run goes on (`Results::take_out`: gone, or read again and
    /// no longer passing), its rank kept by `Results::walked` beside the
    /// files shown, so an Undo puts it back (ADR-094, amended 2026-12-09,
    /// 2): no more than the results it held, never every file ranked below
    /// a folder a plan took away. `Some` from the run's first ranking held
    /// until it is complete.
    taken_out: Option<HashSet<PathBuf>>,
    /// The ranked paths a recheck reads again, noted while a search by
    /// meaning's run goes on (`Results::rerank`: moved, changed, another
    /// file put there, a folder holding it put back), each by the ticket
    /// that recheck learned at, as `moving` is: their ranks kept by
    /// `Results::walked`, so a read still under way as the run ends shows
    /// what passes with its rank. Each let go of as that recheck applies
    /// what it read (`Results::reread`), its rank with it once the run is
    /// complete unless a result was or is there: what the run keeps stays
    /// about what it shows, however many files a plan moved.
    rereading: HashMap<PathBuf, u64>,
    /// The rank of the last file a search by meaning's answer keeps, once a
    /// round was cut to its best (`Results::rank_up_to`): what the ranking
    /// holds past it is no part of the answer (`Results::ranked`), let go
    /// of as the run ends (`Results::walked`), never walked under the lock.
    cut: Option<usize>,
    /// What plans changed while a search by meaning's index is asked: what
    /// the ranking it gives is followed through (`Results::hold_ranking`),
    /// as the index may not know it yet. `None` once that ranking is held.
    asking: Option<Vec<Change>>,
    /// The score of each result ranked, by its id (`keys::SCORE`): told
    /// with every row of it sent (added, renamed, read again), since a row
    /// told anew replaces what the listing held of it. Follows a result
    /// renamed; goes with it.
    scores: HashMap<EntryId, f64>,
    /// Where each result matched in its file, by its id (`keys::MATCHED`,
    /// ADR-178): what its last evaluation noted, or its pages read since
    /// (`pages::Pages`), told again with a row read again (a hydration), which
    /// evaluates nothing and replaces what the listing held of it.
    matched: HashMap<EntryId, skwir_core::fields::Matched>,
    /// How many ranked paths plans' changes followed (`Results::rerank`).
    #[cfg(test)]
    reranked: usize,
    /// The most ranked paths it held at once (`Results::hold_ranking`).
    #[cfg(test)]
    most_ranked: usize,
}

/// The paths `ranking` holds at `path` or below it: paths in order keep
/// those below a folder together, from the folder on (`Results::under`).
fn ranked_under<'a>(
    ranking: &'a BTreeMap<PathBuf, Ranked>,
    path: &'a Path,
) -> impl Iterator<Item = &'a PathBuf> {
    ranking
        .range::<Path, _>((Bound::Included(path), Bound::Unbounded))
        .take_while(move |(at, _)| at.starts_with(path))
        .map(|(at, _)| at)
}

/// A file a search by meaning's index ranked (`Results::ranking`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ranked {
    score: f64,
    /// Its place in the run's ranking, best first: in the order the index
    /// gave the files, each asked of it after those it gave before.
    rank: usize,
}

/// A row asked to be read (`Results::asked`).
#[derive(Clone, Copy)]
struct Asked {
    /// The least ticket its latest read takes: an answer of a read begun
    /// before is not that read's.
    since: u64,
    priority: Priority,
    /// Its latest read is under way: asked again meanwhile, it is not read
    /// twice, and what tells it meanwhile leaves it to that read.
    reading: bool,
}

/// Where a search's reads are counted (`Reading::begin`).
fn newest_of(results: &mut Results) -> &mut Newest<PathBuf> {
    &mut results.newest
}

/// A read of a search's results under way ([`Shared::reading`]): dropped
/// with the results' lock free, after its last answer is applied.
struct Reads<'a> {
    reading: Option<Reading<'a, Results, PathBuf>>,
    results: &'a Mutex<Results>,
}

impl Drop for Reads<'_> {
    fn drop(&mut self) {
        drop(self.reading.take());
        // None left that began before what a recheck learned.
        let mut results = self.results.lock();
        if results.newest.is_idle() {
            results.replaced.clear();
        }
    }
}

/// The results at one path: one, but for a file found there again under
/// another identity before the old result was taken out.
enum Ids {
    One(EntryId),
    Many(Vec<EntryId>),
}

impl Ids {
    fn as_slice(&self) -> &[EntryId] {
        match self {
            Ids::One(id) => std::slice::from_ref(id),
            Ids::Many(ids) => ids,
        }
    }

    fn push(&mut self, id: EntryId) {
        match self {
            Ids::One(one) if *one == id => {}
            Ids::One(one) => *self = Ids::Many(vec![*one, id]),
            Ids::Many(ids) if ids.contains(&id) => {}
            Ids::Many(ids) => ids.push(id),
        }
    }

    /// Take `id` out: whether none is left.
    fn remove(&mut self, id: EntryId) -> bool {
        match self {
            Ids::One(one) => *one == id,
            Ids::Many(ids) => {
                ids.retain(|other| *other != id);
                ids.is_empty()
            }
        }
    }
}

/// The results by path, in the order of their keys ([`ordered_key`]):
/// those below a folder follow it, together, for what asks which are at or
/// below a path (`under`: a plan's changes, a few paths each). A key is
/// compared as bytes: the paths of a walk's results are long and alike,
/// and a lookup in `Path`'s order compared them component by component,
/// under the lock every walker waits on, the most of a search's time once
/// it found tens of thousands. Its paths are `Results::by_id`'s: kept once
/// (ADR-166, Built: a map by path beside it weighed more than it saved).
#[derive(Default)]
struct ByPath {
    ordered: BTreeMap<Box<[u8]>, Ids>,
}

impl ByPath {
    fn get(&self, path: &Path) -> Option<&Ids> {
        self.ordered.get(ordered_key(path).as_slice())
    }

    #[cfg(test)]
    fn contains_key(&self, path: &Path) -> bool {
        self.get(path).is_some()
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.ordered.len()
    }

    fn clear(&mut self) {
        self.ordered.clear();
    }

    /// `id` a result at `path`.
    fn add(&mut self, id: EntryId, path: &Path) {
        match self.ordered.entry(ordered_key(path).into_boxed_slice()) {
            std::collections::btree_map::Entry::Occupied(mut ids) => ids.get_mut().push(id),
            std::collections::btree_map::Entry::Vacant(at) => {
                at.insert(Ids::One(id));
            }
        }
    }

    /// `id` no longer a result at `path`.
    fn take(&mut self, id: EntryId, path: &Path) {
        let key = ordered_key(path);
        if self
            .ordered
            .get_mut(key.as_slice())
            .is_some_and(|ids| ids.remove(id))
        {
            self.ordered.remove(key.as_slice());
        }
    }

    /// The results at `path` or below it, from the folder on: its key
    /// begins theirs, at a component's end.
    fn under(&self, path: &Path) -> impl Iterator<Item = EntryId> + '_ {
        let key = ordered_key(path);
        let from = key.clone();
        self.ordered
            .range::<[u8], _>((Bound::Included(from.as_slice()), Bound::Unbounded))
            .take_while(move |(at, _)| {
                at.starts_with(&key) && at.get(key.len()).is_none_or(|next| *next == 0)
            })
            .flat_map(|(_, ids)| ids.as_slice().iter().copied())
    }
}

/// `path` as a key whose bytes are in the order of its components: each
/// component's bytes after a 0, which no name holds and every byte is
/// above, so a folder's key begins every key below it and they follow it
/// together, as `Path`'s order of components has them.
fn ordered_key(path: &Path) -> Vec<u8> {
    let mut key = Vec::with_capacity(path.as_os_str().len() + 8);
    for component in path.components() {
        key.push(0);
        key.extend_from_slice(component.as_os_str().as_encoded_bytes());
    }
    key
}

impl Results {
    fn get(&self, id: EntryId) -> Option<&Arc<Path>> {
        self.by_id.get(&id)
    }

    /// Whether `id` is a result at `path` still: what a read of it there
    /// says is about its row.
    fn holds(&self, id: EntryId, path: &Path) -> bool {
        self.by_id.get(&id).is_some_and(|at| **at == *path)
    }

    /// `id` a result at `path`, told `filled` or not: a row told again
    /// under its id keeps what the providers filled
    /// (`Listing::upsert`).
    fn insert(&mut self, id: EntryId, path: PathBuf, filled: bool) {
        let kept = self.filled.contains(&id);
        let score = self.scores.get(&id).copied();
        let matched = self.matched.remove(&id);
        let kept = self.remove(id).is_some() && kept;
        if let Some(score) = score {
            self.scores.insert(id, score);
        }
        if let Some(matched) = matched {
            self.matched.insert(id, matched);
        }
        let path: Arc<Path> = Arc::from(path);
        self.by_path.add(id, &path);
        self.by_id.insert(id, path);
        if let Some(again) = &mut self.again {
            again.insert(id);
        }
        if filled || kept {
            self.filled.insert(id);
        }
    }

    fn remove(&mut self, id: EntryId) -> Option<Arc<Path>> {
        let path = self.by_id.remove(&id)?;
        self.by_path.take(id, &path);
        self.filled.remove(&id);
        self.moving.remove(&id);
        self.scores.remove(&id);
        self.matched.remove(&id);
        Some(path)
    }

    /// What the evaluation that just told `entry` noted of where it
    /// matched, kept for its rows read again: none noted, none kept, unless
    /// its pages say it, read after it is told (`asked`): `entry` is told
    /// with what they said last. After `insert`.
    fn note(&mut self, entry: &mut Entry, asked: Option<&pages::Asked>) {
        match skwir_core::fields::Matched::of(&entry.metadata) {
            Some(matched) => {
                self.matched.insert(entry.id, matched);
            }
            None if asked.is_some_and(|asked| asked.has(entry.id)) => self.noted(entry),
            None => {
                self.matched.remove(&entry.id);
            }
        }
    }

    /// `entry`, read again without being evaluated, with where its last
    /// evaluation noted it matched.
    fn noted(&self, entry: &mut Entry) {
        if let Some(matched) = self.matched.get(&entry.id) {
            entry.metadata.set(
                skwir_core::entry::keys::MATCHED,
                matched.value(),
                skwir_core::entry::Provenance::Plugin {
                    name: Arc::from(crate::ID),
                },
            );
        }
    }

    /// `entry`, told at `path`, with its score where its search ranks
    /// (`keys::SCORE`): its own, kept by its id, else the ranking's at
    /// `path`, kept by its id from then on. None in any other search.
    fn score(&mut self, entry: &mut Entry, path: &Path) {
        let score = if let Some(score) = self.scores.get(&entry.id) {
            *score
        } else {
            let Some(Ranked { score, .. }) = self.ranked(path) else {
                return;
            };
            self.scores.insert(entry.id, score);
            score
        };
        entry.metadata.set(
            skwir_core::entry::keys::SCORE,
            skwir_core::entry::Value::Float(score),
            skwir_core::entry::Provenance::Plugin {
                name: Arc::from(crate::ID),
            },
        );
    }

    /// `old`'s score is `new`'s, and where it matched: one result told under
    /// another id (a file renamed). Before `old` is taken out.
    fn rescore(&mut self, old: EntryId, new: EntryId) {
        if let Some(score) = self.scores.get(&old).copied() {
            self.scores.insert(new, score);
        }
        if let Some(matched) = self.matched.get(&old).cloned() {
            self.matched.insert(new, matched);
        }
    }

    /// A result held at `path`, if one: what another file put at its name
    /// (a copy, a link or a rename onto it) replaces.
    fn first_at(&self, path: &Path) -> Option<EntryId> {
        self.by_path.get(path).map(|ids| ids.as_slice()[0])
    }

    /// The results held at `path` but `kept`: none is a file there now,
    /// where the latest read of `path` found `kept`, or no result.
    fn others_than(&self, path: &Path, kept: Option<EntryId>) -> Vec<EntryId> {
        self.by_path.get(path).map_or_else(Vec::new, |ids| {
            ids.as_slice()
                .iter()
                .copied()
                .filter(|id| Some(*id) != kept)
                .collect()
        })
    }

    /// Hold a round of what a search by meaning's index ranked (`round`,
    /// each path where the walk would find it, a map made before the
    /// locks), beside what the run held of it before, followed through
    /// what plans changed while its index was asked (`asking`), which it
    /// may not know yet: each ranked file at or below a path they name
    /// where they put it, one they took away where it was. A file held
    /// already there (ranked before, or a plan put it where one is) is not
    /// held again: what changed it reads it. Under the locks, in as many
    /// steps as the two hold, never a lookup each: both in path order,
    /// walked side by side and merged. Returns the paths to read, in path
    /// order, each with its rank.
    fn hold_ranking(&mut self, mut round: BTreeMap<PathBuf, Ranked>) -> Vec<(PathBuf, usize)> {
        let changes = self.asking.take().unwrap_or_default();
        // The run goes on: what plans' changes take out or read again is
        // noted from now.
        self.taken_out.get_or_insert_default();
        if !changes.is_empty() {
            let follow = skwir_core::op::Follow::new(&changes);
            let mut picked = HashSet::new();
            let reached: Vec<PathBuf> = changes
                .iter()
                .flat_map(Change::paths)
                .flat_map(|path| ranked_under(&round, path))
                .filter(|path| picked.insert(*path))
                .cloned()
                .collect();
            let mut moved = Vec::new();
            for path in reached {
                if let Some(at) = follow.through(&path).at.filter(|at| *at != path)
                    && let Some(ranked) = round.remove(&path)
                {
                    moved.push((at, ranked));
                }
            }
            // A ranked file moved onto another's name is the file there now.
            round.extend(moved);
        }
        let mut before = self.ranking.keys().peekable();
        round.retain(|path, _| {
            while before.next_if(|at| *at < path).is_some() {}
            before.peek() != Some(&path)
        });
        let paths = round
            .iter()
            .map(|(path, ranked)| (path.clone(), ranked.rank))
            .collect();
        self.ranking.append(&mut round);
        #[cfg(test)]
        {
            self.most_ranked = self.most_ranked.max(self.ranking.len());
        }
        paths
    }

    /// What a search by meaning's ranking holds past `rank` is no part of
    /// its answer: no file it keeps is ranked after it (`Shared::ranked`),
    /// so a plan that changes one never adds it (`Results::ranked`). A
    /// result ranked past it (a plan made it pass while its round was
    /// decided whole, read again and shown before the round was cut to its
    /// best) is past the answer's last file: taken out, its id returned.
    /// Each result's rank looked up, never the whole ranking walked: it is
    /// let go of as the run ends, after the lock (`Results::walked`).
    fn rank_up_to(&mut self, rank: usize) -> Vec<EntryId> {
        self.cut = Some(rank);
        // Each path once, though several results be at one.
        let past: skwir_core::hashing::Set<Arc<Path>> = self
            .by_id
            .values()
            .filter(|path| {
                self.ranking
                    .get(&***path)
                    .is_some_and(|ranked| ranked.rank > rank)
            })
            .cloned()
            .collect();
        let out: Vec<EntryId> = past
            .iter()
            .flat_map(|path| self.others_than(path, None))
            .collect();
        for id in &out {
            self.remove(*id);
        }
        out
    }

    /// The rank of the file at `path` in a search by meaning's ranking, if
    /// its answer may hold it: none past the last file it keeps (`cut`).
    fn ranked(&self, path: &Path) -> Option<Ranked> {
        let ranked = self.ranking.get(path)?;
        self.cut
            .is_none_or(|cut| ranked.rank <= cut)
            .then_some(*ranked)
    }

    /// What a plan's `changes` do to a search by meaning's ranking: each
    /// ranked path held followed where they put it, and, while its index
    /// is asked for more (`asking`), kept for what it will give. Returns
    /// the ranked paths to read again, each with whether what the
    /// providers say of it changed: those moved or changed, and those at
    /// or below where a change put something (a copy, a link, a rename, a
    /// move, a restore, a file made): a folder put back reads the ranked
    /// files it holds. While its run goes on, each path returned is noted
    /// as the recheck that learned at `learned` reads it (`rereading`),
    /// its rank kept until that read is applied. None but what it ranks: no
    /// file is added by meaning, and once its run is complete it ranks only
    /// the files it showed then and those kept (`Results::walked`): one of
    /// them a plan took out and put back (Undo) is read again, any other
    /// ranked file no more. A ranked path taken away is kept where it was,
    /// and noted where a result is taken out with it (`Results::take_out`).
    fn rerank(
        &mut self,
        changes: &[Change],
        follow: &skwir_core::op::Follow<'_>,
        learned: u64,
    ) -> Vec<(PathBuf, bool)> {
        if let Some(asking) = &mut self.asking {
            asking.extend_from_slice(changes);
        }
        // Only what is ranked at or below a path a change names can be
        // moved, taken away or changed by it (`Follow::through` follows a
        // path through the changes naming it or a folder above it): the
        // ranking may hold every file of the root, never all followed.
        let mut picked = HashSet::new();
        let touched: Vec<PathBuf> = changes
            .iter()
            .flat_map(Change::paths)
            .flat_map(|path| ranked_under(&self.ranking, path))
            .filter(|path| self.ranked(path).is_some() && picked.insert(*path))
            .cloned()
            .collect();
        #[cfg(test)]
        {
            self.reranked += touched.len();
        }
        let mut again = Vec::new();
        let mut moved = Vec::new();
        for path in touched {
            let through = follow.through(&path);
            // Gone, kept where it was: an Undo brings it back.
            let Some(at) = through.at.filter(|_| through.moved || through.changed) else {
                continue;
            };
            again.push((at.clone(), through.changed));
            if at != path
                && let Some(ranked) = self.ranking.remove(&path)
            {
                moved.push((at, ranked));
            }
        }
        // A ranked file moved onto another's name is the file there now:
        // put back once every one moved is taken out.
        self.ranking.extend(moved);
        // What a change put somewhere (a file copied, made or put back, a
        // folder restored): each ranked path at or below it, the file a
        // plan took out put back (an Undo) or another file put at its
        // name, read again where not read already.
        let mut picked: HashSet<&Path> = again.iter().map(|(path, _)| path.as_path()).collect();
        let came: Vec<PathBuf> = changes
            .iter()
            .filter_map(|change| match change {
                Change::Copy { to: came, .. }
                | Change::Link { to: came, .. }
                | Change::Rename { to: came, .. }
                | Change::Move { to: came, .. }
                | Change::Create { path: came, .. }
                | Change::Restore { path: came } => Some(came),
                _ => None,
            })
            .flat_map(|came| ranked_under(&self.ranking, came))
            .filter(|path| self.ranked(path).is_some() && picked.insert(path))
            .cloned()
            .collect();
        again.extend(came.into_iter().map(|path| (path, false)));
        if self.taken_out.is_some() {
            for (path, _) in &again {
                self.rereading.insert(path.clone(), learned);
            }
        }
        again
    }

    /// `id`, a result at `path`, taken out by a plan's changes (gone, or
    /// read again and no longer passing): while a search by meaning's run
    /// goes on, its rank is kept for an Undo (`taken_out`).
    fn take_out(&mut self, id: EntryId, path: &Path) {
        self.remove(id);
        if self.ranked(path).is_some()
            && let Some(taken_out) = &mut self.taken_out
        {
            taken_out.insert(path.to_path_buf());
        }
    }

    /// The recheck that learned at `learned` applied what it read at
    /// `path`: no longer read for it (`rereading`). Once the run is
    /// complete, its rank goes with it unless `kept` (a result was or is
    /// there): only the files it shows, and those taken out, keep one.
    fn reread(&mut self, path: &Path, learned: u64, kept: bool) {
        if self.rereading.get(path) != Some(&learned) {
            return;
        }
        self.rereading.remove(path);
        if !kept && self.taken_out.is_none() {
            self.ranking.remove(path);
        }
    }

    /// Whether a result other than `id` is at `path`.
    fn others_at(&self, id: EntryId, path: &Path) -> bool {
        self.by_path
            .get(path)
            .is_some_and(|ids| ids.as_slice().iter().any(|other| *other != id))
    }

    /// Every result taken out: their ids. The rows asked to be read stay
    /// asked, their reads (the old walk's) ended: told again by the walk
    /// after, they are read again.
    fn clear(&mut self) -> Vec<EntryId> {
        self.again = None;
        self.by_path.clear();
        self.filled.clear();
        // Asked again by the run after.
        self.ranking.clear();
        self.taken_out = None;
        self.rereading.clear();
        self.cut = None;
        self.asking = None;
        self.scores.clear();
        self.matched.clear();
        // The rechecks to tell them were the old walk's, ended with it.
        self.moving.clear();
        for asked in self.asked.values_mut() {
            asked.reading = false;
        }
        self.by_id.drain().map(|(id, _)| id).collect()
    }

    /// A pane asks `id` to be read at `priority`, a read of it beginning
    /// at `floor` at least: whether it is to be read now. Not where it is
    /// no result, nor where a read of it asked as soon is under way.
    fn ask(&mut self, id: EntryId, floor: u64, priority: Priority) -> bool {
        if !self.by_id.contains_key(&id) {
            return false;
        }
        match self.asked.get_mut(&id) {
            Some(asked) if asked.reading && asked.priority <= priority => false,
            Some(asked) => {
                *asked = Asked {
                    since: floor,
                    priority: asked.priority.min(priority),
                    reading: true,
                };
                true
            }
            None => {
                self.asked.insert(
                    id,
                    Asked {
                        since: floor,
                        priority,
                        reading: true,
                    },
                );
                true
            }
        }
    }

    /// `id` was told (`insert`ed): read again where it was asked to be
    /// read and is told bare, no read of it under way, a read beginning at
    /// `floor` at least. A read under way answers it, or is left out behind
    /// this tell and reads again (`answered`).
    fn told(&mut self, id: EntryId, floor: u64) -> Option<(EntryId, Priority)> {
        if self.filled.contains(&id) {
            return None;
        }
        let asked = self.asked.get_mut(&id).filter(|asked| !asked.reading)?;
        asked.since = floor;
        asked.reading = true;
        Some((id, asked.priority))
    }

    /// The read of `id` that took `ticket` was answered: applied, or left
    /// out (`stood` false). Its latest read ends, unless it was left out
    /// behind a tell that said less than it (a stat alone): then it is
    /// read again, beginning at `floor` at least.
    fn answered(
        &mut self,
        id: EntryId,
        ticket: u64,
        stood: bool,
        floor: u64,
    ) -> Option<(EntryId, Priority)> {
        let less = !stood && self.by_id.contains_key(&id) && !self.filled.contains(&id);
        let asked = self
            .asked
            .get_mut(&id)
            .filter(|asked| asked.since <= ticket)?;
        if less {
            asked.since = floor;
            return Some((id, asked.priority));
        }
        asked.reading = false;
        None
    }

    /// The results at or below the paths a plan's `changes` say, each
    /// with where it was and what became of it there (`follow`), learned
    /// by the recheck that took `learned`. In memory, before anything is
    /// read, as the shelf follows its items: a result moved is held where
    /// the plan put it from now on, so a read where it was is not about
    /// its row (`holds`), and is the recheck's to tell (`moving`), its read
    /// there telling it renamed. One a recheck before still moves is this
    /// one's to tell, whose read of it is the later. Returns, besides, the
    /// results this recheck is to tell (`followed`).
    fn follow(
        &mut self,
        changes: &[Change],
        follow: &skwir_core::op::Follow<'_>,
        learned: u64,
    ) -> (
        Vec<(EntryId, PathBuf, skwir_core::op::Through)>,
        Vec<EntryId>,
    ) {
        let mut picked = HashSet::new();
        let found: Vec<(EntryId, PathBuf)> = changes
            .iter()
            .flat_map(Change::paths)
            .flat_map(|path| self.under(path))
            .filter(|(id, _)| picked.insert(*id))
            .map(|(id, path)| (id, path.to_path_buf()))
            .collect();
        let mut told = Vec::new();
        let followed = found
            .into_iter()
            .map(|(id, path)| {
                let through = follow.through(&path);
                if let Some(at) = through.at.as_ref().filter(|at| **at != path) {
                    // Its fields kept (`insert`): nothing is told yet.
                    self.insert(id, at.clone(), false);
                    self.moving.insert(id, learned);
                    told.push(id);
                } else if let Some(by) = self.moving.get_mut(&id) {
                    *by = learned;
                    told.push(id);
                }
                (id, path, through)
            })
            .collect();
        (followed, told)
    }

    /// The recheck that learned at `learned` is done with `id`, which it
    /// was to tell (`moving`): told (renamed, taken out, told anew), its
    /// mark went with it; left out behind a later read of where it is, the
    /// mark goes now, and its row, asked meanwhile, is read again there,
    /// beginning at `floor` at least.
    fn followed(&mut self, id: EntryId, learned: u64, floor: u64) -> Option<(EntryId, Priority)> {
        if self.moving.get(&id) != Some(&learned) {
            return None;
        }
        self.moving.remove(&id);
        self.told(id, floor)
    }

    /// The run that searched again in place is whole (ADR-166): what it
    /// did not tell is no result any more, taken out. None in any other run.
    #[must_use]
    fn not_found_again(&mut self) -> Vec<EntryId> {
        let Some(again) = self.again.take() else {
            return Vec::new();
        };
        let gone: Vec<EntryId> = self
            .by_id
            .keys()
            .filter(|id| !again.contains(*id))
            .copied()
            .collect();
        for id in &gone {
            self.remove(*id);
        }
        gone
    }

    /// A walk ended: what it did not find is no longer asked for. A search
    /// by meaning's run ended whole keeps the ranks of the files it shows
    /// alone (ADR-094, amended 2026-12-09, the user's choice), of the
    /// results a plan took out while it ran (`taken_out`), put back by its
    /// Undo, and of the files a recheck still reads (`rereading`), shown
    /// with their ranks where they pass. The ranking held while it ran,
    /// every file the index gave where few pass, up to `MEANING_DEEPEST`,
    /// is let go of and its memory with it, so the search holds the ranks
    /// of about `MEANING_LIMIT` files, and of those taken out, for its
    /// life. What reads a rank after (`Results::score`,
    /// `Results::rerank`) asks it of a file kept: a result renamed or moved
    /// takes its rank along, one a plan takes out keeps it where it was for
    /// an Undo. Another ranked file a plan makes pass is no longer added;
    /// F5 asks the index again.
    ///
    /// Returns the ranking let go of, for the caller to drop once the
    /// results' lock is free: under it, only the files kept are looked up,
    /// never every path held.
    #[must_use]
    fn walked(&mut self) -> BTreeMap<PathBuf, Ranked> {
        let Results { asked, by_id, .. } = self;
        asked.retain(|id, _| by_id.contains_key(id));
        let taken_out = self.taken_out.take().unwrap_or_default();
        if self.ranking.is_empty() {
            return BTreeMap::new();
        }
        // A map of its own, as many as are kept, none past the answer's
        // last file (`cut`): none of the room the ranking took is kept for
        // more.
        let kept = self
            .by_id
            .values()
            .map(|path| path.to_path_buf())
            .chain(taken_out)
            .chain(self.rereading.keys().cloned())
            .filter_map(|path| {
                let ranked = self.ranked(&path)?;
                Some((path, ranked))
            })
            .collect();
        std::mem::replace(&mut self.ranking, kept)
    }

    /// Whether what the read that took `ticket` found at `path` is applied:
    /// no read of the path begun later was, nor did a plan learned of since
    /// replace or take away a folder above it (`replaced`).
    fn stands(&mut self, path: &Path, ticket: u64) -> bool {
        if !self.replaced.is_empty() {
            for above in path.ancestors().skip(1) {
                if self
                    .replaced
                    .get(above)
                    .is_some_and(|&learned| learned > ticket)
                {
                    return false;
                }
            }
        }
        self.newest.applies(path, ticket)
    }

    /// What a plan's `changes` say, learned at `ticket` (taken as the
    /// recheck that reads them again begins): what a read begun before
    /// found at a path they name is left out, and below one they replaced
    /// or took away, the recheck reading what is there now. Not the source
    /// of a copy or a link, which stays as it was; a field changed says
    /// nothing of what is below.
    fn learn(&mut self, changes: &[Change], ticket: u64) {
        for change in changes {
            match change {
                Change::Copy { to, .. } | Change::Link { to, .. } => self.learned(to, ticket, true),
                Change::Metadata { path, .. } => self.learned(path, ticket, false),
                other => {
                    for path in other.paths() {
                        self.learned(path, ticket, true);
                    }
                }
            }
        }
    }

    fn learned(&mut self, path: &Path, ticket: u64, below: bool) {
        // Noted for what a read under way begun before holds; what a read
        // begun since found stands over it.
        let _ = self.newest.applies(path, ticket);
        if below {
            let at = self.replaced.entry(path.to_path_buf()).or_insert(ticket);
            *at = (*at).max(ticket);
        }
    }

    /// The results at `path` or below it (`ByPath::under`), with their
    /// paths.
    fn under<'a>(&'a self, path: &'a Path) -> impl Iterator<Item = (EntryId, &'a Arc<Path>)> {
        self.by_path
            .under(path)
            .filter_map(|id| Some((id, self.by_id.get(&id)?)))
    }
}

pub struct QueryLocation {
    location: Location,
    shared: Arc<Shared>,
    rx: Receiver<ListingEvent>,
}

/// Batches results and flushes by size or age so the first ones show early.
struct Batcher<'a> {
    shared: &'a Shared,
    cancel: &'a CancelToken,
    pending: Mutex<(Vec<(Entry, PathBuf)>, Instant)>,
    batch_size: usize,
    /// The ticket its walk took as it began, before it read anything: its
    /// matches are one read (`Results::stands`).
    ticket: u64,
    /// The files it could not read for `content:`: said where it rests on
    /// the index of contents (`RestsOn::unread`).
    unread: lang::Unread,
    /// Its matches held, not sent, where it is `Some`: a search by
    /// meaning's round that may find more than its answer keeps, cut to
    /// the best once every file of it is decided (`Shared::ranked`).
    held: Option<Mutex<Vec<(Entry, PathBuf)>>>,
    /// How many matches it was handed.
    found: AtomicUsize,
    /// The paths it sent, once two read one tree at once (the walk and
    /// what the system's index names, [`Aside`]): each sent once, whoever
    /// reached it first.
    once_each: std::sync::OnceLock<Mutex<HashSet<PathBuf>>>,
}

impl<'a> Batcher<'a> {
    const MAX_AGE: Duration = Duration::from_millis(100);

    /// Whether `real`, below `real_root`, was sent already as the walk
    /// names it (below `root`), where what is sent is kept (`once_each`).
    fn sent(&self, real_root: &Path, root: &Path, real: &Path) -> bool {
        self.once_each.get().is_some_and(|sent| {
            real.strip_prefix(real_root)
                .is_ok_and(|relative| sent.lock().contains(&root.join(relative)))
        })
    }

    /// A batcher of what a read that took `ticket` finds, sending each
    /// match as found.
    fn new(shared: &'a Shared, cancel: &'a CancelToken, ticket: u64) -> Self {
        Batcher {
            shared,
            cancel,
            pending: Mutex::new((Vec::new(), Instant::now())),
            batch_size: shared.ctx.batch_size.max(1),
            ticket,
            unread: lang::Unread::default(),
            held: None,
            found: AtomicUsize::new(0),
            once_each: std::sync::OnceLock::new(),
        }
    }

    /// What the late terms read with, under this search's token, the files
    /// it could not read for `content:` noted.
    fn late(&self) -> Late<'_> {
        Late {
            fields: &self.shared.ctx.fields,
            cancel: self.cancel,
            unread: Some(&self.unread),
            matched: None,
        }
    }

    fn push(&self, entry: Entry, path: PathBuf) {
        if self.cancel.is_cancelled() {
            return;
        }
        if let Some(sent) = self.once_each.get()
            && !sent.lock().insert(path.clone())
        {
            return;
        }
        self.found.fetch_add(1, Ordering::Relaxed);
        if let Some(held) = &self.held {
            held.lock().push((entry, path));
            return;
        }
        let flush = {
            let mut p = self.pending.lock();
            p.0.push((entry, path));
            if p.0.len() >= self.batch_size || p.1.elapsed() >= Self::MAX_AGE {
                p.1 = Instant::now();
                Some(std::mem::take(&mut p.0))
            } else {
                None
            }
        };
        if let Some(batch) = flush {
            self.shared.publish(self.cancel, batch, self.ticket, false);
        }
    }

    /// Publish what waits, now.
    fn flush(&self) {
        let batch = std::mem::take(&mut self.pending.lock().0);
        self.shared.publish(self.cancel, batch, self.ticket, false);
    }

    fn finish(&self) {
        let batch = std::mem::take(&mut self.pending.lock().0);
        self.shared.publish(self.cancel, batch, self.ticket, true);
    }
}

/// Matches that wait for the metadata providers (tag terms), grouped by
/// folder so each provider gets a batch, not a call per file. Shared by
/// the walk's threads, which take a folder's files from one another: a
/// group of each thread waited for the walk to end, holding every
/// candidate of the tree, and showed its matches only then. A folder's
/// group is decided once full, or once it waited `Batcher::MAX_AGE`, by
/// the thread that next passes by its shard (`Shard::take_old`), and what
/// is left when the walk ends (`finish`). The groups are in shards by
/// folder, so the threads seldom wait for one another, and the groups
/// that waited are decided by every thread, a few at a time.
struct Deferred<'a> {
    shared: &'a Shared,
    query: &'a Query,
    batcher: &'a Batcher<'a>,
    shards: Vec<Mutex<Shard>>,
    /// The names of the folders whose groups are being decided
    /// (`Deferred::names_of`): read once for every batch of a folder and
    /// handed to every provider (`fill_listed`), so the stores that look
    /// for files beside a file (an XMP sidecar, a Mac's `._` file, a
    /// `TagSpaces` folder) do not each read the folder, and stat it again
    /// for each batch.
    names: Mutex<Named>,
}

/// Folders' names kept while their groups keep coming ([`Named::IDLE`]),
/// within a bound in all. A folder is let go of once unused a moment, the
/// least recently used first past the bound: 32 folders kept, the last
/// decided, let a folder of a hundred thousand names go between two of
/// its groups while the walk's threads decided others, and read it again
/// for each. A folder is read by the first thread that needs it; those
/// asking meanwhile wait for that read (`Slot`), where two threads deciding
/// two groups of one folder at once read it twice.
#[derive(Default)]
struct Named {
    folders: HashMap<PathBuf, Kept>,
    /// Each use, oldest first, with its stamp: a folder used since has a
    /// later one (`Kept::stamp`), and its older uses are passed over.
    uses: VecDeque<(PathBuf, u64)>,
    stamp: u64,
    /// Names kept in all.
    count: usize,
}

/// A folder's names, filled once by the thread that reads them.
type Slot = Arc<std::sync::OnceLock<Arc<HashSet<OsString>>>>;

struct Kept {
    slot: Slot,
    /// Its names once read, counted against the bound.
    len: usize,
    used: Instant,
    stamp: u64,
}

impl Named {
    /// How long a folder's names are kept unused: its groups come one
    /// after another while the walk passes it, each within
    /// `Batcher::MAX_AGE` of its first file.
    const IDLE: Duration = Duration::from_millis(500);
    /// Names kept at most in all; past it, the folders least recently used
    /// are let go of, never the one just used.
    const AT_MOST: usize = 256 * 1024;

    /// `dir`'s slot, used now: the one kept, filled or being filled, or a
    /// new one for the caller to fill and say so ([`Named::read`]).
    fn slot(&mut self, dir: &Path, now: Instant) -> Slot {
        self.stamp += 1;
        let stamp = self.stamp;
        let slot = if let Some(kept) = self.folders.get_mut(dir) {
            kept.used = now;
            kept.stamp = stamp;
            Arc::clone(&kept.slot)
        } else {
            let slot = Slot::default();
            let kept = Kept {
                slot: Arc::clone(&slot),
                len: 0,
                used: now,
                stamp,
            };
            self.folders.insert(dir.to_path_buf(), kept);
            slot
        };
        self.uses.push_back((dir.to_path_buf(), stamp));
        self.let_go(now);
        slot
    }

    /// `dir`'s `slot` was filled with `len` names: counted against the
    /// bound, unless it was let go of meanwhile.
    fn read(&mut self, dir: &Path, slot: &Slot, len: usize, now: Instant) {
        if let Some(kept) = self
            .folders
            .get_mut(dir)
            .filter(|kept| Arc::ptr_eq(&kept.slot, slot))
        {
            self.count = self.count - kept.len + len;
            kept.len = len;
            self.let_go(now);
        }
    }

    /// Let go of the folders unused a moment, and of the least recently
    /// used past the bound.
    fn let_go(&mut self, now: Instant) {
        while let Some((dir, stamp)) = self.uses.front() {
            let go = match self.folders.get(dir) {
                // Used since (a later use stands for it), or let go of.
                Some(kept) if kept.stamp != *stamp => false,
                None => false,
                Some(kept) => {
                    let idle = now.duration_since(kept.used) >= Self::IDLE;
                    let over = self.count > Self::AT_MOST && *stamp != self.stamp;
                    if !idle && !over {
                        return;
                    }
                    true
                }
            };
            let (dir, _) = self.uses.pop_front().expect("the front was there");
            if go && let Some(kept) = self.folders.remove(&dir) {
                self.count -= kept.len;
            }
        }
    }
}

#[derive(Default)]
struct Shard {
    groups: HashMap<PathBuf, (Vec<Entry>, Instant)>,
    /// The groups as they began, oldest first.
    order: std::collections::VecDeque<(PathBuf, Instant)>,
}

impl Shard {
    /// The oldest group that waited long enough, out of the shard.
    fn take_old(&mut self, now: Instant) -> Option<(PathBuf, Vec<Entry>)> {
        while let Some((_, since)) = self.order.front() {
            if now.duration_since(*since) < Batcher::MAX_AGE {
                return None;
            }
            let (dir, since) = self.order.pop_front()?;
            // Still that group: not decided full and begun again since.
            if self
                .groups
                .get(&dir)
                .is_some_and(|(_, began)| *began == since)
            {
                let (entries, _) = self.groups.remove(&dir)?;
                return Some((dir, entries));
            }
        }
        None
    }
}

impl Deferred<'_> {
    const BATCH: usize = 64;
    const SHARDS: usize = 16;

    fn new<'a>(shared: &'a Shared, query: &'a Query, batcher: &'a Batcher<'a>) -> Deferred<'a> {
        Deferred {
            shared,
            query,
            batcher,
            shards: (0..Self::SHARDS).map(|_| Mutex::default()).collect(),
            names: Mutex::default(),
        }
    }

    /// Every name in `dir`, hidden ones included, read once for the
    /// batches of its group. On a walk's thread.
    fn names_of(&self, dir: &Path) -> Arc<HashSet<OsString>> {
        let slot = self.names.lock().slot(dir, self.now());
        // Read here unless another thread does: then wait for its read.
        let mut read = None;
        let names = slot.get_or_init(|| {
            let names: Arc<HashSet<OsString>> = Arc::new(
                std::fs::read_dir(dir)
                    .map(|entries| entries.flatten().map(|e| e.file_name()).collect())
                    .unwrap_or_default(),
            );
            read = Some(names.len());
            names
        });
        if let Some(len) = read {
            #[cfg(test)]
            self.shared
                .counted
                .names_read
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.names.lock().read(dir, &slot, len, self.now());
        }
        Arc::clone(names)
    }

    /// The time the names kept go by: stopped in a test.
    // `self` holds the clock only in tests.
    #[cfg_attr(not(test), allow(clippy::unused_self))]
    fn now(&self) -> Instant {
        #[cfg(test)]
        return self.shared.counted.clock;
        #[cfg(not(test))]
        Instant::now()
    }

    fn shard(&self, dir: &Path) -> &Mutex<Shard> {
        use std::hash::{BuildHasher, BuildHasherDefault};
        let hash = BuildHasherDefault::<std::collections::hash_map::DefaultHasher>::default()
            .hash_one(dir);
        &self.shards[usize::try_from(hash % Self::SHARDS as u64).unwrap_or(0)]
    }

    fn add(&self, dir: &Path, entry: Entry) {
        let (full, old) = {
            let mut shard = self.shard(dir).lock();
            let now = Instant::now();
            let len = if let Some((group, _)) = shard.groups.get_mut(dir) {
                group.push(entry);
                group.len()
            } else {
                shard.order.push_back((dir.to_path_buf(), now));
                shard.groups.insert(dir.to_path_buf(), (vec![entry], now));
                1
            };
            let full = if len >= Self::BATCH {
                shard.groups.remove(dir).map(|(entries, _)| entries)
            } else {
                None
            };
            (full, shard.take_old(now))
        };
        if let Some(entries) = full {
            self.decide(dir, entries);
        }
        if let Some((dir, entries)) = old {
            self.decide(&dir, entries);
        }
    }

    /// Decide the oldest group of `dir`'s shard if it waited long enough:
    /// a file that needs no metadata passing by.
    fn settle(&self, dir: &Path) {
        let old = self.shard(dir).lock().take_old(Instant::now());
        if let Some((dir, entries)) = old {
            self.decide(&dir, entries);
        }
    }

    /// Decide every group: the walk ended.
    fn finish(&self) {
        for shard in &self.shards {
            let all = std::mem::take(&mut *shard.lock()).groups;
            for (dir, (entries, _)) in all {
                self.decide(&dir, entries);
            }
        }
    }

    fn decide(&self, dir: &Path, mut entries: Vec<Entry>) {
        if self.batcher.cancel.is_cancelled() {
            return;
        }
        // Read once a store asks: only those that look for files beside a
        // file do.
        let names = std::cell::OnceCell::new();
        let listed = |name: &OsStr| names.get_or_init(|| self.names_of(dir)).contains(name);
        self.shared
            .ctx
            .metadata
            .fill_listed(dir, &listed, &mut entries);
        for mut entry in entries {
            let path = dir.join(&entry.name);
            if full_match(self.query, &mut entry, &path, self.batcher.late()) {
                self.batcher.push(entry, path);
            }
        }
    }
}

fn kind_of(ft: Option<std::fs::FileType>) -> EntryKind {
    ft.map_or(EntryKind::Unknown, EntryKind::from)
}

impl QueryLocation {
    fn open(
        location: Location,
        query: Query,
        ctx: &OpenContext,
        plugin: &CancelToken,
        rule: Rule,
        typing: Typing,
    ) -> Arc<Self> {
        let (tx, rx) = ctx.channel();
        let lifetime = ctx.cancel.linked(plugin);
        let shared = Arc::new_cyclic(|me| Shared {
            me: me.clone(),
            ctx: ctx.clone(),
            tx,
            root: query.root.clone(),
            rule,
            lane: Mutex::new(reach::lane_known(&query.root, None)),
            real_root: Mutex::new(None),
            results: Mutex::default(),
            tickets: Tickets::default(),
            walk: Mutex::new(lifetime.child()),
            lifetime,
            first: None,
            unlooked: AtomicBool::new(false),
            typing: Mutex::new(typing),
            pages: Mutex::default(),
            #[cfg(test)]
            counted: Counted::default(),
        });
        Shared::start(&shared, &location, query);
        Arc::new(QueryLocation {
            location,
            shared,
            rx,
        })
    }
}

/// The title of a search's pane when it found no file.
fn nothing_found() -> Words {
    words!(
        query_nothing_found = "Nothing found",
        note = "A search's pane when it found no file."
    )
}

/// The longest a rollover waits before it looks at the clock again: the
/// monotonic clock a wait counts stops while the machine sleeps, the wall
/// clock does not, so a laptop asleep past midnight is at most this late.
const ROLLOVER_CHECK: Duration = Duration::from_secs(600);

impl Shared {
    /// Its root's lane as known ([`Shared::lane`]'s field), the shared one
    /// until it is: what a walk decides once begun. Memory-only: callers
    /// may be on the window thread.
    fn lane(&self) -> Lane {
        self.lane.lock().unwrap_or(Lane::SHARED)
    }

    /// What its work reads: its root's lane once known, else its root,
    /// named where the work is queued.
    fn reads(&self) -> reach::Reads {
        self.lane
            .lock()
            .map_or_else(|| reach::Reads::path(&self.root), reach::Reads::Lane)
    }

    /// Whether a change says a path at or below the root, or a folder
    /// above it (moving it): a search elsewhere has nothing to check
    /// again. From memory, on the thread that applied the plan: the root's
    /// real path was read by the walk, and until it was, every plan is
    /// checked.
    fn touched_by(&self, changes: &[Change]) -> bool {
        let Some(real) = self.real_root.lock().clone() else {
            return true;
        };
        let near = |path: &Path, root: &Path| path.starts_with(root) || root.starts_with(path);
        changes
            .iter()
            .flat_map(Change::paths)
            .any(|path| near(path, &self.root) || near(path, &real))
    }

    /// Walk for `query`, and list again when its periods move on
    /// (`modified:today` at midnight).
    fn start(this: &Arc<Self>, location: &Location, query: Query) {
        let cancel = {
            let walk = this.walk.lock();
            let pages = pages::Pages::of(&query, &walk);
            let mut results = this.results.lock();
            results.walking = true;
            *this.pages.lock() = pages;
            walk.clone()
        };
        if let Some(when) = query.next_change() {
            Shared::roll_over_at(this, location, when, cancel.clone());
        }
        let s = Arc::clone(this);
        this.ctx.scheduler.spawn_reading(
            this.reads(),
            Priority::Normal,
            "query.walk",
            cancel.clone(),
            move || {
                let lane = skwir_core::scheduler::running_lane().unwrap_or(Lane::SHARED);
                Shared::begin(&s, query, cancel, lane);
            },
        );
    }

    /// Opening the root can wait too. Start in its known lane; if its
    /// device reveals a remote alias, move the walk into that lane before
    /// reading any descendants. No filesystem call holds a shared lock.
    fn begin(this: &Arc<Self>, query: Query, cancel: CancelToken, lane: Lane) {
        let device = Dir::open(&query.root).and_then(|dir| dir.device());
        let device = match device {
            Ok(device) => device,
            Err(error) => {
                let _walk = this.walk.lock();
                if !cancel.is_cancelled() {
                    this.tx.send(ListingEvent::Error(skwir_core::ListingError {
                        message: words!(
                            query_root_not_folder = "query root { $path } is not a folder: { $error }",
                            path = query.root.display().to_string(),
                            error = skwir_core::op::io_words(&error),
                            note = "A search's pane whose folder cannot be opened. path: the folder; error: why (permission denied)."
                        ),
                        ..skwir_core::ListingError::of_io(&error)
                    }));
                }
                return;
            }
        };
        if cancel.is_cancelled() {
            return;
        }
        let reached = if lane.is_shared() {
            reach::of_device(device).map_or(lane, |remote| remote.lane())
        } else {
            lane
        };
        *this.lane.lock() = Some(reached);
        if reached == lane {
            this.run(&query, &cancel);
        } else {
            let shared = Arc::clone(this);
            this.ctx.scheduler.spawn_in(
                reached,
                Priority::Normal,
                "query.walk",
                cancel.clone(),
                move || shared.run(&query, &cancel),
            );
        }
    }

    /// Searched as any search is (Enter on it, shown as typed): typed no
    /// longer, so whatever walks it again asks as any search does; walked
    /// again now only where an index answered it as Enter's would not
    /// (`Typing::Typed`: as of, or checked unsynced).
    fn searched(this: &Arc<Self>, location: &Location) {
        let was = std::mem::replace(&mut *this.typing.lock(), Typing::No);
        if was == Typing::Typed {
            Shared::rewalk(this, location);
        }
    }

    /// Walk again from scratch: parsed again, relative dates (`modified<7d`,
    /// `today`) mean "from now".
    fn rewalk(this: &Arc<Self>, location: &Location) {
        let query = match asked(location, &this.ctx) {
            Ok(query) => query,
            Err(e) => {
                this.tx
                    .send(ListingEvent::Error(skwir_core::ListingError::new(
                        Words::of_error(crate::query_error(e)),
                    )));
                return;
            }
        };
        {
            let mut walk = this.walk.lock();
            walk.cancel();
            *walk = this.lifetime.child();
            // Sent under the walk's lock: what the new walk's token lets
            // through (a recheck asked meanwhile) comes after.
            let old = this.results.lock().clear();
            if !old.is_empty() {
                this.tx.send(ListingEvent::Removed(old));
            }
        }
        Shared::start(this, location, query);
    }

    /// Shown again after the pane kept it (ADR-166): searched again with
    /// what it found standing, each result told again as found (an id
    /// already listed replaced in place), and what the run does not find
    /// taken out once it is whole, never the list emptied first. A run
    /// still under way goes on, its answer to come. A search by meaning's
    /// ranking stands as its index gave it: F5 asks again.
    fn search_again(this: &Arc<Self>, location: &Location) {
        let Ok(query) = asked(location, &this.ctx) else {
            return;
        };
        if query.ranking().is_some() {
            return;
        }
        {
            let mut walk = this.walk.lock();
            let mut results = this.results.lock();
            if results.walking || this.lifetime.is_cancelled() {
                return;
            }
            walk.cancel();
            *walk = this.lifetime.child();
            results.again = Some(skwir_core::hashing::Set::default());
        }
        Shared::start(this, location, query);
    }

    /// At `when`, walk again, unless this walk ended first (a refresh, the
    /// pane moving on, the plugin disabled). A thread of its own that
    /// sleeps, not a worker: the wait can last until next year.
    fn roll_over_at(this: &Arc<Self>, location: &Location, when: SystemTime, cancel: CancelToken) {
        let (shared, location) = (Arc::downgrade(this), location.clone());
        let spawned = std::thread::Builder::new()
            .name("skwir-query-rollover".into())
            .spawn(move || {
                let signal = cancel.subscribe();
                while let Ok(left) = when.duration_since(SystemTime::now()) {
                    match signal.receiver().recv_timeout(left.min(ROLLOVER_CHECK)) {
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                        _ => return,
                    }
                }
                if let Some(shared) = shared.upgrade()
                    && !cancel.is_cancelled()
                {
                    Shared::rewalk(&shared, &location);
                }
            });
        if let Err(e) = spawned {
            tracing::warn!("query rollover: {e}");
        }
    }
}

/// Decide with the entry's stat and metadata, reading content and the
/// fields asked of it (a place) last. A match in a document's text, or on a
/// page of an archive, notes where on the entry (`keys::MATCHED`, ADR-178).
pub(crate) fn full_match(q: &Query, entry: &mut Entry, path: &Path, late: Late<'_>) -> bool {
    let Some(expr) = &q.expr else {
        return true;
    };
    let noted = lang::Noted::default();
    let holds = {
        let c = Candidate::of_entry(entry, path).with_late(late.noting(&noted));
        match expr.eval(&c, false) {
            Verdict::No => false,
            Verdict::Yes => true,
            Verdict::Unknown => expr.eval(&c, true) == Verdict::Yes,
        }
    };
    if holds && let Some(matched) = noted.into_inner() {
        entry.metadata.set(
            skwir_core::entry::keys::MATCHED,
            matched.value(),
            skwir_core::entry::Provenance::Plugin {
                name: Arc::from(crate::ID),
            },
        );
    }
    holds
}

/// Evaluate one path as far as the dirent and a stat allow.
/// What is known of a file before its cheap terms: its kind, from the
/// walk's dirent, or the file stat-ed whole, one an index or `plocate`
/// named, stat-ed once for its kind and its entry.
enum Known {
    Kind(EntryKind),
    Stated(Entry),
}

impl Known {
    /// The file `path` named by an index or `plocate`, stat-ed: `None`
    /// once it is gone.
    fn stated(path: &Path, statter: &mut Statter) -> Option<Known> {
        statter.stat(path).map(Known::Stated)
    }

    fn kind(&self) -> EntryKind {
        match self {
            Known::Kind(kind) => *kind,
            Known::Stated(entry) => entry.kind,
        }
    }

    /// The file's entry: stat-ed now, unless it was.
    fn entry(self, path: &Path, statter: &mut Statter) -> Option<Entry> {
        match self {
            Known::Kind(_) => statter.stat(path),
            Known::Stated(entry) => Some(entry),
        }
    }
}

fn first(
    q: &Query,
    path: &Path,
    name: &OsStr,
    known: Known,
    late: Late<'_>,
    statter: &mut Statter,
) -> First {
    let Some(expr) = &q.expr else {
        return known.entry(path, statter).map_or(First::No, First::Yes);
    };
    // 1. Cheap terms from the dirent.
    match expr.eval(&Candidate::new(name, known.kind(), path, None), false) {
        Verdict::No => return First::No,
        Verdict::Yes => return known.entry(path, statter).map_or(First::No, First::Yes),
        Verdict::Unknown => {}
    }
    // 2. Stat; metadata comes later, in batches.
    let Some(mut entry) = known.entry(path, statter) else {
        return First::No;
    };
    if q.needs_metadata() {
        return First::NeedsMetadata(entry);
    }
    if full_match(q, &mut entry, path, late) {
        First::Yes(entry)
    } else {
        First::No
    }
}

fn consider(
    q: &Query,
    path: &Path,
    (name, known): (&OsStr, Known),
    batcher: &Batcher<'_>,
    deferred: &Deferred<'_>,
    statter: &mut Statter,
) {
    match first(q, path, name, known, batcher.late(), statter) {
        First::No => {
            if q.needs_metadata()
                && let Some(dir) = path.parent()
            {
                deferred.settle(dir);
            }
        }
        First::Yes(entry) => batcher.push(entry, path.to_path_buf()),
        First::NeedsMetadata(entry) => {
            if let Some(dir) = path.parent() {
                deferred.add(dir, entry);
            }
        }
    }
}

/// Threads that read what an index named at most: as many as the walker
/// takes (`ignore`'s own bound).
const HINTED_THREADS: usize = 12;

/// The most files a search by meaning (`about:`, `like:`, ADR-094, 5)
/// shows: the nearest that pass every other term, best first, so
/// `about:bills type:pdf` shows the 200 PDFs nearest to "bills", however
/// many other files are nearer. Its index is asked for as many first,
/// then for four times as many each round while fewer passed
/// (`Shared::ranked`), no deeper than [`MEANING_DEEPEST`]. Enough to look
/// over; a ranking is worth little past it.
pub const MEANING_LIMIT: usize = 200;

/// The most files a search by meaning holds of what its index ranks: the
/// fifth round's ([`MEANING_LIMIT`] × 4⁴, the files it ranks nearest). The
/// ranking a run asks for is held while it runs (`Results::ranking`),
/// about 160 bytes a file (a million ranked paths took 163 MB, 3.2 s to
/// hold): where few files pass the other terms, asking deeper would hold
/// every file the index ranks below the root. The last round asks for one
/// more, never held: where the index gives it (it ranks more) and fewer
/// than [`MEANING_LIMIT`] passed, the answer says how many it looked at
/// (`RestsOn::nearest`): more may pass past them, which a smaller folder
/// or other words find (ADR-094, amended 2026-12-09, the user's choice).
/// So does one whose index went away between rounds, saying it went
/// (`Nearest::gone`): there, it finds more once its index answers again.
pub const MEANING_DEEPEST: usize = MEANING_LIMIT * 4usize.pow(4);

/// The file `like:` names (`written`, below `root` when relative) at its
/// real path, as an index of meaning knows it (`hints::LIKE`), and that
/// path as the index is asked it; or why there is none. Reads the folders
/// above it: on the search's worker.
fn like_file(root: &Path, written: &str) -> Result<(PathBuf, String), Words> {
    let path = root.join(written);
    let real = skwir_core::os_path::canonical(&path).map_err(|_| {
        words!(
            query_like_no_file = "{ $key } names no file at { $path }",
            key = "like:",
            path = path.as_path(),
            note = "An error of a search for files like a file (like:, by meaning) that names no file there, or one that cannot be reached. key: a key of the search language, as written; path: where it looked."
        )
    })?;
    let text = real
        .to_str()
        .ok_or_else(|| lang::like_not_utf8(&real))?
        .to_owned();
    Ok((real, text))
}

/// Consider each of `items` (what an index named, admitted as the walk
/// would find it) on at most `threads` threads, each with its stats; one
/// thread, this one.
fn consider_all(
    q: &Query,
    items: Vec<(PathBuf, OsString, Known)>,
    threads: usize,
    batcher: &Batcher<'_>,
    deferred: &Deferred<'_>,
) {
    let threads = threads.min(items.len());
    let queue = Mutex::new(items.into_iter());
    let work = || {
        let mut statter = Statter::default();
        loop {
            let Some((path, name, known)) = queue.lock().next() else {
                break;
            };
            if batcher.cancel.is_cancelled() {
                break;
            }
            consider(q, &path, (&name, known), batcher, deferred, &mut statter);
        }
    };
    if threads <= 1 {
        work();
        return;
    }
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(work);
        }
    });
}

/// Which folders under a search's root the walk reaches (never through a
/// link), each looked at once while changes are checked.
struct Reached {
    real_root: PathBuf,
    folders: HashMap<PathBuf, bool>,
    /// What the walk leaves out below the root.
    below: Arc<Below>,
}

pub(crate) use skwir_core::walks::mounts_below;

/// Whether Windows marks `path`, or a folder of it below `root`, hidden:
/// what the walk (the `ignore` crate) leaves out there beside a name's dot
/// (`plocate::visible`). Each folder is asked once (`known`): an index
/// names many files of one. Elsewhere a dot alone says it.
#[cfg(windows)]
fn marked_hidden(path: &Path, root: &Path, known: &mut HashMap<PathBuf, bool>) -> bool {
    use std::os::windows::fs::MetadataExt;
    /// `FILE_ATTRIBUTE_HIDDEN`.
    const HIDDEN: u32 = 2;
    let marked =
        |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & HIDDEN != 0);
    marked(path)
        || path
            .ancestors()
            .skip(1)
            .take_while(|above| *above != root)
            .any(|above| {
                *known
                    .entry(above.to_path_buf())
                    .or_insert_with(|| marked(above))
            })
}

#[cfg(not(windows))]
fn marked_hidden(_: &Path, _: &Path, _: &mut HashMap<PathBuf, bool>) -> bool {
    false
}

/// Reject paths the walk cannot reach: hidden names, excess depth, a
/// network mount anywhere below the root, a folder on the way the walk
/// leaves out (`below`, a cache's tag read once a folder), and a package on
/// the way, which the walk finds and never enters (ADR-158).
fn in_walk<'a>(q: &Query, below: &Below, path: &'a Path) -> Option<&'a Path> {
    let relative = path.strip_prefix(&q.root).ok()?;
    if !crate::plocate::visible(relative, q.hidden, q.depth)
        || path
            .ancestors()
            .take_while(|above| *above != q.root)
            .any(reach::is_point)
        || below.stops_above(path).is_some()
        || below.package_above(path).is_some()
        || below.leaves_out_path(path)
    {
        return None;
    }
    Some(relative)
}

impl Reached {
    /// Whether `dir`, which is `relative` under the root, is the folder
    /// the walk would find there.
    fn reaches(&mut self, dir: &Path, relative: &Path) -> bool {
        if let Some(&known) = self.folders.get(dir) {
            return known;
        }
        let real = self.real_root.join(relative);
        let reached = skwir_core::os_path::canonical(dir).is_ok_and(|c| c == real);
        self.folders.insert(dir.to_path_buf(), reached);
        reached
    }
}

/// The holes of a names index's answer (real paths) a search of `q` walks
/// (ADR-150, 5), as paths below its root as written, each once (one inside
/// another walked with it): a snapshot passed over unless `excluded:yes`,
/// and what the walk would not reach (hidden, too deep, left out, a
/// network mount, a package or what one holds) left. The root itself,
/// where it is one, is all of it.
fn holes_walked(q: &Query, below: &Below, holes: &[Hole], real_root: &Path) -> Vec<PathBuf> {
    let mut holes: Vec<&Path> = holes
        .iter()
        .filter(|h| q.excluded || !h.why.passed_over())
        .filter_map(|h| h.path.strip_prefix(real_root).ok())
        .collect();
    holes.sort_unstable();
    let mut walked = Vec::new();
    let mut above: Option<&Path> = None;
    for relative in holes {
        // Sorted, a folder's holes follow it.
        if above.is_some_and(|above| relative.starts_with(above)) {
            continue;
        }
        above = Some(relative);
        let path = q.root.join(relative);
        if !relative.as_os_str().is_empty()
            && (in_walk(q, below, &path).is_none()
                || below.leaves_out(&path)
                || below.is_package(&path))
        {
            continue;
        }
        walked.push(path);
    }
    walked
}

/// Whether a search of `q` would be answered at once by a names index,
/// walking nothing (ADR-150, D1): the index a search asks first answers
/// with no check before it (live, its sync a barrier; or one that cannot
/// sync, as of when it is), and every hole it says is one the walk passes
/// over (`holes_walked`). Asked of the indexes as they run now
/// (`NameIndexes::covers`: nothing started), on a worker: what the
/// address field asks before it shows a search of the whole disk as its
/// words are typed, which would otherwise walk it all at each pause.
pub(crate) fn answered_at_once(app: &App, q: &Query, cancel: &CancelToken) -> bool {
    if q.within.is_some() || skwir_core::fs::reach::of(&q.root).is_some() {
        return false;
    }
    let Ok(real_root) = skwir_core::os_path::canonical(&q.root) else {
        return false;
    };
    let Some(asked) = q.named(real_root.clone()) else {
        return false;
    };
    let Some((_, coverage)) = typed_index(&app.names, &asked, cancel) else {
        return false;
    };
    if cancel.is_cancelled() {
        return false;
    }
    let rule = if q.excluded {
        Arc::new(LeftOut::none())
    } else {
        app.left_out()
    };
    let below = rule.below(&q.root, true);
    holes_walked(q, &below, &coverage.holes, &real_root).is_empty()
}

/// Whether `index`, covering a root as `coverage` says, answers a search
/// at once, with no check before it (ADR-150, 13): live, its sync a
/// barrier; or one that cannot sync, as of when it is.
fn answers_at_once(index: &dyn skwir_core::names::NameIndex, coverage: &Coverage) -> bool {
    if index.syncs() {
        matches!(coverage.names, Proof::Live { .. })
    } else {
        coverage.names.answers()
    }
}

/// The index a search of `asked` shown as its words are typed asks, and
/// how it covers the root: the one a search asks first among those that
/// run now (`NameIndexes::covers`: nothing started), where it can be
/// asked `asked` and answers at once; none elsewhere, and the search then
/// waits for Enter. The one rule the address field decides by
/// ([`answered_at_once`]) and the search shown runs on (`Shared::named`).
fn typed_index(
    names: &skwir_core::names::NameIndexes,
    asked: &skwir_core::names::Query,
    cancel: &CancelToken,
) -> Option<(Arc<dyn skwir_core::names::NameIndex>, Coverage)> {
    let (index, coverage) = names.covers(asked, cancel).into_iter().next()?;
    asked.as_covered(&coverage)?;
    answers_at_once(&*index, &coverage).then_some((index, coverage))
}

/// What a names index proved of a search (`Shared::named`): what its
/// answer rests on, what it does not cover, and how many folders what it
/// named fell in that the walk leaves out.
struct Proven {
    rests_on: RestsOn,
    holes: Vec<Hole>,
    left_out: usize,
}

/// Whether a path an index names (a real path below the search's real
/// root) is one the walk would find, and as which path: hidden names and
/// depth as it would, never through a link, nor into a network mount
/// below the root, nor below what it leaves out (counted as it counts
/// them). Each folder asked once: an index names many files of one.
struct Reach<'a> {
    q: &'a Query,
    real_root: &'a Path,
    below: &'a Below,
    statter: Statter,
    linked: HashMap<PathBuf, bool>,
    marked: HashMap<PathBuf, bool>,
    unreached: Vec<PathBuf>,
    /// The folders (or files) left out that what it named fell in.
    left: HashSet<PathBuf>,
}

impl<'a> Reach<'a> {
    fn new(q: &'a Query, real_root: &'a Path, below: &'a Below) -> Self {
        Reach {
            q,
            real_root,
            below,
            statter: Statter::default(),
            linked: HashMap::new(),
            marked: HashMap::new(),
            unreached: mounts_below(real_root),
            left: HashSet::new(),
        }
    }

    /// How many folders or files left out what it named fell in.
    fn left_out(&self) -> usize {
        self.left.len()
    }

    /// Consider `real` as the walk would have found it, unless it was
    /// (`considered`, which gains it), or the walk would not find it, or it
    /// is gone since the index saw it.
    fn consider(
        &mut self,
        real: &Path,
        considered: &mut HashSet<PathBuf>,
        batcher: &Batcher<'_>,
        deferred: &Deferred<'_>,
    ) {
        if let Some((path, name, known)) = self.admit(real, considered) {
            consider(
                self.q,
                &path,
                (&name, known),
                batcher,
                deferred,
                &mut self.statter,
            );
        }
    }

    /// `real` as the walk would find it, to consider (its path, name and
    /// stat), and `considered` gains it; `None` where it was considered,
    /// or the walk would not find it, or it is gone since the index saw it.
    fn admit(
        &mut self,
        real: &Path,
        considered: &mut HashSet<PathBuf>,
    ) -> Option<(PathBuf, OsString, Known)> {
        let q = self.q;
        let Ok(relative) = real.strip_prefix(self.real_root) else {
            return None;
        };
        if !crate::plocate::visible(relative, q.hidden, q.depth)
            || self.unreached.iter().any(|point| real.starts_with(point))
        {
            return None;
        }
        let path = q.root.join(relative);
        // What a package holds, which the walk never enters (ADR-158):
        // no folder left out.
        if self.below.package_above(&path).is_some() {
            return None;
        }
        if let Some(folder) = self.below.stops_above(&path) {
            self.left.insert(folder);
            return None;
        }
        if self.below.leaves_out_path(&path) {
            self.left.insert(path);
            return None;
        }
        if considered.contains(&path) {
            return None;
        }
        // A folder on the way that is a link: the walk would not go there.
        let through_link = real.parent().is_none_or(|parent| {
            *self.linked.entry(parent.to_path_buf()).or_insert_with(|| {
                skwir_core::os_path::canonical(parent).ok().as_deref() != Some(parent)
            })
        });
        let name = real.file_name()?.to_os_string();
        if through_link || (!q.hidden && marked_hidden(real, self.real_root, &mut self.marked)) {
            return None;
        }
        // Gone since the index saw it: the walk will not find it either.
        let known = Known::stated(&path, &mut self.statter)?;
        considered.insert(path.clone());
        Some((path, name, known))
    }
}

/// What the system's index of names (`hints::NAME`: Windows Search,
/// Spotlight) answers a search no names index answered, asked on a thread
/// of its own as the walk begins: its service may take as long as it
/// likes, or never answer, and nothing waits for an index
/// (`docs/invariants/indexes.md`). The first of the walk's threads to pass
/// once it answered considers what it names as the walk would have found
/// it (`Reach`), on as many threads as the walk's hints take
/// (`hinted_threads`: a remote's on that one, in its lane), and the walk
/// skips those from then on; a file both reached is sent once
/// (`Batcher::once_each`). Given up on as the walk ends (dropped): what it
/// would have named, the walk found.
struct Aside {
    /// The ask's token, a child of the search's, cancelled once dropped.
    asking: CancelToken,
    answer: Receiver<Option<Vec<PathBuf>>>,
    /// Whether a thread of the walk took the answer.
    taken: AtomicBool,
    /// What it named that the walk would find, once taken: the walk skips
    /// it.
    named: std::sync::OnceLock<HashSet<PathBuf>>,
    real_root: PathBuf,
    threads: usize,
}

impl Aside {
    /// Ask `hints` on a thread of its own, under a child of `cancel`;
    /// `None` where no thread could be made.
    fn ask(
        hints: &Arc<skwir_core::hints::Hints>,
        part: &str,
        real_root: PathBuf,
        cancel: &CancelToken,
        threads: usize,
    ) -> Option<Aside> {
        let asking = cancel.child();
        let (tell, answer) = crossbeam_channel::bounded(1);
        let (hints, part, root, token) = (
            Arc::clone(hints),
            part.to_owned(),
            real_root.clone(),
            asking.clone(),
        );
        std::thread::Builder::new()
            .name("query-system-index".to_owned())
            .spawn(move || {
                let named = hints.candidates(skwir_core::hints::NAME, &part, &root, &token);
                let _ = tell.send(named);
            })
            .inspect_err(|error| tracing::debug!(%error, "no thread to ask the system's index"))
            .ok()?;
        Some(Aside {
            asking,
            answer,
            taken: AtomicBool::new(false),
            named: std::sync::OnceLock::new(),
            real_root,
            threads,
        })
    }

    /// Whether the walk skips `path`: what it named was considered.
    fn considered(&self, path: &Path) -> bool {
        self.named.get().is_some_and(|named| named.contains(path))
    }

    /// Where it answered and no thread took the answer yet, consider what
    /// it names, but what the walk skips (`checked`): on this thread of the
    /// walk, which goes on with the walk once done.
    fn consider_once_answered(
        &self,
        q: &Query,
        below: &Below,
        checked: &HashSet<PathBuf>,
        batcher: &Batcher<'_>,
        deferred: &Deferred<'_>,
    ) {
        if self.taken.load(Ordering::Relaxed) {
            return;
        }
        let Ok(answer) = self.answer.try_recv() else {
            return;
        };
        self.taken.store(true, Ordering::Relaxed);
        let Some(paths) = answer else {
            return;
        };
        let started = Instant::now();
        let mut reach = Reach::new(q, &self.real_root, below);
        let mut named = HashSet::new();
        let mut admitted = Vec::new();
        for real in &paths {
            if batcher.cancel.is_cancelled() {
                return;
            }
            // Sent already, the walk having passed: not read again.
            if batcher.sent(&self.real_root, &q.root, real) {
                continue;
            }
            admitted.extend(
                reach
                    .admit(real, &mut named)
                    .filter(|(path, ..)| !checked.contains(path)),
            );
        }
        let count = admitted.len();
        // Skipped by the walk from now on: each is considered below.
        let _ = self.named.set(named);
        consider_all(q, admitted, self.threads, batcher, deferred);
        tracing::debug!(
            named = paths.len(),
            considered = count,
            took_us = started.elapsed().as_micros() as u64,
            "the system's index considered beside the walk"
        );
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        self.asking.cancel();
    }
}

/// What the cheap checks decided about a path.
enum First {
    No,
    Yes(Entry),
    /// Stat-ed; the metadata providers must run before it can be decided.
    NeedsMetadata(Entry),
}

impl Shared {
    /// Send a batch of matches (and `Complete` after the last one) unless
    /// the walk was cancelled; see `walk`. Read by the walk that took
    /// `ticket`: a match a read begun later told already, or one below what
    /// a plan learned of since replaced, is left out (`Results::stands`),
    /// under the lock it is sent under.
    fn publish(
        &self,
        cancel: &CancelToken,
        batch: Vec<(Entry, PathBuf)>,
        ticket: u64,
        complete: bool,
    ) {
        let mut again = Vec::new();
        let pages = self.hits_with_pages(batch.iter().map(|(entry, path)| (entry, &**path)));
        // What a search by meaning's ranking lets go of as its run ends.
        let mut let_go = BTreeMap::new();
        {
            let _walk = self.walk.lock();
            if cancel.is_cancelled() {
                return;
            }
            let mut results = self.results.lock();
            if !batch.is_empty() {
                let floor = self.tickets.floor();
                let entries: Vec<Entry> = batch
                    .into_iter()
                    .filter_map(|(mut entry, path)| {
                        if !results.stands(&path, ticket) {
                            return None;
                        }
                        results.score(&mut entry, &path);
                        results.insert(entry.id, path, entry.metadata.is_filled());
                        results.note(&mut entry, pages.as_ref());
                        // Told bare after a pane asked it read (a walk
                        // again): read again.
                        again.extend(results.told(entry.id, floor));
                        Some(entry)
                    })
                    .collect();
                if !entries.is_empty() {
                    self.tx.send(ListingEvent::Added(entries));
                    if let Some(first) = &self.first {
                        first.cancel();
                    }
                }
            }
            if complete {
                let gone = results.not_found_again();
                if !gone.is_empty() {
                    self.tx.send(ListingEvent::Removed(gone));
                }
                results.walking = false;
                let_go = results.walked();
                self.tx.send(ListingEvent::Complete);
            }
        }
        // Freed with no lock held, on the worker that ran (and built it).
        drop(let_go);
        self.read_again(again);
        self.ask_pages(pages);
    }

    /// Read again of its own accord the rows asked to be read whose
    /// answers are owed still (`Results::told`, `Results::answered`), each
    /// at the priority it was asked at, under the walk's token.
    fn read_again(&self, again: Vec<(EntryId, Priority)>) {
        if again.is_empty() {
            return;
        }
        let Some(this) = self.me.upgrade() else {
            return;
        };
        let mut by_priority: BTreeMap<Priority, Vec<EntryId>> = BTreeMap::new();
        for (id, priority) in again {
            by_priority.entry(priority).or_default().push(id);
        }
        for (priority, ids) in by_priority {
            Shared::spawn_reads(&this, &ids, priority);
        }
    }

    /// Read `ids` on workers, a job for each slice, side by side, in the
    /// root's lane, under the current walk's token: a refresh ends them,
    /// what they read left out.
    fn spawn_reads(this: &Arc<Self>, ids: &[EntryId], priority: Priority) {
        for ids in ids.chunks(skwir_core::fs::HYDRATE_JOB) {
            let s = Arc::clone(this);
            let ids = ids.to_vec();
            let cancel = s.walk.lock().child();
            this.ctx.scheduler.spawn_reading(
                this.reads(),
                priority,
                "query.stat",
                cancel.clone(),
                move || s.hydrate(&ids, &cancel),
            );
        }
    }

    /// A read of results begins: counted until dropped, after its last
    /// answer is applied (`Reading`). What a recheck learned is let go of
    /// once no read is under way.
    fn reading(&self) -> Reads<'_> {
        Reads {
            reading: Some(Reading::begin(&self.results, newest_of, &self.tickets)),
            results: &self.results,
        }
    }

    /// Say what this run's answer rests on (`ListingEvent::RestsOn`): an
    /// index, as far as it proves it, or the files as the walk finds them.
    /// Each run says it once its answer is whole, so a walk takes back what
    /// an index said before, and the footer says the proof once.
    fn rests_on(&self, cancel: &CancelToken, rests_on: Option<RestsOn>) {
        let _walk = self.walk.lock();
        if !cancel.is_cancelled() {
            self.tx.send(ListingEvent::RestsOn(rests_on));
        }
    }

    /// Say which names index this run walked the folders for want of
    /// (`ListingEvent::WalkedWithout`): `None` from a run an index answered
    /// or covered, so a run takes back what an earlier one said.
    fn walked_without(&self, cancel: &CancelToken, absent: Option<Absent>) {
        let _walk = self.walk.lock();
        if !cancel.is_cancelled() {
            self.tx.send(ListingEvent::WalkedWithout(absent));
        }
    }

    /// The names index a walk of `q` was for want of: where an index of
    /// names is asked such a query (`Query::named`), the first missing that
    /// would have answered below its root (`NameIndex::absent`: its program
    /// not installed, the root a local folder), from memory. None for a
    /// query no index of names answers (a tag alone), which walks anyway.
    fn wanted(&self, q: &Query) -> Option<Absent> {
        let root = skwir_core::os_path::canonical(&q.root).ok()?;
        q.named(root.clone())?;
        self.ctx.names.absent(Some(&root)).into_iter().next()
    }

    /// Say how many folders this run left out below the root
    /// (`ListingEvent::LeftOut`), none included: never silently (ADR-125).
    fn left_out(&self, cancel: &CancelToken, folders: usize) {
        let _walk = self.walk.lock();
        if !cancel.is_cancelled() {
            self.tx.send(ListingEvent::LeftOut(folders));
        }
    }

    /// What a run of `q` leaves out below its root: the list's folders
    /// (none with `excluded:yes`), a cache's tag read only where the root
    /// is this machine's.
    fn below(&self, q: &Query) -> Arc<Below> {
        let rule = if q.excluded {
            Arc::new(LeftOut::none())
        } else {
            (self.rule)()
        };
        Arc::new(rule.below(&q.root, self.lane().is_shared()))
    }

    fn run(&self, q: &Query, cancel: &CancelToken) {
        // What a plan's changes are compared with (`touched_by`), read here,
        // in the root's lane.
        *self.real_root.lock() = skwir_core::os_path::canonical(&q.root).ok();
        // Its matches one read, begun before anything is read: dropped
        // after the last is published.
        let _reading = self.reading();
        // By meaning: what an index ranks, never a walk, its read begun
        // once the ranking is held.
        if let Some(by) = q.ranking() {
            self.ranked(q, by, &self.below(q), cancel);
            return;
        }
        let batcher = Batcher::new(self, cancel, self.tickets.take());
        let deferred = Deferred::new(self, q, &batcher);
        let below = self.below(q);
        if self.first.is_some()
            && let Some(name) = q.root.file_name()
        {
            let known = Known::Kind(EntryKind::Directory);
            let mut statter = Statter::default();
            consider(q, &q.root, (name, known), &batcher, &deferred, &mut statter);
        }
        // What an index says may match, considered first; the walk skips it.
        let (hinted, answered) = {
            let hinted = self.hinted(q, &below, cancel, &batcher, &deferred);
            deferred.finish();
            batcher.flush();
            hinted
        };
        // What an index of contents proves for the whole root, where it
        // named what may match: considered instead of a walk, its holes
        // walked (ADR-090, 3).
        if answered && let Some((coverage, unread)) = self.contents_proven(q) {
            let walked = Self::walk_holes(q, &below, &coverage.holes, &hinted, &batcher, &deferred);
            self.left_out(cancel, walked);
            deferred.finish();
            // What the index could not read is among what it named: what the
            // search could not read of it (or of its holes) is said (R2T-1).
            let unread = unread + batcher.unread.count();
            self.rests_on(
                cancel,
                Some(RestsOn {
                    by: words!(
                        query_contents_index = "the index of contents",
                        note = "What answered a search by content, said in its footer and its tooltip: the index Skwir keeps of what files hold."
                    ),
                    proof: coverage.names,
                    unread,
                    nearest: None,
                }),
            );
            self.walked_without(cancel, None);
            deferred.finish();
            batcher.finish();
            return;
        }
        if self.covered_by_an_index(q) {
            // Answered by what the hints name: no names index, no walk.
            self.rests_on(cancel, None);
            self.walked_without(cancel, None);
            batcher.finish();
            return;
        }
        // What a names index proves, considered instead of a walk; what it
        // does not cover walked (ADR-150, 5).
        let mut considered = hinted;
        if let Some(Proven {
            rests_on,
            holes,
            left_out,
        }) = self.named(q, &below, &batcher, &deferred, &mut considered)
        {
            let walked = Self::walk_holes(q, &below, &holes, &considered, &batcher, &deferred);
            self.left_out(cancel, left_out + walked);
            self.rests_on(cancel, Some(rests_on));
            self.walked_without(cancel, None);
        } else {
            // What the system's index names (`hints::NAME`: Windows
            // Search, Spotlight), where nothing above answered, asked
            // beside the walk, which waits for none of it; it proves
            // nothing, and the walk goes on as it would have.
            let aside = if !answered && let Some(part) = q.hinted_name() {
                self.ask_aside(q, &part, cancel, &batcher)
            } else {
                None
            };
            // Walked whole, as Enter's search answers it too: shown as
            // typed, Enter leaves it as it is (ADR-098).
            {
                let mut typing = self.typing.lock();
                if *typing == Typing::Typed {
                    *typing = Typing::TypedAnswered;
                }
            }
            let left_out = Self::walk_below(
                q,
                &q.root,
                &below,
                &considered,
                &batcher,
                &deferred,
                aside.as_ref(),
            );
            // Given up on: what it would name, the walk found.
            drop(aside);
            self.left_out(cancel, left_out);
            self.rests_on(cancel, None);
            // For want of an index, where one missing would have answered.
            let wanted = self.wanted(q);
            self.walked_without(cancel, wanted);
        }
        deferred.finish();
        batcher.finish();
    }

    /// Ask the names indexes for `q` (ADR-150, 2 and 5), the strongest
    /// proof first, and consider what the one that answers names, as the
    /// walk would have found it; `considered` gains each. `None` where none
    /// answered whole: the walk then answers, skipping what was considered,
    /// so nothing shown is taken back.
    ///
    /// Live, it is synced (a barrier) and asked. Checked or as of, it is
    /// asked at once, what it names shown; then synced and asked again, what
    /// is new considered. One that cannot be synced (plocate) answers as of
    /// when it is; one that can and fails is walked.
    fn named(
        &self,
        q: &Query,
        below: &Below,
        batcher: &Batcher<'_>,
        deferred: &Deferred<'_>,
        considered: &mut HashSet<PathBuf>,
    ) -> Option<Proven> {
        let cancel = batcher.cancel;
        let real_root = skwir_core::os_path::canonical(&q.root).ok()?;
        let asked = q.named(real_root.clone())?;
        let mut reach = Reach::new(q, &real_root, below);
        // The folders the system shows by a name of their own (ADR-139,
        // 16), which no index names by it: considered as the walk would,
        // whatever an index answers, a name term matching either name.
        for named in skwir_core::folder_names::below(&real_root) {
            reach.consider(named, considered, batcher, deferred);
        }
        let typed = *self.typing.lock() != Typing::No;
        let opened = if typed {
            // Shown as its words are typed: the index the address field
            // found answering at once, asked from what runs alone
            // (`NameIndex::follow`: an engine gone since is not started
            // again, nothing sent to it). Elsewhere, the walk.
            typed_index(&self.ctx.names, &asked, cancel)
                .and_then(|(index, _)| {
                    let opened = index.follow(&real_root, cancel)?;
                    answers_at_once(&*index, &opened.coverage).then(|| skwir_core::names::Asked {
                        index,
                        coverage: opened.coverage,
                        session: opened.session,
                    })
                })
                .into_iter()
                .collect()
        } else {
            self.ctx.names.open(&real_root, cancel)
        };
        for skwir_core::names::Asked {
            index,
            coverage,
            mut session,
        } in opened
        {
            if cancel.is_cancelled() {
                return None;
            }
            // Names as the walk matches them: where a term's forms differ,
            // only what an engine that said it matches both names
            // (`names::Query::answered_by`), else the walk answers.
            if !asked.answered_by(&*session) {
                continue;
            }
            // Sizes and times only of one that holds them live (ADR-150, 5).
            let Some(asked) = asked.as_covered(&coverage) else {
                continue;
            };
            let mut ask = |session: &mut Box<dyn skwir_core::names::Session>,
                           considered: &mut HashSet<PathBuf>| {
                session.query(&asked, &mut |paths| {
                    for real in paths {
                        if cancel.is_cancelled() {
                            return false;
                        }
                        reach.consider(&real, considered, batcher, deferred);
                    }
                    true
                })
            };
            let before = considered.len();
            let answer = if matches!(coverage.names, Proof::Live { .. }) {
                // Live: the barrier first, then what it holds.
                match session.sync() {
                    Some(synced) if synced.names.proves() => ask(&mut session, considered),
                    _ => continue,
                }
            } else {
                let Some(first) = ask(&mut session, considered) else {
                    // Nothing shown of it: the next index may answer.
                    if considered.len() == before {
                        continue;
                    }
                    return None;
                };
                // Shown at once, before the proof.
                deferred.finish();
                batcher.flush();
                if index.syncs() {
                    match session.sync() {
                        Some(synced) if synced.names.proves() => ask(&mut session, considered),
                        // Not proven: the walk answers what it named not.
                        _ => return None,
                    }
                } else {
                    Some(first)
                }
            };
            let answer = answer?;
            // One that can be synced stands proven; one that cannot, as of.
            // Asked by size or time, it stands only where it still held them
            // live as it answered: what it left out by them it may not have
            // seen change (a file rewritten in place after a dropped watch),
            // and the walk answers instead, as where it never held them.
            let stands = if index.syncs() {
                answer.coverage.names.proves()
            } else {
                answer.coverage.names.answers()
            } && (asked.size.is_none() && asked.modified.is_none()
                || matches!(answer.coverage.attrs, Proof::Live { .. }));
            if answer.truncated || !stands || cancel.is_cancelled() {
                return None;
            }
            if typed && index.syncs() {
                let mut typing = self.typing.lock();
                if *typing == Typing::Typed {
                    *typing = Typing::TypedAnswered;
                }
            }
            return Some(Proven {
                rests_on: RestsOn {
                    by: index.by(),
                    proof: answer.coverage.names,
                    // A names index reads every name it holds.
                    unread: 0,
                    nearest: None,
                },
                holes: answer.coverage.holes,
                left_out: reach.left_out(),
            });
        }
        None
    }

    /// Walk what a names index said it does not cover below the root
    /// (`holes`, real paths), as the walk would have, skipping what was
    /// considered: each once (one inside another walked with it), a
    /// snapshot passed over unless `excluded:yes` (ADR-150, 5), what the
    /// walk would not reach (hidden, too deep, left out, a network mount)
    /// left. Returns how many folders the walks left out.
    fn walk_holes(
        q: &Query,
        below: &Arc<Below>,
        holes: &[Hole],
        considered: &HashSet<PathBuf>,
        batcher: &Batcher<'_>,
        deferred: &Deferred<'_>,
    ) -> usize {
        let Ok(real_root) = skwir_core::os_path::canonical(&q.root) else {
            return 0;
        };
        let mut left_out = 0;
        for path in holes_walked(q, below, holes, &real_root) {
            if batcher.cancel.is_cancelled() {
                return left_out;
            }
            left_out += Self::walk_below(q, &path, below, considered, batcher, deferred, None);
        }
        left_out
    }

    /// What an index of contents proves of all of the search's root for
    /// its `content:` term (live or checked), where the search asks no
    /// more than the index read: no hidden files, nothing the exclusions
    /// leave out of searches walked (`excluded:yes`).
    /// The coverage of an index of contents for the whole root, and the
    /// files it could not read (`HintProvider::unread`).
    fn contents_proven(&self, q: &Query) -> Option<(Coverage, u64)> {
        q.required_content()?;
        if q.hidden || q.excluded {
            return None;
        }
        let root = skwir_core::os_path::canonical(&q.root).ok()?;
        let coverage = self.ctx.hints.proven(skwir_core::hints::CONTENT, &root)?;
        let unread = self.ctx.hints.unread(skwir_core::hints::CONTENT, &root);
        Some((coverage, unread))
    }

    /// Whether asking if anything is there at all needs no walk: an index
    /// looked over all of the root, and what it names was considered. A
    /// search walks whatever an index says (ADR-026).
    fn covered_by_an_index(&self, q: &Query) -> bool {
        self.first.is_some()
            && q.required_tag().is_some()
            && skwir_core::os_path::canonical(&q.root)
                .is_ok_and(|root| self.ctx.hints.covers(skwir_core::entry::keys::TAGS, &root))
    }

    /// Stream a subtree by the same rules as the initial walk. Depth is
    /// always relative to the search root, even for an arriving folder.
    /// Returns how many folders it left out below the root (`left`): a
    /// folder left out is not entered, but found itself. What the system's
    /// index names beside it (`aside`) is considered by the first of its
    /// threads to pass once it answered, and skipped from then on.
    #[allow(clippy::too_many_arguments)] // The walk's state, as each caller holds it.
    fn walk_below(
        q: &Query,
        root: &Path,
        left: &Arc<Below>,
        checked: &HashSet<PathBuf>,
        batcher: &Batcher<'_>,
        deferred: &Deferred<'_>,
        aside: Option<&Aside>,
    ) -> usize {
        if batcher.cancel.is_cancelled() {
            return 0;
        }
        let below = root.strip_prefix(&q.root).unwrap().components().count();
        let search_root = q.root.clone();
        let skipped: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let packages: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let mounts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let filter = {
            let (left, skipped, packages, mounts) = (
                Arc::clone(left),
                Arc::clone(&skipped),
                Arc::clone(&packages),
                Arc::clone(&mounts),
            );
            move |dent: &ignore::DirEntry| {
                let path = dent.path();
                if path == search_root || !dent.file_type().is_some_and(|t| t.is_dir()) {
                    return true;
                }
                // A network mount below the folder searched is not
                // entered: a search of one walks it from its own folder
                // (ADR-077).
                if reach::is_point(path) {
                    mounts.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    return false;
                }
                // A snapshot too (ADR-125, 14), its inode read where btrfs
                // may hold one: btrfs lists a subvolume by its id.
                if left.leaves_out(path) {
                    skipped.lock().push(path.to_path_buf());
                    return false;
                }
                // A package is found as the file it is shown as, never
                // entered (ADR-158): no folder left out.
                if left.is_package(path) {
                    packages.lock().push(path.to_path_buf());
                    return false;
                }
                true
            }
        };
        let mut builder = ignore::WalkBuilder::new(root);
        builder
            .hidden(!q.hidden)
            .git_ignore(false)
            .git_global(false)
            .git_exclude(false)
            .ignore(false)
            .parents(false)
            .follow_links(false)
            .max_depth(q.depth.map(|depth| depth.saturating_sub(below)))
            .filter_entry(filter);
        let cancel = batcher.cancel;
        let files_out = std::sync::atomic::AtomicUsize::new(0);
        let visit = |result: Result<ignore::DirEntry, ignore::Error>, statter: &mut Statter| {
            if cancel.is_cancelled() {
                return ignore::WalkState::Quit;
            }
            if let Some(aside) = aside {
                aside.consider_once_answered(q, left, checked, batcher, deferred);
            }
            let Ok(dent) = result else {
                batcher.shared.unlooked.store(true, Ordering::Relaxed);
                return ignore::WalkState::Continue;
            };
            if dent.depth() == 0 {
                return ignore::WalkState::Continue;
            }
            let path = dent.path();
            let Some(name) = path.file_name() else {
                return ignore::WalkState::Continue;
            };
            if checked.contains(path) || aside.is_some_and(|aside| aside.considered(path)) {
                return ignore::WalkState::Continue;
            }
            // A folder is left out by the filter above.
            if !dent.file_type().is_some_and(|t| t.is_dir()) && left.leaves_out_file(path) {
                files_out.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                return ignore::WalkState::Continue;
            }
            let known = Known::Kind(kind_of(dent.file_type()));
            consider(q, path, (name, known), batcher, deferred, statter);
            ignore::WalkState::Continue
        };
        // A remote's tree is walked on this job's thread, in its lane, a
        // folder at a time as a listing reads one (ADR-077): the walker's
        // own threads would ask its server as many at once as this
        // machine has cores, outside the lane, and a server that stops
        // answering would hold threads no one stands in for.
        if batcher.shared.lane().is_shared() && batcher.shared.first.is_none() {
            let visit = &visit;
            builder.build_parallel().run(|| {
                // The walking thread's stats, through the folder it is in.
                let mut statter = Statter::default();
                Box::new(move |result| visit(result, &mut statter))
            });
        } else {
            let mut statter = Statter::default();
            for result in builder.build() {
                if matches!(visit(result, &mut statter), ignore::WalkState::Quit) {
                    return 0;
                }
            }
        }
        if mounts.load(Ordering::Relaxed) > 0 {
            batcher.shared.unlooked.store(true, Ordering::Relaxed);
        }
        // The folders left out, found themselves (`name:node_modules`), and
        // the packages, which count as none.
        let skipped = std::mem::take(&mut *skipped.lock());
        let packages = std::mem::take(&mut *packages.lock());
        let mut statter = Statter::default();
        for path in skipped.iter().chain(&packages) {
            if cancel.is_cancelled() {
                return 0;
            }
            if checked.contains(path) || aside.is_some_and(|aside| aside.considered(path)) {
                continue;
            }
            if let Some(name) = path.file_name() {
                let known = Known::Kind(EntryKind::Directory);
                consider(q, path, (name, known), batcher, deferred, &mut statter);
            }
        }
        skipped.len()
            + mounts.load(std::sync::atomic::Ordering::Relaxed)
            + files_out.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Consider the files the indexes name for the query's tag (ADR-026),
    /// or else its content (ADR-090), as the walk would have (`Reach`),
    /// and return them for the walk to skip, with whether an index named
    /// any (an index of contents names none for a pattern it cannot plan:
    /// the walk answers).
    fn hinted(
        &self,
        q: &Query,
        below: &Below,
        cancel: &CancelToken,
        batcher: &Batcher<'_>,
        deferred: &Deferred<'_>,
    ) -> (HashSet<PathBuf>, bool) {
        let (key, value) = if let Some(tag) = q.required_tag() {
            (skwir_core::entry::keys::TAGS, tag.to_owned())
        } else if let Some(content) = q.required_content() {
            (skwir_core::hints::CONTENT, content.as_regex())
        } else {
            return (HashSet::new(), false);
        };
        self.hinted_by((key, &value), q, below, cancel, batcher, deferred)
    }

    /// The files the indexes name for `asked`, a key and its value below
    /// the query's root, considered as the walk would have (`Reach`), and
    /// returned for the walk to skip, with whether an index named any.
    fn hinted_by(
        &self,
        (key, value): (&str, &str),
        q: &Query,
        below: &Below,
        cancel: &CancelToken,
        batcher: &Batcher<'_>,
        deferred: &Deferred<'_>,
    ) -> (HashSet<PathBuf>, bool) {
        let mut hinted = HashSet::new();
        // Indexes know real paths; the walk goes through the root as typed.
        let Ok(real_root) = skwir_core::os_path::canonical(&q.root) else {
            return (hinted, false);
        };
        let Some(paths) = self.ctx.hints.candidates(key, value, &real_root, cancel) else {
            return (hinted, false);
        };
        let started = Instant::now();
        let mut reach = Reach::new(q, &real_root, below);
        let mut admitted = Vec::new();
        for real in paths {
            if cancel.is_cancelled() {
                break;
            }
            admitted.extend(reach.admit(&real, &mut hinted));
        }
        consider_all(q, admitted, self.hinted_threads(), batcher, deferred);
        tracing::debug!(
            hinted = hinted.len(),
            took_us = started.elapsed().as_micros() as u64,
            "search hints considered"
        );
        (hinted, true)
    }

    /// Ask the system's index of names (`hints::NAME`) for the files below
    /// the query's root whose name holds `part`, beside the walk
    /// ([`Aside`]), what the batcher sends from then on sent once each;
    /// `None` where no provider answers names (Linux's: nothing is
    /// started, nor anything sent kept), the root has no real path, or no
    /// thread could be made.
    fn ask_aside(
        &self,
        q: &Query,
        part: &str,
        cancel: &CancelToken,
        batcher: &Batcher<'_>,
    ) -> Option<Aside> {
        if !self.ctx.hints.any_answers_names() {
            return None;
        }
        // Indexes know real paths; the walk goes through the root as typed.
        let real_root = skwir_core::os_path::canonical(&q.root).ok()?;
        let aside = Aside::ask(
            &self.ctx.hints,
            part,
            real_root,
            cancel,
            self.hinted_threads(),
        )?;
        let _ = batcher.once_each.set(Mutex::default());
        Some(aside)
    }

    /// How many threads consider what an index named. Each may be read
    /// whole (a file the index could not read, up to 128 MiB): on threads
    /// as the walk reads a tree here, bounded as its walker is; a remote's
    /// on this job's thread, in its lane (R2T-3), and a search for its
    /// first match alone, as the walk reads it (R3I-8).
    fn hinted_threads(&self) -> usize {
        if self.lane().is_shared() && self.first.is_none() {
            std::thread::available_parallelism()
                .map_or(1, std::num::NonZero::get)
                .min(HINTED_THREADS)
        } else {
            1
        }
    }

    /// Search by meaning (`about:`, `like:`, ADR-094, 5): the files an
    /// index of meaning ranks nearest to what `by` says below the root
    /// (words, or a file, which is never among them), each considered as
    /// the walk would have found it (`Reach`: hidden files, depth, what
    /// walks leave out, counted) and tested by every other term, the best
    /// [`MEANING_LIMIT`] that pass, each sent with its score
    /// (`keys::SCORE`). Never walks: what no index ranked is not found,
    /// whatever it holds.
    ///
    /// The index is asked for [`MEANING_LIMIT`] files, then, while fewer
    /// passed, again for four times as many, each round reading only the
    /// files it had not given before, until enough passed, it gives fewer
    /// than asked (it ranks no more) or [`MEANING_DEEPEST`] were asked (and
    /// one more, never held), the run's token looked at between rounds.
    /// Stopped there while the index ranks more, or by the index going
    /// away between rounds, the answer says how many it looked at
    /// (`RestsOn::nearest`): more may pass. A round that may find more
    /// than the answer keeps is decided whole, then cut to its best; what
    /// the ranking holds past the last file kept is no part of the answer
    /// from then on (`Results::rank_up_to`). Once the run is complete, the
    /// ranking keeps the ranks of the files shown, of the results a plan
    /// took out while it ran and of the files a recheck still reads, alone
    /// (`Results::walked`).
    ///
    /// Each round's ranking is held, and its read begins (its ticket), at
    /// once under the walk's lock: a plan learned while the index was
    /// asked is followed (`Results::hold_ranking`), one learned after
    /// reads again what it ranks (`Results::rerank`), and a run ended
    /// meanwhile (F5) holds nothing. Its answer rests on that index as far
    /// as it covers the root, never more (`docs/invariants/indexes.md`):
    /// as of when it read, with what it could not read, the holes it says
    /// left out; one that covers less than the root says not covered, what
    /// it ranks listed still. No index of meaning answering at all, or no
    /// file where `like:` says, the search fails, saying so.
    fn ranked(&self, q: &Query, by: Ranking<'_>, below: &Below, cancel: &CancelToken) {
        use skwir_core::hints::{LIKE, MEANING};
        use std::hash::BuildHasher as _;
        if !self.asking_meaning(cancel) {
            return;
        }
        // Indexes know real paths; the walk goes through the root as typed.
        let Ok(real_root) = skwir_core::os_path::canonical(&q.root) else {
            self.no_meaning_index(q, cancel);
            return;
        };
        // What the index is asked: the words, or the file the others are
        // like at its real path, which it never gives.
        let (key, value, itself) = match by {
            Ranking::About(text) => (MEANING, text.to_owned(), None),
            Ranking::Like(written) => match like_file(&q.root, written) {
                Ok((real, text)) => (LIKE, text, Some(real)),
                Err(why) => {
                    self.fails(cancel, why);
                    return;
                }
            },
        };
        let mut reach = Reach::new(q, &real_root, below);
        let mut considered = HashSet::new();
        // Every file the index gave, as it gave it, by a hash of its path
        // keyed for this run: never read twice, and no second copy of each
        // path the run ranks (the ranking holds them). Two of 51,200 paths
        // share a hash about once in ten billion runs: the second is not
        // read.
        let given_by = std::hash::RandomState::new();
        let mut given: HashSet<u64> = HashSet::new();
        let (mut limit, mut next_rank, mut kept, mut unread) = (MEANING_LIMIT, 0, 0, 0);
        let mut ticket = None;
        // How many it looked at, nearest first, where it asked no deeper
        // while the index ranks more.
        let mut nearest = None;
        loop {
            // The last round asks for one more than it holds: given it, the
            // index ranks more than the run looked at.
            let deepest = limit >= MEANING_DEEPEST;
            let asked = limit + usize::from(deepest);
            let Some(mut ranking) = self
                .ctx
                .hints
                .scored(key, &value, &real_root, asked, cancel)
            else {
                if ticket.is_none() {
                    self.no_meaning_index(q, cancel);
                    return;
                }
                // Gone since it answered (its plugin turned off): what it
                // gave stands, and its rounds were not over (they asked for
                // more), so more may pass past the files the last looked at.
                let _walk = self.walk.lock();
                if cancel.is_cancelled() {
                    return;
                }
                self.results.lock().asking = None;
                // The round before asked for a quarter of this one's; what
                // finds more is its index answering again.
                nearest = u64::try_from(limit / 4)
                    .ok()
                    .map(|count| Nearest { count, gone: true });
                break;
            };
            let ranks_no_more = ranking.len() < asked;
            ranking.truncate(limit);
            // Each where the walk would find it, those given before and the
            // file the others are like left out: in path order, a map of its
            // own made before the locks, which merge it with what was held
            // (`Results::hold_ranking`).
            let ranking: BTreeMap<PathBuf, Ranked> = ranking
                .into_iter()
                .filter_map(|(real, score)| {
                    if itself.as_ref() == Some(&real) {
                        return None;
                    }
                    let relative = real.strip_prefix(&real_root).ok()?;
                    if !given.insert(given_by.hash_one(&real)) {
                        return None;
                    }
                    let path = q.root.join(relative);
                    let rank = next_rank;
                    next_rank += 1;
                    let score = f64::from(score);
                    Some((path, Ranked { score, rank }))
                })
                .collect();
            let (mut paths, read) = {
                let _walk = self.walk.lock();
                if cancel.is_cancelled() {
                    return;
                }
                let paths = self.results.lock().hold_ranking(ranking);
                (paths, self.tickets.take())
            };
            // Read best first.
            paths.sort_unstable_by_key(|&(_, rank)| rank);
            ticket = Some(read);
            let mut admitted = Vec::new();
            let mut ranks = HashMap::with_capacity(paths.len());
            for (path, rank) in paths {
                if cancel.is_cancelled() {
                    return;
                }
                // Moved out of the root meanwhile: no longer below it.
                let Ok(relative) = path.strip_prefix(&q.root) else {
                    continue;
                };
                if let Some(found) = reach.admit(&real_root.join(relative), &mut considered) {
                    ranks.insert(found.0.clone(), rank);
                    admitted.push(found);
                }
            }
            #[cfg(test)]
            self.counted
                .read_by_meaning
                .fetch_add(admitted.len(), Ordering::Relaxed);
            // What can find no more than the answer keeps is sent as found.
            let batcher = Batcher {
                held: (kept + admitted.len() > MEANING_LIMIT).then(Mutex::default),
                ..Batcher::new(self, cancel, read)
            };
            {
                let deferred = Deferred::new(self, q, &batcher);
                consider_all(q, admitted, self.hinted_threads(), &batcher, &deferred);
                deferred.finish();
            }
            batcher.flush();
            unread += batcher.unread.count();
            let mut last = ranks.values().max().copied();
            match batcher.held {
                None => kept += batcher.found.into_inner(),
                Some(held) => {
                    let mut held = held.into_inner();
                    held.sort_by_key(|(_, path)| ranks.get(path).copied().unwrap_or(usize::MAX));
                    held.truncate(MEANING_LIMIT - kept);
                    kept += held.len();
                    last = held.last().and_then(|(_, path)| ranks.get(path).copied());
                    self.publish(cancel, held, read, false);
                }
            }
            if cancel.is_cancelled() {
                return;
            }
            if kept >= MEANING_LIMIT {
                // What it ranks past the last file kept is no part of the
                // answer: a plan making one pass never adds it, and one
                // a plan made pass while the round was decided goes.
                if let Some(last) = last {
                    let _walk = self.walk.lock();
                    if cancel.is_cancelled() {
                        return;
                    }
                    let past = self.results.lock().rank_up_to(last);
                    if !past.is_empty() {
                        self.tx.send(ListingEvent::Removed(past));
                    }
                }
                break;
            }
            if ranks_no_more {
                break;
            }
            // As deep as it asks while the index ranks more: what it ranks
            // past is never held, and the answer says more may pass
            // (ADR-094, amended 2026-12-09).
            if deepest {
                nearest = u64::try_from(limit)
                    .ok()
                    .map(|count| Nearest { count, gone: false });
                break;
            }
            limit = limit.saturating_mul(4);
            if !self.asking_meaning(cancel) {
                return;
            }
        }
        // As far as an index covers the root, the holes it says left out:
        // no walk answers there. One that covers less than the root (it
        // ranks what it read below), or none that says, is no proof.
        let (proof, unread_by_index, holes) = match self.ctx.hints.coverage(MEANING, &real_root) {
            // No index answers here yet, and one says why (not read yet).
            Some((coverage, _)) if !coverage.names.answers() => (coverage.names, 0, 0),
            Some((coverage, unread)) => {
                match coverage.holes.iter().find(|hole| hole.path == real_root) {
                    Some(hole) => (Proof::NotCovered(hole.why), unread, 0),
                    None => (
                        coverage.names,
                        unread,
                        holes_walked(q, below, &coverage.holes, &real_root).len(),
                    ),
                }
            }
            None => (Proof::NotCovered(Why::Outside), 0, 0),
        };
        self.left_out(cancel, reach.left_out() + holes);
        self.rests_on(
            cancel,
            Some(RestsOn {
                by: words!(
                    query_meaning_index = "the index of meaning",
                    note = "What answered a search by meaning (about: or like:), said in its footer and its tooltip: the index Skwir keeps of what files are about."
                ),
                proof,
                unread: unread_by_index + unread,
                nearest,
            }),
        );
        self.walked_without(cancel, None);
        self.publish(cancel, Vec::new(), ticket.unwrap_or_default(), true);
    }

    /// A search by meaning is about to ask its index: what plans change
    /// meanwhile, which the ranking it gives may not know yet, is kept for
    /// it (`Results::asking`). False once the run ended.
    fn asking_meaning(&self, cancel: &CancelToken) -> bool {
        let _walk = self.walk.lock();
        if cancel.is_cancelled() {
            return false;
        }
        self.results.lock().asking = Some(Vec::new());
        true
    }

    /// No index of meaning answers a search by meaning of `q`'s root (or
    /// its root cannot be read): it fails, saying so, unless it ended.
    fn no_meaning_index(&self, q: &Query, cancel: &CancelToken) {
        self.fails(
            cancel,
            words!(
                query_no_meaning_index = "no index of meaning covers { $path }",
                path = q.root.as_path(),
                note = "A search by meaning (about: or like:) in a folder no index of what files are about covers. path: the folder searched."
            ),
        );
    }

    /// A search by meaning cannot be answered: it fails, saying `why`,
    /// unless it ended.
    fn fails(&self, cancel: &CancelToken, why: Words) {
        let _walk = self.walk.lock();
        if !cancel.is_cancelled() {
            self.results.lock().asking = None;
            self.tx
                .send(ListingEvent::Error(skwir_core::ListingError::new(why)));
        }
    }

    /// Check again, as the walk would, the files `changes` touched under
    /// the search's root: a result changed is read again and kept or
    /// taken out, one moved is followed, one gone is taken out, and a file
    /// that matches now is added.
    ///
    /// What the changes say is learned first, with a ticket taken as it
    /// begins (`Results::learn`): a read begun before (a hydration, the
    /// walk's matches held in its batch) that found what was there then is
    /// left out, whenever it is told. A result they moved is held where
    /// they put it at once, under the same lock, and is this recheck's to
    /// tell (`Results::follow`): a read of where it was, begun since, is
    /// not about its row. Each path read again takes a ticket of its own,
    /// and what it found is applied under the lock it is sent under,
    /// unless a read begun later told it already.
    fn recheck(&self, location: &Location, changes: &[Change], cancel: &CancelToken) {
        #[cfg(test)]
        let _ended = Rechecked(&self.counted.rechecked.0);
        let Ok(q) = asked(location, &self.ctx) else {
            return;
        };
        // Resolved before anything is learned: a recheck that cannot read
        // leaves out nothing the walk holds.
        let Ok(real_root) = skwir_core::os_path::canonical(&q.root) else {
            return;
        };
        // Dropped last, after what it sends.
        let _reading = self.reading();
        let learned = self.tickets.take();
        // The results a change may move, take away or change: those at or
        // below a path it says (`Follow::through` follows a path through
        // the changes that name it or a folder above it). Followed under
        // the lock it is learned under, in memory, as the results it moves
        // are moved again once told: what reads them meanwhile finds them
        // where the plan put them. Cancelled before it tells them, the
        // walk's results are taken out with what it was to tell
        // (`Results::clear`).
        let follow = skwir_core::op::Follow::new(changes);
        // A search by meaning shows what its index ranked when asked: a
        // result changed is read again and keeps its score, one renamed
        // is followed, one gone taken out, a ranked file not shown yet is
        // read where a plan put it while the run goes on (`Results::rerank`;
        // once it is complete, only the files it showed are ranked, and the
        // results plans took out meanwhile, `Results::walked`), but
        // a file no index ranked is never added, matched or not (F5 asks the
        // index again).
        let ranked = q.ranking().is_some();
        let (results, moving, reranked) = {
            let _walk = self.walk.lock();
            if cancel.is_cancelled() {
                return;
            }
            let mut results = self.results.lock();
            results.learn(changes, learned);
            let (followed, moving) = results.follow(changes, &follow, learned);
            let reranked = if ranked {
                results.rerank(changes, &follow, learned)
            } else {
                Vec::new()
            };
            (followed, moving, reranked)
        };
        #[cfg(test)]
        {
            use std::sync::atomic::Ordering::Relaxed;
            self.counted.rechecks.fetch_add(1, Relaxed);
            self.counted.considered.fetch_add(results.len(), Relaxed);
        }
        // Results the changes took away, where they were.
        let mut gone: Vec<(EntryId, PathBuf)> = Vec::new();
        // Paths to read again, with the result held there, if one, and
        // whether what the providers say of it changed (a field set).
        let mut again: Vec<(PathBuf, Option<(EntryId, PathBuf)>, bool)> = Vec::new();
        for (id, path, through) in results {
            match through.at {
                None => gone.push((id, path)),
                // Held where it went (`Results::follow`).
                Some(at) if through.moved || through.changed => {
                    again.push((at.clone(), Some((id, at)), through.changed));
                }
                Some(_) => {}
            }
        }
        let mut seen: HashSet<PathBuf> = again.iter().map(|(p, ..)| p.clone()).collect();
        for (path, whole) in reranked {
            if seen.insert(path.clone()) {
                again.push((path, None, whole));
            }
        }
        let mut arrived_folders = Vec::new();
        for change in changes.iter().filter(|_| !ranked) {
            let arrived = match change {
                Change::Metadata { path, .. }
                | Change::Create { path, .. }
                | Change::Restore { path } => vec![path.clone()],
                Change::Rename { to, .. }
                | Change::Move { to, .. }
                | Change::Copy { to, .. }
                | Change::Link { to, .. } => vec![to.clone()],
                Change::Swap { a, b } => vec![a.clone(), b.clone()],
                Change::Trash { .. } | Change::Delete { .. } | Change::Remove { .. } => Vec::new(),
            };
            for path in arrived {
                if !matches!(change, Change::Metadata { .. }) {
                    arrived_folders.push(path.clone());
                }
                if seen.insert(path.clone()) {
                    let whole = matches!(change, Change::Metadata { .. });
                    again.push((path, None, whole));
                }
            }
        }
        let mut statter = Statter::default();
        let late = Late {
            fields: &self.ctx.fields,
            cancel,
            unread: None,
            matched: None,
        };
        let mut reached = Reached {
            real_root,
            folders: HashMap::new(),
            below: self.below(&q),
        };
        // What each path read again found, with its read's ticket.
        let mut read = Vec::with_capacity(again.len());
        for (path, was, whole) in again {
            if cancel.is_cancelled() {
                return;
            }
            let ticket = self.tickets.take();
            let matched = self.matches_now(&q, &path, late, &mut statter, &mut reached, whole);
            read.push((path, was, matched, ticket));
        }
        let pages = self.hits_with_pages(
            read.iter()
                .filter_map(|(path, _, matched, _)| Some((matched.as_ref()?, &**path))),
        );
        // Rows a pane asked to be read, told bare here: read again.
        let mut asked_again = Vec::new();
        {
            let _walk = self.walk.lock();
            if cancel.is_cancelled() {
                return;
            }
            let mut results = self.results.lock();
            let floor = self.tickets.floor();
            let mut removed: Vec<EntryId> = Vec::new();
            // A result that is still one under another name (renamed,
            // moved): its row follows it, and so does its selection.
            let mut renamed: Vec<(EntryId, Entry)> = Vec::new();
            let mut added: Vec<Entry> = Vec::new();
            for (id, path) in gone {
                if results.holds(id, &path) && results.stands(&path, learned) {
                    results.take_out(id, &path);
                    removed.push(id);
                }
            }
            for (path, was, matched, ticket) in read {
                // The result held there, unless another read moved it since.
                let was = was.filter(|(id, at)| results.holds(*id, at));
                if !results.stands(&path, ticket) {
                    // What a read begun later found stands: its rank too.
                    results.reread(&path, learned, true);
                    // A read of `path` begun later told it: one that found
                    // the file there under the id it has there (a walk's),
                    // the result held there where the plan put it goes.
                    if let Some((id, at)) = was
                        && results.others_at(id, &at)
                    {
                        results.remove(id);
                        removed.push(id);
                    }
                    continue;
                }
                // Another file put at a result's name (a copy, a link or a
                // rename onto it): the result held there is the one it
                // replaces.
                let was = was.or_else(|| Some((results.first_at(&path)?, path.clone())));
                let held = was.is_some();
                let kept = match (matched, was) {
                    (Some(mut entry), Some((id, _))) if entry.id != id => {
                        results.rescore(id, entry.id);
                        results.score(&mut entry, &path);
                        results.remove(id);
                        results.insert(entry.id, path.clone(), entry.metadata.is_filled());
                        results.note(&mut entry, pages.as_ref());
                        asked_again.extend(results.told(entry.id, floor));
                        let kept = entry.id;
                        renamed.push((id, entry));
                        Some(kept)
                    }
                    // Neither a result it held nor a file it ranks: never
                    // added by meaning.
                    (Some(_), None) if ranked && results.ranked(&path).is_none() => None,
                    (Some(mut entry), _) => {
                        results.score(&mut entry, &path);
                        results.insert(entry.id, path.clone(), entry.metadata.is_filled());
                        results.note(&mut entry, pages.as_ref());
                        asked_again.extend(results.told(entry.id, floor));
                        let kept = entry.id;
                        added.push(entry);
                        Some(kept)
                    }
                    (None, Some((id, _))) => {
                        results.take_out(id, &path);
                        removed.push(id);
                        None
                    }
                    (None, None) => None,
                };
                results.reread(&path, learned, held || kept.is_some());
                // What else is held at `path` (the file a rename onto it
                // replaced) is no file there now: this read, the latest,
                // found what is.
                for other in results.others_than(&path, kept) {
                    results.remove(other);
                    removed.push(other);
                }
            }
            // What it was to tell and did not (left out behind a later
            // read), let go of: asked meanwhile, read where it is.
            for id in moving {
                asked_again.extend(results.followed(id, learned, floor));
            }
            if !removed.is_empty() {
                self.tx.send(ListingEvent::Removed(removed));
            }
            if !renamed.is_empty() {
                self.tx.send(ListingEvent::Renamed(renamed));
            }
            if !added.is_empty() {
                self.tx.send(ListingEvent::Added(added));
            }
        }
        self.read_again(asked_again);
        self.ask_pages(pages);
        if !ranked {
            self.discover(&q, arrived_folders, &seen, cancel, &mut reached);
        }
    }

    /// A directory arriving can contain results the search never knew.
    /// Follow known rows first, then stream only the unexamined descendants
    /// without resetting the listing or announcing another completion.
    fn discover(
        &self,
        q: &Query,
        mut arrivals: Vec<PathBuf>,
        checked: &HashSet<PathBuf>,
        cancel: &CancelToken,
        reached: &mut Reached,
    ) {
        arrivals.sort();
        arrivals.dedup();
        // What it finds one read, begun now: after what the recheck learned.
        let batcher = Batcher::new(self, cancel, self.tickets.take());
        let deferred = Deferred::new(self, q, &batcher);
        let mut statter = Statter::default();
        let mut previous: Option<PathBuf> = None;
        for path in arrivals {
            if cancel.is_cancelled() {
                return;
            }
            if previous
                .as_ref()
                .is_some_and(|above| path.starts_with(above))
            {
                continue;
            }
            if path != q.root {
                // A folder left out, or a package, is found itself (the
                // change that brought it is checked), never walked.
                if reached.below.leaves_out(&path) || reached.below.is_package(&path) {
                    continue;
                }
                let Some(relative) = in_walk(q, &reached.below, &path) else {
                    continue;
                };
                // Canonical parents reject traversal through symlinks;
                // the final entry's kind below rejects a symlink root.
                if !path
                    .parent()
                    .zip(relative.parent())
                    .is_some_and(|(dir, rel)| reached.reaches(dir, rel))
                {
                    continue;
                }
            }
            if !statter.stat(&path).is_some_and(|entry| {
                entry.kind == EntryKind::Directory || (path == q.root && entry.is_dir())
            }) {
                continue;
            }
            let below = Arc::clone(&reached.below);
            Self::walk_below(q, &path, &below, checked, &batcher, &deferred, None);
            previous = Some(path);
        }
        deferred.finish();
        batcher.flush();
    }

    /// `path` as a result of `q`, if it is one now and the walk would
    /// reach it (under the root, hidden files and depth as it would, never
    /// through a link). Read `whole` (filled by the metadata providers)
    /// where what they say of it changed (a field a plan set): a stat
    /// alone would leave its row with what they said before.
    fn matches_now(
        &self,
        q: &Query,
        path: &Path,
        late: Late<'_>,
        statter: &mut Statter,
        reached: &mut Reached,
        whole: bool,
    ) -> Option<Entry> {
        let relative = in_walk(q, &reached.below, path)?;
        let dir = path.parent()?;
        if !reached.reaches(dir, relative.parent()?) {
            return None;
        }
        let name = path.file_name()?;
        let known = Known::stated(path, statter)?;
        match first(q, path, name, known, late, statter) {
            First::No => None,
            First::Yes(mut entry) => {
                if whole {
                    self.ctx
                        .metadata
                        .fill(dir, std::slice::from_mut(&mut entry));
                }
                Some(entry)
            }
            First::NeedsMetadata(entry) => {
                let mut entries = [entry];
                self.ctx.metadata.fill(dir, &mut entries);
                let [mut entry] = entries;
                full_match(q, &mut entry, path, late).then_some(entry)
            }
        }
    }

    /// Read `ids` whole (a stat and the metadata providers' pass) and
    /// answer each, under the walk's token `cancel`, in slices of
    /// [`SENT_EVERY`] answers at least: what was read is applied under the
    /// lock it is sent under, to a result still at the path it was read
    /// at, unless a read of that path begun later told it
    /// (`Results::stands`). One left out behind a tell that said less (a
    /// stat alone) is read again, as the pane asked (`Results::answered`).
    /// One a plan moved is not read until its recheck told it
    /// (`Results::moving`).
    fn hydrate(&self, ids: &[EntryId], cancel: &CancelToken) {
        let items: Vec<(EntryId, PathBuf)> = {
            let mut results = self.results.lock();
            let mut items = Vec::with_capacity(ids.len());
            for &id in ids {
                // Moved by a plan, a recheck's to tell (`Results::moving`):
                // its read ends, and it is read again once told
                // (`Results::told`, `followed`).
                if results.moving.contains_key(&id) {
                    if let Some(asked) = results.asked.get_mut(&id) {
                        asked.reading = false;
                    }
                    continue;
                }
                match results.get(id) {
                    Some(path) => items.push((id, path.to_path_buf())),
                    // No result now: its read ends, and told again, it is
                    // read again (`Results::told`).
                    None => {
                        if let Some(asked) = results.asked.get_mut(&id) {
                            asked.reading = false;
                        }
                    }
                }
            }
            items
        };
        if items.is_empty() {
            return;
        }
        let asked: HashMap<EntryId, &Path> = items
            .iter()
            .map(|(id, path)| (*id, path.as_path()))
            .collect();
        let mut again = Vec::new();
        {
            // Dropped after the last answer is applied.
            let _reading = self.reading();
            let (mut held, mut count) = (Read::default(), 0);
            skwir_core::fs::read_paths_newest(
                &items,
                &self.ctx.metadata,
                cancel,
                &self.tickets,
                |mut folder| {
                    // A folder's at a time, a few each where results are
                    // from many: applied, and sent, a slice at a time.
                    count += folder.found.len() + folder.gone.len() + folder.unread.len();
                    held.found.append(&mut folder.found);
                    held.gone.append(&mut folder.gone);
                    held.unread.append(&mut folder.unread);
                    if count >= SENT_EVERY {
                        self.answer(std::mem::take(&mut held), &asked, cancel, &mut again);
                        count = 0;
                    }
                },
            );
            self.answer(held, &asked, cancel, &mut again);
        }
        self.read_again(again);
    }

    /// What a hydration `read` (`asked`: the path each was read at), under
    /// the walk's token `cancel`, applied under the lock it is sent under,
    /// so events leave in the order decided. What is to be read again goes
    /// in `again`.
    fn answer(
        &self,
        read: Read,
        asked: &HashMap<EntryId, &Path>,
        cancel: &CancelToken,
        again: &mut Vec<(EntryId, Priority)>,
    ) {
        if read.found.is_empty() && read.gone.is_empty() && read.unread.is_empty() {
            return;
        }
        let _walk = self.walk.lock();
        // A refresh walks again: what this read is the old walk's.
        if cancel.is_cancelled() {
            return;
        }
        let mut results = self.results.lock();
        let floor = self.tickets.floor();
        let mut stands = |results: &mut Results, id: EntryId, ticket: u64| {
            let stood = asked
                .get(&id)
                .is_some_and(|&path| results.holds(id, path) && results.stands(path, ticket));
            again.extend(results.answered(id, ticket, stood, floor));
            stood
        };
        let mut updated = Vec::with_capacity(read.found.len());
        for (mut entry, ticket) in read.found {
            if stands(&mut results, entry.id, ticket) {
                results.filled.insert(entry.id);
                if let Some(path) = asked.get(&entry.id) {
                    results.score(&mut entry, path);
                }
                results.noted(&mut entry);
                updated.push(entry);
            }
        }
        let gone: Vec<EntryId> = read
            .gone
            .into_iter()
            .filter(|&(id, ticket)| stands(&mut results, id, ticket))
            .map(|(id, _)| id)
            .collect();
        for id in &gone {
            results.remove(*id);
        }
        let unread: Vec<EntryId> = read
            .unread
            .into_iter()
            .filter(|&(id, ticket)| stands(&mut results, id, ticket))
            .map(|(id, _)| id)
            .collect();
        if !updated.is_empty() {
            self.tx.send(ListingEvent::Updated(updated));
        }
        if !gone.is_empty() {
            self.tx.send(ListingEvent::Removed(gone));
        }
        if !unread.is_empty() {
            self.tx.send(ListingEvent::Unreadable(unread));
        }
    }
}

impl OpenLocation for QueryLocation {
    fn location(&self) -> &Location {
        &self.location
    }

    fn found_under(&self) -> Option<&Path> {
        Some(&self.shared.root)
    }

    fn events(&self) -> &Receiver<ListingEvent> {
        &self.rx
    }

    /// Each row asked is answered by a read begun after what told it
    /// last, across a refresh too (`Results::asked`): one under way, asked
    /// as soon, is not read twice.
    fn hydrate(&self, ids: &[EntryId], priority: Priority) {
        if ids.is_empty() {
            return;
        }
        let wanted: Vec<EntryId> = {
            let mut results = self.shared.results.lock();
            let floor = self.shared.tickets.floor();
            ids.iter()
                .copied()
                .filter(|id| results.ask(*id, floor, priority))
                .collect()
        };
        Shared::spawn_reads(&self.shared, &wanted, priority);
    }

    fn path_of(&self, id: EntryId) -> Option<PathBuf> {
        self.shared.results.lock().get(id).map(|p| p.to_path_buf())
    }

    fn refresh(&self) {
        // F5 searches as Enter does, whatever its words' typing showed.
        *self.shared.typing.lock() = Typing::No;
        Shared::rewalk(&self.shared, &self.location);
    }

    fn shown_again(&self) {
        Shared::search_again(&self.shared, &self.location);
    }

    fn close(&self) {
        self.shared.walk.lock().cancel();
    }
}

impl Drop for QueryLocation {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(root: &Path) -> (Arc<QueryLocation>, Location) {
        open_with(root, "ext:txt", Arc::default())
    }

    fn open_with(
        root: &Path,
        expr: &str,
        metadata: Arc<skwir_core::metadata::MetadataProviders>,
    ) -> (Arc<QueryLocation>, Location) {
        open_hinted(root, expr, metadata, Arc::default())
    }

    /// [`open_with`], the indexes asked first being `hints`.
    fn open_hinted(
        root: &Path,
        expr: &str,
        metadata: Arc<skwir_core::metadata::MetadataProviders>,
        hints: Arc<skwir_core::hints::Hints>,
    ) -> (Arc<QueryLocation>, Location) {
        open_reading(root, expr, metadata, hints, Arc::default())
    }

    /// [`open_hinted`], the fields read on demand being `fields`.
    fn open_reading(
        root: &Path,
        expr: &str,
        metadata: Arc<skwir_core::metadata::MetadataProviders>,
        hints: Arc<skwir_core::hints::Hints>,
        fields: Arc<skwir_core::fields::Fields>,
    ) -> (Arc<QueryLocation>, Location) {
        let location = crate::location_for(expr, Some(root));
        let ctx = OpenContext {
            scheduler: skwir_core::scheduler::Scheduler::new(2),
            cancel: CancelToken::new(),
            batch_size: 64,
            waker: None,
            metadata,
            fields,
            hints,
            names: Arc::default(),
            companions: Arc::default(),
            hidden_shown: false,
            reads: skwir_core::location::Needs::Nothing,
            folders_only: false,
        };
        let query = lang::parse(&location.rest).unwrap();
        let rule: Rule = Arc::new(|| Arc::new(LeftOut::none()));
        let open = QueryLocation::open(
            location.clone(),
            query,
            &ctx,
            &CancelToken::new(),
            rule,
            Typing::No,
        );
        (open, location)
    }

    /// The events until the listing is complete, as (added, removed).
    fn until_complete(open: &QueryLocation) -> (usize, usize) {
        let deadline = Instant::now() + Duration::from_secs(10);
        let (mut added, mut removed) = (0, 0);
        loop {
            match open.rx.recv_deadline(deadline).expect("the walk completes") {
                ListingEvent::Added(batch) => added += batch.len(),
                ListingEvent::Removed(ids) => removed += ids.len(),
                ListingEvent::Complete => return (added, removed),
                ListingEvent::Error(e) => panic!("{e}"),
                ListingEvent::Updated(_)
                | ListingEvent::Unreadable(_)
                | ListingEvent::Renamed(_)
                | ListingEvent::Changed
                | ListingEvent::RestsOn(_)
                | ListingEvent::WalkedWithout(_)
                | ListingEvent::LeftOut(_)
                | ListingEvent::SaysMatches
                | ListingEvent::Redirect(_)
                | ListingEvent::Moved(_) => {}
            }
        }
    }

    /// Stand in for a root whose opened device identified a remote alias.
    /// With two workers only one job may enter this lane; the sender keeps
    /// that job blocked, and dropping it also releases a failing test.
    fn block_remote(open: &QueryLocation) -> crossbeam_channel::Sender<()> {
        let scheduler = &open.shared.ctx.scheduler;
        assert!(scheduler.wait_idle(Duration::from_secs(10)));
        let lane = Lane::keyed(1);
        *open.shared.lane.lock() = Some(lane);
        let (started, running) = crossbeam_channel::bounded(1);
        let (release, waiting) = crossbeam_channel::bounded(1);
        scheduler.spawn_in(
            lane,
            Priority::Normal,
            "test.remote",
            CancelToken::new(),
            move || {
                started.send(()).unwrap();
                let _ = waiting.recv();
            },
        );
        running.recv_timeout(Duration::from_secs(10)).unwrap();
        release
    }

    fn local_work_completes(open: &QueryLocation) {
        let scheduler = &open.shared.ctx.scheduler;
        let (sent, received) = crossbeam_channel::bounded(1);
        scheduler.spawn(
            Priority::Normal,
            "test.local",
            CancelToken::new(),
            move || {
                sent.send(()).unwrap();
            },
        );
        received.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(scheduler.wait_idle_here(Duration::from_secs(10)));
    }

    /// A package below the root (ADR-158) is found as the file it is shown
    /// as and never entered, and it is no folder left out; a search of the
    /// package itself walks what it holds.
    #[test]
    fn a_package_is_found_itself_and_never_entered() {
        skwir_core::package::stand_in();
        let tmp = tempfile::tempdir().unwrap();
        for folder in ["Mail ü.app/Contents", "it's Notes.rtfd", "one"] {
            std::fs::create_dir_all(tmp.path().join(folder)).unwrap();
        }
        for file in [
            "Mail ü.app/Contents/Info.txt",
            "it's Notes.rtfd/TXT.txt",
            "one/a.txt",
        ] {
            std::fs::write(tmp.path().join(file), "x").unwrap();
        }
        let found = |root: &Path| {
            let (open, _) = open_with(root, "ext:txt,app,rtfd", Arc::default());
            let deadline = Instant::now() + Duration::from_secs(10);
            let mut left_out = 0;
            loop {
                match open.rx.recv_deadline(deadline).expect("the walk completes") {
                    ListingEvent::LeftOut(n) => left_out += n,
                    ListingEvent::Complete => break,
                    ListingEvent::Error(e) => panic!("{e}"),
                    _ => {}
                }
            }
            let mut found: Vec<PathBuf> = open
                .shared
                .results
                .lock()
                .by_id
                .values()
                .map(|p| p.strip_prefix(root).unwrap().to_path_buf())
                .collect();
            found.sort();
            (found, left_out)
        };
        assert_eq!(
            found(tmp.path()),
            (
                vec![
                    PathBuf::from("Mail ü.app"),
                    PathBuf::from("it's Notes.rtfd"),
                    PathBuf::from("one/a.txt"),
                ],
                0
            )
        );
        assert_eq!(
            found(&tmp.path().join("Mail ü.app")).0,
            [PathBuf::from("Contents/Info.txt")]
        );
    }

    /// A remote's tree is walked in its lane, on the job's own thread: it
    /// finds what the walkers' threads find of a tree on this machine,
    /// below its folders, its hidden files left out and none counted twice.
    #[test]
    fn a_remote_tree_walked_in_its_lane_finds_what_a_local_walk_finds() {
        let tmp = tempfile::tempdir().unwrap();
        for folder in ["one", "one/two", "it's three", ".hidden"] {
            std::fs::create_dir(tmp.path().join(folder)).unwrap();
        }
        for file in [
            "a.txt",
            "one/b.txt",
            "one/two/c.txt",
            "it's three/d é.txt",
            ".hidden/e.txt",
            "one/f.md",
        ] {
            std::fs::write(tmp.path().join(file), "x").unwrap();
        }
        let (local, _) = open(tmp.path());
        assert_eq!(until_complete(&local), (4, 0));
        let (remote, _) = open(tmp.path());
        // Its first walk was in the shared lane: walk again in a remote's.
        assert_eq!(until_complete(&remote), (4, 0));
        assert!(
            remote
                .shared
                .ctx
                .scheduler
                .wait_idle(Duration::from_secs(10))
        );
        *remote.shared.lane.lock() = Some(Lane::keyed(1));
        remote.refresh();
        assert_eq!(until_complete(&remote), (4, 4));
        let mut found: Vec<PathBuf> = remote
            .shared
            .results
            .lock()
            .by_id
            .values()
            .map(|p| p.to_path_buf())
            .collect();
        found.sort();
        let mut expected: Vec<PathBuf> = local
            .shared
            .results
            .lock()
            .by_id
            .values()
            .map(|p| p.to_path_buf())
            .collect();
        expected.sort();
        assert_eq!(found, expected);
    }

    #[test]
    fn remote_refresh_waits_in_its_lane_and_superseded_walk_is_cancelled() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("a.txt"), "x").unwrap();
        let (open, _) = open(tmp.path());
        assert_eq!(until_complete(&open), (1, 0));
        let release = block_remote(&open);
        open.refresh();
        open.refresh();
        local_work_completes(&open);
        assert!(matches!(open.rx.try_recv(), Ok(ListingEvent::Removed(ids)) if ids.len() == 1));
        assert!(open.rx.is_empty(), "a remote walk must wait for its lane");

        release.send(()).unwrap();
        assert_eq!(until_complete(&open), (1, 0));
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        assert!(open.rx.is_empty(), "only the current walk publishes");
    }

    #[test]
    fn remote_hydration_and_rechecks_wait_in_the_roots_lane() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("a.txt"), "x").unwrap();
        let (open, location) = open(tmp.path());
        assert_eq!(until_complete(&open), (1, 0));
        let id = *open.shared.results.lock().by_id.keys().next().unwrap();
        let release = block_remote(&open);
        open.hydrate(&[id], Priority::Visible);
        let folder = tmp.path().join("arrived");
        std::fs::create_dir(&folder).unwrap();
        let arrived = folder.join("b.txt");
        std::fs::write(&arrived, "y").unwrap();
        let searches = Searches::default();
        searches
            .0
            .lock()
            .push((location, Arc::downgrade(&open.shared)));
        searches.changed(&[Change::Restore { path: folder }]);
        local_work_completes(&open);
        assert!(open.rx.is_empty(), "remote reads must wait for their lane");

        release.send(()).unwrap();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let mut updated = false;
        let mut added = false;
        for event in open.rx.try_iter() {
            match event {
                ListingEvent::Updated(entries) => {
                    updated |= entries.iter().any(|entry| entry.id == id);
                }
                ListingEvent::Added(entries) => {
                    added |= entries
                        .iter()
                        .any(|entry| open.path_of(entry.id) == Some(arrived.clone()));
                }
                other => panic!("unexpected event: {other:?}"),
            }
        }
        assert!(updated, "hydration resumes when the lane is free");
        assert!(added, "the operation's new result is rechecked");
    }

    /// A folder of its own for a test that writes files, on the home
    /// filesystem as the user's are.
    fn home_tempdir() -> tempfile::TempDir {
        let base = std::env::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        tempfile::tempdir_in(base).unwrap()
    }

    fn count(n: &std::sync::atomic::AtomicUsize) -> usize {
        n.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// A plan elsewhere checks nothing again; one under the root checks
    /// again the results at or below the paths it says, not every result.
    #[test]
    fn a_plan_checks_again_only_the_results_it_touched() {
        const MANY: usize = 2_000;
        let tmp = home_tempdir();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(root.join("many")).unwrap();
        std::fs::create_dir_all(root.join("one")).unwrap();
        for i in 0..MANY {
            std::fs::write(root.join("many").join(format!("f{i}.txt")), "x").unwrap();
        }
        std::fs::write(root.join("one/a.txt"), "x").unwrap();
        let elsewhere = tmp.path().join("elsewhere");
        let (open, location) = open(&root);
        assert_eq!(until_complete(&open), (MANY + 1, 0));
        let searches = Searches::default();
        searches
            .0
            .lock()
            .push((location, Arc::downgrade(&open.shared)));
        let idle = || assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        for i in 0..100 {
            let path = elsewhere.join(format!("x{i}.txt"));
            searches.changed(&[Change::Trash { path }]);
        }
        idle();
        assert_eq!(
            count(&open.shared.counted.rechecks),
            0,
            "nothing under the root"
        );

        let (from, to) = (root.join("one/a.txt"), root.join("one/b.txt"));
        std::fs::rename(&from, &to).unwrap();
        searches.changed(&[Change::Rename {
            from,
            to: to.clone(),
        }]);
        idle();
        assert_eq!(count(&open.shared.counted.rechecks), 1);
        assert_eq!(
            count(&open.shared.counted.considered),
            1,
            "the file renamed"
        );
        let renamed = open.rx.try_iter().any(|event| {
            matches!(event, ListingEvent::Renamed(pairs)
                if pairs.iter().any(|(_, entry)| open.path_of(entry.id) == Some(to.clone())))
        });
        assert!(renamed, "the result follows its file");

        // A folder taken away takes its results along, those alone looked at.
        searches.changed(&[Change::Trash {
            path: root.join("many"),
        }]);
        idle();
        assert_eq!(count(&open.shared.counted.considered), 1 + MANY);
        let removed: usize = open
            .rx
            .try_iter()
            .map(|event| match event {
                ListingEvent::Removed(ids) => ids.len(),
                _ => 0,
            })
            .sum();
        assert_eq!(removed, MANY);
        assert_eq!(open.shared.results.lock().by_id.len(), 1);
        assert_eq!(open.shared.results.lock().by_path.len(), 1);
    }

    /// A store that looks for files beside a file has the folder's names,
    /// read once for its groups; when none looks, the folder is not read
    /// again.
    #[test]
    fn a_folders_names_are_read_once_and_only_when_a_store_asks() {
        use skwir_core::entry::{Provenance, Value, keys};
        use skwir_core::metadata::{Listed, MetadataProvider};
        /// Tags every `*.tagged` file; asks for each file's sidecar when
        /// `asks`, as an XMP store does.
        struct Sidecars {
            asks: bool,
        }
        impl MetadataProvider for Sidecars {
            fn id(&self) -> &'static str {
                "sidecars"
            }
            fn fill(&self, _: &Path, entries: &mut [Entry]) {
                for e in entries {
                    if e.name_str().ends_with(".tagged") {
                        let tags = Value::List(vec![Value::Text("Work".into())]);
                        e.metadata.set(keys::TAGS, tags, Provenance::User);
                    }
                }
            }
            fn fill_listed(&self, dir: &Path, listed: &Listed<'_>, entries: &mut [Entry]) {
                if self.asks {
                    for e in entries.iter() {
                        let mut sidecar = e.name.clone();
                        sidecar.push(".xmp");
                        listed(&sidecar);
                    }
                }
                self.fill(dir, entries);
            }
        }
        let tmp = home_tempdir();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(root.join("big")).unwrap();
        for i in 0..300 {
            let ext = if i % 10 == 0 { "tagged" } else { "plain" };
            std::fs::write(root.join("big").join(format!("f{i}.{ext}")), "x").unwrap();
        }
        for i in 0..20 {
            let small = root.join(format!("small{i}"));
            std::fs::create_dir(&small).unwrap();
            std::fs::write(small.join("a.tagged"), "x").unwrap();
            std::fs::write(small.join("b.plain"), "x").unwrap();
        }
        for asks in [false, true] {
            let metadata = Arc::new(skwir_core::metadata::MetadataProviders::default());
            metadata.register("sidecars", Arc::new(Sidecars { asks }));
            let (open, _) = open_with(&root, "tag:work", metadata);
            assert_eq!(until_complete(&open).0, 30 + 20);
            let read = count(&open.shared.counted.names_read);
            if asks {
                // The root (its folders are candidates too), `big` and the
                // small ones: each once, though the walk's threads decide
                // groups of one folder at once.
                assert_eq!(read, 22, "folders read");
            } else {
                assert_eq!(read, 0, "no store asked");
            }
        }
    }

    /// A folder's names stay while its groups keep coming, others decided
    /// meanwhile, and go once unused a moment; past the bound, the least
    /// recently used go first, never the one just used.
    #[test]
    fn a_folders_names_stay_while_its_groups_come() {
        let set = |n: usize| -> Arc<HashSet<OsString>> {
            Arc::new((0..n).map(|i| OsString::from(format!("f{i}"))).collect())
        };
        // A folder read: its slot made and filled, as `names_of` does.
        let keep = |named: &mut Named, dir: &Path, n: usize, at: Instant| {
            let slot = named.slot(dir, at);
            assert!(slot.set(set(n)).is_ok(), "a slot of its own");
            named.read(dir, &slot, n, at);
        };
        // A folder used again: whether its names were kept.
        let used = |named: &mut Named, dir: &Path, at: Instant| {
            let kept = named
                .folders
                .get(dir)
                .is_some_and(|kept| kept.slot.get().is_some());
            named.slot(dir, at);
            kept
        };
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut named = Named::default();
        let big = Path::new("/synthetic/big");
        keep(&mut named, big, 1_000, t0);
        for i in 0..100 {
            let small = format!("/synthetic/small{i}");
            keep(&mut named, Path::new(&small), 3, ms(i));
            assert!(used(&mut named, big, ms(i)), "kept while its groups come");
        }
        assert!(used(&mut named, big, ms(400)));
        let late = Path::new("/synthetic/late");
        keep(&mut named, late, 1, ms(700));
        let mut kept: Vec<&Path> = named.folders.keys().map(PathBuf::as_path).collect();
        kept.sort();
        assert_eq!(kept, [big, late], "the others unused a moment");
        keep(&mut named, Path::new("/synthetic/later"), 1, ms(1_000));
        assert!(!named.folders.contains_key(big), "unused since 400 ms");
        assert_eq!(named.count, 2);

        // Asked again while it is read, a folder is read once.
        let mut named = Named::default();
        let (first, again) = (named.slot(big, t0), named.slot(big, t0));
        assert!(Arc::ptr_eq(&first, &again), "one read for both");

        let mut named = Named::default();
        keep(&mut named, Path::new("/a"), Named::AT_MOST / 2, t0);
        keep(&mut named, Path::new("/b"), Named::AT_MOST / 2, t0);
        keep(&mut named, Path::new("/c"), 10, t0);
        let mut kept: Vec<&Path> = named.folders.keys().map(PathBuf::as_path).collect();
        kept.sort();
        assert_eq!(kept, [Path::new("/b"), Path::new("/c")], "the oldest first");
        keep(&mut named, Path::new("/huge"), Named::AT_MOST + 1, t0);
        let kept: Vec<&Path> = named.folders.keys().map(PathBuf::as_path).collect();
        assert_eq!(kept, [Path::new("/huge")], "the one just used stays");
        assert_eq!(named.count, Named::AT_MOST + 1);
    }

    /// A search that finds nothing says what it looked for, not where:
    /// the folder is its pill.
    #[test]
    fn a_search_that_finds_nothing_says_what_it_looked_for() {
        let provider = QueryProvider::new(CancelToken::new(), Searches::default(), Weak::new());
        let location = crate::location_for("it's a draft", Some(Path::new("/x/a folder")));
        let empty = provider.empty_state(&location).unwrap();
        assert_eq!(empty.title.english(), "Nothing found");
        let detail = empty.detail.english();
        assert!(
            detail.starts_with("No file matches “it's a draft” here."),
            "{detail}"
        );
        assert_eq!(provider.icon(&location), Some("search"));
    }

    /// A search for words says its hits note where they matched (ADR-178):
    /// the window's Matched detail applies there alone.
    #[test]
    fn a_search_for_words_says_its_hits_note_where_they_matched() {
        use skwir_core::location::LocationProvider;
        let provider = QueryProvider::new(CancelToken::new(), Searches::default(), Weak::new());
        let trail = |words: &str| {
            let location = crate::location_for(words, Some(Path::new("/x/a folder")));
            provider
                .trail(&location)
                .unwrap_or_else(|| {
                    panic!(
                        "{location:?}: {:?}",
                        crate::lang::parse(&location.rest).err()
                    )
                })
                .matches
        };
        assert!(trail("content:\"gravel road\""));
        assert!(trail("kind:document content:/b.rd.aux/"));
        assert!(trail("-content:draft content:gravel"));
        // Words left out are found nowhere.
        assert!(!trail("-content:draft"));
        assert!(!trail("kind:document -(content:draft content:old)"));
        assert!(!trail("draft notes"));
        assert!(!trail("kind:document"));
    }

    /// A search whose text does not read keeps the pane's lens (ADR-107):
    /// it says what is wrong where it is shown, and the next location the
    /// pane shows is filtered as before.
    #[test]
    fn a_search_that_does_not_read_keeps_the_pane_s_lens() {
        use skwir_core::workspace::Bring;
        let provider = QueryProvider::new(CancelToken::new(), Searches::default(), Weak::new());
        let lens = crate::lens::lens_of("kind:image").expect("a lens");
        let broken = Location::new(SCHEME, "kind:imagedunes in:/x");
        assert!(
            crate::lang::parse(&broken.rest).is_err(),
            "it does not read"
        );
        for bring in [Bring::Added, Bring::Nothing] {
            let (shown, held) = provider
                .lensed(&broken, Some(&lens), bring)
                .expect("a search answers");
            assert_eq!(shown, broken, "shown as it is written ({bring:?})");
            assert_eq!(
                held.map(|held| held.words.to_string()),
                Some("kind:image".to_owned()),
                "the pane's lens kept ({bring:?})"
            );
        }
    }

    /// A search whose period moves on (`today` at midnight) lists again
    /// then, by itself; one whose walk ended first does not.
    #[test]
    fn a_search_lists_again_when_its_period_moves_on() {
        let tmp = tempfile::tempdir().unwrap();
        for name in ["a.txt", "b.txt", "c.png"] {
            std::fs::write(tmp.path().join(name), "x").unwrap();
        }
        let (open, location) = open(tmp.path());
        assert_eq!(until_complete(&open), (2, 0));
        let soon = SystemTime::now() + Duration::from_millis(50);
        let walk = open.shared.walk.lock().clone();
        Shared::roll_over_at(&open.shared, &location, soon, walk);
        assert_eq!(until_complete(&open), (2, 2), "removed, then found again");

        // A refresh ends the walk the rollover belonged to: it never fires.
        // Due ahead still, whatever the first wait took: one already due
        // would list again before the refresh began.
        let later = SystemTime::now() + Duration::from_millis(150);
        let walk = open.shared.walk.lock().clone();
        Shared::roll_over_at(&open.shared, &location, later, walk);
        open.refresh();
        assert_eq!(until_complete(&open), (2, 2));
        let quiet = open.rx.recv_timeout(Duration::from_millis(400));
        assert!(quiet.is_err(), "nothing after: {quiet:?}");
    }

    /// Holds the first fill it is asked for, once it said so, until let
    /// go: a read held between its stat and what it tells. Tags what ends
    /// in `.tagged` as `Work`, as a store would.
    struct Held(
        Mutex<
            Option<(
                crossbeam_channel::Sender<()>,
                crossbeam_channel::Receiver<()>,
            )>,
        >,
    );

    impl skwir_core::metadata::MetadataProvider for Held {
        fn id(&self) -> &'static str {
            "held"
        }
        fn fill(&self, _: &Path, entries: &mut [Entry]) {
            use skwir_core::entry::{Provenance, Value, keys};
            let held = self.0.lock().take();
            if let Some((reached, release)) = held {
                reached.send(()).unwrap();
                // Let go, or the test ended.
                let _ = release.recv();
            }
            for e in entries {
                if e.name_str().ends_with(".tagged") {
                    let tags = Value::List(vec![Value::Text("Work".into())]);
                    e.metadata.set(keys::TAGS, tags, Provenance::User);
                }
            }
        }
    }

    /// Holds the first fill of the file named `name` it is asked for, once
    /// it said so, until let go: a recheck's read of it held between its
    /// stat and what it tells, the rest read at once.
    struct HeldAt {
        name: String,
        gate: Mutex<
            Option<(
                crossbeam_channel::Sender<()>,
                crossbeam_channel::Receiver<()>,
            )>,
        >,
    }

    impl skwir_core::metadata::MetadataProvider for HeldAt {
        fn id(&self) -> &'static str {
            "held at"
        }
        fn fill(&self, _: &Path, entries: &mut [Entry]) {
            if !entries.iter().any(|e| e.name_str() == self.name) {
                return;
            }
            let held = self.gate.lock().take();
            if let Some((reached, release)) = held {
                reached.send(()).unwrap();
                // Let go, or the test ended.
                let _ = release.recv();
            }
        }
    }

    /// Providers whose first fill of the file named `name` is held
    /// (`HeldAt`): said held on the receiver, let go by the sender.
    fn held_at(
        name: &str,
    ) -> (
        Arc<skwir_core::metadata::MetadataProviders>,
        crossbeam_channel::Receiver<()>,
        crossbeam_channel::Sender<()>,
    ) {
        let (reached, held_there) = crossbeam_channel::bounded(1);
        let (release, waits) = crossbeam_channel::bounded(1);
        let metadata = Arc::new(skwir_core::metadata::MetadataProviders::default());
        let held = HeldAt {
            name: name.to_owned(),
            gate: Mutex::new(Some((reached, waits))),
        };
        metadata.register("held", Arc::new(held));
        (metadata, held_there, release)
    }

    /// Providers whose first fill is held (`Held`): said held on the
    /// first receiver, let go by the sender.
    fn held() -> (
        Arc<skwir_core::metadata::MetadataProviders>,
        crossbeam_channel::Receiver<()>,
        crossbeam_channel::Sender<()>,
    ) {
        let (reached, held_there) = crossbeam_channel::bounded(1);
        let (release, waits) = crossbeam_channel::bounded(1);
        let metadata = Arc::new(skwir_core::metadata::MetadataProviders::default());
        metadata.register("held", Arc::new(Held(Mutex::new(Some((reached, waits))))));
        (metadata, held_there, release)
    }

    /// Providers that tag `work` each file whose name ends `.tagged`.
    fn tagged_work() -> Arc<skwir_core::metadata::MetadataProviders> {
        struct Tagged;
        impl skwir_core::metadata::MetadataProvider for Tagged {
            fn id(&self) -> &'static str {
                "tagged"
            }
            fn fill(&self, _: &Path, entries: &mut [Entry]) {
                for entry in entries {
                    if entry.name_str().ends_with(".tagged") {
                        entry.metadata.set(
                            skwir_core::entry::keys::TAGS,
                            skwir_core::Value::List(vec![skwir_core::Value::Text("work".into())]),
                            skwir_core::entry::Provenance::User,
                        );
                    }
                }
            }
        }
        let metadata = Arc::new(skwir_core::metadata::MetadataProviders::default());
        metadata.register("tagged", Arc::new(Tagged));
        metadata
    }

    /// Take events until one `wanted` comes, by a deadline.
    fn wait_for(open: &QueryLocation, wanted: impl Fn(&ListingEvent) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let event = open.rx.recv_deadline(deadline).expect("the event comes");
            if wanted(&event) {
                return;
            }
        }
    }

    /// The result at `path`.
    fn result_at(open: &QueryLocation, path: &Path) -> EntryId {
        open.shared
            .results
            .lock()
            .by_path
            .get(path)
            .expect("a result")
            .as_slice()[0]
    }

    fn size(e: &Entry) -> Option<u64> {
        match e.metadata.value(skwir_core::entry::keys::SIZE) {
            Some(skwir_core::entry::Value::UInt(n)) => Some(*n),
            _ => None,
        }
    }

    /// The searches a plan's changes are told to, this one among them.
    fn followed(open: &QueryLocation, location: Location) -> Searches {
        let searches = Searches::default();
        searches
            .0
            .lock()
            .push((location, Arc::downgrade(&open.shared)));
        searches
    }

    /// A result told again by a stat alone keeps what the providers filled,
    /// as its row does; one taken out and told anew does not.
    #[test]
    fn a_result_told_again_by_a_stat_alone_stays_filled() {
        let mut results = Results::default();
        let id = EntryId::at_path(skwir_core::entry::FileId::new(9, 1), Path::new("/x/it's é"));
        let path = PathBuf::from("/x/it's é");
        results.insert(id, path.clone(), true);
        results.insert(id, path.clone(), false);
        assert!(results.filled.contains(&id), "kept");
        results.remove(id);
        results.insert(id, path, false);
        assert!(!results.filled.contains(&id), "told anew");
    }

    /// A hydration that read a file gone, held while a plan renamed it and
    /// its undo named it back (the same file, the same name: the same
    /// result), tells it gone after both: the later read stands, and the
    /// result stays where it is.
    #[test]
    fn a_file_renamed_and_named_back_as_a_hydration_reads_it_stays() {
        let tmp = home_tempdir();
        let root = tmp.path().join("root d'été");
        std::fs::create_dir_all(&root).unwrap();
        let (a, b) = (root.join("it's a é.txt"), root.join("it's b é.txt"));
        let other = root.join("held one ü.txt");
        std::fs::write(&a, "x").unwrap();
        std::fs::write(&other, "x").unwrap();
        let (metadata, held_there, release) = held();
        let (open, location) = open_with(&root, "ext:txt", metadata);
        assert_eq!(until_complete(&open), (2, 0));
        let (id, other_id) = (result_at(&open, &a), result_at(&open, &other));
        let searches = followed(&open, location);

        // Renamed: the hydration reads it gone, and is held before it says so.
        std::fs::rename(&a, &b).unwrap();
        open.hydrate(&[id, other_id], Priority::Visible);
        held_there.recv_timeout(Duration::from_secs(10)).unwrap();
        searches.changed(&[Change::Rename {
            from: a.clone(),
            to: b.clone(),
        }]);
        wait_for(
            &open,
            |event| matches!(event, ListingEvent::Renamed(pairs) if pairs.iter().any(|(old, _)| *old == id)),
        );
        // Undone: the same file under its name again.
        std::fs::rename(&b, &a).unwrap();
        searches.changed(&[Change::Rename {
            from: b.clone(),
            to: a.clone(),
        }]);
        wait_for(
            &open,
            |event| matches!(event, ListingEvent::Renamed(pairs) if pairs.iter().any(|(_, e)| e.id == id)),
        );
        release.send(()).unwrap();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let late: Vec<ListingEvent> = open.rx.try_iter().collect();
        assert!(
            !late
                .iter()
                .any(|event| matches!(event, ListingEvent::Removed(ids) if ids.contains(&id))),
            "the older read left out: {late:?}"
        );
        assert_eq!(open.path_of(id), Some(a), "a result still");
        assert!(
            late.iter().any(|event| matches!(event,
                ListingEvent::Updated(entries) if entries.iter().any(|e| e.id == other_id))),
            "what it read of the other told: {late:?}"
        );
        assert!(open.shared.results.lock().replaced.is_empty(), "let go of");
    }

    /// A hydration held while a plan set a field of its file (and the file
    /// was written meanwhile) tells nothing over what the recheck read
    /// after it: its row is the file as it is, read whole.
    #[test]
    fn a_hydration_held_while_a_plan_changes_its_file_tells_nothing_older() {
        let tmp = home_tempdir();
        let root = tmp.path().join("root d'été");
        std::fs::create_dir_all(&root).unwrap();
        let a = root.join("l'été ü.txt");
        std::fs::write(&a, "x").unwrap();
        let (metadata, held_there, release) = held();
        let (open, location) = open_with(&root, "ext:txt", metadata);
        assert_eq!(until_complete(&open), (1, 0));
        let id = result_at(&open, &a);
        let searches = followed(&open, location);

        open.hydrate(&[id], Priority::Visible);
        held_there.recv_timeout(Duration::from_secs(10)).unwrap();
        std::fs::write(&a, "longer").unwrap();
        searches.changed(&[Change::Metadata {
            path: a.clone(),
            field: skwir_core::entry::keys::TAGS.into(),
            words: None,
        }]);
        wait_for(&open, |event| {
            matches!(event, ListingEvent::Added(entries)
                if entries.iter().any(|e| e.id == id && size(e) == Some(6) && e.metadata.is_filled()))
        });
        release.send(()).unwrap();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let late: Vec<ListingEvent> = open.rx.try_iter().collect();
        assert!(
            !late.iter().any(|event| matches!(event,
                ListingEvent::Updated(entries) | ListingEvent::Added(entries)
                    if entries.iter().any(|e| e.id == id && size(e) == Some(1)))),
            "nothing read before the plan told after it: {late:?}"
        );
    }

    /// Every event until one `until` takes, by a deadline, applied to
    /// `listing` as a window would.
    fn apply_until(
        open: &QueryLocation,
        listing: &mut skwir_core::location::Listing,
        until: impl Fn(&ListingEvent) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let event = open.rx.recv_deadline(deadline).expect("the event comes");
            let done = until(&event);
            listing.apply(event);
            if done {
                return;
            }
        }
    }

    /// A search shown again (ADR-166) is searched again in place: what
    /// it found stands meanwhile, what another program made since is
    /// found, and what it took away goes, nothing else taken out.
    #[test]
    fn a_search_shown_again_is_found_again_in_place() {
        let tmp = home_tempdir();
        let root = tmp.path().join("root d'été");
        std::fs::create_dir_all(root.join("sub ü")).unwrap();
        let kept = root.join("sub ü").join("kept 'a'.txt");
        let gone = root.join("gone é.txt");
        std::fs::write(&kept, "x").unwrap();
        std::fs::write(&gone, "x").unwrap();
        let (open, _) = open_with(&root, "ext:txt", Arc::default());
        let mut listing = skwir_core::location::Listing::default();
        apply_until(&open, &mut listing, |e| matches!(e, ListingEvent::Complete));
        let (kept_id, gone_id) = (result_at(&open, &kept), result_at(&open, &gone));

        std::fs::remove_file(&gone).unwrap();
        let new = root.join("sub ü").join("new  ü.txt");
        std::fs::write(&new, "x").unwrap();
        open.shown_again();
        let mut removed = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let event = open.rx.recv_deadline(deadline).expect("the event comes");
            if let ListingEvent::Removed(ids) = &event {
                removed.extend(ids.iter().copied());
            }
            let done = matches!(event, ListingEvent::Complete);
            listing.apply(event);
            if done {
                break;
            }
        }
        assert_eq!(removed, vec![gone_id], "only what is gone is taken out");
        assert!(listing.get(kept_id).is_some(), "what stands is kept");
        assert!(
            listing.get(result_at(&open, &new)).is_some(),
            "what is new is found"
        );
        assert_eq!(listing.len(), 2);

        // Shown again while its run goes on: the run goes on, alone.
        open.shown_again();
        open.shown_again();
        apply_until(&open, &mut listing, |e| matches!(e, ListingEvent::Complete));
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let late: Vec<ListingEvent> = open.rx.try_iter().collect();
        assert!(
            !late
                .iter()
                .any(|e| matches!(e, ListingEvent::Complete | ListingEvent::Removed(_))),
            "one run: {late:?}"
        );
        assert_eq!(listing.len(), 2);
    }

    /// A hydration held across a refresh tells nothing of what it read,
    /// and the row it was asked for is read again once the walk after
    /// finds it: the window may apply the row taken out and found again in
    /// one sync, and then never asks for it again (`pending_hydrate`).
    #[test]
    fn a_row_asked_for_across_a_refresh_is_read_again_as_it_is_now() {
        let tmp = home_tempdir();
        let root = tmp.path().join("root d'été");
        std::fs::create_dir_all(&root).unwrap();
        let a = root.join("l'été ü.txt");
        std::fs::write(&a, "x").unwrap();
        let (metadata, held_there, release) = held();
        let (open, _) = open_with(&root, "ext:txt", metadata);
        let mut listing = skwir_core::location::Listing::default();
        apply_until(&open, &mut listing, |e| matches!(e, ListingEvent::Complete));
        let id = result_at(&open, &a);

        open.hydrate(&[id], Priority::Visible);
        held_there.recv_timeout(Duration::from_secs(10)).unwrap();
        std::fs::write(&a, "longer").unwrap();
        open.refresh();
        // Taken out and found again, applied together.
        apply_until(&open, &mut listing, |e| matches!(e, ListingEvent::Complete));
        release.send(()).unwrap();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let late: Vec<ListingEvent> = open.rx.try_iter().collect();
        assert!(
            !late.iter().any(|event| matches!(event,
                ListingEvent::Updated(entries) if entries.iter().any(|e| size(e) == Some(1)))),
            "nothing the old walk's hydration read: {late:?}"
        );
        for event in late {
            listing.apply(event);
        }
        let row = listing.get(id).expect("found again");
        assert!(row.metadata.is_filled(), "read again");
        assert_eq!(size(row), Some(6), "as it is now");
    }

    /// Results from many folders, one each, are told read a slice at a
    /// time, not an event a folder.
    #[test]
    fn a_hydration_tells_results_of_many_folders_in_slices() {
        const FOLDERS: usize = 300;
        let tmp = home_tempdir();
        let root = tmp.path().join("root d'été");
        for i in 0..FOLDERS {
            let folder = root.join(format!("folder {i} ü"));
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("it's.txt"), "x").unwrap();
        }
        let (open, _) = open(&root);
        assert_eq!(until_complete(&open), (FOLDERS, 0));
        let ids: Vec<EntryId> = open.shared.results.lock().by_id.keys().copied().collect();
        open.hydrate(&ids, Priority::Normal);
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let told: Vec<usize> = open
            .rx
            .try_iter()
            .filter_map(|event| match event {
                ListingEvent::Updated(entries) => Some(entries.len()),
                _ => None,
            })
            .collect();
        assert_eq!(told, [SENT_EVERY, FOLDERS - SENT_EVERY]);
    }

    /// Where a hit's words matched (ADR-178) is told with its row, and
    /// again with the row read again, which evaluates nothing.
    #[test]
    fn where_a_hit_matched_stays_told_as_its_row_is_read_again() {
        use skwir_core::fields::{FieldProvider, Matched, Part};
        /// A file's lines as its pages.
        struct Paged;
        impl FieldProvider for Paged {
            fn id(&self) -> &'static str {
                "paged"
            }
            fn keys(&self) -> &'static [&'static str] {
                &[skwir_core::entry::keys::TEXT]
            }
            fn accepts(&self, _: &str, name: &OsStr) -> bool {
                name.to_string_lossy().ends_with(".pages")
            }
            fn parts(&self, _: &OsStr) -> Option<Part> {
                Some(Part::Page)
            }
            fn read(
                &self,
                _: &str,
                path: &Path,
                _: &CancelToken,
            ) -> anyhow::Result<Option<skwir_core::Value>> {
                Ok(skwir_core::fields::text_of(
                    std::fs::read_to_string(path)?.lines(),
                ))
            }
        }
        let tmp = home_tempdir();
        let root = tmp.path().join("root d'été");
        std::fs::create_dir_all(&root).unwrap();
        let paged = root.join("it's “draft”.pages");
        std::fs::write(&paged, "cover\nmud\ngravel road\n").unwrap();
        let fields = Arc::new(skwir_core::fields::Fields::default());
        fields.register("documents", Arc::new(Paged));
        let (open, _) = open_reading(
            &root,
            "content:gravel",
            Arc::default(),
            Arc::default(),
            fields,
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut added = Vec::new();
        loop {
            match open.rx.recv_deadline(deadline).expect("the walk completes") {
                ListingEvent::Added(batch) => added.extend(batch),
                ListingEvent::Complete => break,
                _ => {}
            }
        }
        let page = Some(Matched {
            part: 3,
            parts: 1,
            kind: Part::Page,
            name: None,
        });
        let [hit] = added.as_slice() else {
            panic!("one hit: {added:?}");
        };
        assert_eq!(Matched::of(&hit.metadata), page);
        open.hydrate(&[hit.id], Priority::Normal);
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let updated: Vec<Entry> = open
            .rx
            .try_iter()
            .filter_map(|event| match event {
                ListingEvent::Updated(entries) => Some(entries),
                _ => None,
            })
            .flatten()
            .collect();
        assert!(!updated.is_empty(), "read again");
        for entry in &updated {
            assert_eq!(Matched::of(&entry.metadata), page, "{entry:?}");
        }
    }

    /// Found by its own tags, an archive's row then says the page that has
    /// them (ADR-186): only the archives found are read, and a row read
    /// again, or a file tagged since, says it still.
    #[test]
    fn a_hit_by_its_tags_says_the_page_that_has_them() {
        use skwir_core::fields::{FieldProvider, Matched, Part, TaggedPart};
        /// The pages of `it's à.tagged.cbz`: the lines of the file, each a
        /// page's tags; and how many files were read.
        struct Lines(AtomicUsize);
        impl FieldProvider for Lines {
            fn id(&self) -> &'static str {
                "lines"
            }
            fn keys(&self) -> &'static [&'static str] {
                &[skwir_core::entry::keys::PART_TAGS]
            }
            fn accepts(&self, _: &str, name: &OsStr) -> bool {
                name.to_string_lossy().contains(".cbz")
            }
            fn parts(&self, _: &OsStr) -> Option<Part> {
                Some(Part::Page)
            }
            fn read(
                &self,
                _: &str,
                path: &Path,
                _: &CancelToken,
            ) -> anyhow::Result<Option<skwir_core::Value>> {
                self.0.fetch_add(1, Ordering::Relaxed);
                let pages: Vec<_> = (1..)
                    .zip(std::fs::read_to_string(path)?.lines())
                    .map(|(part, line)| TaggedPart {
                        part,
                        name: "".into(),
                        tags: line.split_whitespace().map(Arc::from).collect(),
                    })
                    .collect();
                Ok(TaggedPart::value(&pages, false))
            }
        }
        let tmp = home_tempdir();
        let root = tmp.path().join("root d'été");
        std::fs::create_dir_all(&root).unwrap();
        for (name, pages) in [
            ("it's à.cbz.tagged", "\nwork\nwork late\n"),
            ("none.cbz.tagged", "\nlate\n"),
            ("text.tagged", "work\n"),
            ("untagged.cbz", "work\n"),
        ] {
            std::fs::write(root.join(name), pages).unwrap();
        }
        let lines = Arc::new(Lines(AtomicUsize::new(0)));
        let fields = Arc::new(skwir_core::fields::Fields::default());
        fields.register("comics", Arc::clone(&lines) as _);
        let (open, location) = open_reading(
            &root,
            "tag:work",
            tagged_work(),
            Arc::default(),
            Arc::clone(&fields),
        );
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let mut listing = skwir_core::location::Listing::default();
        let pump = |listing: &mut skwir_core::location::Listing| {
            for event in open.rx.try_iter() {
                listing.apply(event);
            }
        };
        pump(&mut listing);
        let page = |listing: &skwir_core::location::Listing, name: &str| {
            let hit = listing
                .iter()
                .find(|entry| entry.name_str() == name)
                .expect("a hit");
            Matched::of(&hit.metadata).map(|m| (m.part, m.parts))
        };
        assert_eq!(listing.len(), 3);
        assert!(listing.says_matches());
        assert_eq!(page(&listing, "it's à.cbz.tagged"), Some((2, 2)));
        assert_eq!(page(&listing, "none.cbz.tagged"), None, "no page has it");
        assert_eq!(page(&listing, "text.tagged"), None);
        assert_eq!(lines.0.load(Ordering::Relaxed), 2, "only the hits read");

        // Its row read again keeps it, nothing read of the archive.
        let comic = root.join("it's à.cbz.tagged");
        let searches = followed(&open, location);
        open.hydrate(&[result_at(&open, &comic)], Priority::Normal);
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        pump(&mut listing);
        assert_eq!(page(&listing, "it's à.cbz.tagged"), Some((2, 2)));
        assert_eq!(lines.0.load(Ordering::Relaxed), 2);

        // Renamed, its row says it at once, nothing read of the archive
        // for it.
        let renamed = root.join("it's b.cbz.tagged");
        std::fs::rename(&comic, &renamed).unwrap();
        searches.changed(&[Change::Rename {
            from: comic,
            to: renamed.clone(),
        }]);
        let rechecked = || {
            open.shared
                .counted
                .rechecked
                .1
                .recv_timeout(Duration::from_secs(10))
                .expect("the recheck ends");
            assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        };
        rechecked();
        for event in open.rx.try_iter() {
            if let ListingEvent::Renamed(renamed) = &event {
                assert!(renamed.iter().all(|(_, entry)| {
                    Matched::of(&entry.metadata).is_some_and(|m| (m.part, m.parts) == (2, 2))
                }));
            }
            listing.apply(event);
        }
        assert_eq!(page(&listing, "it's b.cbz.tagged"), Some((2, 2)));
        let comic = renamed;

        // Its pages tagged otherwise by a plan, then none of them: read
        // again with the file.
        for (pages, said) in [
            ("late\n\nlate\nlate work\n", Some((4, 1))),
            ("late\n", None),
        ] {
            std::fs::write(&comic, pages).unwrap();
            searches.changed(&[Change::Metadata {
                path: comic.clone(),
                field: skwir_core::entry::keys::TAGS.into(),
                words: None,
            }]);
            rechecked();
            pump(&mut listing);
            assert_eq!(page(&listing, "it's b.cbz.tagged"), said);
        }

        // Found again once nothing reads its pages any more, it says no
        // page: what they said before is not known to hold.
        std::fs::write(&comic, "work\n").unwrap();
        open.shown_again();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        pump(&mut listing);
        assert_eq!(page(&listing, "it's b.cbz.tagged"), Some((1, 1)));
        fields.unregister_owner("comics");
        open.shown_again();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        pump(&mut listing);
        assert_eq!(page(&listing, "it's b.cbz.tagged"), None);
    }

    /// Nothing says a place in a file where no archive found has a page
    /// with the tags: the window shows no column for it.
    #[test]
    fn a_search_by_tags_with_no_archive_says_no_place() {
        let tmp = home_tempdir();
        let root = tmp.path().join("root d'été");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.tagged"), "x").unwrap();
        let (open, _) = open_with(&root, "tag:work", tagged_work());
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let mut listing = skwir_core::location::Listing::default();
        for event in open.rx.try_iter() {
            listing.apply(event);
        }
        assert_eq!(listing.len(), 1);
        assert!(!listing.says_matches());
    }

    /// A recheck that cannot resolve the search's folder learns nothing:
    /// the walk's match it holds meanwhile is shown, not left out behind
    /// what no read followed.
    #[cfg(unix)]
    #[test]
    fn a_recheck_that_cannot_read_leaves_out_nothing() {
        use std::os::unix::fs::PermissionsExt;

        /// The folder made reachable again, so the fixture can be removed.
        struct Opened(PathBuf);
        impl Drop for Opened {
            fn drop(&mut self) {
                let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o700));
            }
        }

        let tmp = home_tempdir();
        let outer = tmp.path().join("outer d'été");
        let root = outer.join("root ü");
        std::fs::create_dir_all(&root).unwrap();
        let a = root.join("it's à.tagged");
        std::fs::write(&a, "x").unwrap();
        let (metadata, held_there, release) = held();
        let (open, location) = open_with(&root, "tag:work", metadata);
        // Stat-ed by the walk, held as its tags are read.
        held_there.recv_timeout(Duration::from_secs(10)).unwrap();
        let shut = Opened(outer.clone());
        std::fs::set_permissions(&shut.0, std::fs::Permissions::from_mode(0o000)).unwrap();
        if skwir_core::os_path::canonical(&root).is_ok() {
            // Resolved all the same (as root): the case cannot be made.
            drop(release);
            return;
        }
        let searches = followed(&open, location);
        searches.changed(&[Change::Metadata {
            path: a.clone(),
            field: skwir_core::entry::keys::TAGS.into(),
            words: None,
        }]);
        open.shared
            .counted
            .rechecked
            .1
            .recv_timeout(Duration::from_secs(10))
            .expect("the recheck ends");
        drop(shut);
        release.send(()).unwrap();
        assert_eq!(until_complete(&open), (1, 0), "the match shown");
        assert_eq!(open.path_of(result_at(&open, &a)), Some(a));
    }

    /// A filled answer left out behind a newer stat alone is read again:
    /// the row is filled, as the file is now.
    #[test]
    fn a_filled_answer_left_out_behind_a_stat_alone_is_read_again() {
        let tmp = home_tempdir();
        let root = tmp.path().join("root d'été");
        std::fs::create_dir_all(&root).unwrap();
        let a = root.join("l'été ü.txt");
        std::fs::write(&a, "x").unwrap();
        let (metadata, held_there, release) = held();
        let (open, location) = open_with(&root, "ext:txt", metadata);
        assert_eq!(until_complete(&open), (1, 0));
        let id = result_at(&open, &a);
        let searches = followed(&open, location);

        open.hydrate(&[id], Priority::Visible);
        held_there.recv_timeout(Duration::from_secs(10)).unwrap();
        std::fs::write(&a, "longer").unwrap();
        // Made there: checked again by a stat alone.
        searches.changed(&[Change::Create {
            path: a.clone(),
            directory: false,
            words: None,
        }]);
        wait_for(&open, |event| {
            matches!(event, ListingEvent::Added(entries)
                if entries.iter().any(|e| e.id == id && size(e) == Some(6) && !e.metadata.is_filled()))
        });
        release.send(()).unwrap();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let late: Vec<Entry> = open
            .rx
            .try_iter()
            .flat_map(|event| match event {
                ListingEvent::Updated(entries) => entries,
                _ => Vec::new(),
            })
            .filter(|e| e.id == id)
            .collect();
        assert_eq!(late.len(), 1, "read again, once: {late:?}");
        assert!(late[0].metadata.is_filled() && size(&late[0]) == Some(6));
    }

    /// A match the walk holds (its tags read last) while a plan renames its
    /// file is not shown where it was: the recheck found it where it went.
    #[test]
    fn a_match_held_by_the_walk_as_its_file_is_renamed_is_shown_where_it_went() {
        let tmp = home_tempdir();
        let root = tmp.path().join("root d'été");
        std::fs::create_dir_all(&root).unwrap();
        let (a, b) = (root.join("it's à.tagged"), root.join("it's b à.tagged"));
        std::fs::write(&a, "x").unwrap();
        let (metadata, held_there, release) = held();
        let (open, location) = open_with(&root, "tag:work", metadata);
        // Stat-ed by the walk, held as its tags are read.
        held_there.recv_timeout(Duration::from_secs(10)).unwrap();
        let searches = followed(&open, location);
        std::fs::rename(&a, &b).unwrap();
        searches.changed(&[Change::Rename {
            from: a.clone(),
            to: b.clone(),
        }]);
        wait_for(&open, |event| {
            matches!(event, ListingEvent::Added(entries)
                if entries.iter().any(|e| e.name_str() == "it's b à.tagged"))
        });
        release.send(()).unwrap();
        let (added, removed) = until_complete(&open);
        assert_eq!((added, removed), (0, 0), "nothing where it was");
        let results = open.shared.results.lock();
        let found: Vec<&Path> = results.by_id.values().map(|p| &**p).collect();
        assert_eq!(found, [b.as_path()]);
    }

    /// A row a plan renamed, drawn for the first time while the recheck
    /// reads the file where it went (its tags read last, held), is asked
    /// for then: not read where the file was and taken out, it is renamed
    /// by the recheck, so it keeps its place and its selection.
    #[test]
    fn a_row_asked_for_as_a_recheck_reads_its_rename_follows_it() {
        let tmp = home_tempdir();
        let root = tmp.path().join("root d'été");
        std::fs::create_dir_all(&root).unwrap();
        let (a, b) = (root.join("it's à.tagged"), root.join("it's b à.tagged"));
        std::fs::write(&a, "x").unwrap();
        // Tags what ends in `.tagged`, holding nothing until armed.
        let held = Arc::new(Held(Mutex::new(None)));
        let metadata = Arc::new(skwir_core::metadata::MetadataProviders::default());
        metadata.register("held", Arc::clone(&held) as _);
        let (open, location) = open_with(&root, "tag:work", metadata);
        assert_eq!(until_complete(&open), (1, 0));
        let id = result_at(&open, &a);
        let searches = followed(&open, location);

        let (reached, held_there) = crossbeam_channel::bounded(1);
        let (release, waits) = crossbeam_channel::bounded(1);
        *held.0.lock() = Some((reached, waits));
        std::fs::rename(&a, &b).unwrap();
        searches.changed(&[Change::Rename {
            from: a.clone(),
            to: b.clone(),
        }]);
        // The plan learned, the recheck held as it reads where it went.
        held_there.recv_timeout(Duration::from_secs(10)).unwrap();
        open.hydrate(&[id], Priority::Visible);
        let deadline = Instant::now() + Duration::from_secs(10);
        while open
            .shared
            .results
            .lock()
            .asked
            .get(&id)
            .is_none_or(|asked| asked.reading)
        {
            assert!(Instant::now() < deadline, "the hydration ends");
            std::thread::sleep(Duration::from_millis(1));
        }
        release.send(()).unwrap();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let late: Vec<ListingEvent> = open.rx.try_iter().collect();
        assert!(
            !late
                .iter()
                .any(|event| matches!(event, ListingEvent::Removed(ids) if ids.contains(&id))),
            "not taken out: {late:?}"
        );
        let renamed = late.iter().find_map(|event| match event {
            ListingEvent::Renamed(pairs) => pairs
                .iter()
                .find(|(old, _)| *old == id)
                .map(|(_, entry)| entry.id),
            _ => None,
        });
        let renamed = renamed.unwrap_or_else(|| panic!("renamed: {late:?}"));
        assert_eq!(open.path_of(renamed), Some(b));
        assert_eq!(open.path_of(id), None);
        assert!(open.shared.results.lock().moving.is_empty(), "let go of");
    }

    /// An index of meaning standing in (ADR-094, 5): ranks fixed files
    /// (real paths) whatever the words, as of a time, with files it could
    /// not read; held where `gate` is given until the test lets it go.
    struct Meaning {
        ranked: Vec<(PathBuf, f32)>,
        gate: Option<(
            crossbeam_channel::Sender<()>,
            crossbeam_channel::Receiver<()>,
        )>,
    }

    impl skwir_core::hints::HintProvider for Meaning {
        fn id(&self) -> &'static str {
            "meaning"
        }
        fn candidates(&self, _: &str, _: &str, _: &Path, _: &CancelToken) -> Option<Vec<PathBuf>> {
            None
        }
        fn coverage(&self, key: &str, _: &Path) -> Option<Coverage> {
            (key == skwir_core::hints::MEANING).then(|| Coverage::as_of(Some(meaning_as_of())))
        }
        fn unread(&self, key: &str, _: &Path) -> u64 {
            if key == skwir_core::hints::MEANING {
                1204
            } else {
                0
            }
        }
        fn scored(
            &self,
            key: &str,
            _: &str,
            _: &Path,
            limit: usize,
            _: &CancelToken,
        ) -> Option<Vec<(PathBuf, f32)>> {
            if key != skwir_core::hints::MEANING {
                return None;
            }
            if let Some((asked, release)) = &self.gate {
                asked.send(()).unwrap();
                release.recv().unwrap();
            }
            Some(self.ranked.iter().take(limit).cloned().collect())
        }
    }

    fn meaning_as_of() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_007)
    }

    /// `name` as the system takes it in a file's name: Windows refuses a
    /// double quote there (os error 123), so the names these tests make
    /// hold an apostrophe in its place, the quoting of `in:` and `like:`
    /// tested there by the apostrophes, spaces and accents they keep.
    fn on_disk(name: &str) -> String {
        if cfg!(windows) {
            name.replace('"', "'")
        } else {
            name.to_owned()
        }
    }

    /// Files whose names hold quotes, accents and spaces, below a root
    /// that does too ([`on_disk`]), with the score the stand-in ranks each
    /// by: a hidden one, one deeper, and one every other term would keep
    /// that it ranks not.
    const MEANING_TREE: [(&str, Option<f32>); 6] = [
        ("l'été \"bills\".pdf", Some(0.9)),
        ("it's a bill.txt", Some(0.8)),
        ("sub dir ü/deep ü.pdf", Some(0.7)),
        ("near é.pdf", Some(0.5)),
        (".hidden bill.pdf", Some(0.95)),
        ("unranked bills.pdf", None),
    ];

    /// [`MEANING_TREE`] made below a folder of its own: the folder, the
    /// root, and what the stand-in ranks.
    fn meaning_tree() -> (tempfile::TempDir, PathBuf, Vec<(PathBuf, f32)>) {
        let tmp = home_tempdir();
        let root = tmp.path().join(on_disk("it's \"bills\" é"));
        std::fs::create_dir_all(root.join("sub dir ü")).unwrap();
        for (name, _) in MEANING_TREE {
            std::fs::write(root.join(on_disk(name)), "x").unwrap();
        }
        let real = skwir_core::os_path::canonical(&root).unwrap();
        let ranked = MEANING_TREE
            .iter()
            .filter_map(|(name, score)| Some((real.join(on_disk(name)), (*score)?)))
            .collect();
        (tmp, root, ranked)
    }

    fn open_meaning(root: &Path, expr: &str, meaning: Meaning) -> (Arc<QueryLocation>, Location) {
        let hints = Arc::new(skwir_core::hints::Hints::default());
        hints.register("test", Arc::new(meaning));
        open_hinted(root, expr, Arc::default(), hints)
    }

    fn score(e: &Entry) -> Option<f64> {
        match e.metadata.value(skwir_core::entry::keys::SCORE) {
            Some(skwir_core::entry::Value::Float(score)) => Some(*score),
            _ => None,
        }
    }

    /// What a search by meaning found, until complete: each file by its
    /// path below `root` with its score, and what its answer rests on.
    fn scored(open: &QueryLocation, root: &Path) -> (BTreeMap<String, f64>, Option<RestsOn>) {
        scored_within(open, root, Duration::from_secs(10))
    }

    /// [`scored`], complete `within`.
    fn scored_within(
        open: &QueryLocation,
        root: &Path,
        within: Duration,
    ) -> (BTreeMap<String, f64>, Option<RestsOn>) {
        let deadline = Instant::now() + within;
        let (mut found, mut rests_on) = (BTreeMap::new(), None);
        loop {
            match open
                .rx
                .recv_deadline(deadline)
                .expect("the search completes")
            {
                ListingEvent::Added(batch) => {
                    for e in batch {
                        let path = open.path_of(e.id).unwrap();
                        let name = path.strip_prefix(root).unwrap().to_string_lossy();
                        found.insert(name.into_owned(), score(&e).expect("a score"));
                    }
                }
                ListingEvent::RestsOn(on) => rests_on = on,
                ListingEvent::Complete => return (found, rests_on),
                ListingEvent::Error(e) => panic!("{e}"),
                _ => {}
            }
        }
    }

    /// Each file as the stand-in scores it, by its name as made.
    fn scores_of(names: &[&str]) -> BTreeMap<String, f64> {
        names
            .iter()
            .map(|name| {
                let (_, score) = MEANING_TREE.iter().find(|(n, _)| n == name).unwrap();
                (on_disk(name), f64::from(score.unwrap()))
            })
            .collect()
    }

    /// A search by meaning shows what its index ranks, each with its
    /// score, never what it does not rank, whatever it holds; every other
    /// term filters the ranking, hidden files left out unless asked for;
    /// its answer rests on the index as of when it read.
    #[test]
    fn a_search_by_meaning_shows_what_its_index_ranks_filtered_by_the_rest() {
        let (_tmp, root, ranked) = meaning_tree();
        let meaning = || Meaning {
            ranked: ranked.clone(),
            gate: None,
        };
        let (open, _) = open_meaning(&root, "about:bills", meaning());
        let (found, rests_on) = scored(&open, &root);
        assert_eq!(
            found,
            scores_of(&[
                "l'été \"bills\".pdf",
                "it's a bill.txt",
                "sub dir ü/deep ü.pdf",
                "near é.pdf",
            ]),
            "the ranked, no hidden file, none unranked"
        );
        let rests_on = rests_on.expect("rests on the index");
        assert_eq!(
            rests_on.proof,
            Proof::AsOf {
                at: Some(meaning_as_of())
            }
        );
        assert_eq!(rests_on.unread, 1204);
        assert_eq!(rests_on.by.english(), "the index of meaning");

        let (open, _) = open_meaning(&root, "about:bills ext:pdf", meaning());
        assert_eq!(
            scored(&open, &root).0,
            scores_of(&["l'été \"bills\".pdf", "sub dir ü/deep ü.pdf", "near é.pdf"]),
            "the PDFs among the ranked, never the one unranked"
        );
        let (open, _) = open_meaning(&root, "about:bills ext:pdf hidden:true", meaning());
        assert_eq!(
            scored(&open, &root).0,
            scores_of(&[
                "l'été \"bills\".pdf",
                "sub dir ü/deep ü.pdf",
                "near é.pdf",
                ".hidden bill.pdf",
            ]),
            "hidden files asked for"
        );
        let (open, _) = open_meaning(&root, "about:bills depth:1", meaning());
        assert!(
            !scored(&open, &root).0.contains_key("sub dir ü/deep ü.pdf"),
            "as deep as the walk would go"
        );
    }

    /// With no index of meaning covering the root, the search fails,
    /// saying so, and finds nothing.
    #[test]
    fn a_search_by_meaning_no_index_covers_says_so() {
        let (_tmp, root, _) = meaning_tree();
        let (open, _) = open_with(&root, "about:bills", Arc::default());
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match open.rx.recv_deadline(deadline).expect("the search ends") {
                ListingEvent::Error(e) => {
                    let said = e.message.english();
                    assert!(said.starts_with("no index of meaning covers"), "{said}");
                    assert!(said.contains(&on_disk("it's \"bills\" é")), "{said}");
                    break;
                }
                ListingEvent::Added(_) | ListingEvent::Complete => panic!("found something"),
                _ => {}
            }
        }
    }

    /// An index of meaning standing in for `like:` (ADR-094, 5): ranks
    /// fixed files (real paths) whatever the file, as of a time, the file
    /// itself among them as an index that keeps it would; keeps the files
    /// it was asked about. Its coverage is the one of meaning.
    struct Like {
        ranked: Vec<(PathBuf, f32)>,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl skwir_core::hints::HintProvider for Like {
        fn id(&self) -> &'static str {
            "like"
        }
        fn candidates(&self, _: &str, _: &str, _: &Path, _: &CancelToken) -> Option<Vec<PathBuf>> {
            None
        }
        fn coverage(&self, key: &str, _: &Path) -> Option<Coverage> {
            (key == skwir_core::hints::MEANING).then(|| Coverage::as_of(Some(meaning_as_of())))
        }
        fn scored(
            &self,
            key: &str,
            value: &str,
            _: &Path,
            limit: usize,
            _: &CancelToken,
        ) -> Option<Vec<(PathBuf, f32)>> {
            if key != skwir_core::hints::LIKE {
                return None;
            }
            self.asked.lock().push(value.to_owned());
            Some(self.ranked.iter().take(limit).cloned().collect())
        }
    }

    /// Files like one (`like:`) are what an index of meaning ranks nearest
    /// to it, asked by its real path whether written below the search's
    /// folder or whole, never the file itself whatever the index says,
    /// filtered by every other term, the answer resting on the index of
    /// meaning as `about:`'s does.
    #[test]
    fn files_like_one_are_what_its_index_ranks_never_itself() {
        let (_tmp, root, ranked) = meaning_tree();
        let real = skwir_core::os_path::canonical(&root).unwrap();
        let like = |expr: &str| {
            let asked = Arc::new(Mutex::new(Vec::new()));
            let hints = Arc::new(skwir_core::hints::Hints::default());
            let ranked = ranked.clone();
            let index = Like {
                ranked,
                asked: Arc::clone(&asked),
            };
            hints.register("test", Arc::new(index));
            let (open, _) = open_hinted(&root, expr, Arc::default(), hints);
            let (found, rests_on) = scored(&open, &root);
            // As paths: a system may write the same path otherwise.
            let asked: Vec<PathBuf> = asked.lock().iter().map(PathBuf::from).collect();
            (found, rests_on.expect("rests on the index"), asked)
        };
        let itself = on_disk("l'été \"bills\".pdf");
        let whole = root.join(&itself);
        for written in [lang::quote(&itself), lang::quote_os(whole.as_os_str())] {
            let (found, rests_on, asked) = like(&format!("like:{written}"));
            assert_eq!(
                found,
                scores_of(&["it's a bill.txt", "sub dir ü/deep ü.pdf", "near é.pdf"]),
                "{written}: the ranked but itself, no hidden file"
            );
            assert_eq!(asked, [real.join(&itself)], "{written}");
            assert_eq!(
                rests_on.proof,
                Proof::AsOf {
                    at: Some(meaning_as_of())
                },
                "{written}"
            );
        }
        let (found, _, asked) = like("like:\"sub dir ü/deep ü.pdf\" ext:pdf");
        assert_eq!(
            found,
            scores_of(&["l'été \"bills\".pdf", "near é.pdf"]),
            "the PDFs ranked but itself"
        );
        assert_eq!(asked, [real.join("sub dir ü/deep ü.pdf")]);
    }

    /// Files like one that is not there: the search fails, saying where it
    /// looked, and the index is never asked.
    #[test]
    fn files_like_one_not_there_say_so() {
        let (_tmp, root, ranked) = meaning_tree();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let hints = Arc::new(skwir_core::hints::Hints::default());
        let index = Like {
            ranked,
            asked: Arc::clone(&asked),
        };
        hints.register("test", Arc::new(index));
        let (open, _) = open_hinted(&root, "like:\"gone ü.pdf\"", Arc::default(), hints);
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match open.rx.recv_deadline(deadline).expect("the search ends") {
                ListingEvent::Error(e) => {
                    let said = e.message.english();
                    assert!(said.starts_with("like: names no file at"), "{said}");
                    assert!(said.contains("gone ü.pdf"), "{said}");
                    break;
                }
                ListingEvent::Added(_) | ListingEvent::Complete => panic!("found something"),
                _ => {}
            }
        }
        assert!(asked.lock().is_empty());
    }

    /// A search by meaning ended while its index ranks sends nothing.
    #[test]
    fn a_search_by_meaning_cancelled_sends_nothing() {
        let (_tmp, root, ranked) = meaning_tree();
        let (asked, asked_rx) = crossbeam_channel::bounded(1);
        let (release, release_rx) = crossbeam_channel::bounded(1);
        let (open, _) = open_meaning(
            &root,
            "about:bills",
            Meaning {
                ranked,
                gate: Some((asked, release_rx)),
            },
        );
        asked_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        open.close();
        release.send(()).unwrap();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let sent: Vec<ListingEvent> = open.rx.try_iter().collect();
        assert!(
            !sent.iter().any(|event| matches!(
                event,
                ListingEvent::Added(_) | ListingEvent::Complete | ListingEvent::RestsOn(_)
            )),
            "{sent:?}"
        );
    }

    /// What a plan does to a search by meaning's results: one changed is
    /// read again and keeps its score, one renamed is followed with it,
    /// one gone is taken out; a file that came, even one that would
    /// match, is never added (F5 asks the index again). A row read keeps
    /// its score too.
    #[test]
    fn a_search_by_meaning_follows_its_results_and_adds_none() {
        let (_tmp, root, ranked) = meaning_tree();
        let (open, location) = open_meaning(&root, "about:bills", Meaning { ranked, gate: None });
        assert_eq!(scored(&open, &root).0.len(), 4);
        let searches = followed(&open, location);
        let idle = || assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));

        let (from, to) = (root.join("it's a bill.txt"), root.join("it's a bill ü.txt"));
        let id = result_at(&open, &from);
        std::fs::rename(&from, &to).unwrap();
        searches.changed(&[Change::Rename {
            from,
            to: to.clone(),
        }]);
        idle();
        let renamed: Vec<(EntryId, Entry)> = open
            .rx
            .try_iter()
            .flat_map(|event| match event {
                ListingEvent::Renamed(pairs) => pairs,
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(renamed.len(), 1);
        assert_eq!(renamed[0].0, id);
        assert_eq!(score(&renamed[0].1), Some(f64::from(0.8_f32)));
        assert_eq!(open.path_of(renamed[0].1.id), Some(to));

        let near = root.join("near é.pdf");
        let came = root.join("new bills é.pdf");
        std::fs::write(&came, "x").unwrap();
        searches.changed(&[
            Change::Metadata {
                path: near.clone(),
                field: "tags".into(),
                words: None,
            },
            Change::Create {
                path: came,
                directory: false,
                words: None,
            },
        ]);
        idle();
        let added: Vec<Entry> = open
            .rx
            .try_iter()
            .flat_map(|event| match event {
                ListingEvent::Added(entries) => entries,
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(added.len(), 1, "read again, nothing new: {added:?}");
        assert_eq!(open.path_of(added[0].id), Some(near.clone()));
        assert_eq!(score(&added[0]), Some(f64::from(0.5_f32)));

        let near_id = result_at(&open, &near);
        open.hydrate(&[near_id], Priority::Visible);
        idle();
        let updated: Vec<Entry> = open
            .rx
            .try_iter()
            .flat_map(|event| match event {
                ListingEvent::Updated(entries) => entries,
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(updated.len(), 1);
        assert_eq!(score(&updated[0]), Some(f64::from(0.5_f32)));

        let gone = root.join(on_disk("l'été \"bills\".pdf"));
        let gone_id = result_at(&open, &gone);
        std::fs::remove_file(&gone).unwrap();
        searches.changed(&[Change::Trash { path: gone }]);
        idle();
        assert!(
            open.rx
                .try_iter()
                .any(|event| matches!(event, ListingEvent::Removed(ids) if ids == [gone_id]))
        );
        assert_eq!(open.path_of(gone_id), None);
    }

    /// The results a walk search holds at `path`.
    fn ids_at(open: &QueryLocation, path: &Path) -> Vec<EntryId> {
        open.shared
            .results
            .lock()
            .by_path
            .get(path)
            .map_or_else(Vec::new, |ids| ids.as_slice().to_vec())
    }

    /// Another file put at a walk search's result's name, whole (a copy
    /// with Replace writes it beside and puts it in its place: another
    /// identity), is one row still, read again: the result it replaced is
    /// followed to it, never kept beside it.
    #[test]
    fn a_result_replaced_whole_at_its_name_is_one_row_still() {
        let (tmp, root, _) = meaning_tree();
        let (open, location) = open_with(&root, "ext:pdf", Arc::default());
        until_complete(&open);
        let searches = followed(&open, location);
        let held = root.join("near é.pdf");
        let old = result_at(&open, &held);
        let other = tmp.path().join("l'autre é.pdf");
        std::fs::write(&other, "a longer file than x").unwrap();
        let beside = root.join(".near é.pdf.part");
        std::fs::copy(&other, &beside).unwrap();
        std::fs::rename(&beside, &held).unwrap();
        searches.changed(&[Change::Copy {
            from: other,
            to: held.clone(),
        }]);
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let now = ids_at(&open, &held);
        assert_eq!(now.len(), 1, "one row at its name: {now:?}");
        assert_ne!(now[0], old, "the file there now");
        assert_eq!(open.path_of(old), None, "the one it replaced is not kept");
        let told: Vec<ListingEvent> = open.rx.try_iter().collect();
        assert!(
            told.iter().any(|event| matches!(
                event,
                ListingEvent::Renamed(pairs)
                    if pairs.iter().any(|(id, e)| *id == old && size(e) == Some(20))
            )),
            "followed to the file there now: {told:?}"
        );
    }

    /// A walk search's result renamed onto another's name: the one it
    /// replaced goes, one row at the name.
    #[test]
    fn a_result_renamed_onto_another_is_one_row_still() {
        let (_tmp, root, _) = meaning_tree();
        let (open, location) = open_with(&root, "ext:pdf", Arc::default());
        until_complete(&open);
        let searches = followed(&open, location);
        let held = root.join("near é.pdf");
        let replaced = result_at(&open, &held);
        let from = root.join(on_disk("l'été \"bills\".pdf"));
        let moved = result_at(&open, &from);
        std::fs::rename(&from, &held).unwrap();
        searches.changed(&[Change::Rename {
            from,
            to: held.clone(),
        }]);
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let now = ids_at(&open, &held);
        assert_eq!(now.len(), 1, "one row at its name: {now:?}");
        assert_eq!(open.path_of(replaced), None, "the file replaced goes");
        assert_eq!(open.path_of(moved), None, "followed to its new name");
        let told: Vec<ListingEvent> = open.rx.try_iter().collect();
        assert!(
            told.iter().any(
                |event| matches!(event, ListingEvent::Removed(ids) if ids.contains(&replaced))
            ),
            "{told:?}"
        );
    }

    /// What a search by meaning said until complete: each file by its path
    /// below `root` with its score, what its answer rests on, and how many
    /// folders it said it left out.
    fn said(
        open: &QueryLocation,
        root: &Path,
    ) -> (BTreeMap<String, f64>, Option<RestsOn>, Option<usize>) {
        let deadline = Instant::now() + Duration::from_secs(10);
        let (mut found, mut rests_on, mut left_out) = (BTreeMap::new(), None, None);
        loop {
            match open
                .rx
                .recv_deadline(deadline)
                .expect("the search completes")
            {
                ListingEvent::Added(batch) => {
                    for e in batch {
                        let path = open.path_of(e.id).unwrap();
                        let name = path.strip_prefix(root).unwrap().to_string_lossy();
                        found.insert(name.into_owned(), score(&e).expect("a score"));
                    }
                }
                ListingEvent::RestsOn(on) => rests_on = on,
                ListingEvent::LeftOut(n) => left_out = Some(n),
                ListingEvent::Complete => return (found, rests_on, left_out),
                ListingEvent::Error(e) => panic!("{e}"),
                _ => {}
            }
        }
    }

    /// The stand-in index of meaning ranking `ranked`, held as it ranks
    /// until the test lets it go: it, what says it was asked, and what
    /// lets it go.
    fn gated(
        ranked: Vec<(PathBuf, f32)>,
    ) -> (Meaning, Receiver<()>, crossbeam_channel::Sender<()>) {
        let (asked, asked_rx) = crossbeam_channel::bounded(1);
        let (release, release_rx) = crossbeam_channel::bounded(1);
        let meaning = Meaning {
            ranked,
            gate: Some((asked, release_rx)),
        };
        (meaning, asked_rx, release)
    }

    /// A ranked file a plan changed while the index was asked is shown
    /// still, read as it is now: the run's read begins once the ranking is
    /// held, after what the plan's recheck learned.
    #[test]
    fn a_ranked_file_changed_while_its_index_is_asked_still_shows() {
        let (_tmp, root, ranked) = meaning_tree();
        let (meaning, asked, release) = gated(ranked);
        let (open, location) = open_meaning(&root, "about:bills", meaning);
        asked.recv_timeout(Duration::from_secs(10)).unwrap();
        let searches = followed(&open, location);
        searches.changed(&[Change::Metadata {
            path: root.join("near é.pdf"),
            field: "tags".into(),
            words: None,
        }]);
        open.shared
            .counted
            .rechecked
            .1
            .recv_timeout(Duration::from_secs(10))
            .unwrap();
        release.send(()).unwrap();
        assert_eq!(
            scored(&open, &root).0,
            scores_of(&[
                "l'été \"bills\".pdf",
                "it's a bill.txt",
                "sub dir ü/deep ü.pdf",
                "near é.pdf",
            ])
        );
    }

    /// A ranked file a plan renamed while the index was asked, which the
    /// ranking names where it was, is shown where it went, with its score.
    #[test]
    fn a_ranked_file_renamed_while_its_index_is_asked_shows_where_it_went() {
        let (_tmp, root, ranked) = meaning_tree();
        let (meaning, asked, release) = gated(ranked);
        let (open, location) = open_meaning(&root, "about:bills", meaning);
        asked.recv_timeout(Duration::from_secs(10)).unwrap();
        let searches = followed(&open, location);
        let (from, to) = (root.join("it's a bill.txt"), root.join("it's a bill ü.txt"));
        std::fs::rename(&from, &to).unwrap();
        searches.changed(&[Change::Rename { from, to }]);
        open.shared
            .counted
            .rechecked
            .1
            .recv_timeout(Duration::from_secs(10))
            .unwrap();
        release.send(()).unwrap();
        let found = scored(&open, &root).0;
        assert_eq!(
            found.get("it's a bill ü.txt"),
            Some(&f64::from(0.8_f32)),
            "{found:?}"
        );
        assert!(!found.contains_key("it's a bill.txt"), "{found:?}");
        assert_eq!(found.len(), 4, "{found:?}");
    }

    /// `ranked` (each path with its score), ranked in that order from
    /// `first` on, as a round is held (`Results::hold_ranking`).
    fn ranks(ranked: &[(PathBuf, f64)], first: usize) -> BTreeMap<PathBuf, Ranked> {
        ranked
            .iter()
            .enumerate()
            .map(|(i, (path, score))| {
                let ranked = Ranked {
                    score: *score,
                    rank: first + i,
                };
                (path.clone(), ranked)
            })
            .collect()
    }

    /// What a ranking holds: each path with its score.
    fn held_scores(results: &Results) -> BTreeMap<PathBuf, f64> {
        results
            .ranking
            .iter()
            .map(|(path, ranked)| (path.clone(), ranked.score))
            .collect()
    }

    /// A ranking held follows what plans do: kept for it while the index
    /// is asked, then each ranked path followed where a plan put it, read
    /// again where moved, changed or another file put at it; a file made
    /// at a name it does not rank is never read. Asked for more, what it
    /// held is followed still, what the index gives then is followed
    /// through what plans did meanwhile, and none held is held twice; what
    /// it ranks past the last file kept is let go of.
    #[test]
    fn a_ranking_follows_plans_and_reads_again_only_what_it_ranks() {
        let root = Path::new("/r/it's \"é\"");
        let mut results = Results {
            asking: Some(Vec::new()),
            ..Results::default()
        };
        let asked = [Change::Rename {
            from: root.join("a ü"),
            to: root.join("b ü"),
        }];
        let again = results.rerank(&asked, &skwir_core::op::Follow::new(&asked), 1);
        assert!(again.is_empty(), "kept for the ranking: {again:?}");
        let paths = results.hold_ranking(ranks(
            &[
                (root.join("a ü"), 0.9),
                (root.join("c'est"), 0.5),
                (root.join("d é"), 0.4),
            ],
            0,
        ));
        assert_eq!(
            paths,
            [
                (root.join("b ü"), 0),
                (root.join("c'est"), 1),
                (root.join("d é"), 2)
            ]
        );
        assert_eq!(results.asking, None);

        let changes = [
            Change::Metadata {
                path: root.join("c'est"),
                field: "tags".into(),
                words: None,
            },
            Change::Copy {
                from: PathBuf::from("/elsewhere/x"),
                to: root.join("d é"),
            },
            Change::Create {
                path: root.join("new é"),
                directory: false,
                words: None,
            },
            Change::Rename {
                from: root.join("b ü"),
                to: root.join("sub/b ü"),
            },
        ];
        let again: std::collections::BTreeSet<(PathBuf, bool)> = results
            .rerank(&changes, &skwir_core::op::Follow::new(&changes), 1)
            .into_iter()
            .collect();
        assert_eq!(
            again,
            std::collections::BTreeSet::from([
                (root.join("c'est"), true),
                (root.join("d é"), false),
                (root.join("sub/b ü"), false),
            ])
        );
        assert_eq!(
            held_scores(&results),
            BTreeMap::from([
                (root.join("sub/b ü"), 0.9),
                (root.join("c'est"), 0.5),
                (root.join("d é"), 0.4),
            ])
        );

        // Asked for more: a plan meanwhile moves what is held at once, and
        // is kept for what the index gives.
        results.asking = Some(Vec::new());
        let meanwhile = [
            Change::Rename {
                from: root.join("c'est"),
                to: root.join("c'était"),
            },
            Change::Rename {
                from: root.join("e ü"),
                to: root.join("f ü"),
            },
        ];
        let again: std::collections::BTreeSet<(PathBuf, bool)> = results
            .rerank(&meanwhile, &skwir_core::op::Follow::new(&meanwhile), 1)
            .into_iter()
            .collect();
        assert_eq!(
            again,
            std::collections::BTreeSet::from([(root.join("c'était"), false)])
        );
        let paths = results.hold_ranking(ranks(
            &[
                // Held already where the plan put it: not again.
                (root.join("c'était"), 0.3),
                (root.join("e ü"), 0.2),
                (root.join("g é"), 0.1),
            ],
            3,
        ));
        assert_eq!(paths, [(root.join("f ü"), 4), (root.join("g é"), 5)]);
        assert_eq!(results.asking, None);
        assert_eq!(
            held_scores(&results),
            BTreeMap::from([
                (root.join("sub/b ü"), 0.9),
                (root.join("c'était"), 0.5),
                (root.join("d é"), 0.4),
                (root.join("f ü"), 0.2),
                (root.join("g é"), 0.1),
            ])
        );
        assert!(results.rank_up_to(4).is_empty(), "no result held past it");
        assert!(
            results.ranked(&root.join("g é")).is_none(),
            "past the answer"
        );
        assert!(results.ranked(&root.join("f ü")).is_some());
    }

    /// A plan's changes follow only what a ranking holds at or below the
    /// paths they name, however many files it ranks: one where few pass
    /// holds every file the index gave below its root.
    #[test]
    fn a_plan_follows_only_the_ranked_paths_it_names() {
        use skwir_core::op::Follow;
        use std::collections::BTreeSet;
        let root = Path::new("/r/it's \"é\"");
        let mut results = Results::default();
        let ranked: Vec<(PathBuf, f64)> = (0..10_000)
            .map(|i| {
                let folder = root.join(format!("d {} ü", i % 100));
                (folder.join(format!("f {i} é.pdf")), 0.5)
            })
            .collect();
        results.hold_ranking(ranks(&ranked, 0));
        let renamed = root.join("d 7 ü/g é.pdf");
        let one = [Change::Rename {
            from: root.join("d 7 ü/f 7 é.pdf"),
            to: renamed.clone(),
        }];
        let again: BTreeSet<(PathBuf, bool)> = results
            .rerank(&one, &Follow::new(&one), 1)
            .into_iter()
            .collect();
        assert_eq!(again, BTreeSet::from([(renamed.clone(), false)]));
        assert_eq!(results.reranked, 1, "the one it names");
        assert!(results.ranking.contains_key(&renamed));

        // A folder moved: what is below it, never `d 10 ü`'s beside it.
        results.reranked = 0;
        let folder = [Change::Move {
            from: root.join("d 1 ü"),
            to: root.join("sub/d 1 ü"),
        }];
        let again = results.rerank(&folder, &Follow::new(&folder), 1);
        assert_eq!(again.len(), 100);
        assert_eq!(results.reranked, 100);
        assert!(
            results
                .ranking
                .contains_key(&root.join("sub/d 1 ü/f 1 é.pdf"))
        );
        assert!(
            results
                .ranking
                .contains_key(&root.join("d 10 ü/f 10 é.pdf"))
        );
        assert_eq!(results.ranking.len(), 10_000);
    }

    /// Cut to its answer's last file, a search by meaning's ranking ranks
    /// nothing past it: a result shown there is taken out, a plan putting
    /// a file at a name past it reads nothing, and the run's end keeps the
    /// ranks of what the answer may hold alone. What it holds past the cut
    /// is not walked under the lock: let go of as the run ends, after it.
    #[test]
    fn a_ranking_cut_to_its_answer_ranks_nothing_past_it() {
        use skwir_core::entry::FileId;
        use skwir_core::op::Follow;
        let root = Path::new("/r/l'été \"ü\"");
        let path = |i: usize| root.join(format!("f {i} é.pdf"));
        let id = |i: usize| EntryId::at_path(FileId::new(7, i as u64), &path(i));
        let mut results = Results::default();
        let ranking = (0..10)
            .map(|rank| (path(rank), Ranked { score: 0.5, rank }))
            .collect();
        assert_eq!(results.hold_ranking(ranking).len(), 10);
        for i in [2, 7] {
            results.insert(id(i), path(i), false);
        }
        assert_eq!(results.rank_up_to(4), [id(7)], "past the last kept");
        assert_eq!(results.ranking.len(), 10, "let go of as the run ends");
        assert!(results.ranked(&path(4)).is_some());
        assert!(results.ranked(&path(5)).is_none());
        let came = [Change::Restore { path: path(6) }];
        assert!(results.rerank(&came, &Follow::new(&came), 1).is_empty());
        let let_go = results.walked();
        assert_eq!(let_go.len(), 10);
        let kept: Vec<&PathBuf> = results.ranking.keys().collect();
        assert_eq!(kept, [&path(2)]);
    }

    /// What a ranking held costs where few pass and it holds every file
    /// the index gave below the root: the memory the most a run holds now
    /// takes (`MEANING_DEEPEST` paths), then a million as a run could hold
    /// before (the process's resident size before and after each, in that
    /// order: what is let go of may stay the allocator's), a plan's
    /// changes followed now (the paths they name) and as they were (every
    /// path held), and the run's end keeping the ranks of the files shown
    /// alone (`Results::walked`): `cargo nextest run -p skwir-plugin-query
    /// --run-ignored only -E 'test(a_ranking_held_costs)' --no-capture`.
    #[test]
    #[ignore = "a measurement"]
    #[cfg(target_os = "linux")]
    fn a_ranking_held_costs_per_file() {
        use skwir_core::op::Follow;
        fn resident() -> u64 {
            let status = std::fs::read_to_string("/proc/self/status").unwrap();
            let line = status.lines().find(|l| l.starts_with("VmRSS:")).unwrap();
            let kb: u64 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
            kb * 1024
        }
        const FILES: usize = 1_000_000;
        let root = Path::new("/r/Documents et notes");
        let path = |i: usize| {
            root.join(format!("dossier {} ü", i / 1000))
                .join(format!("facture {i} de l'été.pdf"))
        };
        let rank = |results: &mut Results, files: usize| {
            for i in 0..files {
                let ranked = Ranked {
                    score: 0.5,
                    rank: i,
                };
                results.ranking.insert(path(i), ranked);
            }
        };
        // The files a run shows once it ends: `MEANING_LIMIT` of those held.
        let shown = |results: &mut Results, files: usize| {
            for i in (0..files)
                .step_by(files / MEANING_LIMIT)
                .take(MEANING_LIMIT)
            {
                let id = EntryId::at_path(skwir_core::entry::FileId::new(7, i as u64), &path(i));
                results.insert(id, path(i), false);
            }
        };

        let before = resident();
        let mut deepest = Results::default();
        let start = Instant::now();
        rank(&mut deepest, MEANING_DEEPEST);
        let deepest_held = start.elapsed();
        let deepest_after = resident();
        shown(&mut deepest, MEANING_DEEPEST);
        // Cut to the answer's last file: each result's rank looked up.
        let start = Instant::now();
        let past = deepest.rank_up_to(MEANING_DEEPEST - 1);
        let deepest_cut = start.elapsed();
        assert!(past.is_empty());
        let start = Instant::now();
        let let_go = deepest.walked();
        let deepest_kept = start.elapsed();
        let start = Instant::now();
        drop(let_go);
        let deepest_let_go = start.elapsed();
        assert_eq!(deepest.ranking.len(), MEANING_LIMIT);
        let deepest_ended = resident();
        println!(
            "{MEANING_DEEPEST} paths, the most a run holds: {} bytes resident each \
             ({} kB), held in {deepest_held:?}; cut to the answer's last \
             file in {deepest_cut:?} under the lock; once the run ended, \
             the {MEANING_LIMIT} shown kept in {deepest_kept:?} under the \
             lock, the rest let go of in {deepest_let_go:?} after it, {} kB \
             resident above the start",
            (deepest_after - before) / MEANING_DEEPEST as u64,
            (deepest_after - before) / 1000,
            deepest_ended.saturating_sub(before) / 1000,
        );
        drop(deepest);

        // The fifth round's ranking held, under the locks: the files it
        // gives past the fourth's, beside those, made a map before them.
        let ranked = |files: std::ops::Range<usize>| -> Vec<(PathBuf, Ranked)> {
            files
                .map(|rank| (path(rank), Ranked { score: 0.5, rank }))
                .collect()
        };
        let mut round = Results::default();
        let fourth = MEANING_DEEPEST / 4;
        round.hold_ranking(ranked(0..fourth).into_iter().collect());
        let fifth = ranked(fourth..MEANING_DEEPEST);
        let start = Instant::now();
        let fifth: BTreeMap<PathBuf, Ranked> = fifth.into_iter().collect();
        let fifth_made = start.elapsed();
        let start = Instant::now();
        let read = round.hold_ranking(fifth);
        let fifth_held = start.elapsed();
        assert_eq!(read.len(), MEANING_DEEPEST - fourth);
        println!(
            "the fifth round's {} paths made a map in {fifth_made:?} before \
             the lock, held beside the {fourth} before in {fifth_held:?} \
             under it",
            MEANING_DEEPEST - fourth,
        );
        drop((round, read));

        let bytes: usize = (0..FILES).map(|i| path(i).as_os_str().len()).sum();
        let before = resident();
        let mut results = Results::default();
        let start = Instant::now();
        rank(&mut results, FILES);
        let held = start.elapsed();
        let after = resident();
        let one = [Change::Rename {
            from: path(4242),
            to: root.join("renamed é.pdf"),
        }];
        let follow = Follow::new(&one);
        let start = Instant::now();
        let again = results.rerank(&one, &follow, 1);
        let now = start.elapsed();
        assert_eq!(results.reranked, 1);
        assert!(!again.is_empty());
        let start = Instant::now();
        let moved = results
            .ranking
            .keys()
            .filter(|path| follow.through(path).moved)
            .count();
        let every = start.elapsed();
        assert_eq!(moved, 0, "the one moved is held where it went");
        shown(&mut results, FILES);
        let start = Instant::now();
        let let_go = results.walked();
        let kept = start.elapsed();
        let start = Instant::now();
        drop(let_go);
        let let_go = start.elapsed();
        assert_eq!(results.ranking.len(), MEANING_LIMIT);
        let ended = resident();
        println!(
            "{FILES} paths of {} bytes on average: {} bytes resident each \
             ({} MB), held in {held:?}; a plan renaming one followed in \
             {now:?}, every path followed in {every:?}; once the run ended, \
             the {MEANING_LIMIT} shown kept in {kept:?} under the lock, the \
             rest let go of in {let_go:?} after it, {} MB resident above \
             the start",
            bytes / FILES,
            (after - before) / FILES as u64,
            (after - before) / 1_000_000,
            ended.saturating_sub(before) / 1_000_000,
        );
    }

    /// What a search by meaning holds at most, at its deepest (ADR-094,
    /// amended 2026-12-09): `MEANING_DEEPEST` files ranked, each admitted
    /// and read, none passing, the index's answer as the stand-in gives it
    /// (a copy of each path it ranks, a round). The most the allocator held
    /// in use at once above what it held as the search opened, every
    /// thread's arena (`mallinfo2(3)`, sampled every 2 ms), and the
    /// process's peak resident size above where it was (`VmHWM`, reset
    /// first), which counts what each reading thread's arena keeps of what
    /// it freed: `cargo nextest run -p skwir-plugin-query --run-ignored
    /// only -E 'test(a_run_by_meaning_at_its_deepest_peaks)' --no-capture`.
    #[test]
    #[ignore = "a measurement"]
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    fn a_run_by_meaning_at_its_deepest_peaks() {
        fn status(key: &str) -> u64 {
            let status = std::fs::read_to_string("/proc/self/status").unwrap();
            let line = status.lines().find(|l| l.starts_with(key)).unwrap();
            let kb: u64 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
            kb * 1024
        }
        /// What glibc's allocator holds in use, every arena's.
        // A measurement reads the allocator's own count: glibc's
        // `mallinfo2`, which takes nothing and returns a plain struct.
        #[allow(unsafe_code)]
        fn in_use() -> u64 {
            #[repr(C)]
            struct MallInfo2 {
                arena: usize,
                ordblks: usize,
                smblks: usize,
                hblks: usize,
                hblkhd: usize,
                usmblks: usize,
                fsmblks: usize,
                uordblks: usize,
                fordblks: usize,
                keepcost: usize,
            }
            unsafe extern "C" {
                fn mallinfo2() -> MallInfo2;
            }
            // SAFETY: glibc 2.33 or later (the dev shell's), no argument,
            // its answer a struct of counts returned by value.
            let info = unsafe { mallinfo2() };
            (info.uordblks + info.hblkhd) as u64
        }
        // What any search's first run makes once for the process (its
        // workers, what it reads of the system), made before.
        let (_warm, warm_root, warm) = deep_tree(300, 0);
        let (open, _) = open_deep(&warm_root, "about:bills ext:pdf", warm);
        scored(&open, &warm_root);
        drop(open);
        let (_tmp, root, ranked) = deep_tree(MEANING_DEEPEST + 1, 0);
        let bytes: usize = ranked.iter().map(|(path, _)| path.as_os_str().len()).sum();
        let average = bytes / ranked.len();
        // The peak from here (Linux 4.0's clear_refs: 5 resets VmHWM).
        std::fs::write("/proc/self/clear_refs", "5").unwrap();
        let (before, held) = (status("VmRSS:"), in_use());
        let done = Arc::new(AtomicBool::new(false));
        let sampler = {
            let done = Arc::clone(&done);
            std::thread::spawn(move || {
                let mut most = 0;
                while !done.load(Ordering::Relaxed) {
                    most = in_use().max(most);
                    std::thread::sleep(Duration::from_millis(2));
                }
                most
            })
        };
        let start = Instant::now();
        let (open, limits) = open_deep(&root, "about:bills ext:pdf", ranked);
        let (found, rests_on) = scored_within(&open, &root, Duration::from_secs(300));
        let took = start.elapsed();
        // What the run let go of as it ended, freed.
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        done.store(true, Ordering::Relaxed);
        let most = sampler.join().unwrap();
        let (peak, after, held_after) = (status("VmHWM:"), status("VmRSS:"), in_use());
        assert!(found.is_empty());
        let nearest = rests_on.expect("said").nearest.expect("more may pass");
        assert_eq!(nearest.count, 51_200);
        assert_eq!(limits.lock().len(), 5);
        let mb = |bytes: u64| bytes / 1_000_000;
        println!(
            "a run at its deepest ({MEANING_DEEPEST} paths of {average} bytes on \
             average, each read, none passing) in {took:?}: at most {} MB in use \
             above where it opened ({} bytes a path), {} MB once complete; \
             resident, at most {} MB above, {} MB once complete",
            mb(most.saturating_sub(held)),
            most.saturating_sub(held) / MEANING_DEEPEST as u64,
            mb(held_after.saturating_sub(held)),
            mb(peak.saturating_sub(before)),
            mb(after.saturating_sub(before)),
        );
    }

    /// A ranked file a plan makes pass while a round that may pass more
    /// than the answer keeps is decided whole, ranked past the last file
    /// the round keeps, is no part of the answer: shown by the recheck
    /// meanwhile, it is taken out once the round is cut to its best.
    #[test]
    fn a_ranked_file_a_plan_makes_pass_past_the_answer_is_taken_out() {
        let (_tmp, root, ranked) = deep_tree(300, 250);
        let (metadata, held_there, release) = held();
        let hints = Arc::new(skwir_core::hints::Hints::default());
        let deep = Deep {
            ranked,
            limits: Arc::default(),
            gate: None,
        };
        hints.register("test", Arc::new(deep));
        let (open, location) =
            open_hinted(&root, "about:bills ext:pdf NOT tag:Work", metadata, hints);
        // The second round's PDFs wait for the providers, held there.
        held_there.recv_timeout(Duration::from_secs(10)).unwrap();
        let past = bill(240);
        followed(&open, location).changed(&[Change::Metadata {
            path: root.join(&past),
            field: "tags".into(),
            words: None,
        }]);
        // Read again by the recheck and shown as the round is decided.
        wait_for(&open, |event| {
            matches!(event, ListingEvent::Added(batch)
                if batch.iter().any(|e| e.name_str() == past))
        });
        release.send(()).unwrap();
        let (found, _) = scored(&open, &root);
        assert_eq!(found, best_bills(300, MEANING_LIMIT), "the 200 best PDFs");
        let results = open.shared.results.lock();
        assert!(
            !results.by_path.contains_key(root.join(&past).as_path()),
            "past the last file kept: taken out"
        );
        assert_eq!(results.by_id.len(), MEANING_LIMIT);
    }

    /// A search by meaning's result another file was put at (a copy onto
    /// it), or another result renamed onto, is read again there: one row,
    /// the file there now, with the score of the file ranked there or
    /// moved there.
    #[test]
    fn a_ranked_result_replaced_at_its_name_is_read_again() {
        let (tmp, root, ranked) = meaning_tree();
        let (open, location) = open_meaning(&root, "about:bills", Meaning { ranked, gate: None });
        assert_eq!(scored(&open, &root).0.len(), 4);
        let searches = followed(&open, location);
        let idle = || assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let held = root.join("near é.pdf");
        let other = tmp.path().join("l'autre é.pdf");
        std::fs::write(&other, "a longer file than x").unwrap();
        std::fs::copy(&other, &held).unwrap();
        searches.changed(&[Change::Copy {
            from: other,
            to: held.clone(),
        }]);
        idle();
        let told: Vec<Entry> = open
            .rx
            .try_iter()
            .flat_map(|event| match event {
                ListingEvent::Added(entries) | ListingEvent::Updated(entries) => entries,
                _ => Vec::new(),
            })
            .collect();
        assert!(
            told.iter()
                .any(|e| size(e) == Some(20) && score(e) == Some(f64::from(0.5_f32))),
            "read again, its score kept: {told:?}"
        );

        let from = root.join(on_disk("l'été \"bills\".pdf"));
        let moved = result_at(&open, &from);
        let replaced = result_at(&open, &held);
        std::fs::rename(&from, &held).unwrap();
        searches.changed(&[Change::Rename {
            from,
            to: held.clone(),
        }]);
        idle();
        let told: Vec<ListingEvent> = open.rx.try_iter().collect();
        assert_eq!(ids_at(&open, &held).len(), 1, "one row: {told:?}");
        assert_eq!(open.path_of(replaced), None, "the file replaced goes");
        assert!(
            told.iter().any(|event| matches!(
                event,
                ListingEvent::Renamed(pairs)
                    if pairs.iter().any(|(id, e)| *id == moved
                        && score(e) == Some(f64::from(0.9_f32)))
            )),
            "{told:?}"
        );
    }

    /// The stand-in index of meaning, saying `coverage` of every root it
    /// is asked of (none where `None`).
    struct Covering(Meaning, Option<Coverage>);

    impl skwir_core::hints::HintProvider for Covering {
        fn id(&self) -> &'static str {
            "covering"
        }
        fn candidates(&self, _: &str, _: &str, _: &Path, _: &CancelToken) -> Option<Vec<PathBuf>> {
            None
        }
        fn coverage(&self, key: &str, _: &Path) -> Option<Coverage> {
            self.1.clone().filter(|_| key == skwir_core::hints::MEANING)
        }
        fn unread(&self, key: &str, root: &Path) -> u64 {
            self.0.unread(key, root)
        }
        fn scored(
            &self,
            key: &str,
            value: &str,
            root: &Path,
            limit: usize,
            cancel: &CancelToken,
        ) -> Option<Vec<(PathBuf, f32)>> {
            self.0.scored(key, value, root, limit, cancel)
        }
    }

    /// A search by meaning never says more of its index than it covers
    /// (`docs/invariants/indexes.md`): where none says it covers the root
    /// (it ranks what it read below), what it ranks is listed, not
    /// covered; the holes of one that covers it are said left out; one
    /// whose hole is the root covers none of it; one that covers it and has
    /// not read it says so; and one that ranks only files elsewhere lists
    /// nothing, not covered, with no error.
    #[test]
    fn a_search_by_meaning_says_what_its_index_does_not_cover() {
        let (tmp, root, ranked) = meaning_tree();
        let real = skwir_core::os_path::canonical(&root).unwrap();
        let all = scores_of(&[
            "l'été \"bills\".pdf",
            "it's a bill.txt",
            "sub dir ü/deep ü.pdf",
            "near é.pdf",
        ]);
        let open_covering = |ranked: Vec<(PathBuf, f32)>, coverage: Option<Coverage>| {
            let hints = Arc::new(skwir_core::hints::Hints::default());
            let meaning = Meaning { ranked, gate: None };
            hints.register("test", Arc::new(Covering(meaning, coverage)));
            open_hinted(&root, "about:bills", Arc::default(), hints).0
        };

        let open = open_covering(ranked.clone(), None);
        let (found, rests_on, left_out) = said(&open, &root);
        assert_eq!(found, all, "what it has, listed");
        let rests_on = rests_on.expect("said");
        assert_eq!(rests_on.proof, Proof::NotCovered(Why::Outside));
        assert_eq!(rests_on.by.english(), "the index of meaning");
        assert_eq!(left_out, Some(0));

        std::fs::create_dir(root.join("privé l'été")).unwrap();
        let as_of = Coverage {
            holes: vec![Hole {
                path: real.join("privé l'été"),
                why: Why::Private,
            }],
            ..Coverage::as_of(Some(meaning_as_of()))
        };
        let open = open_covering(ranked.clone(), Some(as_of));
        let (found, rests_on, left_out) = said(&open, &root);
        assert_eq!(found, all);
        let rests_on = rests_on.expect("said");
        assert_eq!(
            rests_on.proof,
            Proof::AsOf {
                at: Some(meaning_as_of())
            }
        );
        assert_eq!(rests_on.unread, 1204);
        assert_eq!(left_out, Some(1), "its hole left out");

        let none = Coverage {
            holes: vec![Hole {
                path: real.clone(),
                why: Why::Denied,
            }],
            ..Coverage::as_of(Some(meaning_as_of()))
        };
        let open = open_covering(ranked.clone(), Some(none));
        let (found, rests_on, _) = said(&open, &root);
        assert_eq!(found, all);
        assert_eq!(
            rests_on.expect("said").proof,
            Proof::NotCovered(Why::Denied)
        );

        // One covering the root that has not read it yet (its model
        // fetched since, or changed): not read, never "outside".
        let unread = Coverage {
            names: Proof::NotCovered(Why::Unread),
            attrs: Proof::NotCovered(Why::Unread),
            holes: Vec::new(),
        };
        let open = open_covering(ranked, Some(unread));
        let (found, rests_on, left_out) = said(&open, &root);
        assert_eq!(found, all, "what it has, listed");
        let rests_on = rests_on.expect("said");
        assert_eq!(rests_on.proof, Proof::NotCovered(Why::Unread));
        assert_eq!((rests_on.unread, left_out), (0, Some(0)));

        let elsewhere = skwir_core::os_path::canonical(tmp.path())
            .unwrap()
            .join("ailleurs é.pdf");
        std::fs::write(&elsewhere, "x").unwrap();
        let open = open_covering(vec![(elsewhere, 0.9)], None);
        let (found, rests_on, _) = said(&open, &root);
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            rests_on.expect("said").proof,
            Proof::NotCovered(Why::Outside)
        );
    }

    /// A stand-in index of meaning giving each search a ranking of its
    /// own, each held until the test lets it go: what tells two runs of
    /// one search apart.
    struct Rankings {
        each: Mutex<VecDeque<(Vec<(PathBuf, f32)>, Receiver<()>)>>,
        asked: crossbeam_channel::Sender<()>,
    }

    impl skwir_core::hints::HintProvider for Rankings {
        fn id(&self) -> &'static str {
            "rankings"
        }
        fn candidates(&self, _: &str, _: &str, _: &Path, _: &CancelToken) -> Option<Vec<PathBuf>> {
            None
        }
        fn scored(
            &self,
            key: &str,
            _: &str,
            _: &Path,
            _: usize,
            _: &CancelToken,
        ) -> Option<Vec<(PathBuf, f32)>> {
            if key != skwir_core::hints::MEANING {
                return None;
            }
            let (ranked, release) = self.each.lock().pop_front()?;
            self.asked.send(()).unwrap();
            release.recv().unwrap();
            Some(ranked)
        }
    }

    /// A run of a search by meaning ended (F5) while its index ranks holds
    /// nothing of its ranking once the index answers: the run after keeps
    /// its own, whichever answers last.
    #[test]
    fn a_search_by_meaning_asked_again_keeps_the_new_ranking() {
        let (_tmp, root, ranked) = meaning_tree();
        let (asked, asked_rx) = crossbeam_channel::unbounded();
        let (first, first_rx) = crossbeam_channel::bounded(1);
        let (second, second_rx) = crossbeam_channel::bounded(1);
        let hints = Arc::new(skwir_core::hints::Hints::default());
        hints.register(
            "test",
            Arc::new(Rankings {
                each: Mutex::new(VecDeque::from([
                    (Vec::new(), first_rx),
                    (ranked, second_rx),
                ])),
                asked,
            }),
        );
        let (open, _) = open_hinted(&root, "about:bills", Arc::default(), hints);
        asked_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        open.refresh();
        asked_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        second.send(()).unwrap();
        let (found, ..) = said(&open, &root);
        assert_eq!(found.len(), 4, "{found:?}");
        first.send(()).unwrap();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let ranking: BTreeMap<String, f64> = open
            .shared
            .results
            .lock()
            .ranking
            .iter()
            .filter_map(|(path, ranked)| {
                let name = path.strip_prefix(&root).ok()?.to_string_lossy();
                Some((name.into_owned(), ranked.score))
            })
            .filter(|(name, _)| found.contains_key(name))
            .collect();
        assert_eq!(ranking, found, "the second run's ranking kept");
    }

    /// A stand-in for the system's index of names (`hints::NAME`): what it
    /// names (real paths), noting each key and value it is asked and the
    /// token it was asked under; where it is `held`, answering only once
    /// the test lets it, whatever its token says, as a service that hangs.
    struct SystemNamed {
        named: Vec<PathBuf>,
        asked: Arc<Mutex<Vec<(String, String)>>>,
        tokens: Arc<Mutex<Vec<CancelToken>>>,
        held: Option<crossbeam_channel::Receiver<()>>,
        /// Whether it says it answers names (`answers_names`).
        names: bool,
    }

    impl SystemNamed {
        fn new(named: Vec<PathBuf>, asked: &Arc<Mutex<Vec<(String, String)>>>) -> Self {
            SystemNamed {
                named,
                asked: Arc::clone(asked),
                tokens: Arc::default(),
                held: None,
                names: true,
            }
        }
    }

    impl skwir_core::hints::HintProvider for SystemNamed {
        fn id(&self) -> &'static str {
            "named"
        }
        fn answers_names(&self) -> bool {
            self.names
        }
        fn candidates(
            &self,
            key: &str,
            value: &str,
            _: &Path,
            cancel: &CancelToken,
        ) -> Option<Vec<PathBuf>> {
            self.asked.lock().push((key.to_owned(), value.to_owned()));
            self.tokens.lock().push(cancel.clone());
            if let Some(held) = &self.held {
                let _ = held.recv();
            }
            (key == skwir_core::hints::NAME).then(|| self.named.clone())
        }
    }

    /// What the system's index named, once it answered, is considered by
    /// the first thread of the walk to pass, as the walk would find it: a
    /// match sent, one that does not match left out, the walk told to skip
    /// what it stated; one the walk sent already neither stated again nor
    /// sent twice; and the answer taken once.
    #[test]
    fn what_the_systems_index_answered_is_considered_once_beside_the_walk() {
        let tmp = home_tempdir();
        let root = tmp.path().join(on_disk("aside é"));
        std::fs::create_dir_all(&root).unwrap();
        for name in ["an invoice.pdf", "invoice.txt", "invoice 2.pdf"] {
            std::fs::write(root.join(name), "x").unwrap();
        }
        let real = skwir_core::os_path::canonical(&root).unwrap();
        let mut query = lang::parse("name:*invoice*.pdf").unwrap();
        query.root = root.clone();
        let ctx = OpenContext {
            scheduler: skwir_core::scheduler::Scheduler::new(1),
            cancel: CancelToken::new(),
            batch_size: 64,
            waker: None,
            metadata: Arc::default(),
            fields: Arc::default(),
            hints: Arc::default(),
            names: Arc::default(),
            companions: Arc::default(),
            hidden_shown: false,
            reads: skwir_core::location::Needs::Nothing,
            folders_only: false,
        };
        let (tx, rx) = ctx.channel();
        let cancel = CancelToken::new();
        let shared = Shared {
            me: Weak::new(),
            tx,
            root: root.clone(),
            rule: Arc::new(|| Arc::new(LeftOut::none())),
            lane: Mutex::new(None),
            real_root: Mutex::new(None),
            results: Mutex::default(),
            tickets: Tickets::default(),
            walk: Mutex::new(cancel.clone()),
            lifetime: cancel.clone(),
            first: None,
            unlooked: AtomicBool::new(false),
            typing: Mutex::new(Typing::No),
            pages: Mutex::default(),
            ctx,
            counted: Counted::default(),
        };
        let batcher = Batcher::new(&shared, &cancel, 0);
        let deferred = Deferred::new(&shared, &query, &batcher);
        let below = shared.below(&query);
        let _ = batcher.once_each.set(Mutex::default());
        // The walk found one first.
        let walked = root.join("invoice 2.pdf");
        consider(
            &query,
            &walked,
            (OsStr::new("invoice 2.pdf"), Known::Kind(EntryKind::File)),
            &batcher,
            &deferred,
            &mut Statter::default(),
        );
        let (tell, answer) = crossbeam_channel::bounded(1);
        tell.send(Some(
            ["an invoice.pdf", "invoice.txt", "invoice 2.pdf"]
                .iter()
                .map(|name| real.join(name))
                .collect(),
        ))
        .unwrap();
        let aside = Aside {
            asking: cancel.child(),
            answer,
            taken: AtomicBool::new(false),
            named: std::sync::OnceLock::new(),
            real_root: real.clone(),
            threads: 1,
        };
        let none = HashSet::new();
        aside.consider_once_answered(&query, &below, &none, &batcher, &deferred);
        // Taken once: a later pass considers nothing again.
        tell.send(Some(vec![real.join("an invoice.pdf")])).unwrap();
        aside.consider_once_answered(&query, &below, &none, &batcher, &deferred);
        deferred.finish();
        batcher.finish();
        let mut sent: Vec<String> = rx
            .try_iter()
            .filter_map(|event| match event {
                ListingEvent::Added(batch) => Some(batch),
                _ => None,
            })
            .flatten()
            .map(|entry| entry.name.to_string_lossy().into_owned())
            .collect();
        sent.sort();
        assert_eq!(sent, ["an invoice.pdf", "invoice 2.pdf"], "each once");
        assert!(aside.considered(&root.join("an invoice.pdf")));
        assert!(
            aside.considered(&root.join("invoice.txt")),
            "stated, left out"
        );
        assert!(!aside.considered(&walked), "sent before: not stated again");
    }

    /// Where no hint provider answers names (Linux's), a search by name
    /// asks none for them: nothing is started beside the walk.
    #[test]
    fn a_search_by_name_asks_names_only_of_what_answers_them() {
        let tmp = home_tempdir();
        let root = tmp.path().join("no names");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("an invoice.pdf"), "x").unwrap();
        let asked = Arc::default();
        let hints = Arc::new(skwir_core::hints::Hints::default());
        hints.register(
            "test",
            Arc::new(SystemNamed {
                names: false,
                ..SystemNamed::new(Vec::new(), &asked)
            }),
        );
        let (open, _) = open_hinted(&root, "name:*invoice*.pdf", Arc::default(), hints);
        assert_eq!(names_found(&open), ["an invoice.pdf"]);
        assert!(asked.lock().is_empty(), "{:?}", asked.lock());
    }

    /// The names a search sends until it is complete, as many times as
    /// each is sent.
    fn names_found(open: &QueryLocation) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut found = Vec::new();
        loop {
            match open
                .rx
                .recv_deadline(deadline)
                .expect("the search completes")
            {
                ListingEvent::Added(batch) => {
                    found.extend(batch.iter().map(|e| e.name.to_string_lossy().into_owned()));
                }
                ListingEvent::Complete => break,
                ListingEvent::Error(e) => panic!("{e}"),
                _ => {}
            }
        }
        found.sort();
        found
    }

    /// A search by name that no names index answers asks the system's
    /// index, beside the walk, for the longest part every match's name
    /// holds: what it names is matched as any other file, one that does not
    /// match left out, and the walk finds what it missed, each file once.
    /// The walk may end before the index is asked: then it is not.
    #[test]
    fn a_search_by_name_considers_what_the_systems_index_names_beside_the_walk() {
        let tmp = home_tempdir();
        let root = tmp.path().join(on_disk("it's \"bills\" é"));
        std::fs::create_dir_all(root.join("below")).unwrap();
        for name in [
            "l'été invoice.pdf",
            "below/an invoice é.pdf",
            "invoice.txt",
            "other.pdf",
        ] {
            std::fs::write(root.join(name), "x").unwrap();
        }
        let real = skwir_core::os_path::canonical(&root).unwrap();
        let asked = Arc::default();
        let hints = Arc::new(skwir_core::hints::Hints::default());
        hints.register(
            "test",
            Arc::new(SystemNamed::new(
                // Not the one below: the walk finds it.
                ["l'été invoice.pdf", "invoice.txt", "other.pdf"]
                    .iter()
                    .map(|name| real.join(name))
                    .collect(),
                &asked,
            )),
        );
        let expr = "name:*invoice*.pdf";
        assert_eq!(
            lang::parse(expr).unwrap().hinted_name().as_deref(),
            Some("invoice")
        );
        let (open, _) = open_hinted(&root, expr, Arc::default(), hints);
        assert_eq!(
            names_found(&open),
            ["an invoice é.pdf", "l'été invoice.pdf"]
        );
        let asked = asked.lock().clone();
        assert!(
            asked.is_empty()
                || asked == [(skwir_core::hints::NAME.to_owned(), "invoice".to_owned())],
            "{asked:?}"
        );
    }

    /// The system's index that never answers (its service hung) holds no
    /// search: the walk finds every match and the search completes, and
    /// the index, where it was asked, is given up on as the walk ends.
    #[test]
    fn a_system_index_that_does_not_answer_holds_no_search() {
        let tmp = home_tempdir();
        let root = tmp.path().join(on_disk("it's \"held\" é"));
        std::fs::create_dir_all(root.join("below")).unwrap();
        for name in ["l'été invoice.pdf", "below/an invoice é.pdf", "other.pdf"] {
            std::fs::write(root.join(name), "x").unwrap();
        }
        let real = skwir_core::os_path::canonical(&root).unwrap();
        let asked = Arc::default();
        let (release, held) = crossbeam_channel::unbounded();
        let mut named = SystemNamed::new(vec![real.join("l'été invoice.pdf")], &asked);
        named.held = Some(held);
        let tokens = Arc::clone(&named.tokens);
        let hints = Arc::new(skwir_core::hints::Hints::default());
        hints.register("test", Arc::new(named));
        let (open, _) = open_hinted(&root, "name:*invoice*.pdf", Arc::default(), hints);
        assert_eq!(
            names_found(&open),
            ["an invoice é.pdf", "l'été invoice.pdf"]
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        while !tokens.lock().iter().all(CancelToken::is_cancelled) {
            assert!(Instant::now() < deadline, "the index is given up on");
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(release);
    }

    /// What the system's index names while the walk runs is sent once,
    /// whichever reached it first: it names every match of a tree the walk
    /// is still in once its first matches are sent.
    #[test]
    fn what_the_systems_index_names_while_the_walk_runs_is_sent_once() {
        let tmp = home_tempdir();
        let root = tmp.path().join(on_disk("it's \"both\" é"));
        let mut expected = Vec::new();
        let mut named = Vec::new();
        for folder in 0..40 {
            let dir = root.join(format!("d{folder}"));
            std::fs::create_dir_all(&dir).unwrap();
            for file in 0..50 {
                let name = format!("l'été invoice {folder}-{file}.pdf");
                std::fs::write(dir.join(&name), "x").unwrap();
                std::fs::write(dir.join(format!("other {folder}-{file}.pdf")), "x").unwrap();
                named.push(dir.join(&name));
                expected.push(name);
            }
        }
        expected.sort();
        let real = skwir_core::os_path::canonical(&root).unwrap();
        let named = named
            .iter()
            .map(|path| real.join(path.strip_prefix(&root).unwrap()))
            .collect();
        let asked = Arc::default();
        let (release, held) = crossbeam_channel::unbounded();
        let mut system = SystemNamed::new(named, &asked);
        system.held = Some(held);
        let hints = Arc::new(skwir_core::hints::Hints::default());
        hints.register("test", Arc::new(system));
        let (open, _) = open_hinted(&root, "name:*invoice*.pdf", Arc::default(), hints);
        // Let it answer once the walk sent its first matches.
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut found = Vec::new();
        loop {
            match open
                .rx
                .recv_deadline(deadline)
                .expect("the search completes")
            {
                ListingEvent::Added(batch) => {
                    found.extend(batch.iter().map(|e| e.name.to_string_lossy().into_owned()));
                    let _ = release.send(());
                }
                ListingEvent::Complete => break,
                ListingEvent::Error(e) => panic!("{e}"),
                _ => {}
            }
        }
        found.sort();
        assert_eq!(found.len(), expected.len(), "each once");
        assert_eq!(found, expected);
    }

    /// A stand-in index of meaning ranking `ranked` (real paths) for any
    /// words, as of a time, noting each limit it is asked for; held as it
    /// ranks for more than `gate`'s first until the test lets it go.
    struct Deep {
        ranked: Vec<(PathBuf, f32)>,
        limits: Arc<Mutex<Vec<usize>>>,
        gate: Option<(
            usize,
            crossbeam_channel::Sender<()>,
            crossbeam_channel::Receiver<()>,
        )>,
    }

    impl skwir_core::hints::HintProvider for Deep {
        fn id(&self) -> &'static str {
            "deep"
        }
        fn candidates(&self, _: &str, _: &str, _: &Path, _: &CancelToken) -> Option<Vec<PathBuf>> {
            None
        }
        fn coverage(&self, key: &str, _: &Path) -> Option<Coverage> {
            (key == skwir_core::hints::MEANING).then(|| Coverage::as_of(Some(meaning_as_of())))
        }
        fn scored(
            &self,
            key: &str,
            _: &str,
            _: &Path,
            limit: usize,
            _: &CancelToken,
        ) -> Option<Vec<(PathBuf, f32)>> {
            if key != skwir_core::hints::MEANING {
                return None;
            }
            self.limits.lock().push(limit);
            if let Some((above, asked, release)) = &self.gate
                && limit > *above
            {
                asked.send(()).unwrap();
                release.recv().unwrap();
            }
            Some(self.ranked.iter().take(limit).cloned().collect())
        }
    }

    /// The score the stand-in gives the file at `rank`: each lower than
    /// the one before.
    fn deep_score(rank: usize) -> f32 {
        1.0 - rank as f32 / 10_000.0
    }

    /// The name of the PDF at `i` among [`deep_tree`]'s ([`on_disk`]).
    fn bill(i: usize) -> String {
        on_disk(&format!("bill {i} \"ü\".pdf"))
    }

    /// `notes` text files ranked first, then `bills` PDFs, below a root
    /// whose name holds quotes and accents, as do theirs ([`on_disk`]): the
    /// folder, the root, and what the stand-in ranks.
    fn deep_tree(notes: usize, bills: usize) -> (tempfile::TempDir, PathBuf, Vec<(PathBuf, f32)>) {
        let tmp = home_tempdir();
        let root = tmp.path().join(on_disk("it's \"bills\" é"));
        std::fs::create_dir_all(&root).unwrap();
        let real = skwir_core::os_path::canonical(&root).unwrap();
        let names = (0..notes)
            .map(|i| format!("note {i} l'été.txt"))
            .chain((0..bills).map(bill));
        let ranked = names
            .enumerate()
            .map(|(rank, name)| {
                std::fs::write(root.join(&name), "x").unwrap();
                (real.join(name), deep_score(rank))
            })
            .collect();
        (tmp, root, ranked)
    }

    /// Open `expr` below `root` on the stand-in ranking `ranked`: the
    /// search and the limits its index is asked for.
    fn open_deep(
        root: &Path,
        expr: &str,
        ranked: Vec<(PathBuf, f32)>,
    ) -> (Arc<QueryLocation>, Arc<Mutex<Vec<usize>>>) {
        let limits = Arc::default();
        let deep = Deep {
            ranked,
            limits: Arc::clone(&limits),
            gate: None,
        };
        let hints = Arc::new(skwir_core::hints::Hints::default());
        hints.register("test", Arc::new(deep));
        (open_hinted(root, expr, Arc::default(), hints).0, limits)
    }

    /// The `n` best PDFs of [`deep_tree`] below `notes` text files, with
    /// their scores.
    fn best_bills(notes: usize, n: usize) -> BTreeMap<String, f64> {
        (0..n)
            .map(|i| {
                let score = f64::from(deep_score(notes + i));
                (bill(i), score)
            })
            .collect()
    }

    /// A search by meaning shows the best files that pass its other terms,
    /// however many nearer ones do not: its index asked again for four
    /// times as many while too few passed, each file read once, the
    /// ranking let go of past the last file kept. Where enough pass at
    /// once, it is asked once.
    #[test]
    fn a_search_by_meaning_shows_the_best_that_pass_however_deep() {
        let (_tmp, root, ranked) = deep_tree(300, 250);
        let (open, limits) = open_deep(&root, "about:bills ext:pdf", ranked.clone());
        let (found, rests_on) = scored(&open, &root);
        assert_eq!(found, best_bills(300, MEANING_LIMIT), "the 200 best PDFs");
        assert_eq!(*limits.lock(), [MEANING_LIMIT, 4 * MEANING_LIMIT]);
        assert_eq!(
            count(&open.shared.counted.read_by_meaning),
            550,
            "each once"
        );
        let rests_on = rests_on.expect("said");
        assert_eq!(
            rests_on.proof,
            Proof::AsOf {
                at: Some(meaning_as_of())
            }
        );
        assert_eq!(rests_on.nearest, None, "enough passed");
        let results = open.shared.results.lock();
        assert_eq!(results.most_ranked, 550, "all it ranks, while it ran");
        let held: std::collections::BTreeSet<&Path> =
            results.ranking.keys().map(PathBuf::as_path).collect();
        let shown: std::collections::BTreeSet<&Path> =
            results.by_id.values().map(|path| &**path).collect();
        assert_eq!(held, shown, "once complete, the ranks of what it shows");
        assert_eq!(held.len(), MEANING_LIMIT);
        drop(results);

        let (open, limits) = open_deep(&root, "about:bills", ranked);
        let (found, _) = scored(&open, &root);
        assert_eq!(found.len(), MEANING_LIMIT);
        assert!(
            found.keys().all(|name| name.starts_with("note ")),
            "{found:?}"
        );
        assert_eq!(*limits.lock(), [MEANING_LIMIT], "enough at once");
        assert_eq!(count(&open.shared.counted.read_by_meaning), MEANING_LIMIT);
    }

    /// A search by meaning stops asking once its index gives fewer files
    /// than asked: it ranks no more. What passed is shown, or nothing, and
    /// the search completes, saying what it rests on.
    #[test]
    fn a_search_by_meaning_asks_no_more_once_its_index_ranks_no_more() {
        let (_tmp, root, ranked) = deep_tree(245, 5);
        let (open, limits) = open_deep(&root, "about:bills ext:pdf", ranked.clone());
        let (found, rests_on) = scored(&open, &root);
        assert_eq!(found, best_bills(245, 5), "every PDF it ranks");
        assert_eq!(*limits.lock(), [MEANING_LIMIT, 4 * MEANING_LIMIT]);
        assert_eq!(rests_on.expect("said").nearest, None, "it ranks no more");

        let (open, limits) = open_deep(&root, "about:bills ext:odt", ranked);
        let (found, rests_on) = scored(&open, &root);
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(*limits.lock(), [MEANING_LIMIT, 4 * MEANING_LIMIT]);
        assert_eq!(rests_on.expect("said").nearest, None, "it ranks no more");
    }

    /// A search by meaning where few files pass asks its index no deeper
    /// than [`MEANING_DEEPEST`], its fifth round, and holds no more of its
    /// ranking: where that round gave as many as it asked (the index may
    /// rank more), its answer says how many of the nearest it looked at
    /// (`RestsOn::nearest`), more may pass; where the index ranked fewer
    /// than asked, it says nothing of it.
    #[test]
    fn a_search_by_meaning_asks_no_deeper_than_its_cap_and_says_more_may_pass() {
        let tmp = home_tempdir();
        let root = tmp.path().join(on_disk("l'été \"é\""));
        std::fs::create_dir_all(&root).unwrap();
        let real = skwir_core::os_path::canonical(&root).unwrap();
        let there = bill(0);
        std::fs::write(root.join(&there), "x").unwrap();
        // The one file there ranked first, then `hidden` hidden files the
        // search leaves out (no `hidden:yes`), each left before it is
        // stat-ed: none of those passes, every round asks for more.
        let ranking = |hidden: usize| -> Vec<(PathBuf, f32)> {
            std::iter::once((real.join(&there), deep_score(0)))
                .chain((1..=hidden).map(|rank| {
                    let name = format!(".hidden {rank} ü.pdf");
                    (real.join(name), deep_score(rank))
                }))
                .collect()
        };
        assert_eq!(MEANING_DEEPEST, 51_200);
        // The last asks for one more than it holds.
        let rounds = [200, 800, 3_200, 12_800, 51_201];
        // Tens of thousands of paths ranked, each round: seconds in a debug
        // build, more under Wine.
        let within = Duration::from_secs(120);

        let (open, limits) = open_deep(&root, "about:bills", ranking(MEANING_DEEPEST));
        let (found, rests_on) = scored_within(&open, &root, within);
        assert_eq!(
            found,
            BTreeMap::from([(there.clone(), f64::from(deep_score(0)))])
        );
        assert_eq!(*limits.lock(), rounds, "no deeper");
        let results = open.shared.results.lock();
        assert_eq!(
            results.most_ranked, MEANING_DEEPEST,
            "what the index ranks past it never held"
        );
        assert_eq!(results.ranking.len(), 1, "once complete, the one shown");
        drop(results);
        let rests_on = rests_on.expect("said");
        let deepest = Nearest {
            count: 51_200,
            gone: false,
        };
        assert_eq!(rests_on.nearest, Some(deepest), "more may pass");
        assert_eq!(
            rests_on.proof,
            Proof::AsOf {
                at: Some(meaning_as_of())
            }
        );

        // Exactly as many ranked as it holds at most: the last round given
        // fewer than it asked, the index ranks no more.
        let (open, limits) = open_deep(&root, "about:bills", ranking(MEANING_DEEPEST - 1));
        let (found, rests_on) = scored_within(&open, &root, within);
        assert_eq!(found.len(), 1);
        assert_eq!(*limits.lock(), rounds);
        assert_eq!(open.shared.results.lock().most_ranked, MEANING_DEEPEST);
        assert_eq!(rests_on.expect("said").nearest, None, "it ranks no more");
    }

    /// A stand-in index of meaning that ranks `0`'s files once, then goes
    /// away (its plugin turned off): asked for more, it answers nothing.
    struct Leaves(Vec<(PathBuf, f32)>);

    impl skwir_core::hints::HintProvider for Leaves {
        fn id(&self) -> &'static str {
            "leaves"
        }
        fn candidates(&self, _: &str, _: &str, _: &Path, _: &CancelToken) -> Option<Vec<PathBuf>> {
            None
        }
        fn coverage(&self, key: &str, _: &Path) -> Option<Coverage> {
            (key == skwir_core::hints::MEANING).then(|| Coverage::as_of(Some(meaning_as_of())))
        }
        fn scored(
            &self,
            key: &str,
            _: &str,
            _: &Path,
            limit: usize,
            _: &CancelToken,
        ) -> Option<Vec<(PathBuf, f32)>> {
            (key == skwir_core::hints::MEANING && limit <= MEANING_LIMIT)
                .then(|| self.0.iter().take(limit).cloned().collect())
        }
    }

    /// A search by meaning whose index goes away between rounds, before
    /// enough passed, shows what it gave and says how many of the nearest
    /// it looked at, and that its index went: more may pass, which a
    /// search finds once it answers again (review r5, R5-3).
    #[test]
    fn a_search_by_meaning_whose_index_goes_away_says_more_may_pass() {
        let (_tmp, root, ranked) = deep_tree(150, 250);
        let hints = Arc::new(skwir_core::hints::Hints::default());
        hints.register("test", Arc::new(Leaves(ranked)));
        let (open, _) = open_hinted(&root, "about:bills ext:pdf", Arc::default(), hints);
        let (found, rests_on) = scored(&open, &root);
        assert_eq!(found, best_bills(150, 50), "what the first round gave");
        let gone = Nearest {
            count: 200,
            gone: true,
        };
        assert_eq!(rests_on.expect("said").nearest, Some(gone), "more may pass");
    }

    /// Once a search by meaning's run is complete, its ranking holds the
    /// ranks of the files it shows alone (ADR-094, amended 2026-12-09): a
    /// result renamed takes its rank along, one a plan took out comes
    /// back with it on Undo, and another ranked file a plan makes pass is
    /// no longer added (F5 asks the index again).
    #[test]
    fn a_search_by_meaning_keeps_the_ranks_of_what_it_shows() {
        let (tmp, root, ranked) = deep_tree(300, 250);
        let hints = Arc::new(skwir_core::hints::Hints::default());
        let deep = Deep {
            ranked,
            limits: Arc::default(),
            gate: None,
        };
        hints.register("test", Arc::new(deep));
        let (open, location) = open_hinted(&root, "about:bills ext:pdf", Arc::default(), hints);
        assert_eq!(scored(&open, &root).0, best_bills(300, MEANING_LIMIT));
        assert_eq!(open.shared.results.lock().ranking.len(), MEANING_LIMIT);
        let searches = followed(&open, location);
        let idle = || assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let told = || -> Vec<ListingEvent> { open.rx.try_iter().collect() };

        // A result renamed takes its rank along.
        let (from, to) = (root.join(bill(3)), root.join(on_disk("bill 3 \"é\".pdf")));
        let id = result_at(&open, &from);
        std::fs::rename(&from, &to).unwrap();
        searches.changed(&[Change::Rename {
            from,
            to: to.clone(),
        }]);
        idle();
        let renamed: Vec<(EntryId, Entry)> = told()
            .into_iter()
            .flat_map(|event| match event {
                ListingEvent::Renamed(pairs) => pairs,
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(renamed.len(), 1, "{renamed:?}");
        assert_eq!(renamed[0].0, id);
        assert_eq!(score(&renamed[0].1), Some(f64::from(deep_score(303))));
        let results = open.shared.results.lock();
        assert!(results.ranking.contains_key(&to));
        assert_eq!(results.ranking.len(), MEANING_LIMIT);
        drop(results);

        // One a plan took out keeps its rank where it was: put back, it
        // shows again with it.
        let gone = root.join(bill(5));
        let gone_id = result_at(&open, &gone);
        let aside = tmp.path().join("aside é.pdf");
        std::fs::rename(&gone, &aside).unwrap();
        searches.changed(&[Change::Trash { path: gone.clone() }]);
        idle();
        assert!(
            told()
                .iter()
                .any(|event| matches!(event, ListingEvent::Removed(ids) if *ids == [gone_id]))
        );
        std::fs::rename(&aside, &gone).unwrap();
        searches.changed(&[Change::Restore { path: gone.clone() }]);
        idle();
        let back: Vec<Entry> = told()
            .into_iter()
            .flat_map(|event| match event {
                ListingEvent::Added(entries) => entries,
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(back.len(), 1, "{back:?}");
        assert_eq!(open.path_of(back[0].id), Some(gone));
        assert_eq!(score(&back[0]), Some(f64::from(deep_score(305))));

        // Another file it ranked, which a plan makes pass: not added.
        let (note, pdf) = (root.join("note 0 l'été.txt"), root.join("note 0 l'été.pdf"));
        std::fs::rename(&note, &pdf).unwrap();
        searches.changed(&[Change::Rename {
            from: note,
            to: pdf.clone(),
        }]);
        idle();
        let after = told();
        assert!(
            !after.iter().any(|event| matches!(
                event,
                ListingEvent::Added(_) | ListingEvent::Renamed(_) | ListingEvent::Updated(_)
            )),
            "{after:?}"
        );
        let results = open.shared.results.lock();
        assert!(!results.by_path.contains_key(pdf.as_path()));
        assert_eq!(results.ranking.len(), MEANING_LIMIT);
    }

    /// Open `expr` below `root` on the stand-in ranking `ranked`, read by
    /// `metadata`, its index held as it is asked for more than
    /// [`MEANING_LIMIT`] (the second round) until let go: the search, its
    /// location, the receiver said the second round asks, and what lets
    /// it go.
    fn open_deep_gated(
        root: &Path,
        expr: &str,
        ranked: Vec<(PathBuf, f32)>,
        metadata: Arc<skwir_core::metadata::MetadataProviders>,
    ) -> (
        Arc<QueryLocation>,
        Location,
        crossbeam_channel::Receiver<()>,
        crossbeam_channel::Sender<()>,
    ) {
        let (asked, asked_rx) = crossbeam_channel::bounded(1);
        let (release, release_rx) = crossbeam_channel::bounded(1);
        let deep = Deep {
            ranked,
            limits: Arc::default(),
            gate: Some((MEANING_LIMIT, asked, release_rx)),
        };
        let hints = Arc::new(skwir_core::hints::Hints::default());
        hints.register("test", Arc::new(deep));
        let (open, location) = open_hinted(root, expr, metadata, hints);
        (open, location, asked_rx, release)
    }

    /// What was added among `events`.
    fn added(events: impl IntoIterator<Item = ListingEvent>) -> Vec<Entry> {
        events
            .into_iter()
            .flat_map(|event| match event {
                ListingEvent::Added(entries) => entries,
                _ => Vec::new(),
            })
            .collect()
    }

    /// A ranked file a plan makes pass while a search by meaning's run
    /// goes on is shown with its score, however late its recheck's read
    /// ends: the run, complete meanwhile, keeps the ranks of what a recheck
    /// still reads (ADR-094, amended 2026-12-09, 2).
    #[test]
    fn a_ranked_file_a_plan_makes_pass_while_the_run_goes_on_is_shown() {
        let (_tmp, root, ranked) = deep_tree(300, 250);
        let (note, pdf) = (root.join("note 0 l'été.txt"), root.join("note 0 l'été.pdf"));
        let (metadata, read_there, let_read) = held_at("note 0 l'été.pdf");
        let (open, location, asked, release) =
            open_deep_gated(&root, "about:bills ext:pdf NOT tag:Work", ranked, metadata);
        // The second round asks its index: the run goes on.
        asked.recv_timeout(Duration::from_secs(10)).unwrap();
        std::fs::rename(&note, &pdf).unwrap();
        followed(&open, location).changed(&[Change::Rename {
            from: note,
            to: pdf.clone(),
        }]);
        // Its recheck reads the file where the plan put it, held there
        // until the run is complete.
        read_there.recv_timeout(Duration::from_secs(10)).unwrap();
        release.send(()).unwrap();
        assert_eq!(scored(&open, &root).0, best_bills(300, MEANING_LIMIT));
        let_read.send(()).unwrap();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let shown = added(open.rx.try_iter());
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert_eq!(open.path_of(shown[0].id), Some(pdf));
        assert_eq!(score(&shown[0]), Some(f64::from(deep_score(0))));
    }

    /// A result a search by meaning showed in an early round, which a plan
    /// takes out while later rounds go on, keeps its rank for an Undo once
    /// the run is complete: put back, it shows again with its score
    /// (ADR-094, amended 2026-12-09, 2).
    #[test]
    fn a_result_a_plan_takes_out_while_the_run_goes_on_comes_back_on_undo() {
        let (tmp, root, ranked) = deep_tree(150, 250);
        let (open, location, asked, release) =
            open_deep_gated(&root, "about:bills ext:pdf", ranked, Arc::default());
        // The first round showed the 50 PDFs it ranks; the second asks.
        asked.recv_timeout(Duration::from_secs(10)).unwrap();
        let searches = followed(&open, location);
        let gone = root.join(bill(5));
        let gone_id = result_at(&open, &gone);
        let aside = tmp.path().join("aside é.pdf");
        std::fs::rename(&gone, &aside).unwrap();
        searches.changed(&[Change::Trash { path: gone.clone() }]);
        wait_for(
            &open,
            |event| matches!(event, ListingEvent::Removed(ids) if *ids == [gone_id]),
        );
        release.send(()).unwrap();
        scored(&open, &root);
        // Undone once the run is complete.
        std::fs::rename(&aside, &gone).unwrap();
        searches.changed(&[Change::Restore { path: gone.clone() }]);
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let back = added(open.rx.try_iter());
        assert_eq!(back.len(), 1, "{back:?}");
        assert_eq!(open.path_of(back[0].id), Some(gone));
        assert_eq!(score(&back[0]), Some(f64::from(deep_score(155))));
    }

    /// `bills` PDFs ranked in that order, the first `inside` in a folder
    /// below the root (names with quotes, accents and apostrophes,
    /// [`on_disk`]): the tempdir, the root, the folder's name, and what the
    /// stand-in ranks.
    fn bills_in_a_folder(
        bills: usize,
        inside: usize,
    ) -> (tempfile::TempDir, PathBuf, String, Vec<(PathBuf, f32)>) {
        let tmp = home_tempdir();
        let root = tmp.path().join(on_disk("it's \"bills\" é"));
        let folder = on_disk("Impôts \"l'été\"");
        std::fs::create_dir_all(root.join(&folder)).unwrap();
        let real = skwir_core::os_path::canonical(&root).unwrap();
        let ranked = (0..bills)
            .map(|rank| {
                let name = if rank < inside {
                    Path::new(&folder).join(bill(rank))
                } else {
                    PathBuf::from(bill(rank))
                };
                std::fs::write(root.join(&name), "x").unwrap();
                (real.join(name), deep_score(rank))
            })
            .collect();
        (tmp, root, folder, ranked)
    }

    /// A folder holding results of a search by meaning, trashed once its
    /// run is complete and put back (Undo), shows them again with their
    /// scores: what a change puts back reads the ranked files below it,
    /// not the folder alone, which no index ranks.
    #[test]
    fn a_folder_of_results_put_back_shows_them_again() {
        let (tmp, root, folder, ranked) = bills_in_a_folder(10, 2);
        let hints = Arc::new(skwir_core::hints::Hints::default());
        let deep = Deep {
            ranked,
            limits: Arc::default(),
            gate: None,
        };
        hints.register("test", Arc::new(deep));
        let (open, location) = open_hinted(&root, "about:bills ext:pdf", Arc::default(), hints);
        assert_eq!(scored(&open, &root).0.len(), 10);
        let searches = followed(&open, location);
        let inside = root.join(&folder);
        let mut ids = vec![
            result_at(&open, &inside.join(bill(0))),
            result_at(&open, &inside.join(bill(1))),
        ];
        ids.sort();
        let aside = tmp.path().join("aside l'été");
        std::fs::rename(&inside, &aside).unwrap();
        searches.changed(&[Change::Trash {
            path: inside.clone(),
        }]);
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let mut removed: Vec<EntryId> = open
            .rx
            .try_iter()
            .flat_map(|event| match event {
                ListingEvent::Removed(ids) => ids,
                _ => Vec::new(),
            })
            .collect();
        removed.sort();
        assert_eq!(removed, ids);

        std::fs::rename(&aside, &inside).unwrap();
        searches.changed(&[Change::Restore {
            path: inside.clone(),
        }]);
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let back: BTreeMap<PathBuf, Option<f64>> = added(open.rx.try_iter())
            .iter()
            .map(|entry| (open.path_of(entry.id).unwrap(), score(entry)))
            .collect();
        assert_eq!(
            back,
            BTreeMap::from([
                (inside.join(bill(0)), Some(f64::from(deep_score(0)))),
                (inside.join(bill(1)), Some(f64::from(deep_score(1)))),
            ])
        );
    }

    /// What a search by meaning keeps of its ranking once its run is
    /// complete is bounded by its results, whatever plans did while it ran
    /// (review r5, R5-2): a folder trashed meanwhile keeps the ranks of the
    /// results it held alone, for an Undo, never of every file ranked
    /// below it; a folder moved meanwhile, whose files a recheck read
    /// again, keeps none past those it shows, each let go of once read.
    /// Put back once the run is complete, the folder trashed shows its
    /// results again with their scores.
    #[test]
    fn a_run_keeps_no_ranks_of_what_plans_moved_or_took_away_but_its_results() {
        use std::collections::BTreeSet;
        let tmp = home_tempdir();
        let root = tmp.path().join(on_disk("it's \"bills\" é"));
        let (trashed, moved) = (on_disk("Impôts \"l'été\""), on_disk("Projets ü"));
        for folder in [&trashed, &moved] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        let real = skwir_core::os_path::canonical(&root).unwrap();
        // Two PDFs in each folder ranked first, then a hundred notes in
        // each, then PDFs beside them: the first round shows the four,
        // and the second, asked while the plans run, the rest.
        let names: Vec<PathBuf> = (0..2)
            .map(|i| Path::new(&trashed).join(bill(i)))
            .chain((2..4).map(|i| Path::new(&moved).join(bill(i))))
            .chain((0..200).map(|i| {
                let folder = if i < 100 { &trashed } else { &moved };
                Path::new(folder).join(format!("note {i} l'été.txt"))
            }))
            .chain((4..50).map(|i| PathBuf::from(bill(i))))
            .collect();
        let ranked = names
            .iter()
            .enumerate()
            .map(|(rank, name)| {
                std::fs::write(root.join(name), "x").unwrap();
                (real.join(name), deep_score(rank))
            })
            .collect();
        let (open, location, asked, release) =
            open_deep_gated(&root, "about:bills ext:pdf", ranked, Arc::default());
        asked.recv_timeout(Duration::from_secs(10)).unwrap();
        // What the first round told, all of it before the second asked.
        while open.rx.try_recv().is_ok() {}
        let searches = followed(&open, location);
        let (gone, went) = (root.join(&trashed), root.join(&moved));
        let gone_ids = [
            result_at(&open, &gone.join(bill(0))),
            result_at(&open, &gone.join(bill(1))),
        ];
        let moved_to = root.join(on_disk("Projets \"2\" ü"));
        let aside = tmp.path().join("aside l'été");
        std::fs::rename(&gone, &aside).unwrap();
        std::fs::rename(&went, &moved_to).unwrap();
        searches.changed(&[
            Change::Trash { path: gone.clone() },
            Change::Move {
                from: went,
                to: moved_to.clone(),
            },
        ]);
        // One recheck: what it took out is said before what it told where
        // the plan put it (a folder moved keeps its files' entries: told
        // again, not renamed).
        let deadline = Instant::now() + Duration::from_secs(10);
        let (mut removed, mut told) = (Vec::new(), 0);
        while told < 2 {
            match open.rx.recv_deadline(deadline).expect("the recheck tells") {
                ListingEvent::Removed(ids) => removed.extend(ids),
                ListingEvent::Renamed(pairs) => told += pairs.len(),
                ListingEvent::Added(entries) => told += entries.len(),
                _ => {}
            }
        }
        assert_eq!(told, 2);
        removed.sort();
        let mut taken = gone_ids.to_vec();
        taken.sort();
        assert_eq!(removed, taken);
        release.send(()).unwrap();
        scored(&open, &root);
        let results = open.shared.results.lock();
        let kept: BTreeSet<PathBuf> = results.ranking.keys().cloned().collect();
        let shown: BTreeSet<PathBuf> = results.by_id.values().map(|p| p.to_path_buf()).collect();
        assert_eq!(shown.len(), 48, "the moved two and the 46 beside");
        let expected: BTreeSet<PathBuf> = shown
            .iter()
            .cloned()
            .chain([gone.join(bill(0)), gone.join(bill(1))])
            .collect();
        assert_eq!(kept, expected);
        assert!(results.rereading.is_empty());
        drop(results);

        std::fs::rename(&aside, &gone).unwrap();
        searches.changed(&[Change::Restore { path: gone.clone() }]);
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        let back: BTreeMap<PathBuf, Option<f64>> = added(open.rx.try_iter())
            .iter()
            .map(|entry| (open.path_of(entry.id).unwrap(), score(entry)))
            .collect();
        assert_eq!(
            back,
            BTreeMap::from([
                (gone.join(bill(0)), Some(f64::from(deep_score(0)))),
                (gone.join(bill(1)), Some(f64::from(deep_score(1)))),
            ])
        );
    }

    /// A search by meaning ended while its index is asked for more asks
    /// no more, and sends nothing after: no rows, no proof, no end.
    #[test]
    fn a_search_by_meaning_ended_between_rounds_asks_no_more() {
        let tmp = home_tempdir();
        let root = tmp.path().join(on_disk("l'été \"é\""));
        std::fs::create_dir_all(&root).unwrap();
        let real = skwir_core::os_path::canonical(&root).unwrap();
        // Gone since the index saw them: none passes, every round asks
        // for more.
        let ranked = (0..2000)
            .map(|rank| (real.join(format!("gone {rank} ü.pdf")), deep_score(rank)))
            .collect();
        let limits = Arc::default();
        let (asked, asked_rx) = crossbeam_channel::bounded(1);
        let (release, release_rx) = crossbeam_channel::bounded(1);
        let deep = Deep {
            ranked,
            limits: Arc::clone(&limits),
            gate: Some((MEANING_LIMIT, asked, release_rx)),
        };
        let hints = Arc::new(skwir_core::hints::Hints::default());
        hints.register("test", Arc::new(deep));
        let (open, _) = open_hinted(&root, "about:bills", Arc::default(), hints);
        asked_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        open.close();
        release.send(()).unwrap();
        assert!(open.shared.ctx.scheduler.wait_idle(Duration::from_secs(10)));
        assert_eq!(*limits.lock(), [MEANING_LIMIT, 4 * MEANING_LIMIT]);
        let sent: Vec<ListingEvent> = open.rx.try_iter().collect();
        assert!(
            !sent.iter().any(|event| matches!(
                event,
                ListingEvent::Added(_) | ListingEvent::Complete | ListingEvent::RestsOn(_)
            )),
            "{sent:?}"
        );
    }
}
