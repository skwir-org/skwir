//! Locations and streaming listings.
//!
//! A location is a string: a path, or `scheme:rest` for anything a plugin
//! provides (queries, trash, recent, ...). Opening one yields an
//! [`OpenLocation`] that streams [`ListingEvent`]s over a channel. The UI
//! applies them to a [`Listing`] (or its own model) and never waits.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::hash::BuildHasher as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crossbeam_channel::{Receiver, Sender};
use serde::{Deserialize, Serialize};

use crate::cancel::CancelToken;
use crate::entry::{Entry, EntryId, FileId};
use crate::grouping::{Group, Sort, SortStamp, Span};
use crate::os_path::PathArg;
use crate::scheduler::{Priority, Scheduler};
use crate::words::Words;

/// The scheme used for plain filesystem paths.
pub const PATH_SCHEME: &str = "path";

/// A parsed location string.
///
/// A path location keeps its exact path: a name that is not valid UTF-8 has
/// no faithful string form, so `rest` then holds a display form and the path
/// itself travels beside it (serialized as bytes, see [`crate::os_path`]).
/// Build path locations with [`Location::from_path`] and read them with
/// [`Location::path`]; never round-trip one through `to_string`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Location {
    /// `path` for filesystem paths, otherwise a plugin's scheme.
    pub scheme: Arc<str>,
    /// Everything after the scheme; the path itself for `path` (a display
    /// form when the path is not valid UTF-8).
    pub rest: String,
    /// The exact path, only when `rest` cannot hold it.
    #[serde(default, rename = "path", skip_serializing_if = "Option::is_none")]
    raw: Option<PathArg>,
}

impl Location {
    /// A location of a plugin's `scheme`.
    pub fn new(scheme: &str, rest: impl Into<String>) -> Self {
        Location {
            scheme: scheme.into(),
            rest: rest.into(),
            raw: None,
        }
    }

    /// Parse `s`. Absolute or relative paths, `~`, and `scheme:rest` are all accepted.
    /// A single letter before the colon is treated as a Windows drive, not a scheme.
    pub fn parse(s: &str) -> Self {
        if let Some((scheme, rest)) = s.split_once(':')
            && scheme.len() > 1
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Location::new(scheme, rest);
        }
        Location::new(PATH_SCHEME, s)
    }

    /// [`Location::parse`] for text that arrived as an OS string (a command
    /// argument, see [`crate::os_path`]): what is not UTF-8 can only be a path.
    pub fn parse_os(s: &OsStr) -> Self {
        match s.to_str() {
            Some(text) => Location::parse(text),
            None => Location::from_path(s),
        }
    }

    /// A path location, exact whatever bytes the path holds.
    pub fn from_path(p: impl AsRef<Path>) -> Self {
        let p = p.as_ref();
        match p.to_str() {
            Some(text) => Location::new(PATH_SCHEME, text),
            None => Location {
                scheme: PATH_SCHEME.into(),
                rest: p.to_string_lossy().into_owned(),
                raw: Some(PathArg::from(p)),
            },
        }
    }

    pub fn is_path(&self) -> bool {
        &*self.scheme == PATH_SCHEME
    }

    /// Whether `other` is the same place: a folder by its path (`~` and the
    /// exact bytes resolved), anything else as written.
    pub fn same_place(&self, other: &Location) -> bool {
        match (self.path(), other.path()) {
            (Some(a), Some(b)) => a == b,
            (None, None) => self == other,
            _ => false,
        }
    }

    /// This location as a command's `location` argument, which
    /// `parse_os` reads back as it: a folder's exact path, whatever bytes
    /// it holds, anything else its text.
    pub fn arg(&self) -> PathArg {
        match self.path() {
            Some(path) => PathArg(path),
            None => PathArg(PathBuf::from(self.to_string())),
        }
    }

    /// The filesystem path, with `~` expanded, for `path` locations.
    pub fn path(&self) -> Option<PathBuf> {
        if !self.is_path() {
            return None;
        }
        if let Some(raw) = &self.raw {
            return Some(raw.to_path_buf());
        }
        let r = &self.rest;
        if r == "~" || r.starts_with("~/") || (cfg!(windows) && r.starts_with("~\\")) {
            let home = crate::os_path::home()?;
            return Some(if r == "~" { home } else { home.join(&r[2..]) });
        }
        Some(PathBuf::from(r))
    }
}

/// `text` written into a location's text with what would end it or read
/// otherwise escaped (`%`, `?`, `&`, `=`, `#`, control characters), and
/// bytes that are not UTF-8: the rest stays readable, as typed. A tag's
/// name, a folder's path in a location of a plugin's (`tags:`, `trash:`).
pub fn escape(text: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(text.len());
    for chunk in text.utf8_chunks() {
        for c in chunk.valid().chars() {
            if matches!(c, '%' | '?' | '&' | '=' | '#') || c.is_control() {
                let mut buf = [0u8; 4];
                for b in c.encode_utf8(&mut buf).bytes() {
                    let _ = write!(out, "%{b:02X}");
                }
            } else {
                out.push(c);
            }
        }
        for b in chunk.invalid() {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// The value of a hex digit, any case.
fn hex_digit(c: u8) -> Option<u8> {
    char::from(c)
        .to_digit(16)
        .and_then(|d| u8::try_from(d).ok())
}

/// What `escape` wrote, as bytes again.
pub fn unescape(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        // Two hex digits, nothing else: `from_str_radix` takes a sign too.
        if bytes[i] == b'%'
            && let Some(&[high, low]) = bytes.get(i + 1..i + 3)
            && let (Some(high), Some(low)) = (hex_digit(high), hex_digit(low))
        {
            out.push(high << 4 | low);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_path() {
            f.write_str(&self.rest)
        } else {
            write!(f, "{}:{}", self.scheme, self.rest)
        }
    }
}

/// What a listing's answer rests on when an index gave it, not a walk
/// (ADR-050, ADR-150): which index, and how far its names are proven. A
/// search of `/` that plocate answers is as of its database's update, so
/// what was made, renamed or removed since is not in it; one skwird
/// answers is live or checked, the files as they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestsOn {
    /// What answered: "plocate's database", said where it is shown.
    pub by: Words,
    /// How far its answer is proven: live, checked or as of a time; not
    /// covered only for a search by meaning, which has no walk to fall
    /// back on and lists what its index ranks below a root it has not
    /// read all of (ADR-094, 5). Elsewhere a walk answers there, and
    /// rests on nothing.
    pub proof: crate::coverage::Proof,
    /// The files the answer did not look into: those an index could not
    /// read (`HintProvider::unread`), and, under the index of contents, those
    /// it named that the search could not read either (past what it
    /// reads, denied, a line too long). Said where it is shown.
    pub unread: u64,
    /// How many of the files its index ranks nearest a search by meaning
    /// looked at, where it asked no deeper (ADR-094, amended 2026-12-09)
    /// while the index may rank more and fewer than the answer shows at
    /// most passed its other terms: more may pass past them. Said where it
    /// is shown, with why it looked no further. `None` for every other
    /// answer.
    pub nearest: Option<Nearest>,
}

/// How far a search by meaning looked among the files its index ranks
/// nearest, where more may pass past them (`RestsOn::nearest`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nearest {
    /// How many it looked at.
    pub count: u64,
    /// Its index went away while it was asked for more (its plugin turned
    /// off, the folder no longer indexed): more is found once it answers
    /// again. Else it asked as deep as it asks (`MEANING_DEEPEST`), and a
    /// smaller folder or other words find more.
    pub gone: bool,
}

/// What an open location streams. Every variant is a batch.
#[derive(Clone, Debug)]
pub enum ListingEvent {
    /// New entries, or for an id already present its replacement. A
    /// replacement that carries no stat under the same name (a re-listing)
    /// keeps the metadata the listing already has.
    Added(Vec<Entry>),
    /// Entries whose name, kind, or metadata changed. Ids the listing does
    /// not hold are ignored: a late stat must not resurrect a removed entry.
    Updated(Vec<Entry>),
    /// Entries that no longer exist here.
    Removed(Vec<EntryId>),
    /// Entries asked for (`OpenLocation::hydrate`) that are there and
    /// cannot be read: a folder that cannot be opened, a stat refused. They
    /// are answered, so nothing waits for them: what was known of each
    /// stands, and one known nothing of is read without facts
    /// (`keys::UNREAD`). Ids the listing does not hold are ignored.
    Unreadable(Vec<EntryId>),
    /// Entries renamed: each the entry an id now is, under its new name
    /// (a file's name changed, its file the same). The listing tells its
    /// holders the old id is the new one (`Listing::take_renamed`), so a
    /// selection follows it. An id the listing does not hold arrives as an
    /// addition.
    Renamed(Vec<(EntryId, Entry)>),
    /// The initial listing is complete; further events come from watching.
    Complete,
    /// The listing failed or was interrupted.
    Error(ListingError),
    /// The location itself changed, not what it lists: the folder's
    /// permissions, times or attributes (its tags). Whoever describes the
    /// location reads it again (`Listing::itself_version`).
    Changed,
    /// What the answer rests on: an index, as far as it proves it, or
    /// `None` for the files as a walk finds them. Said by each run of a
    /// listing that may rest on either, so a run that walks takes back
    /// what an earlier one said.
    RestsOn(Option<RestsOn>),
    /// The names index a run walked the folders for want of: one that
    /// would have answered below the root, its program not installed
    /// (`names::NameIndex::absent`), said where the answer is. `None` from
    /// every other run: an index answered, another covered it (the tags'),
    /// the query is none an index of names is asked, none is missing, or
    /// none would have answered there (a server's folder). Said by each run
    /// of a search, so a run takes back what an earlier one said.
    WalkedWithout(Option<crate::names::Absent>),
    /// Some of its entries say where a search matched in them
    /// (`keys::MATCHED`), which its trail does not say they all may
    /// ([`Trail::matches`]): the archives among the files a search finds by
    /// their tags, whose pages are read after (ADR-186). It stays so.
    SaysMatches,
    /// How many folders below the root a walk left out (ADR-125: the list
    /// of `walks::LeftOut`, caches, trash, network mounts), said so rather
    /// than silently. Said by each run of a listing that walks, none
    /// included, so a run takes back what an earlier one said.
    LeftOut(usize),
    /// The location is reached at another, which is shown instead, in
    /// its place in the history: an address connected to a mount shows
    /// the mounted folder (ADR-077). Sent once, as the last event.
    Redirect(Location),
    /// The folder listed moved, and the listing followed it: it lists it
    /// at this path from now on. A path location is then reached there:
    /// its holder shows it at that address, in its place in the history,
    /// with what it opened in place inside it (`Listing::moved_to`).
    Moved(PathBuf),
}

/// Called after events are queued so a sleeping UI can wake and pump.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// What a provider gets when a location is opened.
#[derive(Clone)]
pub struct OpenContext {
    pub scheduler: Scheduler,
    pub cancel: CancelToken,
    /// Preferred batch size for `Added` events.
    pub batch_size: usize,
    /// Wake hook; providers should send through [`OpenContext::channel`] which calls it.
    pub waker: Option<Waker>,
    /// Metadata providers to run after stat (see [`crate::metadata`]).
    pub metadata: Arc<crate::metadata::MetadataProviders>,
    /// Fields read on demand (see [`crate::fields`]): a search's `near:`.
    pub fields: Arc<crate::fields::Fields>,
    /// Indexes a search asks first (see [`crate::hints`]): a `tag:`.
    pub hints: Arc<crate::hints::Hints>,
    /// Indexes of names a search asks whether they cover its root (see
    /// [`crate::names`], ADR-150): skwird's, plocate's.
    pub names: Arc<crate::names::NameIndexes>,
    /// Files beside a file (see [`crate::companions`]): a listing marks
    /// them.
    pub companions: Arc<crate::companions::Companions>,
    /// Whether the pane it is opened for shows hidden files; no pane, no.
    /// A search that does not say follows it
    /// ([`LocationProvider::follows_hidden`]).
    pub hidden_shown: bool,
    /// How much of each entry the order of the pane it is opened for reads
    /// (`SortSpec::needs`: sorted or grouped by a date, a size, an owner;
    /// by a rating, tags). A folder then reads that much of every entry
    /// before it says it is complete, so that it appears in that order at
    /// once rather than moving as each entry is read (ADR-120, amended):
    /// a stat alone for a date (ADR-121, amended 2026-11-24), what the
    /// providers say read after, of what is drawn, as in any listing. A
    /// provider that cannot leaves it to the view's hydration, as without
    /// it; no pane, nothing.
    pub reads: Needs,
    /// Whether the pane it is opened for lists folders alone (the Folders
    /// pane, ADR-154): a provider that can leaves out what is no folder as
    /// it lists and as it is told of changes, so a folder of many files
    /// holds its folders alone. One that cannot sends them all; the pane
    /// takes no file (`Pane::is_folders`).
    pub folders_only: bool,
}

impl OpenContext {
    /// An event channel whose sender wakes the UI after each send.
    pub fn channel(&self) -> (EventSink, Receiver<ListingEvent>) {
        let (tx, rx) = crossbeam_channel::unbounded();
        (
            EventSink {
                out: Arc::new(Out::new(tx, self.waker.clone())),
                keyers: Some(self.scheduler.clone()),
            },
            rx,
        )
    }
}

/// Sender half of a listing channel. Never blocks; wakes the UI.
///
/// The names of what arrives or is renamed are keyed for the order
/// (`Entry::name_key`) before the listing takes them, never on the window's
/// thread: a locale's key costs about 0.36 us, 36 ms a hundred thousand
/// (ADR-139, 15). A batch of many is keyed on one of the scheduler's
/// workers while the provider goes on listing, so a folder's names are
/// keyed beside its reading rather than after it; a few are keyed where
/// they are sent. Events arrive in the order they were sent: one waits
/// for the batches before it to be keyed. The fonts drawing the names'
/// characters, and their metadata's texts, are made ready in the same pass
/// (`glyphs`), on a worker where any was never made ready before: a folder
/// appears whole, its names' fonts included, and no sender waits for a font.
#[derive(Clone)]
pub struct EventSink {
    out: Arc<Out>,
    /// The workers a batch of many names is keyed on; none for a sink
    /// made without a scheduler, which keys where it sends.
    keyers: Option<Scheduler>,
}

/// Fewer names than this are keyed where they are sent: about what
/// handing a batch to a worker costs (a job queued and a worker woken,
/// some microseconds), a few names' keys.
const KEYED_APART: usize = 64;

/// What a sink passes on, and what waits to be.
struct Out {
    tx: Sender<ListingEvent>,
    waker: Option<Waker>,
    waiting: parking_lot::Mutex<Waiting>,
    /// The receiver was found gone.
    gone: std::sync::atomic::AtomicBool,
}

/// Events sent and not yet passed on, in their order: a batch's place is
/// empty while its names are keyed.
#[derive(Default)]
struct Waiting {
    /// The number of the first of them, counted from the sink's first.
    first: u64,
    events: std::collections::VecDeque<Option<ListingEvent>>,
}

impl Out {
    fn new(tx: Sender<ListingEvent>, waker: Option<Waker>) -> Self {
        Out {
            tx,
            waker,
            waiting: parking_lot::Mutex::default(),
            gone: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// Pass `event` on, under the lock of what waits so that nothing
    /// passes it.
    fn pass(&self, event: ListingEvent) {
        if self.tx.send(event).is_err() {
            self.gone.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Pass on what waits first and is ready, then wake the window once.
    fn pass_ready(&self, waiting: &mut Waiting) -> bool {
        let mut passed = false;
        while let Some(Some(_)) = waiting.events.front() {
            if let Some(Some(event)) = waiting.events.pop_front() {
                self.pass(event);
                waiting.first += 1;
                passed = true;
            }
        }
        passed
    }

    fn wake(&self) {
        if let Some(w) = &self.waker {
            w();
        }
    }

    fn is_gone(&self) -> bool {
        self.gone.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// Each name `event` brings keyed for the order (`Entry::name_key`), before
/// the listing takes them.
fn key_names(event: &mut ListingEvent) {
    let key = |entry: &mut Entry| {
        let keyed = crate::collate::sort_key(entry.shown_name());
        entry.name_key.0 = Some(keyed);
    };
    match event {
        ListingEvent::Added(batch) => {
            for entry in batch {
                key(entry);
            }
        }
        ListingEvent::Renamed(pairs) => {
            for (_, entry) in pairs {
                key(entry);
            }
        }
        _ => {}
    }
}

/// The characters whose fonts `event` needs made ready (`glyphs`): of the
/// names it brings and of their metadata's texts, an update's included
/// (ADR-120, 9); none where nothing makes fonts ready.
fn characters_of(event: &ListingEvent) -> Option<crate::glyphs::Characters> {
    let mut characters = crate::glyphs::Characters::collecting()?;
    match event {
        ListingEvent::Added(batch) | ListingEvent::Updated(batch) => {
            for entry in batch {
                characters.add_entry(entry);
            }
        }
        ListingEvent::Renamed(pairs) => {
            for (_, entry) in pairs {
                characters.add_entry(entry);
            }
        }
        _ => {}
    }
    Some(characters)
}

impl EventSink {
    /// Queue an event. Returns false if the receiver is gone (found so by
    /// an event passed on before, where one waits to be keyed).
    ///
    /// A batch of many names is keyed, and its characters handed to make
    /// their fonts ready, on a worker; a few where they are sent, unless
    /// they bring a character never handed over before: making its fonts
    /// ready may rank a language and read a font (milliseconds), and a
    /// sender may hold a lock the window waits for (a folder's names, which
    /// `path_of` reads). An update counts where fonts are made ready.
    pub fn send(&self, mut event: ListingEvent) -> bool {
        let names = match &event {
            ListingEvent::Added(batch) => batch.len(),
            ListingEvent::Renamed(pairs) => pairs.len(),
            _ => 0,
        };
        let texts = match &event {
            ListingEvent::Updated(batch) if crate::glyphs::prepares() => batch.len(),
            _ => names,
        };
        let Some(keyers) = &self.keyers else {
            key_names(&mut event);
            if let Some(characters) = characters_of(&event) {
                characters.prepare();
            }
            return self.pass_here(event);
        };
        // Collected here for a few, handed to the worker with the batch.
        let mut characters = None;
        if names < KEYED_APART && texts < KEYED_APART {
            characters = characters_of(&event).filter(|_| texts > 0);
            if !characters
                .as_mut()
                .is_some_and(crate::glyphs::Characters::keep_new)
            {
                key_names(&mut event);
                return self.pass_here(event);
            }
        }
        let at = {
            let mut waiting = self.out.waiting.lock();
            waiting.events.push_back(None);
            waiting.first + (waiting.events.len() as u64 - 1)
        };
        let out = Arc::clone(&self.out);
        // Never skipped: what is sent after it waits for its place to fill.
        keyers.spawn(
            Priority::Visible,
            "listing.keys",
            CancelToken::new(),
            move || {
                key_names(&mut event);
                if let Some(characters) = characters.or_else(|| characters_of(&event)) {
                    characters.prepare();
                }
                let mut waiting = out.waiting.lock();
                let place = usize::try_from(at - waiting.first).unwrap_or(usize::MAX);
                if let Some(slot) = waiting.events.get_mut(place) {
                    *slot = Some(event);
                }
                let passed = out.pass_ready(&mut waiting);
                drop(waiting);
                if passed {
                    out.wake();
                }
            },
        );
        !self.out.is_gone()
    }

    /// Pass `event` on where it is sent: at once, or after the batches
    /// before it once they are keyed.
    fn pass_here(&self, event: ListingEvent) -> bool {
        let mut waiting = self.out.waiting.lock();
        if waiting.events.is_empty() {
            self.out.pass(event);
            drop(waiting);
            self.out.wake();
        } else {
            waiting.events.push_back(Some(event));
        }
        !self.out.is_gone()
    }
}

/// An opened location. Dropping it (or `close`) stops all work for it.
///
/// The workspace asks `path_of`, `location_of`, `holds` and `close` while it holds
/// its lock, as panes are drawn, selected from and let go of: they answer
/// from what the location already knows, or cancel its work (handing
/// anything slower to a worker), and never take the workspace lock,
/// dispatch a command or wait. `hydrate` and `refresh`, which may start
/// work, are asked without it.
pub trait OpenLocation: Send + Sync {
    fn location(&self) -> &Location;

    /// The event stream. Never blocks the producer: the channel is unbounded.
    fn events(&self) -> &Receiver<ListingEvent>;

    /// Ask for metadata on these entries (lazy stat). Results arrive as `Updated`.
    fn hydrate(&self, ids: &[EntryId], priority: Priority);

    /// Ask for as much of these entries as `needs` says, for an order that
    /// waits for it (`Listing::reading_wanted`, ADR-121 amended): a stat
    /// alone where it reads no more (a date, a size), the providers' pass
    /// left to what asks for it after (`hydrate`, the rows drawn). Every
    /// id is answered, as for `hydrate`. By default all of it, `hydrate`.
    fn read(&self, ids: &[EntryId], needs: Needs, priority: Priority) {
        let _ = needs;
        self.hydrate(ids, priority);
    }

    /// Where this entry lives on disk, if anywhere. Operations need this.
    fn path_of(&self, id: EntryId) -> Option<PathBuf>;

    /// Where a place (`EntryId::is_place`: an entry that is no file)
    /// leads: what opening it shows. Asked of a folder too, which leads
    /// to a location of the provider's when it is not the user's to open
    /// as a folder (a trashed folder stays in the trash, `trash:`); `None`
    /// opens a folder at its path.
    fn location_of(&self, _id: EntryId) -> Option<Location> {
        None
    }

    /// The lane its work runs in, as it found it opening its folder
    /// (ADR-077): its remote's, a link on the way followed (`~/tablet`), the
    /// shared one on this machine. `None` until it knows, and for a
    /// location of files from anywhere (a search, the shelf), each of
    /// which says its own (`fs::reach::Reads`). Answers from memory.
    fn lane(&self) -> Option<crate::scheduler::Lane> {
        None
    }

    /// The folder it lists, and so holds open (its directory, its
    /// watches), when it lists one: a folder's own listing, and one a
    /// location lists through it (a trashed folder's). As the system
    /// resolved it once opened, a link on the way followed: what
    /// `App::release` compares with a volume's mount point, and lets go of
    /// before it is unmounted, whatever its scheme. The folder held now:
    /// one opened again through a link that leads elsewhere holds the
    /// other.
    fn holds(&self) -> Option<std::path::PathBuf> {
        None
    }

    /// The folder its entries are found below when they are found across
    /// the folders under one (a search of a folder): what the Tree view
    /// lays them out under. `None`: its entries stand as they come.
    fn found_under(&self) -> Option<&Path> {
        None
    }

    /// Re-list from scratch (emits `Removed` for gone entries, `Added` for new).
    fn refresh(&self);

    /// Shown again after the pane kept it while it showed another (a
    /// search left, ADR-166): what it lists stands, and what no watch told
    /// meanwhile may be looked for, its rows changed in place (`Added` for
    /// new or changed, `Removed` for gone), never emptied first. Nothing
    /// by default: a watched location is current already.
    fn shown_again(&self) {}

    /// The volume or server holding what it lists was let go of
    /// (`App::volumes_changed`, ADR-149): it lets go of what it holds
    /// open there (a folder's descriptor, which would keep a filesystem
    /// unmounted lazily alive) and fails with `error`; `refresh` or
    /// `reopen` opens it again from its path. Nothing by default.
    fn volume_gone(&self, _error: ListingError) {}

    /// The volume or server holding what it lists is about to be let go
    /// of (`App::release`, ADR-149 amended): it holds nothing open
    /// there from now on (a folder is read by its path), so the unmount is
    /// not refused as busy, and goes on showing what it lists until the
    /// volume goes (`volume_gone`). Whether it holds nothing now: a
    /// location that cannot say (by default) is left, or closed, instead.
    fn hold_nothing(&self) -> bool {
        false
    }

    /// A volume or server was mounted at or above where it lists
    /// (`App::volumes_changed`, ADR-149): where its path leads elsewhere
    /// now (the mount's own folder), it is opened again from it, what it
    /// held open let go of; one opened since the mount was made is left as
    /// it is. What is asked of it meanwhile is answered all the same.
    /// `refresh` by default.
    fn reopen(&self) {
        self.refresh();
    }

    /// Stop listing, stat, and watching.
    fn close(&self);
}

/// Something that can open locations of one scheme.
pub trait LocationProvider: Send + Sync {
    fn scheme(&self) -> &str;
    fn open(&self, location: &Location, ctx: OpenContext) -> anyhow::Result<Arc<dyn OpenLocation>>;

    /// A name for `location` in words (a tab, a message), when the text
    /// after the scheme is not one: "PDF files in Projects" for a search.
    /// What the user or the system named (a tag, a server) is
    /// `Words::as_written`. Answered from the text alone, without I/O: it
    /// is asked while drawing labels.
    fn title(&self, _location: &Location) -> Option<Words> {
        None
    }

    /// `location` as a trail of places, for one that is no folder but
    /// lives in a hierarchy of its own (a tag in its categories): what the
    /// address draws, what Up goes back along. Answered from the text
    /// alone, like `title`. One that gives none reads as a single place,
    /// named as its tab is (`App::trail`): the trash, the shelf.
    fn trail(&self, _location: &Location) -> Option<Trail> {
        None
    }

    /// The bundled symbolic glyph that stands for `location` where it is
    /// named among others (its tab, the history) and in its pane when it
    /// lists nothing: `trash`, `tag`. A folder's when `None`. Answered
    /// from the text alone, like `title`.
    fn icon(&self, _location: &Location) -> Option<&'static str> {
        None
    }

    /// Whether `location` is a search: what it lists are results (counted
    /// so, "Searching…" while it walks), and its text is what the address
    /// edits (its pills, `query.describe`), words typed there editing it
    /// rather than filtering it. Answered from the text alone.
    fn searches(&self, _location: &Location) -> bool {
        false
    }

    /// The order a location is shown in where nothing remembers one
    /// (ADR-132): a search by meaning's, by `SortKey::Score`, its ranking
    /// meaningless in any other. Shown as a remembered order is (from the
    /// first listing on, the pane's own set aside), but never remembered:
    /// a sort chosen there stays the pane's while it shows it, and the
    /// pane's own comes back once it goes elsewhere (`Pane::show_located`).
    /// None, the default: the pane's own. Answered from the text alone.
    fn order(&self, _location: &Location) -> Option<crate::orders::Order> {
        None
    }

    /// The groups `location` is shown with folded where nothing remembers
    /// any (a saved search's, ADR-131, 2), where the pane groups by their
    /// criterion: the pane's own are set aside meanwhile. Answers from
    /// memory.
    fn folded(&self, _location: &Location) -> Option<crate::grouping::FoldedGroups> {
        None
    }

    /// The view `location` is shown in where nothing remembers one, by its
    /// id: a place whose entries are known by their icons asks the grid,
    /// one whose entries read as something else than files a view of its
    /// own ([`crate::registry::ViewRole::Place`], offered there alone).
    /// Shown as a remembered view is (ADR-132): the pane's own set aside,
    /// and back once it goes elsewhere. A pane in the columns, the tree or
    /// a lens stays there, but for a place's own view, which no other shows
    /// alike. A view a folder may remember, chosen there, is that visit's,
    /// unless the place remembers its order. None, the default: the pane's
    /// own. Answered from the text alone.
    fn view(&self, _location: &Location) -> Option<&'static str> {
        None
    }

    /// What the entries of `location` are sorted by, each by the
    /// criterion it is and in the place's own words (ADR-184): the games
    /// by when they were last played, not by when a file was last read.
    /// The sorts offered there are these alone, and nothing groups. None,
    /// the default: every criterion that applies, in its own words.
    /// Answered from the text alone.
    fn criteria(&self, _location: &Location) -> Option<Vec<Criterion>> {
        None
    }

    /// Whether what `location` lists is shown as it comes (ADR-120): a
    /// search's results, and what is gathered from several sources (the
    /// trash of every volume, servers nearby), each an answer of its own,
    /// one slow source not holding back the others. A folder's contents
    /// are shown whole once listed, built and sorted on a worker. By
    /// default, a search's.
    /// Whether what `location` lists depends on whether the pane shows
    /// hidden files (a search that does not say): it is opened again when
    /// the pane's switch moves. Answered from its text alone.
    fn follows_hidden(&self, _location: &Location) -> bool {
        false
    }

    /// Whether `location` shows the hidden entries it lists whatever the
    /// pane's switch says: a search that asked for them (`hidden:true`).
    /// Answered from its text alone.
    fn shows_hidden(&self, _location: &Location) -> bool {
        false
    }

    fn streams(&self, location: &Location) -> bool {
        self.searches(location)
    }

    /// Whether what `location` lists may be handed to another program as
    /// the files a person chose for it (ADR-144, 3): true, but for a place
    /// whose files are not where they were (the trash), which a window
    /// answering another program's dialog offers nowhere. Answered from the
    /// text alone, as `title` is.
    fn gives_files(&self, _location: &Location) -> bool {
        true
    }

    /// Whether `location` lists the files used lately (ADR-144, 7): a
    /// window answering another program's dialog to open files offers it
    /// first among its places, and starts there when nothing names a
    /// folder. Answered from the text alone, as `title` is.
    fn lists_recent(&self, _location: &Location) -> bool {
        false
    }

    /// Whether words typed in the address field can search what `location`
    /// lists, with it as their scope (ADR-098): a folder and its
    /// subfolders, a tag's place and every tag's (ADR-108), Recent's. The
    /// field offers it as one: Ctrl+F there and on its row, its Search
    /// button, the scopes listed (`App::searchable`). Not one words cannot
    /// look in (the trash); a search is edited, not searched within.
    /// Answered from the text alone, like `title`.
    fn searchable(&self, _location: &Location) -> bool {
        false
    }

    /// How deep words typed in the address field look in `location`, a
    /// place that is no folder (ADR-108): the place holding its own
    /// entries, and the same place holding everything within it, each a
    /// location of its provider, both filtered by the words as a folder
    /// is. `None` (the default): a folder's, below which words search its
    /// subfolders. `location` itself is one of the two, as it is written,
    /// the other as the provider writes it, so another spelling of the
    /// place shares one. Answered from the text alone, as `title` is.
    fn depths(&self, _location: &Location) -> Option<Depths> {
        None
    }

    /// `location` as it takes `lens`, the pane's (ADR-107), as `bring`
    /// says, asked before it is opened, from its text as `title` is:
    /// `None` (the default) when the pane filters what it lists by the
    /// lens (a folder, the trash, a tag's place); a location whose own
    /// terms hold one (a search) answers itself with the lens's terms in
    /// them, and the lens it then holds (`None`: its terms are no lens).
    fn lensed(
        &self,
        _location: &Location,
        _lens: Option<&crate::workspace::Lens>,
        _bring: crate::workspace::Bring,
    ) -> Option<(Location, Option<crate::workspace::Lens>)> {
        None
    }

    /// The tags `location` says of every entry it lists, each of which has
    /// them or a tag within them: a tag's place, its tag; a search, the `tag:` terms
    /// every match meets. The views leave them out of each entry's tags,
    /// that tag exactly, never one within it: the place already says it.
    /// Answered from the text alone, like `title`.
    fn tags_shown(&self, _location: &Location) -> Vec<String> {
        Vec::new()
    }

    /// The folders opening `location` reads what is under, as its text
    /// resolves them: a search's root, or what the place it searches
    /// within reads. An agent's call opens it only when none is private
    /// or would reach another machine (`App::open_location`, ADR-044).
    /// Answered from the text alone, like `title`.
    fn folders_read(&self, _location: &Location) -> Vec<PathBuf> {
        Vec::new()
    }

    /// What a pane showing `location` says when it lists nothing, in the
    /// user's words: what the place holds and how it fills ("The shelf is
    /// empty"). Answered from the text alone, like `title`.
    fn empty_state(&self, _location: &Location) -> Option<EmptyState> {
        None
    }

    /// The places inside `location` (a tag's tags), each with where it
    /// leads: what the trail's menus list. Called on a worker.
    fn places(&self, _location: &Location) -> Vec<Crumb> {
        Vec::new()
    }

    /// The places of this scheme that are of `folder` (its tags,
    /// `tags:/?in=folder`), whose trail goes on from it (`Trail::base`):
    /// listed in the folder's menu of what it holds before its folders
    /// (`App::places_in`). `along` is where the trail shown goes on from
    /// `folder`: when it is one of these places as that trail has it
    /// (narrowed), give it as it is, so the menu marks it and choosing it
    /// keeps what narrows it. Answered from the locations alone, without
    /// I/O.
    fn places_of(&self, _folder: &Path, _along: Option<&Location>) -> Vec<Crumb> {
        Vec::new()
    }

    /// What gestures mean in `location`, when its entries are not its own
    /// files (ADR-032). Answered from the text alone, like `title`.
    fn verbs(&self, _location: &Location) -> Verbs {
        Verbs::default()
    }

    /// What `rest`, the text after the scheme being typed in the address
    /// field, can go on with (ADR-070): the name being typed, and every
    /// place it can be at that depth (a tag's tags, for `tags:/Places/Fr`).
    /// The address matches them as it matches a folder's names. `None` for
    /// a scheme whose text is not typed a name at a time (a search).
    /// Called on a worker.
    fn complete(&self, _rest: &str) -> Option<Completions> {
        None
    }
}

/// What a location's text being typed can go on with
/// (`LocationProvider::complete`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Completions {
    /// The part of the text after the scheme being typed: what a
    /// completion's `text` replaces.
    pub range: std::ops::Range<usize>,
    /// That part as a name reads (its escapes undone): what the names are
    /// matched against.
    pub typed: String,
    pub items: Vec<Completion>,
}

/// A place a location's text being typed can go on with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    /// Its name as it reads: what is matched and shown.
    pub label: String,
    /// What replaces the part being typed, as the location's text writes
    /// it (escaped).
    pub text: String,
    /// Where it leads.
    pub location: Location,
    /// What follows it once taken when it holds places of its own, so the
    /// typing goes on inside it (`/`).
    pub inside: Option<char>,
}

/// One place of a trail: its words, and where it leads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Crumb {
    /// What it is called, said where it is drawn; in English to agents
    /// and scripts (ADR-139, 7). What the user or the system named (a
    /// tag, a folder) is as written.
    pub label: Words,
    pub location: Location,
    /// The tag it stands for, by its full name as `keys::PLACE_TAG` names
    /// a place's: the address draws a place as that tag's chip, in its
    /// color, so it never reads as a folder, and a pill in that color,
    /// hollow for the files without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<crate::metadata::TagRef>,
    /// Its entry's name among those of the place before it in its trail,
    /// or of the place whose places it is (`LocationProvider::places`): a
    /// tag's among its category's, a trashed folder's in the trash, where
    /// it is one. What going up selects (`App::name_in_parent`) and the
    /// columns view marks: the name as data, as its label is words, said
    /// where drawn and never read back (ADR-139).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Crumb {
    pub fn new(label: impl Into<Words>, location: Location) -> Self {
        Crumb {
            label: label.into(),
            location,
            tag: None,
            name: None,
        }
    }

    /// A place that is an entry named `name` of the place before it (see
    /// `Crumb::name`), called by that name, a name drawn alone
    /// (`Words::name_alone`: its bidirectional controls shown, never
    /// obeyed).
    pub fn entry(name: impl Into<String>, location: Location) -> Self {
        let name = name.into();
        Crumb {
            name: Some(name.clone()),
            ..Crumb::new(Words::name_alone(name), location)
        }
    }

    /// The crumb, standing for `tag`: one that is its entry says it as a
    /// tag is said (`Words::tag`), its name still the tag's own.
    #[must_use]
    pub fn of_tag(mut self, tag: crate::metadata::TagRef) -> Self {
        if self.name.is_some() {
            self.label = crate::words::Words::tag(tag.name.as_str());
        }
        self.tag = Some(tag);
        self
    }
}

/// A location that is no folder, read as a trail of places
/// (`LocationProvider::trail`): a tag location reads `Home › Tags ›
/// Places › France`, then what narrows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trail {
    /// The folder it is of, drawn first as that folder's own trail: the
    /// folder whose tags a tag location shows. What Up goes to from the
    /// first crumb.
    pub base: Option<PathBuf>,
    /// The places it is in, outermost first; the last is itself.
    pub crumbs: Vec<Crumb>,
    /// What narrows it ("with family"), each with where it leads without
    /// it: a pill after the crumbs, whose × goes there. Kept while going
    /// up and down the crumbs.
    pub filters: Vec<Crumb>,
    /// How it can show otherwise, for the View menu ("Include Sub-Tags").
    pub toggles: Vec<Toggle>,
    /// The place shown holds places of its own (a tag its tags, the
    /// trash its trashed folders, which `LocationProvider::places`
    /// lists): the trail ends with the chevron that lists them. A place
    /// that holds only files (the shelf, Recent) has none.
    pub holds_places: bool,
    /// What it lists is in one folder (a trashed folder's files): the list
    /// has no Folder column, which says where files from many are.
    pub one_folder: bool,
    /// Its entries say where a search's terms matched in them
    /// (`keys::MATCHED`, ADR-178): the Matched detail applies.
    pub matches: bool,
}

/// What a location says when it lists nothing
/// (`LocationProvider::empty_state`), said where it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmptyState {
    /// What is so: "The trash is empty".
    pub title: Words,
    /// What fills it, or the way out: "Files moved to the trash wait
    /// here…".
    pub detail: Words,
}

impl EmptyState {
    pub fn new(title: impl Into<Words>, detail: impl Into<Words>) -> Self {
        EmptyState {
            title: title.into(),
            detail: detail.into(),
        }
    }
}

/// A way a location can show otherwise, for the View menu: its words,
/// whether it does now, and where it leads switched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toggle {
    /// What its menu item says, said where it is drawn.
    pub label: Words,
    pub on: bool,
    pub location: Location,
}

impl Trail {
    /// Where Up goes from the location: the crumb before the last, else
    /// the folder it is of.
    pub fn parent(&self) -> Option<Location> {
        match self.crumbs.len() {
            0 | 1 => self.base.as_ref().map(Location::from_path),
            n => Some(self.crumbs[n - 2].location.clone()),
        }
    }
}

/// A gesture's words and command (`Verbs`).
#[derive(Clone, Debug, PartialEq)]
pub struct Verb {
    /// What a menu item says: "Remove from “France”", said where it is
    /// drawn.
    pub title: Words,
    pub command: crate::command::Invocation,
}

impl Verb {
    pub fn new(title: impl Into<Words>, command: crate::command::Invocation) -> Self {
        Verb {
            title: title.into(),
            command,
        }
    }
}

/// A sort as a place words it (`LocationProvider::criteria`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Criterion {
    pub key: SortKey,
    /// What a menu calls it there: "Last played".
    pub title: Words,
}

impl Criterion {
    pub fn new(key: SortKey, title: impl Into<Words>) -> Self {
        Criterion {
            key,
            title: title.into(),
        }
    }
}

/// What gestures mean in a location whose entries are not its own files,
/// but files kept elsewhere it lists (a tag's, the shelf's) and places
/// (ADR-032). Each `None` keeps what it means in a folder; a gesture with
/// no meaning in such a location does nothing there. The commands it
/// gives say what they act on: `pane` (that pane's selection) is added
/// when they run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Verbs {
    /// Opening an entry here (Enter, a double click, `open`), where that
    /// is not showing where it leads: an application starts. Run with
    /// `pane` and `ids`, the entries opened. What is listed is then no file
    /// to a person: it is neither copied, cut nor renamed there. Opening
    /// where one leads stays beside it: a new tab, the address.
    pub open: Option<crate::command::Invocation>,
    /// Files dropped or pasted here: run with `pane` (the pane they are
    /// dragged from: its selection, and where they are) or `entries`
    /// (another application's files, or those of the clipboard with
    /// `from`, where they were cut or copied, and `places`, the places
    /// it holds), and `move` when they were cut or dragged without Ctrl.
    /// A tag's gives them its tag, and moved from another tag takes that
    /// one off; tags dropped go into it.
    pub drop: Option<crate::command::Invocation>,
    /// Taking the selection out: the Delete key there (`take_out`), and a
    /// menu item of these words. The files stay where they are: a tag's
    /// takes its tag off them, the shelf's unshelves them. Move to Trash
    /// keeps its meaning beside it.
    pub remove: Option<Verb>,
    /// Making a new place here: New Folder's key and menu item ("New
    /// Tag…").
    pub create: Option<Verb>,
    /// Renaming the place this location is, for its entry where it is
    /// listed (F2): run with the new name as `to`.
    pub rename: Option<Verb>,
    /// What Quick filters offer within it (a tag's place: the tags within
    /// its tag), shown by themselves there.
    pub quick_filters: Option<QuickFilters>,
    /// Copying the place this location is into a folder, for its entry
    /// dropped or pasted there: run with `dest`. A tag's makes a folder of
    /// its files there.
    pub export: Option<crate::command::Invocation>,
    /// Its files are the trash's, put back where they came from by this
    /// (run with `pane`): a menu item for them. Move to Trash does not
    /// apply to them, and Delete deletes them for good, after asking. It
    /// keeps files, not copies of them: files copied are refused here
    /// (pasted after Copy, the split's Copy), as GNOME's Files refuses
    /// them, and a drag puts them in the trash whatever keys are held.
    pub restore: Option<crate::command::Invocation>,
    /// Buttons of its own in its pane's row, after the view's: the shelf's
    /// Move and Copy to the other pane, the trash's Empty Trash.
    pub tools: Vec<Tool>,
}

/// A button a location puts in its pane's row (`Verbs::tools`). It acts
/// on what the location lists, so it can be pressed only while that is
/// something, and where its `pane` says it can.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    /// The bundled symbolic glyph it shows (as `LocationProvider::icon`).
    pub icon: &'static str,
    /// What it does, its tooltip: "Empty Trash…", said where it is drawn.
    pub title: Words,
    /// Run with `pane` added (`ToolPane`): a command that takes it, as
    /// commands refuse an argument they do not take.
    pub command: crate::command::Invocation,
    /// The pane it is run with, as `pane`.
    pub pane: ToolPane,
}

/// The pane a `Tool` is run with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolPane {
    /// The pane showing the location.
    Shown,
    /// The other pane of the split, a folder its files go to: pressed only
    /// while the window is split and that pane shows a folder, so never
    /// when both show the shelf.
    OtherFolder,
}

impl Tool {
    pub fn new(
        icon: &'static str,
        title: impl Into<Words>,
        command: crate::command::Invocation,
        pane: ToolPane,
    ) -> Self {
        Tool {
            icon,
            title: title.into(),
            command,
            pane,
        }
    }
}

/// A place's two depths (`LocationProvider::depths`, ADR-108): what the
/// address field's switch shows for each, and says of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Depths {
    /// The place holding its own entries (a tag's: the files tagged with
    /// it exactly, and the tags within it).
    pub here: Location,
    /// The place holding everything within it (a tag's: every file of
    /// every tag within it too).
    pub below: Location,
    /// What the switch says of each (`This tag`, `With sub-tags`), said
    /// where it is drawn.
    pub here_label: Words,
    pub below_label: Words,
}

/// What Quick filters offer within a location by itself (a tag's place):
/// the tags every file listed has, whose tags within are offered. A choice
/// changes the pane's lens (ADR-107), as anywhere.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuickFilters {
    /// The tags every file listed has.
    pub tags: Vec<String>,
}

/// The setting that puts folders before files, whatever the sort
/// (`SortSpec::folders_first`): on by default; off, they are sorted
/// together. Where no folder remembers its own (ADR-132, amended
/// 2026-12-16).
pub const FOLDERS_FIRST: &str = "core.folders_first";

/// The setting that says where hidden entries stand among the others,
/// whatever the sort (`SortSpec::hidden_place`, [`HiddenPlace`]): among
/// them by default. Where no folder remembers its own (ADR-132, amended
/// 2026-12-16).
pub const HIDDEN_PLACE: &str = "core.hidden_place";

/// Where hidden entries (`Entry::is_hidden`: a name starting with a dot,
/// the system's mark, a hidden folder they were found in) stand among the
/// others: sorted with them, before them or after them, whatever the sort
/// and its direction. While folders come first, within folders and within
/// files: hidden folders, folders, hidden files, files.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum HiddenPlace {
    /// Sorted with the others: a name starting with a dot happens to come
    /// before letters and digits by name, A to Z.
    #[default]
    Among,
    First,
    Last,
}

impl HiddenPlace {
    pub const ALL: [HiddenPlace; 3] = [HiddenPlace::Among, HiddenPlace::First, HiddenPlace::Last];

    /// Its name, as the setting and the `sort` command write it.
    pub fn as_str(self) -> &'static str {
        match self {
            HiddenPlace::Among => "among",
            HiddenPlace::First => "first",
            HiddenPlace::Last => "last",
        }
    }

    /// What it is called, as the setting and the View menu offer it.
    pub fn words(self) -> Words {
        match self {
            HiddenPlace::Among => crate::words!(
                hidden_place_among = "Among the others",
                note = "A choice of Where hidden files go: hidden files and folders are sorted with the others."
            ),
            HiddenPlace::First => crate::words!(
                hidden_place_first = "First",
                note = "A choice of Where hidden files go: before the other files (and folders before the other folders)."
            ),
            HiddenPlace::Last => crate::words!(
                hidden_place_last = "Last",
                note = "A choice of Where hidden files go: after the other files (and folders after the other folders)."
            ),
        }
    }

    /// The place `name` names ([`HiddenPlace::as_str`]).
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|place| place.as_str() == name)
    }

    /// Where an entry stands for it, hidden or not: the lower first.
    fn tier(self, hidden: bool) -> u8 {
        match self {
            HiddenPlace::Among => 0,
            HiddenPlace::First => u8::from(!hidden),
            HiddenPlace::Last => u8::from(hidden),
        }
    }
}

/// How entries are arranged beside what they are sorted by: folders
/// first, and where hidden entries stand. The user's settings in their
/// windows, the dialogs' own in theirs (ADR-145), given every pane, which
/// shows them unless the folder shown remembers its own (ADR-132, amended
/// 2026-12-16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arranged {
    pub folders_first: bool,
    pub hidden_place: HiddenPlace,
}

impl Default for Arranged {
    fn default() -> Self {
        Arranged::of(SortSpec::default())
    }
}

impl Arranged {
    /// How `sort` arranges its entries.
    pub fn of(sort: SortSpec) -> Self {
        Arranged {
            folders_first: sort.folders_first,
            hidden_place: sort.hidden_place,
        }
    }

    /// `sort` arranged so.
    #[must_use]
    pub fn on(self, sort: SortSpec) -> SortSpec {
        SortSpec {
            folders_first: self.folders_first,
            hidden_place: self.hidden_place,
            ..sort
        }
    }
}

/// How much of an entry an order reads beyond what its listing says
/// (ADR-121, amended 2026-11-24): of a criterion (`SortKey::needs`), of
/// an order (`SortSpec::needs`, the most of its sort's and its groups').
/// Each reads what the one before it does: the providers run over what a
/// stat found. An order by a stat alone waits for no more, its folder
/// complete once its entries are stat-ed (`OpenContext::reads`), what the
/// providers say read after, of what is drawn, as in any listing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Needs {
    /// What a listing says: a name, a kind, a type, an extension.
    #[default]
    Nothing,
    /// What a stat finds: a size, a date, an owner
    /// (`Metadata::is_hydrated`).
    Stat,
    /// What the metadata providers read after the stat: tags, a rating
    /// (`Metadata::is_filled`).
    Providers,
}

impl Needs {
    /// Whether `metadata` holds what it reads.
    pub fn met_by(self, metadata: &crate::entry::Metadata) -> bool {
        match self {
            Needs::Nothing => true,
            Needs::Stat => metadata.is_hydrated(),
            Needs::Providers => metadata.is_filled(),
        }
    }
}

/// What to sort a listing by, and to group it by (ADR-130: one list of
/// criteria for both): within folders and files apart while folders come
/// first (`SortSpec::folders_first`), else all together. What has none
/// (no date, no rating, no tags, no extension, a folder's size) is the
/// lowest: first going up, last going down.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SortKey {
    #[default]
    Name,
    /// An entry not stat-ed yet sorts after those that are, in either
    /// direction, as for every key below that reads metadata
    /// (`needs_metadata`): a pane sorted by one asks for every entry's
    /// metadata (`Listing::reading_wanted`). A folder has no size
    /// (`applies_to`): it sorts as none, below every file, an empty one
    /// included. A place by how many files it holds.
    Size,
    Modified,
    /// The user's rating (`keys::RATING`); unrated sorts as none.
    Rating,
    /// When a file of the trash was put there (`keys::TRASHED`); a file
    /// that does not say sorts as the oldest.
    Deleted,
    /// What the type database calls its kind (`mime::Kind`'s title, a file
    /// of several kinds by its first): the sorter's keys say it
    /// (`keyed`).
    Kind,
    /// What its type is called (`JPEG image`): the sorter's keys say it.
    Type,
    /// Its name's extension, case folded; a folder has none.
    Extension,
    Created,
    Accessed,
    /// The whole set of its tags (`keys::TAGS`), A to Z within.
    Tags,
    /// Its owner's name: the sorter's keys say it.
    Owner,
    /// The folder it is in, by its path, where files from many folders are
    /// listed (a search, a tag, the shelf; a file of the trash by where it
    /// was put there from): the sort asks the location (`Sort::folder_of`).
    Folder,
    /// When a picture or a film was taken, by its camera's clock
    /// (`keys::TAKEN`), read on demand (ADR-131, `field`).
    Taken,
    /// A picture's size in pixels, by its area, then its width
    /// (`keys::DIMENSIONS`), read on demand.
    Dimensions,
    /// How long a sound or a film lasts (`keys::DURATION`), read on demand.
    Duration,
    /// What its repository says of it (`keys::VCS`, ADR-134), the most
    /// pressing first: in conflict, changed, staged, new, then what is as
    /// the last commit has it, then what is not known, the ignored last
    /// (`vcs::State::rank`).
    Vcs,
    /// How near a search by meaning ranked it (`keys::SCORE`, ADR-094, 5),
    /// the nearest first: the order such a search is shown in
    /// (`LocationProvider::order`). Not among `ALL`: what no search
    /// ranked has no score, so no menu offers it elsewhere.
    Score,
    /// Where a search's `content:` term matched in a document's text
    /// (`keys::MATCHED`, ADR-178), the earliest part first, then the most
    /// parts matched. Not among `ALL`: offered where a search says its
    /// hits note it (`Trail::matches`).
    Matched,
}

impl SortKey {
    /// Every criterion, in the order menus offer them.
    pub const ALL: [SortKey; 17] = [
        SortKey::Name,
        SortKey::Kind,
        SortKey::Type,
        SortKey::Extension,
        SortKey::Size,
        SortKey::Dimensions,
        SortKey::Duration,
        SortKey::Modified,
        SortKey::Created,
        SortKey::Accessed,
        SortKey::Taken,
        SortKey::Deleted,
        SortKey::Rating,
        SortKey::Tags,
        SortKey::Vcs,
        SortKey::Owner,
        SortKey::Folder,
    ];

    /// What it reads of an entry beyond what a listing says (ADR-121,
    /// amended 2026-11-24): a size, a date or an owner from a stat; a
    /// rating or tags from the metadata providers' pass after it. The one
    /// list every reader of an order asks: what the order waits for
    /// (`has_read`), what a folder reads of every entry before it is
    /// complete (`OpenContext::reads`), what a reading asks of its
    /// location (`OpenLocation::read`). What is read on demand is not
    /// among it (`field`).
    pub fn needs(self) -> Needs {
        match self {
            SortKey::Size
            | SortKey::Modified
            | SortKey::Created
            | SortKey::Accessed
            | SortKey::Owner => Needs::Stat,
            SortKey::Rating | SortKey::Tags => Needs::Providers,
            _ => Needs::Nothing,
        }
    }

    /// Whether the order depends on what a stat finds, or the providers,
    /// which a listing learns only when its entries are hydrated or
    /// filled (`needs`).
    pub fn needs_metadata(self) -> bool {
        self.needs() > Needs::Nothing
    }

    /// Whether what it sorts by has been read of an entry whose metadata
    /// is `metadata` (`needs`, `Needs::met_by`), or what it reads on
    /// demand (`field`); a name always. What a sort waits for, and asks to
    /// be read, is this alone, of an entry it applies to (`applies_to`): a
    /// search's hits, stat-ed by its walk, sort by size at once, and an
    /// entry being created (`op::arriving`) already carries its dates
    /// without a stat (`keys::SIZE` not set yet).
    pub fn has_read(self, metadata: &crate::entry::Metadata) -> bool {
        use crate::entry::keys;
        if let Some(field) = self.field() {
            return metadata.value(field).is_some();
        }
        if self.needs().met_by(metadata) {
            return true;
        }
        match self {
            SortKey::Modified => metadata.value(keys::MODIFIED).is_some(),
            SortKey::Created => metadata.value(keys::CREATED).is_some(),
            SortKey::Accessed => metadata.value(keys::ACCESSED).is_some(),
            _ => false,
        }
    }

    /// Whether `entry` has what it sorts by. Every entry does, but a
    /// folder sorted by size or extension: a folder is not walked (the
    /// Usage view weighs it), and what its stat calls its size (4 KiB, its
    /// names' length) is none of its files', so it sorts as having none
    /// and is never waited for; a dot in a folder's name is no type. A
    /// package (ADR-158) is a folder by its size, a file by its extension.
    /// A place counts its files, or says its size.
    pub fn applies_to(self, entry: &crate::entry::Entry) -> bool {
        match self {
            SortKey::Size => !entry.is_folder_on_disk() || entry.is_place(),
            SortKey::Extension => !entry.is_dir(),
            // A file: what reads it says whether it has one.
            SortKey::Taken | SortKey::Dimensions | SortKey::Duration => {
                !entry.is_folder_on_disk() && !entry.is_place()
            }
            _ => true,
        }
    }

    /// The field it reads on demand (ADR-131), from the file itself, on a
    /// worker (`App::fields`): too costly for every listing.
    pub fn field(self) -> Option<&'static str> {
        use crate::entry::keys;
        match self {
            SortKey::Taken => Some(keys::TAKEN),
            SortKey::Dimensions => Some(keys::DIMENSIONS),
            SortKey::Duration => Some(keys::DURATION),
            _ => None,
        }
    }

    /// Whether an entry waits for something read of it before it is placed
    /// (`needs_metadata`, or `field`): until then, after the rest.
    pub fn waits(self) -> bool {
        self.needs_metadata() || self.field().is_some()
    }

    /// Whether only a plugin reads it (a kind, a type's name, an owner's
    /// name): sorted by the sorter's keys (`grouping::Keys::value`), by
    /// name without them.
    pub fn keyed(self) -> bool {
        matches!(self, SortKey::Kind | SortKey::Type | SortKey::Owner)
    }

    /// The direction it starts in when chosen (ADR-130, 3): words A to Z,
    /// sizes largest first, dates newest first, ratings highest first.
    pub fn starts_ascending(self) -> bool {
        matches!(
            self,
            SortKey::Name
                | SortKey::Kind
                | SortKey::Type
                | SortKey::Extension
                | SortKey::Tags
                | SortKey::Owner
                | SortKey::Folder
                | SortKey::Vcs
        )
    }

    /// What a menu or a column calls it, said where it is drawn:
    /// `Modified`.
    pub fn title_words(self) -> Words {
        use crate::words;
        match self {
            SortKey::Name => words!(
                sort_title_name = "Name",
                note = "A column's header and a sort's name in menus: the file's name."
            ),
            SortKey::Kind => words!(
                sort_title_kind = "Kind",
                note =
                    "A column's header and a sort's name: what a file is (a picture, a document)."
            ),
            SortKey::Type => words!(
                sort_title_type = "Type",
                note = "A column's header and a sort's name: the file's type by name (PNG image)."
            ),
            SortKey::Extension => words!(
                sort_title_extension = "Extension",
                note = "A column's header and a sort's name: what the name ends with (.png)."
            ),
            SortKey::Size => words!(
                sort_title_size = "Size",
                note = "A column's header and a sort's name."
            ),
            SortKey::Modified => words!(
                sort_title_modified = "Modified",
                note = "A column's header and a sort's name: when the file last changed."
            ),
            SortKey::Created => words!(
                sort_title_created = "Created",
                note = "A column's header and a sort's name: when the file was made."
            ),
            SortKey::Accessed => words!(
                sort_title_accessed = "Accessed",
                note = "A column's header and a sort's name: when the file was last read."
            ),
            SortKey::Deleted => words!(
                sort_title_deleted = "Deleted",
                note = "A column's header and a sort's name in the Trash: when the file was put there."
            ),
            SortKey::Rating => words!(
                sort_title_rating = "Rating",
                note = "A column's header and a sort's name: the stars a file was given."
            ),
            SortKey::Tags => words!(
                sort_title_tags = "Tags",
                note = "A column's header and a sort's name."
            ),
            SortKey::Owner => words!(
                sort_title_owner = "Owner",
                note = "A column's header and a sort's name: who owns the file."
            ),
            SortKey::Folder => words!(
                sort_title_folder = "Folder",
                note =
                    "A column's header and a sort's name: the folder a file is in (in a search)."
            ),
            SortKey::Taken => words!(
                sort_title_taken = "Taken",
                note = "A column's header and a sort's name: when a picture or a film was taken."
            ),
            SortKey::Dimensions => words!(
                sort_title_dimensions = "Dimensions",
                note = "A column's header and a sort's name: a picture's width and height."
            ),
            SortKey::Duration => words!(
                sort_title_duration = "Duration",
                note = "A column's header and a sort's name: how long a song or a film plays."
            ),
            SortKey::Vcs => words!(
                sort_title_vcs = "Git",
                note = "A column's header and a sort's name: the file's state in Git (changed, new). Git is a program's name."
            ),
            SortKey::Score => words!(
                sort_title_score = "Relevance",
                note = "A sort's name: how near a search by meaning (about: or like:) ranked each file to the words or the file searched."
            ),
            SortKey::Matched => words!(
                sort_title_matched = "Matched",
                note = "A column's header and a sort's name: where in a document a search for its words found them (Page 87)."
            ),
        }
    }

    /// What a sentence calls it ("Sort by date modified"), as words:
    /// `date modified`.
    pub fn phrase_words(self) -> Words {
        use crate::words;
        match self {
            SortKey::Name => words!(
                sort_phrase_name = "name",
                note = "A sort's name inside a sentence: Sort by name, Group by name."
            ),
            SortKey::Kind => words!(
                sort_phrase_kind = "kind",
                note = "Inside a sentence: Sort by kind."
            ),
            SortKey::Type => words!(
                sort_phrase_type = "type",
                note = "Inside a sentence: Sort by type."
            ),
            SortKey::Extension => words!(
                sort_phrase_extension = "extension",
                note = "Inside a sentence: Sort by extension."
            ),
            SortKey::Size => words!(
                sort_phrase_size = "size",
                note = "Inside a sentence: Sort by size."
            ),
            SortKey::Modified => words!(
                sort_phrase_modified = "date modified",
                note = "Inside a sentence: Sort by date modified."
            ),
            SortKey::Created => words!(
                sort_phrase_created = "date created",
                note = "Inside a sentence: Sort by date created."
            ),
            SortKey::Accessed => words!(
                sort_phrase_accessed = "date accessed",
                note = "Inside a sentence: Sort by date accessed."
            ),
            SortKey::Deleted => words!(
                sort_phrase_deleted = "date deleted",
                note = "Inside a sentence: Sort by date deleted (in the Trash)."
            ),
            SortKey::Rating => words!(
                sort_phrase_rating = "rating",
                note = "Inside a sentence: Sort by rating."
            ),
            SortKey::Tags => words!(
                sort_phrase_tags = "tags",
                note = "Inside a sentence: Sort by tags."
            ),
            SortKey::Owner => words!(
                sort_phrase_owner = "owner",
                note = "Inside a sentence: Sort by owner."
            ),
            SortKey::Folder => words!(
                sort_phrase_folder = "folder",
                note = "Inside a sentence: Sort by folder."
            ),
            SortKey::Taken => words!(
                sort_phrase_taken = "date taken",
                note = "Inside a sentence: Sort by date taken (a picture's)."
            ),
            SortKey::Dimensions => words!(
                sort_phrase_dimensions = "dimensions",
                note = "Inside a sentence: Sort by dimensions (a picture's)."
            ),
            SortKey::Duration => words!(
                sort_phrase_duration = "duration",
                note = "Inside a sentence: Sort by duration (a song's, a film's)."
            ),
            SortKey::Vcs => words!(
                sort_phrase_vcs = "Git state",
                note =
                    "Inside a sentence: Sort by Git state (changed, new). Git is a program's name."
            ),
            SortKey::Score => words!(
                sort_phrase_score = "relevance",
                note = "Inside a sentence: Sort by relevance (a search by meaning's ranking)."
            ),
            SortKey::Matched => words!(
                sort_phrase_matched = "where it matched",
                note = "Inside a sentence: Sort by where it matched (the page of a document where a search found its words)."
            ),
        }
    }

    /// Its directions in its own words, going up then going down, short
    /// (a menu's buttons: `Oldest`, `Newest`) and whole (`oldest first`),
    /// as words.
    pub fn direction_words(self) -> [(Words, Words); 2] {
        use crate::words;
        match self {
            SortKey::Size | SortKey::Dimensions => [
                (
                    words!(
                        sort_smallest = "Smallest",
                        note = "A sort's direction, on a button: smallest first."
                    ),
                    words!(
                        sort_smallest_first = "smallest first",
                        note =
                            "A sort's direction inside a sentence: Sort by size, smallest first."
                    ),
                ),
                (
                    words!(
                        sort_largest = "Largest",
                        note = "A sort's direction, on a button: largest first."
                    ),
                    words!(
                        sort_largest_first = "largest first",
                        note = "A sort's direction inside a sentence: Sort by size, largest first."
                    ),
                ),
            ],
            SortKey::Duration => [
                (
                    words!(
                        sort_shortest = "Shortest",
                        note = "A sort's direction, on a button: shortest first."
                    ),
                    words!(
                        sort_shortest_first = "shortest first",
                        note = "A sort's direction inside a sentence: Sort by duration, shortest first."
                    ),
                ),
                (
                    words!(
                        sort_longest = "Longest",
                        note = "A sort's direction, on a button: longest first."
                    ),
                    words!(
                        sort_longest_first = "longest first",
                        note = "A sort's direction inside a sentence: Sort by duration, longest first."
                    ),
                ),
            ],
            SortKey::Modified
            | SortKey::Created
            | SortKey::Accessed
            | SortKey::Deleted
            | SortKey::Taken => [
                (
                    words!(
                        sort_oldest = "Oldest",
                        note = "A sort's direction, on a button: oldest first."
                    ),
                    words!(
                        sort_oldest_first = "oldest first",
                        note = "A sort's direction inside a sentence: Sort by date modified, oldest first."
                    ),
                ),
                (
                    words!(
                        sort_newest = "Newest",
                        note = "A sort's direction, on a button: newest first."
                    ),
                    words!(
                        sort_newest_first = "newest first",
                        note = "A sort's direction inside a sentence: Sort by date modified, newest first."
                    ),
                ),
            ],
            SortKey::Rating => {
                [
                    (
                        words!(
                            sort_lowest = "Lowest",
                            note = "A sort's direction, on a button: lowest rating first."
                        ),
                        words!(
                            sort_lowest_first = "lowest first",
                            note = "A sort's direction inside a sentence: Sort by rating, lowest first."
                        ),
                    ),
                    (
                        words!(
                            sort_highest = "Highest",
                            note = "A sort's direction, on a button: highest rating first."
                        ),
                        words!(
                            sort_highest_first = "highest first",
                            note = "A sort's direction inside a sentence: Sort by rating, highest first."
                        ),
                    ),
                ]
            }
            SortKey::Vcs => [
                (
                    words!(
                        sort_changes_first = "Changes first",
                        note = "A sort's direction by Git state, on a button: changed files first."
                    ),
                    words!(
                        sort_changes_first_phrase = "changes first",
                        note = "A sort's direction inside a sentence: Sort by Git state, changes first."
                    ),
                ),
                (
                    words!(
                        sort_changes_last = "Changes last",
                        note = "A sort's direction by Git state, on a button: changed files last."
                    ),
                    words!(
                        sort_changes_last_phrase = "changes last",
                        note = "A sort's direction inside a sentence: Sort by Git state, changes last."
                    ),
                ),
            ],
            SortKey::Score => [
                (
                    words!(
                        sort_least_relevant = "Least relevant",
                        note = "A sort's direction by relevance (a search by meaning's ranking), on a button: the farthest from the words or the file searched first."
                    ),
                    words!(
                        sort_least_relevant_first = "least relevant first",
                        note = "A sort's direction inside a sentence: Sort by relevance, least relevant first."
                    ),
                ),
                (
                    words!(
                        sort_most_relevant = "Most relevant",
                        note = "A sort's direction by relevance (a search by meaning's ranking), on a button: the nearest to the words or the file searched first."
                    ),
                    words!(
                        sort_most_relevant_first = "most relevant first",
                        note = "A sort's direction inside a sentence: Sort by relevance, most relevant first."
                    ),
                ),
            ],
            SortKey::Matched => [
                (
                    words!(
                        sort_earliest_match = "Earliest pages",
                        note = "A sort's direction by where a search matched, on a button: the files whose words were found nearest their start first."
                    ),
                    words!(
                        sort_earliest_match_first = "earliest pages first",
                        note = "A sort's direction inside a sentence: Sort by where it matched, earliest pages first."
                    ),
                ),
                (
                    words!(
                        sort_latest_match = "Latest pages",
                        note = "A sort's direction by where a search matched, on a button: the files whose words were found furthest in first."
                    ),
                    words!(
                        sort_latest_match_first = "latest pages first",
                        note = "A sort's direction inside a sentence: Sort by where it matched, latest pages first."
                    ),
                ),
            ],
            SortKey::Name
            | SortKey::Kind
            | SortKey::Type
            | SortKey::Extension
            | SortKey::Tags
            | SortKey::Owner
            | SortKey::Folder => [
                (
                    words!(
                        sort_a_to_z = "A to Z",
                        note = "A sort's direction by words, on a button: alphabetical."
                    ),
                    words!(
                        sort_a_to_z_phrase = "A to Z",
                        note =
                            "A sort's direction by words inside a sentence: Sort by name, A to Z."
                    ),
                ),
                (
                    words!(
                        sort_z_to_a = "Z to A",
                        note = "A sort's direction by words, on a button: reverse alphabetical."
                    ),
                    words!(
                        sort_z_to_a_phrase = "Z to A",
                        note =
                            "A sort's direction by words inside a sentence: Sort by name, Z to A."
                    ),
                ),
            ],
        }
    }

    /// Whether `old` becoming `new` moves an entry ordered by it: what
    /// `delta` says for the facts every listing's versions follow, the
    /// others compared here, only for an order by them.
    fn moved_by(self, delta: &Delta, old: &crate::entry::Entry, new: &crate::entry::Entry) -> bool {
        use crate::entry::keys;
        let differs = |key: &str| old.metadata.value(key) != new.metadata.value(key);
        match self {
            // A name or a folder another is another entry, listed anew.
            SortKey::Name | SortKey::Extension | SortKey::Folder => false,
            SortKey::Size => delta.size,
            SortKey::Modified | SortKey::Deleted => delta.modified,
            SortKey::Rating => delta.rating,
            SortKey::Created => differs(keys::CREATED),
            SortKey::Accessed => differs(keys::ACCESSED),
            SortKey::Tags => differs(keys::TAGS),
            SortKey::Owner => differs(keys::UID),
            SortKey::Taken => differs(keys::TAKEN),
            SortKey::Dimensions => differs(keys::DIMENSIONS),
            SortKey::Duration => differs(keys::DURATION),
            SortKey::Vcs => differs(keys::VCS),
            SortKey::Score => differs(keys::SCORE),
            SortKey::Matched => differs(keys::MATCHED),
            // What it is or leads to changed, so its type may have.
            SortKey::Kind | SortKey::Type => old.typed() != new.typed(),
        }
    }
}

/// A pane's sort and filter settings; the sorted order is cached in the listing.
// Each flag is a setting of its own (a direction, hidden files, folders
// first, the groups' direction): a state machine would say less.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SortSpec {
    pub key: SortKey,
    pub ascending: bool,
    /// Include dot-prefixed entries.
    pub show_hidden: bool,
    /// Folders before files, each sorted by `key` among themselves; else
    /// sorted together. The user's setting ([`FOLDERS_FIRST`]), which the
    /// workspace gives every pane of their windows, and the dialogs' own
    /// in theirs (ADR-145), unless the folder shown remembers its own
    /// (ADR-132, amended 2026-12-16). While grouped, within each group
    /// (ADR-130, 5).
    #[serde(default = "folders_first")]
    pub folders_first: bool,
    /// Where hidden entries stand among the others ([`HiddenPlace`]),
    /// within folders and within files while folders come first: as
    /// `folders_first` is given ([`HIDDEN_PLACE`]).
    #[serde(default)]
    pub hidden_place: HiddenPlace,
    /// What the entries are grouped by: the group comes first in the
    /// order, so each is one run of it (ADR-130).
    #[serde(default)]
    pub group: crate::grouping::GroupBy,
    /// The groups' direction, for a criterion of their own; Same as sort
    /// goes the sort's.
    #[serde(default = "going_up")]
    pub group_ascending: bool,
}

/// Folders first, as Skwir always sorted them: what a spec that does not
/// say means.
fn folders_first() -> bool {
    true
}

/// Groups going up: what a spec that does not say means.
fn going_up() -> bool {
    true
}

impl Default for SortSpec {
    fn default() -> Self {
        SortSpec {
            key: SortKey::Name,
            ascending: true,
            show_hidden: false,
            folders_first: folders_first(),
            hidden_place: HiddenPlace::Among,
            group: crate::grouping::GroupBy::None,
            group_ascending: true,
        }
    }
}

impl SortSpec {
    /// The criterion the entries are grouped by, if any.
    pub fn group_key(&self) -> Option<SortKey> {
        self.group.key(self.key)
    }

    /// The fields its order reads on demand (ADR-131), by what it is sorted
    /// by and what it is grouped by: whoever orders so asks for them.
    pub fn fields(&self) -> Vec<&'static str> {
        let mut fields: Vec<&'static str> = std::iter::once(self.key)
            .chain(self.group_key())
            .filter_map(SortKey::field)
            .collect();
        fields.dedup();
        fields
    }

    /// How much of each entry its order reads (`SortKey::needs`): the most
    /// of what it is sorted by and what it is grouped by.
    /// Hidden files placed apart need a stat where only a stat says what
    /// is hidden (`hidden_needs_stat`).
    pub fn needs(&self) -> Needs {
        let needs = std::iter::once(self.key)
            .chain(self.group_key())
            .map(SortKey::needs)
            .max()
            .unwrap_or_default();
        if self.hidden_needs_stat() {
            needs.max(Needs::Stat)
        } else {
            needs
        }
    }

    /// Whether where hidden files go reads a stat of every entry: on a Mac,
    /// while they are shown first or last, a name the system hides there
    /// (`UF_HIDDEN`, `~/Library`) being known hidden only from it, so the
    /// folder appears whole, each in its place (ADR-120), never moving once
    /// read. Linux names a hidden file by its dot, and Windows' listing
    /// reads its attribute.
    pub fn hidden_needs_stat(&self) -> bool {
        cfg!(target_os = "macos") && self.show_hidden && self.hidden_place != HiddenPlace::Among
    }

    /// Whether its order reads what a stat or the metadata providers say
    /// (`needs`): by what it is sorted by, or by what it is grouped by.
    /// Whoever orders so asks for every entry's, else those not read yet
    /// wait after the rest until each is drawn.
    pub fn needs_metadata(&self) -> bool {
        self.needs() > Needs::Nothing
    }

    /// The groups' direction: the sort's for Same as sort.
    pub fn groups_ascending(&self) -> bool {
        match self.group {
            crate::grouping::GroupBy::SameAsSort => self.ascending,
            _ => self.group_ascending,
        }
    }

    /// Whether a sorter's keys answer something of it: a criterion only a
    /// plugin reads, or a group.
    pub fn needs_keys(&self) -> bool {
        self.key.keyed() || self.group_key().is_some()
    }
}

#[derive(Debug)]
struct SortCache {
    /// The version the order depends on whole: see [`Listing::sorted`].
    stamp: u64,
    /// The sort it was made for, its keys with it: what is placed in it
    /// later is keyed alike.
    sort: Sort,
    /// `sort`'s stamp when the order was made: keys whose answers changed
    /// since make it again.
    made: SortStamp,
    ids: Arc<[EntryId]>,
    /// The order before `ids`, kept to be written over by the next once
    /// no one holds it (`ids_of`).
    spare: Option<Arc<[EntryId]>>,
    /// Where each group starts in `ids`, once asked (`Listing::spans`).
    spans: Option<Arc<[Span]>>,
    /// How many entries each group holds, while it is grouped: what
    /// `spans` is told from.
    runs: Option<Runs>,
    /// Whether companions were shown when `ids` was made.
    companions_shown: bool,
    /// How many entries the listing held when `ids` was made: the ones
    /// after, in insertion order, are arrivals it has not placed yet.
    seen: usize,
    /// `ids`' sort keys in brief, side by side, so that arrivals and
    /// entries that moved find their place without looking every entry
    /// up (`Listing::place`).
    ranks: Vec<Rank>,
    /// What `ranks` point at.
    extras: Extras,
    /// Entries placed whose key under `spec` changed since (a size, a
    /// date, a rating), each with what it was placed by: found by it,
    /// taken out and placed again.
    moved: Vec<Moved>,
    /// Entries placed that the listing let go of since.
    gone: IdSet,
    /// Entries placed that moved while the order waited for its reading
    /// (`Listing::reading_wanted`), left where they were: the order is made
    /// whole on a worker once read (`Listing::order_before`).
    unplaced: bool,
}

impl SortCache {
    /// A cache of `ids`, ranked `ranks`, made with `sort` over a listing
    /// whose order stood at `stamp` and which held `seen` entries.
    fn new(
        stamp: u64,
        sort: Sort,
        companions_shown: bool,
        ids: Arc<[EntryId]>,
        Ranked {
            ranks,
            extras,
            runs,
        }: Ranked,
        seen: usize,
    ) -> Self {
        SortCache {
            stamp,
            made: sort.stamp(),
            sort,
            spans: None,
            runs,
            ids,
            spare: None,
            companions_shown,
            seen,
            ranks,
            extras,
            moved: Vec::new(),
            gone: IdSet::default(),
            unplaced: false,
        }
    }

    /// Whether `old` becoming `new`, as `delta` says, moves an entry in
    /// this order: what it is sorted by changed, or what it is grouped by,
    /// or either was read where it was not (`unread`: a file whose tags
    /// were read and are none, placed after the rest while unread, goes
    /// among those that have none).
    fn moves(&self, delta: &Delta, old: &Entry, new: &Entry) -> bool {
        let spec = &self.sort.spec;
        std::iter::once(spec.key)
            .chain(spec.group_key())
            .any(|key| key.moved_by(delta, old, new) || unread(key, old) != unread(key, new))
    }

    /// Whether it holds `sort`'s order, made with the keys as they answer.
    fn holds(&self, sort: &SortStamp) -> bool {
        self.made == *sort
    }
}

/// An entry's sort key in brief: what `Listing::compare` compares, with
/// the name's collation key cut to its first sixteen bytes (eight tied a
/// quarter of the time: a run of digits takes two bytes of marker). Two ranks that
/// differ order their entries as the full keys do; equal ones are compared
/// in full. Its group and words are its key's (`Extra`), kept beside the
/// order and named by a number (`Extras`), none while the order is
/// neither grouped nor by words: a rank is a plain value, as big as
/// before groups were, which the placing of what changed moves in blocks
/// (`Listing::place`).
#[derive(Clone, Copy, Debug)]
struct Rank {
    later: bool,
    /// Its group and words, in its order's `Extras`.
    extra: u32,
    /// Where it stands before its value (`SortKeyOf::tier`): a file after
    /// every folder while folders come first, a hidden entry where the
    /// order puts it.
    tier: u8,
    unknown: bool,
    num: u64,
    prefix: u128,
    id: EntryId,
}

impl Rank {
    /// `key`'s rank, its extra kept in `extras`.
    fn of(key: &SortKeyOf<'_>, extras: &mut Extras) -> Self {
        Rank::with(key, extras.add(key.extra.as_ref()))
    }

    /// `key`'s rank pointing at `extra`: 0, for a rank only compared with
    /// (`Listing::compare_rank` reads the key's extra, not its rank's).
    fn with(key: &SortKeyOf<'_>, extra: u32) -> Self {
        let mut prefix = [0u8; 16];
        let n = key.name.len().min(16);
        prefix[..n].copy_from_slice(&key.name[..n]);
        Rank {
            later: key.later,
            extra,
            tier: key.tier,
            unknown: key.unknown,
            num: key.num,
            prefix: u128::from_be_bytes(prefix),
            id: key.id,
        }
    }
}

/// An entry placed whose key changed, with what of it was placed: what a
/// change can move (a name, a kind or whether it is hidden changes the
/// order whole). Found by it among the ranks in a search, rather than in
/// a pass over them all (`Listing::place`): 24 bytes more than its id
/// while it waits to be placed.
#[derive(Debug)]
struct Moved {
    id: EntryId,
    later: bool,
    unknown: bool,
    num: u64,
    extra: Option<Arc<Extra>>,
}

impl Moved {
    fn of(key: SortKeyOf<'_>) -> Self {
        let SortKeyOf {
            later,
            extra,
            unknown,
            num,
            id,
            ..
        } = key;
        Moved {
            id,
            later,
            unknown,
            num,
            extra,
        }
    }

    /// Its key as it was placed, its name and its tier (a file, hidden)
    /// `now`'s, which no move changes: a change of either orders anew.
    fn placed<'a>(self, now: &SortKeyOf<'a>) -> SortKeyOf<'a> {
        SortKeyOf {
            later: self.later,
            extra: self.extra,
            tier: now.tier,
            unknown: self.unknown,
            num: self.num,
            name: now.name,
            id: self.id,
        }
    }
}

/// An order's ranks, what they point at, and its groups' counts.
#[derive(Debug)]
struct Ranked {
    ranks: Vec<Rank>,
    extras: Extras,
    runs: Option<Runs>,
}

/// The ranks of `keyed`, in its order under `sort`, what they point at,
/// and while it is grouped how many each group holds.
fn ranks_of(sort: &Sort, keyed: &[SortKeyOf<'_>]) -> Ranked {
    let mut extras = Extras::default();
    let ranks = keyed.iter().map(|key| Rank::of(key, &mut extras)).collect();
    let runs = sort.grouping().is_some().then(|| {
        let mut runs = Runs::default();
        for key in keyed {
            runs.push(sort.spec, key.extra.as_ref().and_then(|e| e.group.as_ref()));
        }
        runs
    });
    Ranked {
        ranks,
        extras,
        runs,
    }
}

/// The groups of an order, in it, and how many of its entries each holds:
/// each starts where those before it end (`Listing::spans_shown`). Kept as
/// entries are placed and taken out, so that a change in a grouped order
/// is told in its groups without a pass over the whole order (ADR-130):
/// a group's entries are one run of it, the order being by group first,
/// those not read yet last (`Listing::compare`).
#[derive(Debug, Default)]
struct Runs(Vec<(Option<Arc<Group>>, usize)>);

impl Runs {
    /// Where groups `a` and `b` stand in an order by `spec`: by
    /// `group_order`, none (not read yet) after every group.
    fn order(spec: SortSpec, a: Option<&Group>, b: Option<&Group>) -> std::cmp::Ordering {
        a.is_none()
            .cmp(&b.is_none())
            .then_with(|| group_order(spec, a, b))
    }

    /// One more of `group` after the rest: what an order made whole holds,
    /// in its order.
    fn push(&mut self, spec: SortSpec, group: Option<&Arc<Group>>) {
        match self.0.last_mut() {
            Some((last, n)) if Self::order(spec, last.as_deref(), group.map(|g| &**g)).is_eq() => {
                *n += 1;
            }
            _ => self.0.push((group.cloned(), 1)),
        }
    }

    /// One more of `group`, wherever it stands.
    fn add(&mut self, spec: SortSpec, group: Option<&Arc<Group>>) {
        let found = self
            .0
            .binary_search_by(|(g, _)| Self::order(spec, g.as_deref(), group.map(|g| &**g)));
        match found {
            Ok(at) => self.0[at].1 += 1,
            Err(at) => self.0.insert(at, (group.cloned(), 1)),
        }
    }

    /// One fewer of `group`: gone with the last of it.
    fn take(&mut self, spec: SortSpec, group: Option<&Group>) {
        let found = self
            .0
            .binary_search_by(|(g, _)| Self::order(spec, g.as_deref(), group));
        debug_assert!(found.is_ok(), "{group:?} counted in its order");
        if let Ok(at) = found {
            self.0[at].1 -= 1;
            if self.0[at].1 == 0 {
                self.0.remove(at);
            }
        }
    }

    /// Where each group starts in the order, and how many it holds.
    fn spans(&self) -> Vec<Span> {
        let mut start = 0;
        self.0
            .iter()
            .map(|(group, n)| {
                let span = Span {
                    start,
                    len: *n,
                    count: *n,
                    group: group.clone(),
                };
                start += n;
                span
            })
            .collect()
    }
}

/// What an order's ranks point at (`Rank::extra`): 0 is none, `n` the
/// `n`th kept. Each rank points at one of its own; a rank taken out lets
/// go of its at once (`free`), and a rank placed takes the first let go
/// of, so the table never holds more than the most ranks pointed at once.
#[derive(Debug, Default)]
struct Extras {
    kept: Vec<Option<Arc<Extra>>>,
    /// Numbers let go of, for the next kept.
    free: Vec<u32>,
}

impl Extras {
    /// Keep `extra`: its number, 0 for none.
    fn add(&mut self, extra: Option<&Arc<Extra>>) -> u32 {
        let Some(extra) = extra else {
            return 0;
        };
        if let Some(at) = self.free.pop() {
            self.kept[at as usize - 1] = Some(Arc::clone(extra));
            return at;
        }
        self.kept.push(Some(Arc::clone(extra)));
        u32::try_from(self.kept.len()).expect("an order of fewer than four billion entries")
    }

    /// Let go of what `at` names, its rank taken out.
    fn free(&mut self, at: u32) {
        if at != 0 {
            self.kept[at as usize - 1] = None;
            self.free.push(at);
        }
    }

    #[inline]
    fn get(&self, at: u32) -> Option<&Extra> {
        let at = usize::try_from(at).ok()?.checked_sub(1)?;
        self.kept[at].as_deref()
    }

    fn group(&self, at: u32) -> Option<&Group> {
        self.get(at)?.group.as_deref()
    }

    fn words(&self, at: u32) -> Option<&[u8]> {
        self.get(at)?.words.as_deref()
    }
}

/// Entries asked about for every rank of an order (`Listing::place`): a
/// bit per hash, sixteen for each entry, tells most ranks apart without
/// asking the set.
struct Taken<'a> {
    bits: Vec<u64>,
    /// What brings a hash down to a bit's index.
    shift: u32,
    set: &'a IdSet,
}

impl<'a> Taken<'a> {
    fn new(set: &'a IdSet) -> Self {
        let len = (set.len() * 16).next_power_of_two().max(64);
        let shift = 64 - len.trailing_zeros();
        let mut bits = vec![0u64; len / 64];
        for id in set {
            let at = Self::bit(*id, shift);
            bits[at / 64] |= 1 << (at % 64);
        }
        Taken { bits, shift, set }
    }

    // The hash's top bits, fewer than `shift` leaves: a usize holds them.
    #[allow(clippy::cast_possible_truncation)]
    #[inline]
    fn bit(id: EntryId, shift: u32) -> usize {
        ((id.at ^ id.file.ino.rotate_left(32)).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> shift)
            as usize
    }

    #[inline]
    fn holds(&self, id: EntryId) -> bool {
        let at = Self::bit(id, self.shift);
        self.bits[at / 64] & (1 << (at % 64)) != 0 && self.set.contains(&id)
    }
}

/// `ranks` with those at `drops` (in order) taken out and each of `new`
/// put before the rank that stood at its `ins` (in order), in one pass:
/// what stays between two of these is a run, moved as one block, each
/// rank once. The runs that go down are moved first, from the start, then
/// those that go up, from the end: as the order keeps its order, a run
/// never lands where one still to move stands. What is placed is put in
/// the places left.
fn shift(ranks: &mut Vec<Rank>, drops: &[usize], ins: &[usize], new: &[Rank]) {
    let n = ranks.len();
    // (from, to, length) for each run; where each of `new` lands.
    let mut runs: Vec<(usize, usize, usize)> = Vec::with_capacity(drops.len() + ins.len() + 1);
    let mut lands = Vec::with_capacity(ins.len());
    let (mut at, mut to, mut d, mut j) = (0, 0, 0, 0);
    loop {
        let stop = drops
            .get(d)
            .copied()
            .unwrap_or(n)
            .min(ins.get(j).copied().unwrap_or(n));
        if stop > at {
            runs.push((at, to, stop - at));
            to += stop - at;
            at = stop;
        }
        if ins.get(j) == Some(&at) {
            lands.push(to);
            to += 1;
            j += 1;
        } else if drops.get(d) == Some(&at) {
            d += 1;
            at += 1;
        } else {
            break;
        }
    }
    debug_assert!(at == n && j == ins.len() && d == drops.len());
    if let Some(&first) = new.first()
        && to > n
    {
        ranks.resize(to, first);
    }
    for &(from, to, len) in runs.iter().filter(|(from, to, _)| to < from) {
        ranks.copy_within(from..from + len, to);
    }
    for &(from, to, len) in runs.iter().rev().filter(|(from, to, _)| to > from) {
        ranks.copy_within(from..from + len, to);
    }
    for (&at, rank) in lands.iter().zip(new) {
        ranks[at] = *rank;
    }
    ranks.truncate(to);
}

/// The ids of `ranks`, in order: written over `spare` (an order before)
/// where no one holds it any more and it is as long, made anew where
/// not. A list of 100 000 ids made anew at each hydrated batch was a third
/// of the time a folder took to hydrate, the system giving its pages
/// again each time; what the pane drew holds the order before, so the
/// one before it is the one written over: 24 bytes an entry more while
/// the order is kept, as the user chose (2026-11-11).
fn ids_of(ranks: &[Rank], spare: Option<Arc<[EntryId]>>) -> Arc<[EntryId]> {
    if let Some(mut spare) = spare
        && let Some(ids) = Arc::get_mut(&mut spare)
        && ids.len() == ranks.len()
    {
        for (id, rank) in ids.iter_mut().zip(ranks) {
            *id = rank.id;
        }
        return spare;
    }
    ranks.iter().map(|r| r.id).collect()
}

/// Where `above` starts to hold in `s`, along which it holds from some
/// point to the end: found from the end, by steps that double, then
/// halving the last; cheap where that point is near the end.
fn gallop_back<T>(s: &[T], above: impl Fn(&T) -> bool) -> usize {
    let mut hi = s.len();
    let mut step = 1;
    while step <= hi && above(&s[hi - step]) {
        hi -= step;
        step *= 2;
    }
    let lo = if step > hi { 0 } else { hi - step + 1 };
    lo + s[lo..hi].partition_point(|x| !above(x))
}

/// What an entry is sorted by beyond numbers and its name: its group
/// while grouped, its value in words (a kind, a type's name, an
/// extension, tags) while sorted by them. Made once per entry for an
/// order, shared by its key and its rank.
#[derive(Debug)]
struct Extra {
    group: Option<Arc<Group>>,
    words: Option<Arc<[u8]>>,
}

#[derive(Clone, Debug)]
struct Slot {
    entry: Entry,
    /// [`crate::collate::sort_key`] of the name, computed once per name.
    key: Box<[u8]>,
    /// The file it is a companion of (ADR-028), by its name, when it is
    /// one; the empty name for a folder of companions (`.ts`).
    beside: Option<OsString>,
}

impl Slot {
    fn new(mut entry: Entry, companions: Option<&crate::companions::Companions>) -> Self {
        let key = entry
            .name_key
            .0
            .take()
            .unwrap_or_else(|| crate::collate::sort_key(entry.shown_name()));
        let beside = companions.and_then(|c| {
            if c.is_folder(&entry.name) {
                Some(OsString::new())
            } else {
                c.owner(&entry.name)
            }
        });
        Slot { entry, key, beside }
    }
}

/// What one replacement changed, for the versions that depend on it.
// One flag per version it bumps; a state machine would say less.
#[allow(clippy::struct_excessive_bools)]
#[derive(Default)]
struct Delta {
    any: bool,
    name: bool,
    /// Something already listed may have moved. An arrival alone does not
    /// move anything: it is placed among the rest (`Listing::sorted`).
    order: bool,
    size: bool,
    /// A date changed: when it was modified, or put in the trash.
    modified: bool,
    /// A modification time already known changed: the file was written
    /// again, not stat-ed for the first time.
    rewritten: bool,
    rating: bool,
    /// What was read of an entry on demand went with a change of its file
    /// (`keys::READ_ON_DEMAND`): to read again.
    fields: bool,
    /// Entries were taken out.
    gone: bool,
    /// The entries that arrived or changed in place, for
    /// `Listing::updated_since`.
    touched: Vec<EntryId>,
}

impl Delta {
    fn between(old: &Entry, new: &Entry) -> Self {
        use crate::entry::keys;
        let name = old.name != new.name;
        let size = old.metadata.value(keys::SIZE) != new.metadata.value(keys::SIZE)
            || old.metadata.value(keys::FILES) != new.metadata.value(keys::FILES);
        let modified = old.metadata.value(keys::MODIFIED) != new.metadata.value(keys::MODIFIED)
            || old.metadata.value(keys::TRASHED) != new.metadata.value(keys::TRASHED);
        let rewritten = old.metadata.value(keys::MODIFIED).is_some()
            && old.metadata.value(keys::MODIFIED) != new.metadata.value(keys::MODIFIED);
        let rating = old.metadata.value(keys::RATING) != new.metadata.value(keys::RATING);
        Delta {
            any: old != new,
            name,
            // Folders sort first, and a link sorts as what it leads to. A
            // file the system hides now, or no longer (a Mac's UF_HIDDEN
            // found by its stat, `attrib +h`, a folder above it a place
            // found hidden), is shown or not: the order is made again, as
            // `shows` says.
            order: name || old.is_dir() != new.is_dir() || old.is_hidden() != new.is_hidden(),
            size,
            modified,
            rewritten,
            rating,
            ..Delta::default()
        }
    }

    /// Entries that went: nothing left moves (the order takes them out,
    /// `SortCache::gone`), unless one decided whether another is shown.
    fn removal(companions: bool) -> Self {
        Delta {
            any: true,
            name: true,
            order: companions,
            gone: true,
            ..Delta::default()
        }
    }
}

/// The renames a listing keeps for its holders until one asks
/// (`Listing::take_renamed`).
const RENAMED_KEPT: usize = 4096;

/// The entries that arrived or changed a listing keeps at least, for whoever
/// tests them again (`Listing::updated_since`); a quarter of the listing
/// when that is more: further back, testing them all costs as much.
const UPDATES_KEPT: usize = 4096;

/// A set of entries asked about once per entry of a big order
/// (`Listing::place`): hashed by a multiply, an id being two numbers the
/// system gave, not a key anyone chooses.
type IdSet = std::collections::HashSet<EntryId, std::hash::BuildHasherDefault<IdHasher>>;

#[derive(Default)]
struct IdHasher(u64);

impl std::hash::Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

/// The entries a name's hash leads to (`Listing::by_name`): one, as in a
/// folder, or several, as a search lists `README.md` from every folder
/// that has one, kept by file so that the entry of one file under that
/// name (`Listing::named_file`) is found at once among thousands.
#[derive(Debug)]
enum Named {
    One(EntryId),
    More(Box<crate::hashing::IndexMap<FileId, Vec<EntryId>>>),
}

impl Named {
    /// Its entries, of `file` alone when one is given.
    fn ids(&self, file: Option<FileId>) -> impl Iterator<Item = EntryId> + '_ {
        let (one, all, of_file) = match (self, file) {
            (Named::One(id), _) => (
                Some(*id).filter(|id| file.is_none_or(|f| id.file == f)),
                None,
                None,
            ),
            (Named::More(files), None) => (None, Some(files), None),
            (Named::More(files), Some(file)) => (None, None, files.get(&file)),
        };
        one.into_iter()
            .chain(
                all.into_iter()
                    .flat_map(|files| files.values().flatten().copied()),
            )
            .chain(of_file.into_iter().flatten().copied())
    }
}

/// `id` has the name whose hash is `hash` (`Listing::by_name`): named
/// when it arrives or is renamed.
fn name(by_name: &mut crate::hashing::Map<u64, Named>, hash: u64, id: EntryId) {
    let Some(named) = by_name.get_mut(&hash) else {
        by_name.insert(hash, Named::One(id));
        return;
    };
    match named {
        Named::One(first) if *first == id => {}
        Named::One(first) => {
            let first = *first;
            let mut files = crate::hashing::IndexMap::default();
            files.insert(first.file, vec![first]);
            files.entry(id.file).or_insert_with(Vec::new).push(id);
            *named = Named::More(Box::new(files));
        }
        Named::More(files) => {
            let ids = files.entry(id.file).or_default();
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
}

/// `id` no longer has the name whose hash is `hash`.
fn unname(by_name: &mut crate::hashing::Map<u64, Named>, hash: u64, id: EntryId) {
    let Some(named) = by_name.get_mut(&hash) else {
        return;
    };
    let left = match named {
        Named::One(only) if *only == id => None,
        Named::One(_) => return,
        Named::More(files) => {
            if let Some(ids) = files.get_mut(&id.file) {
                ids.retain(|other| *other != id);
                if ids.is_empty() {
                    files.swap_remove(&id.file);
                }
            }
            match files.first() {
                None => None,
                // One left, as a folder's names are.
                Some((_, ids)) if files.len() == 1 && ids.len() == 1 => Some(Named::One(ids[0])),
                Some(_) => return,
            }
        }
    };
    match left {
        Some(one) => *named = one,
        None => {
            by_name.remove(&hash);
        }
    }
}

/// What an entry sorts by: see `Listing::sort_key`.
#[derive(Clone, Debug)]
struct SortKeyOf<'a> {
    /// Its group is not read yet: after every group, either direction.
    later: bool,
    /// Its group, and its value in words after `num` (none the lowest).
    extra: Option<Arc<Extra>>,
    /// Where it stands before its value is looked at: a file after the
    /// folders while folders come first, then a hidden entry where
    /// `SortSpec::hidden_place` puts it, the lower first.
    tier: u8,
    /// What it is sorted by is not read yet: after the rest, either
    /// direction.
    unknown: bool,
    num: u64,
    /// The name's collation key.
    name: &'a [u8],
    id: EntryId,
}

impl SortKeyOf<'_> {
    fn group(&self) -> Option<&Group> {
        self.extra.as_ref()?.group.as_deref()
    }

    fn words(&self) -> Option<&[u8]> {
        self.extra.as_ref()?.words.as_deref()
    }
}

/// The first place from `from` on, of `len`, that `before` no longer
/// holds of (`before` holding of a run from the start, then of none), all
/// before `from` known to hold: probed a step after `from`, then twice as
/// far each time, then searched between the last two probes. As cheap as
/// a search from the start for one, and a walk for many in order.
fn gallop(len: usize, from: usize, before: impl Fn(usize) -> bool) -> usize {
    if from >= len || !before(from) {
        return from;
    }
    // `before(low)` holds; the answer is past it, at `high` at most.
    let (mut low, mut step) = (from, 1usize);
    let mut high = from + 1;
    while high < len && before(high) {
        low = high;
        step = step.saturating_mul(2);
        high = from.saturating_add(step);
    }
    let (mut a, mut b) = (low + 1, high.min(len));
    while a < b {
        let mid = a + (b - a) / 2;
        if before(mid) {
            a = mid + 1;
        } else {
            b = mid;
        }
    }
    a
}

/// An entry no listing holds (what a plan brings, ADR-135), keyed once for
/// the sort of the order it is placed in: what [`Listing::stand`] searches
/// the order's ranks by each time that order changes, no key made again.
/// What the sort reads of it and its name's collation key, not the entry.
#[derive(Clone, Debug)]
pub struct Keyed {
    stamp: SortStamp,
    later: bool,
    extra: Option<Arc<Extra>>,
    tier: u8,
    unknown: bool,
    num: u64,
    name: Box<[u8]>,
    id: EntryId,
}

impl Keyed {
    /// `entry` keyed for `sort`, as a listing keys what it holds.
    pub fn new(sort: &Sort, entry: &Entry) -> Self {
        let slot = Slot::new(entry.clone(), None);
        let SortKeyOf {
            later,
            extra,
            tier,
            unknown,
            num,
            id,
            ..
        } = Listing::sort_key(sort, &slot);
        Keyed {
            stamp: sort.stamp(),
            later,
            extra,
            tier,
            unknown,
            num,
            name: slot.key,
            id,
        }
    }

    fn key(&self) -> SortKeyOf<'_> {
        SortKeyOf {
            later: self.later,
            extra: self.extra.clone(),
            tier: self.tier,
            unknown: self.unknown,
            num: self.num,
            name: &self.name,
            id: self.id,
        }
    }

    /// The sort it was keyed for.
    pub fn stamp(&self) -> SortStamp {
        self.stamp
    }

    /// Where it stands against `other`, keyed for the same sort, in an
    /// order of that sort.
    pub fn against(&self, other: &Keyed) -> std::cmp::Ordering {
        Listing::compare(self.stamp.spec, &self.key(), &other.key())
    }

    /// The group it is in, where its sort groups; none while what groups
    /// it is not read (after every group).
    pub fn group(&self) -> Option<&Arc<Group>> {
        self.extra.as_ref()?.group.as_ref()
    }
}

/// Every version of every listing is read from this one clock, so a value
/// names one state of one listing. A pane that reopens its folder gets a
/// new listing whose versions cannot repeat the old one's: work keyed on a
/// version (a sorted order, requests already sent, measured names) sees the
/// replacement even though the location reads the same.
fn stamp() -> u64 {
    static CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    CLOCK.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// A sort of a listing shown, running on a worker (ADR-121): what it was
/// asked for, and where its order comes back.
#[derive(Debug)]
struct Sorting {
    sort: Sort,
    /// `sort`'s stamp when it was asked.
    made: SortStamp,
    companions_shown: bool,
    /// The listing's version when it was asked: one changed since is
    /// sorted again. Its events and what is changed directly wait for the
    /// order (`Listing::direct`): only what changes what is shown otherwise
    /// moves it (companions shown or not).
    version: u64,
    order: Receiver<Sorted>,
    /// Ends the sort once nothing waits for it.
    cancel: CancelToken,
}

/// An order made on a worker, and its ranks for placing what arrives
/// after it.
#[derive(Debug)]
struct Sorted {
    ids: Arc<[EntryId]>,
    ranks: Ranked,
}

/// A sort of a listing shown, for a worker (`Listing::sort_job`): the
/// window's thread sorts no folder anew.
pub struct SortJob {
    entries: Arc<crate::hashing::IndexMap<EntryId, Slot>>,
    sort: Sort,
    companions: bool,
    /// The names companions belong to that are listed.
    named: crate::hashing::Set<OsString>,
    order: Sender<Sorted>,
    /// Asked for another order since, or none at all: not worth finishing.
    cancel: CancelToken,
}

impl fmt::Debug for SortJob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SortJob")
            .field("entries", &self.entries.len())
            .field("sort", &self.sort)
            .finish_non_exhaustive()
    }
}

impl SortJob {
    /// Sort, then send the order. The entries are let go first, so the
    /// listing that takes the order finds them its own again and copies
    /// nothing when its events go on.
    pub fn run(self) {
        let SortJob {
            entries,
            sort,
            companions,
            named,
            order,
            cancel,
        } = self;
        if cancel.is_cancelled() {
            return;
        }
        let sorted = {
            let mut keyed = keys_of(
                &sort,
                &entries,
                0,
                |slot| shown_with(sort.spec, slot, companions, |owner| named.contains(owner)),
                &cancel,
            );
            // The sort is the long part: a sort let go of ends here, so
            // the entries are the listing's again at once.
            if cancel.is_cancelled() {
                return;
            }
            keyed.sort_unstable_by(|a, b| Listing::compare(sort.spec, a, b));
            Sorted {
                ids: keyed.iter().map(|key| key.id).collect(),
                ranks: ranks_of(&sort, &keyed),
            }
        };
        drop(entries);
        // A listing gone, or asked for another order since, does not wait
        // for it.
        let _ = order.send(sorted);
    }
}

/// What a pump hands to a worker for the listings it shows: a folder to
/// fill (ADR-120), an order to make (ADR-121).
#[derive(Debug)]
pub enum ListingJob {
    Fill(FillJob),
    Sort(SortJob),
    Read(ReadJob),
}

impl ListingJob {
    pub fn run(self) {
        match self {
            ListingJob::Fill(job) => job.run(),
            ListingJob::Sort(job) => job.run(),
            ListingJob::Read(job) => job.run(),
        }
    }

    /// What the scheduler calls it.
    pub fn label(&self) -> &'static str {
        match self {
            ListingJob::Fill(_) => "listing.fill",
            ListingJob::Sort(_) => "listing.sort",
            ListingJob::Read(_) => "listing.read",
        }
    }
}

/// What an order waits to read of a listing's entries
/// (`Listing::reading_wanted`), asked of its location from a worker: a
/// plugin's location is never called under the workspace's lock.
pub struct ReadJob {
    pub open: Arc<dyn OpenLocation>,
    pub ids: Vec<EntryId>,
    /// How much of them the order reads (`SortSpec::needs`).
    pub needs: Needs,
}

impl ReadJob {
    /// Ask for them, after what is drawn (`OpenLocation::read`).
    pub fn run(self) {
        self.open.read(&self.ids, self.needs, Priority::Normal);
    }
}

impl fmt::Debug for ReadJob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadJob")
            .field("ids", &self.ids.len())
            .field("needs", &self.needs)
            .finish_non_exhaustive()
    }
}

/// Whether `slot` is shown under `spec`, `is_named` saying whether a
/// companion's file is listed: see [`Listing::shown`].
fn shown_with(
    spec: SortSpec,
    slot: &Slot,
    companions: bool,
    is_named: impl Fn(&OsStr) -> bool,
) -> bool {
    if beside_its_file(slot, is_named) {
        return spec.show_hidden && companions;
    }
    spec.show_hidden || !slot.entry.is_hidden()
}

/// Whether `slot` is a companion whose file is listed, or a folder of
/// companions for its whole folder (`TagSpaces`' `.ts`), `is_named` saying
/// whether a name is listed: hidden even with hidden files (ADR-028).
fn beside_its_file(slot: &Slot, is_named: impl Fn(&OsStr) -> bool) -> bool {
    slot.beside
        .as_ref()
        .is_some_and(|owner| owner.is_empty() || is_named(owner))
}

/// Why what a listing holds is not shown ([`Listing::unshown`]): what a
/// pane with nothing shown says of itself, and the way to see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unshown {
    /// Everything listed is shown, or nothing is listed.
    #[default]
    Nothing,
    /// Hidden files are among it: Show hidden files shows them.
    Hidden,
    /// Only companions beside their file (ADR-028): shown with hidden
    /// files and `core.show_companions` both.
    Companions,
}

/// The entries a listing holds, which a sort on a worker shares
/// (`Listing::entries`).
type Entries = Arc<crate::hashing::IndexMap<EntryId, Slot>>;

/// The sort keys under `sort` of `entries` from the `from`th on that
/// `shown` keeps, not sorted yet. None once `cancel` fired while what the
/// sorter's keys answer was asked on every core (`answered_of`): the order
/// is let go of.
fn keys_of<'a>(
    sort: &Sort,
    entries: &'a Entries,
    from: usize,
    shown: impl Fn(&Slot) -> bool,
    cancel: &CancelToken,
) -> Vec<SortKeyOf<'a>> {
    let slots = || {
        entries.as_slice()[from..]
            .values()
            .filter(|slot| shown(slot))
    };
    let costly = sort.keys.as_ref().is_some_and(|keys| keys.costly);
    if !costly || crate::scheduler::on_window_thread() {
        return slots().map(|slot| Listing::sort_key(sort, slot)).collect();
    }
    let at: Arc<[usize]> = (from..entries.len())
        .filter(|&at| shown(&entries[at]))
        .collect();
    match answered_of(sort, entries, &at, cancel) {
        Some(answered) => at
            .iter()
            .zip(answered)
            .map(|(&at, answered)| Listing::key_answered(sort, &entries[at], answered))
            .collect(),
        None if cancel.is_cancelled() => Vec::new(),
        None => slots().map(|slot| Listing::sort_key(sort, slot)).collect(),
    }
}

/// What the sorter's keys answered for an entry (`Listing::answered`):
/// its group, and its value where only a plugin reads it.
#[derive(Clone, Default)]
struct Answered {
    group: Option<Arc<Group>>,
    value: Option<Arc<Group>>,
}

/// What the sorter's keys answer for the entries at `at` of `entries`, in
/// their order, in parts shared with the idle workers of the job's pool
/// (`scheduler::share`): never a thread more than it has, each part
/// begun only while `cancel` has not fired. None where they are too few
/// to be worth sharing, or once cancelled. Asked only of keys that are
/// costly (`Keys::costly`, `keys_of`): what a plugin reads of an entry's
/// name (its type, in the type database) costs a microsecond or more,
/// half a second for a folder of 300 000 files on one core, while what it
/// answers from groups it shares (a date's) costs nanoseconds, and
/// threads asking that at once only wait on one another (an order of
/// /nix/store by date took four times as long). Only the answers are made
/// there, which the keys share with every entry that has them; each
/// entry's key is made where its order is (`key_answered`). Never from the
/// window's thread, where keys answer from memory and leave to a worker
/// what reads (a type's name).
fn answered_of(
    sort: &Sort,
    entries: &Entries,
    at: &Arc<[usize]>,
    cancel: &CancelToken,
) -> Option<Vec<Answered>> {
    /// The entries of a part: sharing one costs tens of microseconds,
    /// what it answers a microsecond an entry.
    const EACH: usize = 4096;
    let parts = at.len().div_ceil(EACH);
    if parts < 2 {
        return None;
    }
    let out: Arc<Vec<parking_lot::Mutex<Vec<Answered>>>> =
        Arc::new((0..parts).map(|_| parking_lot::Mutex::default()).collect());
    let ran = {
        let (sort, entries, at, out) = (
            sort.clone(),
            Arc::clone(entries),
            Arc::clone(at),
            Arc::clone(&out),
        );
        crate::scheduler::share(parts, Priority::Visible, cancel, move |part| {
            let these = &at[part * EACH..((part + 1) * EACH).min(at.len())];
            *out[part].lock() = these
                .iter()
                .map(|&at| Listing::answered(&sort, &entries[at]))
                .collect();
        })
    };
    // Every part ended and what ran them let go of them (`share`).
    let out = Arc::try_unwrap(out).ok()?;
    ran.then(|| {
        out.into_iter()
            .flat_map(parking_lot::Mutex::into_inner)
            .collect()
    })
}

/// Whether what `key` reads of `e` is not read yet, or could not be: it
/// waits for it (`SortKey::waits`), after the rest.
fn unread(key: SortKey, e: &Entry) -> bool {
    key.waits() && key.applies_to(e) && (!key.has_read(&e.metadata) || e.metadata.is_unread())
}

/// The sort keys under `sort` of `entries` that `shown` keeps, in order.
fn keyed_of<'a>(
    sort: &Sort,
    entries: &'a Entries,
    shown: impl Fn(&Slot) -> bool,
) -> Vec<SortKeyOf<'a>> {
    let mut keyed = keys_of(sort, entries, 0, shown, &CancelToken::new());
    keyed.sort_unstable_by(|a, b| Listing::compare(sort.spec, a, b));
    keyed
}

/// The value of `key` for `e`, as sorted: a number, then words (its
/// collation key), each none where it has none, the lowest. `answered` is
/// what the sorter's keys said of what only a plugin reads
/// (`SortKey::keyed`); without it, nothing.
fn value_of(
    key: SortKey,
    answered: Option<&Arc<Group>>,
    e: &crate::grouping::Of<'_>,
) -> (u64, Option<Arc<[u8]>>) {
    use crate::entry::{Value, keys};
    let time = |k: &str| {
        e.metadata
            .value(k)
            .and_then(Value::as_time)
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs())
    };
    match key {
        SortKey::Name => (0, None),
        // A folder has none, below every size, 0 bytes included: a size
        // counts from 1.
        SortKey::Size if !key.applies_to(e) => (0, None),
        // A place by how many files it holds, or by the size it says it
        // has (a game's).
        SortKey::Size => (
            e.metadata
                .value(keys::FILES)
                .filter(|_| e.is_place())
                .or_else(|| e.metadata.value(keys::SIZE))
                .and_then(Value::as_u64)
                .map_or(0, |size| size.saturating_add(1)),
            None,
        ),
        SortKey::Modified => (time(keys::MODIFIED), None),
        SortKey::Deleted => (time(keys::TRASHED), None),
        SortKey::Created => (time(keys::CREATED), None),
        SortKey::Accessed => (time(keys::ACCESSED), None),
        SortKey::Rating => (
            e.metadata
                .value(keys::RATING)
                .and_then(Value::as_u64)
                .unwrap_or(0),
            None,
        ),
        // Case folded whole: a collation key tells `PNG` from `png` last.
        SortKey::Extension => (
            0,
            extension_of(e).map(|ext| Arc::from(collated(&ext.to_lowercase()))),
        ),
        SortKey::Tags => (0, tags_of(e).map(|tags| Arc::from(collated(&tags)))),
        SortKey::Kind | SortKey::Type | SortKey::Owner => answered.map_or((0, None), |group| {
            (group.rank, Some(Arc::clone(&group.key)))
        }),
        // As the file says it, from 1: none (`Bool(false)`) is the lowest.
        SortKey::Taken | SortKey::Duration => (
            key.field()
                .and_then(|field| e.metadata.value(field))
                .and_then(Value::as_u64)
                .map_or(0, |n| n.saturating_add(1)),
            None,
        ),
        // By its area, then its width.
        SortKey::Dimensions => (dimensions_rank(e), None),
        SortKey::Vcs => (
            u64::from(crate::vcs::State::rank(crate::vcs::State::known(e))),
            None,
        ),
        SortKey::Score => (score_rank(e), None),
        SortKey::Matched => (matched_rank(e), None),
        // Its path's words: a folder's files together, its subfolders' after.
        SortKey::Folder => (
            0,
            e.folder
                .map(|folder| Arc::from(crate::collate::sort_key(folder.as_os_str()))),
        ),
    }
}

/// Where a search matched in `e` (`keys::MATCHED`), as a sort by Matched
/// ranks it: its part from 1, then the more parts matched first among one
/// part's; where none is noted, the lowest.
fn matched_rank(e: &Entry) -> u64 {
    crate::fields::Matched::of(&e.metadata).map_or(0, |matched| {
        (u64::from(matched.part) << 32) | u64::from(u32::MAX - matched.parts)
    })
}

/// How near a search by meaning ranked `e` (`keys::SCORE`), as a sort by
/// Score ranks it: the score's order kept whole in a number from 1 (a
/// float's bits, the negative ones turned over, as `f64::total_cmp` orders
/// them); none the lowest.
fn score_rank(e: &Entry) -> u64 {
    use crate::entry::{Value, keys};
    let Some(&Value::Float(score)) = e.metadata.value(keys::SCORE) else {
        return 0;
    };
    let bits = score.to_bits();
    let ordered = if bits >> 63 == 1 {
        !bits
    } else {
        bits | 1 << 63
    };
    ordered.max(1)
}

/// A picture's size in pixels as a sort by Dimensions ranks it: its area,
/// then its width, from 1; none the lowest.
fn dimensions_rank(e: &Entry) -> u64 {
    use crate::entry::{Value, keys};
    let Some(Value::List(sides)) = e.metadata.value(keys::DIMENSIONS) else {
        return 0;
    };
    let side = |at: usize| sides.get(at).and_then(Value::as_u64).unwrap_or(0);
    let (width, height) = (side(0).min((1 << 24) - 1), side(1).min((1 << 24) - 1));
    ((width * height).min((1 << 39) - 1) << 24 | width) + 1
}

/// `text`'s collation key.
fn collated(text: &str) -> Box<[u8]> {
    crate::collate::sort_key(OsStr::new(text))
}

/// The extension of `e`'s name, as a sort and a group by extension read
/// it ([`extension_start`]).
pub fn extension_of(e: &Entry) -> Option<&str> {
    let name = e.name.as_encoded_bytes();
    let at = extension_start(name, e.is_dir())?;
    std::str::from_utf8(&name[at..]).ok()
}

/// Where the extension of `name` (a name's bytes,
/// `OsStr::as_encoded_bytes`, or a `str`'s) starts, after its last dot:
/// what a sort, a group by extension and a bulk rename read alike. None
/// for a folder, nor for a name that only starts with a dot (`.bashrc`),
/// nor after a dot that ends it (`notes.` keeps its dot); `archive.tar.gz`
/// has `gz`. A dot is one byte whatever the encoding, so both sides of it
/// are names still.
pub fn extension_start(name: &[u8], is_dir: bool) -> Option<usize> {
    if is_dir {
        return None;
    }
    let dot = name.iter().rposition(|&b| b == b'.')?;
    (dot > 0 && dot + 1 < name.len()).then_some(dot + 1)
}

/// `e`'s tags as one set, A to Z, as a sort and a group by tags read
/// them: none without any.
pub fn tags_of(e: &Entry) -> Option<String> {
    use crate::entry::{Value, keys};
    let Some(Value::List(tags)) = e.metadata.value(keys::TAGS) else {
        return None;
    };
    let mut tags: Vec<&str> = tags.iter().filter_map(Value::as_str).collect();
    if tags.is_empty() {
        return None;
    }
    tags.sort_by_cached_key(|tag| collated(tag));
    tags.dedup();
    Some(tags.join(", "))
}

/// Where the groups `a` and `b` stand under `spec`: a group that holds
/// only folders first while folders come first, then in the groups'
/// direction; alike when either is none (the order is not grouped).
// Out of line: only grouped orders come here, and the comparisons that do
// stay small enough to be inlined into every sort and merge.
#[inline(never)]
/// Where group `a` stands against `b` under `spec`, as an order has them
/// (`Listing::compare`): what places a group no entry is in yet among
/// those that are (ADR-135, `Pane::fresh_before`).
pub(crate) fn group_order(
    spec: SortSpec,
    a: Option<&Group>,
    b: Option<&Group>,
) -> std::cmp::Ordering {
    let (Some(a), Some(b)) = (a, b) else {
        return std::cmp::Ordering::Equal;
    };
    if std::ptr::eq(a, b) {
        return std::cmp::Ordering::Equal;
    }
    let folders = if spec.folders_first {
        b.folders.cmp(&a.folders)
    } else {
        std::cmp::Ordering::Equal
    };
    folders.then_with(|| {
        let o = a.standing(b);
        if spec.groups_ascending() {
            o
        } else {
            o.reverse()
        }
    })
}

/// Where `group`, which none of `spans` is, stands among them in an order
/// sorted by `spec` (ADR-135): before the first that comes after it,
/// `spans.len()` after them all. What places the heading of a group no
/// entry is in yet, over what arrives in it: the pane's
/// (`Pane::fresh_before`), and a column's beside it in its own order.
pub fn fresh_before(spec: SortSpec, group: &Group, spans: &[Span]) -> usize {
    spans.partition_point(|span| group_order(spec, span.group.as_deref(), Some(group)).is_lt())
}

/// A listing filled on a worker while it is not shown (ADR-120): shared by
/// the listing standing in for it and the job filling it.
#[derive(Debug)]
struct Fill {
    /// The listing filled, taken whole once done.
    filled: parking_lot::Mutex<Option<Listing>>,
    /// How many entries it holds so far: "Loading…" says it.
    count: std::sync::atomic::AtomicUsize,
    /// A job runs or is asked for: one at a time, in the events' order.
    asked: std::sync::atomic::AtomicBool,
    /// Whole, failed or sent elsewhere, and sorted: to be taken.
    done: std::sync::atomic::AtomicBool,
}

/// A job filling a listing on a worker (`Listing::fill_job`): the
/// window's thread builds no folder it opens.
pub struct FillJob {
    fill: Arc<Fill>,
    events: Receiver<ListingEvent>,
    sort: Sort,
}

impl fmt::Debug for FillJob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FillJob")
            .field("sort", &self.sort)
            .finish_non_exhaustive()
    }
}

impl FillJob {
    /// Apply what the location sent until nothing waits, then let the
    /// next wake ask again. Once the listing is whole, failed or sent
    /// elsewhere, sort it (its order kept in its cache, for the window to
    /// take ready) and say it is done: what comes after is the window's
    /// to apply, once the listing is shown. A listing nobody waits for
    /// (its folder left) is not filled further.
    pub fn run(self) {
        use std::sync::atomic::Ordering;
        let FillJob { fill, events, sort } = self;
        loop {
            if Arc::strong_count(&fill) == 1 {
                return;
            }
            {
                let mut filled = fill.filled.lock();
                let Some(listing) = filled.as_mut() else {
                    return;
                };
                while let Ok(event) = events.try_recv() {
                    let ends = matches!(
                        event,
                        ListingEvent::Complete | ListingEvent::Error(_) | ListingEvent::Redirect(_)
                    );
                    listing.apply(event);
                    fill.count.store(listing.len(), Ordering::Relaxed);
                    if ends {
                        listing.sorted(&sort);
                        fill.done.store(true, Ordering::Release);
                        return;
                    }
                }
            }
            // What came since the last look is still this job's, unless
            // the window asked for another (`fill_job`): no event is left
            // without a job to take it.
            fill.asked.store(false, Ordering::SeqCst);
            if events.is_empty() || fill.asked.swap(true, Ordering::SeqCst) {
                return;
            }
        }
    }
}

/// Why a listing failed (`ListingEvent::Error`): its kind, which what shows
/// it reads, and its message, the system's or its provider's, said where
/// it is shown (ADR-139, 8: nothing reads the kind back from the words).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListingError {
    pub kind: Failure,
    pub message: Words,
    /// The way out its provider offers, a button under its words: what
    /// asks the system for the access it refused (a Mac's Full Disk
    /// Access, ADR-165). Shown before the window's own.
    pub way_out: Option<(Words, crate::command::Invocation)>,
}

/// What kind of failure a listing's was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The system refused it: no permission.
    Denied,
    /// What it lists is not there, or not a folder.
    Missing,
    /// The volume or server holding it was let go of while it was shown
    /// (unmounted, its drive removed, its connection ended): it shows
    /// again once one is mounted there (ADR-149).
    Left,
    /// Anything else, a retry worth trying.
    Other,
}

impl ListingError {
    /// A failure its provider says in its own words.
    pub fn new(message: impl Into<Words>) -> Self {
        ListingError {
            kind: Failure::Other,
            message: message.into(),
            way_out: None,
        }
    }

    /// The system refused it (no permission), said in its provider's
    /// words.
    pub fn denied(message: impl Into<Words>) -> Self {
        ListingError {
            kind: Failure::Denied,
            message: message.into(),
            way_out: None,
        }
    }

    /// It offers `command`, said `label`, as the way out.
    #[must_use]
    pub fn with_way_out(
        mut self,
        label: impl Into<Words>,
        command: crate::command::Invocation,
    ) -> Self {
        self.way_out = Some((label.into(), command));
        self
    }

    /// What it lists is not there (a folder deleted while shown), said in
    /// its provider's words.
    pub fn missing(message: impl Into<Words>) -> Self {
        ListingError {
            kind: Failure::Missing,
            message: message.into(),
            way_out: None,
        }
    }

    /// The volume or server holding it was let go of (ADR-149), said in
    /// the words of what saw it go.
    pub fn left(message: impl Into<Words>) -> Self {
        ListingError {
            kind: Failure::Left,
            message: message.into(),
            way_out: None,
        }
    }

    /// The system's `error`, of the kind its code says, said by its kind
    /// (`op::io_words`).
    pub fn of_io(error: &std::io::Error) -> Self {
        ListingError {
            kind: Failure::of(error.kind()),
            message: crate::op::io_words(error),
            way_out: None,
        }
    }

    /// `error`, of the kind the first system error in its chain says, its
    /// chain said link by link (`Words::of_error`).
    pub fn of(error: anyhow::Error) -> Self {
        let kind = error
            .chain()
            .find_map(|cause| cause.downcast_ref::<std::io::Error>())
            .map_or(Failure::Other, |io| Failure::of(io.kind()));
        ListingError {
            kind,
            message: Words::of_error(error),
            way_out: None,
        }
    }
}

impl Failure {
    /// The kind of failure a system error of `kind` is.
    pub fn of(kind: std::io::ErrorKind) -> Self {
        use std::io::ErrorKind as K;
        match kind {
            K::PermissionDenied => Failure::Denied,
            K::NotFound | K::NotADirectory => Failure::Missing,
            _ => Failure::Other,
        }
    }
}

impl std::fmt::Display for ListingError {
    /// Its message in English, for logs (`Words`' `Display`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt::Display::fmt(&self.message, f)
    }
}

/// An in-memory view of a listing, kept up to date by applying events.
/// Insertion order is preserved so streaming order is stable; `sorted`
/// gives a cached order for a [`SortSpec`].
#[derive(Debug)]
pub struct Listing {
    /// Which listing this is; see [`stamp`].
    id: u64,
    /// Its hidden entries are shown whatever the pane's switch says.
    hidden_asked: bool,
    /// Shared only with a sort running on a worker (`sort_job`), which
    /// lets go before its order is sent: while it runs the listing takes
    /// no events, so `Arc::make_mut` finds them its own and copies
    /// nothing.
    entries: Arc<crate::hashing::IndexMap<EntryId, Slot>>,
    complete: bool,
    error: Option<ListingError>,
    /// What the answer rests on, when an index gave it
    /// (`ListingEvent::RestsOn`).
    rests_on: Option<RestsOn>,
    /// How many folders the walk left out (`ListingEvent::LeftOut`).
    left_out: usize,
    /// The names index the walk was for want of
    /// (`ListingEvent::WalkedWithout`).
    walked_without: Option<crate::names::Absent>,
    /// Some of its entries say where a search matched in them
    /// (`ListingEvent::SaysMatches`).
    says_matches: bool,
    /// Incremented on every change, so views know when to recompute. An
    /// event that changes nothing (a stat that found what the listing
    /// already had) leaves it alone, so work keyed on it cannot loop.
    version: u64,
    /// Incremented when a name appears, disappears or changes. Hydration
    /// leaves it alone, so work that depends only on names (a grid counting
    /// the lines each one wraps to) is not redone for every metadata batch.
    names_version: u64,
    /// Incremented when what was read of an entry on demand went, its file
    /// changed (ADR-131): what reads it asks again.
    fields_version: u64,
    /// Incremented when a change can move an entry already listed under
    /// every sort: a removal, a new name or kind. Arrivals leave it alone:
    /// they are appended to `entries`, and `sorted` places them.
    order_version: u64,
    /// Incremented when a size or a date (modified, put in the trash)
    /// changes: only the sorts by those keys depend on them.
    size_version: u64,
    modified_version: u64,
    /// Incremented when a known modification time changes (`Delta::rewritten`).
    rewritten_version: u64,
    rating_version: u64,
    /// Incremented when the location itself changed (`ListingEvent::Changed`).
    itself_version: u64,
    /// Incremented when entries were taken out: one that comes back (a
    /// file given a tag again) arrives bare, to be hydrated anew.
    removed_version: u64,
    /// Incremented when whether an entry already listed is shown may have
    /// changed: one taken out, renamed (to a dot name), hidden or no
    /// longer (a Mac's `UF_HIDDEN` its stat found), its companion's file
    /// arriving or going, companions shown or not. Metadata batches leave
    /// it alone.
    shown_version: u64,
    /// The entries that arrived or changed in place, each batch with the
    /// version it came with (`updated_since`): what a filter that reads
    /// metadata tests again, rather than every entry. Bounded
    /// (`UPDATES_KEPT`), its oldest let go first.
    updates: std::collections::VecDeque<(u64, Vec<EntryId>)>,
    /// How many ids `updates` holds.
    updates_len: usize,
    /// The version since which `updates` holds every change.
    updates_from: u64,
    sort_cache: parking_lot::Mutex<Option<SortCache>>,
    /// The rules of files beside a file, to hide them (ADR-028).
    companions: Option<Arc<crate::companions::Companions>>,
    /// The names companions listed belong to: one arriving re-sorts, so
    /// its companion is hidden.
    owners: crate::hashing::Set<OsString>,
    /// Each name listed, by its hash (`name_hasher`), with the entries that
    /// have it (`named`): a name is looked up, never searched for along the
    /// listing, which was the whole listing's for each name a command was
    /// given, each companion placed, each entry of a selection resolved.
    by_name: crate::hashing::Map<u64, Named>,
    name_hasher: crate::hashing::State,
    /// Entries renamed since a holder last asked (`take_renamed`): each
    /// id before and after.
    renamed: Vec<(EntryId, EntryId)>,
    /// Where the location said it is reached (`ListingEvent::Redirect`),
    /// until its holder shows it (`take_redirect`).
    redirect: Option<Location>,
    /// Where the folder it lists is reached since it moved
    /// (`ListingEvent::Moved`), `None` while it is where it was opened.
    moved: Option<Location>,
    /// A move its holder has not followed yet (`take_moved`): where it
    /// was reached before (`None`: where it was opened), and now.
    unfollowed: Option<(Option<Location>, Location)>,
    /// Where it is filled while it is not shown (ADR-120): a folder's
    /// listing is built and sorted on a worker and taken whole by
    /// `drain`; until then the one shown holds nothing. `None`: filled
    /// here, as it comes (a search's results, a listing shown).
    fill: Option<Arc<Fill>>,
    /// How many entries its fill had read when `drain` last looked.
    counted: usize,
    /// An order asked anew, made on a worker (ADR-121): until it is back
    /// the order before is shown (`order_shown`), and the listing takes
    /// no events.
    sorting: Option<Sorting>,
    /// What the pane's order reads of the entries and is being read
    /// (`reading_wanted`): until each is read, the order waits.
    reading: Option<Reading>,
    /// The changes made to it directly (`apply`, `set_fields`) while a sort
    /// on a worker held its entries (`is_sorting`), in the order made:
    /// applied by the next `drain`, once the order is back, as its events
    /// are. No change copies the entries a sort reads, nor voids the order
    /// it makes (ADR-121).
    direct: Vec<Direct>,
}

/// A change made to a listing directly while a sort held its entries
/// (`Listing::direct`).
#[derive(Debug)]
enum Direct {
    Event(ListingEvent),
    /// What was read on demand, or what the version control said
    /// (`Listing::set_fields`): the entries it updates are made from the
    /// listing's as they are when it is applied.
    Fields(Vec<(EntryId, &'static str, crate::entry::Value)>),
}

/// The reading an order waits for (ADR-121, amended): what a sort by a
/// stat or by what the providers read (a size, a date, an owner, tags)
/// needs of the entries shown, asked once the listing is whole. Until all
/// of it is read, the order shown stays as it is (the one before, or what
/// moved left where it was), and the order is then made whole on a
/// worker: placed as each batch of a reading came, a grouped folder of
/// 385 000 entries spent two seconds of the window's thread placing 377
/// of them, one pass over the order each.
///
/// What it asked is told without a list of ids: the entries are kept in
/// the order they came, so what came before `asked_to` was asked if it
/// waited, what came after is asked at the next pump. How many still wait
/// is kept as each is answered: read, unreadable, or gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reading {
    /// What an entry waits for: the sort's criteria that read
    /// (`SortKey::needs_metadata`), and whether hidden files are shown.
    reads: Reads,
    /// Whether companions were shown: an entry waits only if shown.
    companions: bool,
    /// The order's version it was counted at: what is shown changed
    /// otherwise (a companion's file came) is counted again.
    order_version: u64,
    /// The entries before this one, in the order they came, were asked.
    asked_to: usize,
    /// How many were asked in all, and how many of them still wait.
    asked: usize,
    waiting: usize,
}

/// What an order reads of its entries (`Reading::reads`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reads {
    key: Option<SortKey>,
    group: Option<SortKey>,
    show_hidden: bool,
    /// A stat, for where hidden files go (`SortSpec::hidden_needs_stat`).
    stat: bool,
}

impl Reads {
    fn of(spec: SortSpec) -> Self {
        let reads = |key: SortKey| key.needs_metadata().then_some(key);
        Reads {
            key: reads(spec.key),
            group: spec.group_key().and_then(reads),
            show_hidden: spec.show_hidden,
            stat: spec.hidden_needs_stat(),
        }
    }

    /// Whether `e` lacks what it reads (`SortKey::has_read`: a size or a
    /// date from a stat, tags or a rating from the providers), where it
    /// applies (`SortKey::applies_to`: a folder has no size); a place
    /// counts its files from the start. Where hidden files go reads a
    /// stat of every entry (`stat`).
    fn lacks(self, e: &Entry) -> bool {
        !e.is_place()
            && ((self.stat && !e.metadata.is_hydrated())
                || [self.key, self.group]
                    .into_iter()
                    .flatten()
                    .any(|key| key.applies_to(e) && !key.has_read(&e.metadata)))
    }
}

/// The spans of an order that is not grouped (`Listing::spans_shown`,
/// `Pane::groups`): one `Arc` for all of them, so what is kept by the
/// spans' identity (a view's rows, what arrives placed among them) is kept
/// while nothing is grouped, as it is while the groups stand.
pub(crate) fn no_spans() -> Arc<[Span]> {
    static NONE: std::sync::LazyLock<Arc<[Span]>> = std::sync::LazyLock::new(|| Arc::from([]));
    Arc::clone(&NONE)
}

impl Default for Listing {
    fn default() -> Self {
        let id = stamp();
        Listing {
            hidden_asked: false,
            id,
            entries: Arc::default(),
            complete: false,
            error: None,
            rests_on: None,
            left_out: 0,
            walked_without: None,
            says_matches: false,
            version: id,
            names_version: id,
            fields_version: id,
            order_version: id,
            size_version: id,
            modified_version: id,
            rewritten_version: id,
            rating_version: id,
            itself_version: id,
            removed_version: id,
            shown_version: id,
            updates: std::collections::VecDeque::new(),
            updates_len: 0,
            updates_from: id,
            sort_cache: parking_lot::Mutex::new(None),
            companions: None,
            owners: crate::hashing::Set::default(),
            by_name: crate::hashing::Map::default(),
            name_hasher: crate::hashing::State::default(),
            renamed: Vec::new(),
            redirect: None,
            moved: None,
            unfollowed: None,
            fill: None,
            counted: 0,
            sorting: None,
            reading: None,
            direct: Vec::new(),
        }
    }
}

/// A listing let go of on the window's thread (a pane showing another
/// folder, a tab going to sleep, a column closed) is freed on a worker.
impl Drop for Listing {
    fn drop(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        let entries = std::mem::take(&mut self.entries);
        let order = self.sort_cache.get_mut().take();
        let owners = std::mem::take(&mut self.owners);
        let by_name = std::mem::take(&mut self.by_name);
        crate::scheduler::let_go((entries, order, owners, by_name));
    }
}

impl Listing {
    /// A listing that hides the files beside a file `companions` names,
    /// while their file is listed (ADR-028).
    pub fn with_companions(companions: Arc<crate::companions::Companions>) -> Self {
        let mut listing = Listing::default();
        listing.companions = Some(companions);
        listing
    }

    /// This listing, its hidden entries shown whatever the pane's switch
    /// says ([`LocationProvider::shows_hidden`]).
    #[must_use]
    pub fn showing_hidden(mut self) -> Self {
        self.hidden_asked = true;
        self
    }

    /// This listing, filled on a worker while it is not shown (ADR-120):
    /// what is returned stands for it, holding nothing (`is_held`), until
    /// `drain` takes it whole and sorted, under the same id. The pump
    /// asks for the jobs that fill it (`fill_job`). A folder appears so;
    /// a search's results are shown as they come.
    #[must_use]
    pub fn filled_elsewhere(self) -> Self {
        let mut shown = Listing::default();
        shown.id = self.id;
        shown.fill = Some(Arc::new(Fill {
            filled: parking_lot::Mutex::new(Some(self)),
            count: std::sync::atomic::AtomicUsize::new(0),
            asked: std::sync::atomic::AtomicBool::new(false),
            done: std::sync::atomic::AtomicBool::new(false),
        }));
        shown
    }

    /// Whether it stands for a listing filled elsewhere (ADR-120): nothing
    /// of it is shown, and it is neither complete nor failed, until it is
    /// taken whole.
    pub fn is_held(&self) -> bool {
        self.fill.is_some()
    }

    /// How many entries the listing filled elsewhere holds so far.
    pub fn filling_count(&self) -> Option<usize> {
        self.fill
            .as_ref()
            .map(|fill| fill.count.load(std::sync::atomic::Ordering::Relaxed))
    }

    /// The job that applies what `events` hold to the listing filled
    /// elsewhere, for a worker: when some wait, none runs, and it is not
    /// done. `sort` is the order it is shown in.
    pub fn fill_job(
        &self,
        events: &Receiver<ListingEvent>,
        sort: impl Into<Sort>,
    ) -> Option<FillJob> {
        use std::sync::atomic::Ordering;
        let fill = self.fill.as_ref()?;
        if fill.done.load(Ordering::Acquire)
            || events.is_empty()
            || fill.asked.swap(true, Ordering::SeqCst)
        {
            return None;
        }
        Some(FillJob {
            fill: Arc::clone(fill),
            events: events.clone(),
            sort: sort.into(),
        })
    }

    /// The listing filled elsewhere, once done and its job let go of it.
    fn take_filled(&self) -> Option<Listing> {
        let fill = self.fill.as_ref()?;
        if !fill.done.load(std::sync::atomic::Ordering::Acquire) {
            return None;
        }
        // A job still letting go of it: taken at the wake it sends after.
        fill.filled.try_lock()?.take()
    }

    /// The order to show for `spec` (ADR-121): its own when the listing
    /// has it, or can place what changed in it; while one asked anew is
    /// made on a worker (`sort_job`), the order the listing had before,
    /// kept current as entries come and go. Sorted here only when it has
    /// no order to show. What reads a pane's order reads this one: it
    /// acts on the order drawn.
    pub fn order_shown(&self, sort: impl Into<Sort>) -> Arc<[EntryId]> {
        let sort = sort.into();
        match self.order_before(&sort) {
            Some(before) => self.sorted(before),
            None => self.sorted(sort),
        }
    }

    /// The sort the order shown for `sort` is made with (`order_shown`):
    /// another's while `sort`'s is made on a worker (ADR-121). What
    /// arrives is keyed for it ([`Keyed`]).
    pub fn sort_shown(&self, sort: impl Into<Sort>) -> Sort {
        let sort = sort.into();
        self.order_before(&sort).unwrap_or(sort)
    }

    /// Where each of `likes`, entries it does not hold (what a plan brings,
    /// ADR-135), would stand in the order shown for `sort` (`order_shown`):
    /// the place of the first shown entry after it, the order's length past
    /// the last; and where they stand among themselves, as the order would
    /// have them. Each keyed once ([`Keyed`]), then placed by
    /// [`Listing::stand`]. Whether each is shown (a hidden name, a filter)
    /// is not asked here.
    pub fn standing(&self, sort: impl Into<Sort>, likes: &[&Entry]) -> (Vec<usize>, Vec<usize>) {
        let sort = self.sort_shown(sort);
        let keyed: Vec<Keyed> = likes.iter().map(|e| Keyed::new(&sort, e)).collect();
        let mut among: Vec<usize> = (0..keyed.len()).collect();
        among.sort_by(|a, b| keyed[*a].against(&keyed[*b]));
        let mut rank = vec![0; keyed.len()];
        for (at, i) in among.into_iter().enumerate() {
            rank[i] = at;
        }
        let keyed: Vec<&Keyed> = keyed.iter().collect();
        let at = self
            .stand(&sort, &keyed)
            .expect("keyed for the sort it is placed by");
        (at, rank)
    }

    /// Where each of `keyed` (entries it does not hold, keyed for `sort`,
    /// the order shown's: [`Listing::sort_shown`]) would stand in the order
    /// shown: the place of the first entry after it, the order's length
    /// past the last. Searched among the order's ranks, as arrivals are
    /// placed (`place`): a few comparisons each, none of them looking an
    /// entry up unless two names begin alike for 16 bytes, and no key made
    /// again. Given in their order among themselves (as `Keyed::against`
    /// has them), each is searched from where the one before stands, a
    /// step and then twice as far (a galloping search): placing as many as
    /// the order holds is a walk of it, not a search from its start for
    /// each. `None` where one was keyed for another sort, to be keyed
    /// again.
    pub fn stand(&self, sort: &Sort, keyed: &[&Keyed]) -> Option<Vec<usize>> {
        let stamp = sort.stamp();
        if keyed.iter().any(|k| k.stamp != stamp) {
            return None;
        }
        let order = self.sorted(sort);
        // Where each of `keyed` stands, `before(i, key)` saying whether the
        // `i`th of `len` comes before `key`.
        let walk = |len: usize, before: &dyn Fn(usize, &SortKeyOf<'_>) -> bool| {
            let mut from = 0;
            let mut last: Option<&Keyed> = None;
            keyed
                .iter()
                .map(|keyed| {
                    // One out of order: searched from the start.
                    if last.is_some_and(|last| keyed.against(last).is_lt()) {
                        from = 0;
                    }
                    last = Some(keyed);
                    let key = keyed.key();
                    from = gallop(len, from, |i| before(i, &key));
                    from
                })
                .collect::<Vec<usize>>()
        };
        let ranked: Option<Vec<usize>> = {
            let cache = self.sort_cache.lock();
            cache
                .as_ref()
                .filter(|c| Arc::ptr_eq(&c.ids, &order) && c.ranks.len() == order.len())
                .map(|c| {
                    walk(c.ranks.len(), &|i, key| {
                        let probe = Rank::with(key, 0);
                        self.compare_rank(sort.spec, &c.extras, &c.ranks[i], key, &probe)
                            .is_lt()
                    })
                })
        };
        // No ranks beside the order (it is being made again): each entry
        // probed is keyed as it is compared.
        Some(ranked.unwrap_or_else(|| {
            walk(order.len(), &|i, key| {
                self.entries.get(&order[i]).is_some_and(|slot| {
                    Self::compare(sort.spec, &Self::sort_key(sort, slot), key).is_lt()
                })
            })
        }))
    }

    /// Where each group starts in the order shown for `sort`
    /// (`order_shown`), its label and its count (ADR-130); empty when it is
    /// not grouped. Told from how many each group holds, which the order
    /// keeps as entries are placed (`Runs`): as many steps as groups, not
    /// entries.
    ///
    /// One `Arc` for as long as they stand, and one for every order not
    /// grouped (`no_spans`): what is made of them is kept by their
    /// identity (`Arc::ptr_eq`).
    pub fn spans_shown(&self, sort: impl Into<Sort>) -> Arc<[Span]> {
        let sort = sort.into();
        self.order_shown(&sort);
        let mut cache = self.sort_cache.lock();
        let Some(c) = cache.as_mut() else {
            return no_spans();
        };
        if c.sort.grouping().is_none() {
            return no_spans();
        }
        if let Some(spans) = &c.spans {
            return Arc::clone(spans);
        }
        let spans: Arc<[Span]> = match &c.runs {
            Some(runs) => runs.spans().into(),
            None => no_spans(),
        };
        c.spans = Some(Arc::clone(&spans));
        spans
    }

    /// The sort of the order it holds, when that order is current but for
    /// another sort than `sort`: the one to show while `sort`'s is made.
    /// Also when it is `sort`'s, but what moved in it while it waited for
    /// its reading was left where it was: once read, it is made whole.
    fn order_before(&self, sort: &Sort) -> Option<Sort> {
        let cache = self.sort_cache.lock();
        let c = cache.as_ref()?;
        let current =
            c.stamp == self.order_version && c.companions_shown == self.companions_shown();
        let read = c.unplaced && !self.reading_holds();
        (current && (!c.holds(&sort.stamp()) || read)).then(|| c.sort.clone())
    }

    /// The sort that makes `spec`'s order on a worker (ADR-121), when the
    /// order shown is another's (`order_shown`) and none runs for it. A
    /// sort asked for another spec is let go, whether `spec` needs one or
    /// has its order already: the last asked wins. Until its order is back
    /// the listing takes no events.
    pub fn sort_job(&mut self, sort: impl Into<Sort>) -> Option<SortJob> {
        let sort = sort.into();
        let made = sort.stamp();
        if self.fill.is_some() || self.sorting.as_ref().is_some_and(|s| s.made == made) {
            return None;
        }
        self.let_go_of_sort();
        // An order that reads what its entries lack is made once they are
        // read: the order before stays shown meanwhile.
        if sort.spec.needs_metadata() && self.reading_holds() {
            return None;
        }
        self.order_before(&sort)?;
        let cancel = CancelToken::new();
        let companions = self.companions_shown();
        let named = self
            .owners
            .iter()
            .filter(|owner| self.is_named(owner))
            .cloned()
            .collect();
        let (order, sorted) = crossbeam_channel::bounded(1);
        let asked = self.as_asked(&sort);
        self.sorting = Some(Sorting {
            sort,
            made,
            companions_shown: companions,
            version: self.version,
            order: sorted,
            cancel: cancel.clone(),
        });
        Some(SortJob {
            entries: Arc::clone(&self.entries),
            sort: asked,
            companions,
            named,
            order,
            cancel,
        })
    }

    /// Let go of the sort under way, its order no one's any more.
    fn let_go_of_sort(&mut self) {
        if let Some(sorting) = self.sorting.take() {
            sorting.cancel.cancel();
        }
    }

    /// Whether an order asked anew is made on a worker: its events wait
    /// until it is back, which wakes the window. Also while a sort let go
    /// of still holds the entries, which applying them would copy whole on
    /// the window's thread (ADR-121): its end wakes it too.
    pub fn is_sorting(&self) -> bool {
        self.sorting.is_some() || Arc::strong_count(&self.entries) > 1
    }

    /// Whether what a worker made waits to be taken (a folder filled, an
    /// order made), or what was changed directly while a sort ran waits to
    /// be applied now that none holds the entries: the next pump takes it,
    /// and the job's one wake may have been spent on a pump that had no
    /// budget left for this listing.
    pub fn has_result(&self) -> bool {
        self.fill
            .as_ref()
            .is_some_and(|fill| fill.done.load(std::sync::atomic::Ordering::Acquire))
            || self
                .sorting
                .as_ref()
                .is_some_and(|sorting| !sorting.order.is_empty())
            || (!self.direct.is_empty() && !self.is_sorting())
    }

    /// Take the order a worker made, if it came: shown from now on.
    /// Whether it was.
    fn take_sorted(&mut self) -> bool {
        let Some(sorting) = &self.sorting else {
            return false;
        };
        let sorted = match sorting.order.try_recv() {
            Ok(sorted) => sorted,
            Err(crossbeam_channel::TryRecvError::Empty) => return false,
            // Never run: asked again.
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                self.sorting = None;
                return false;
            }
        };
        let Some(sorting) = self.sorting.take() else {
            return false;
        };
        if sorting.version != self.version {
            // Changed under it: sorted again.
            return false;
        }
        let mut cache = SortCache::new(
            self.order_version,
            sorting.sort,
            sorting.companions_shown,
            sorted.ids,
            sorted.ranks,
            self.entries.len(),
        );
        // Made with the keys as they answered when asked: answers changed
        // since make it again.
        cache.made = sorting.made;
        *self.sort_cache.get_mut() = Some(cache);
        // Another order, and other entries shown where hidden files are.
        let now = stamp();
        self.shown_version = now;
        self.version = now;
        true
    }

    fn slot(&mut self, e: Entry) -> Slot {
        let slot = Slot::new(e, self.companions.as_deref());
        if let Some(owner) = &slot.beside {
            self.owners.insert(owner.clone());
        }
        slot
    }

    /// Whether companions are shown changed (`core.show_companions`):
    /// what is shown may, so the order is made again and whoever keys on
    /// the listing's versions sees it.
    pub fn companions_changed(&mut self) {
        if self.owners.is_empty() {
            return;
        }
        self.order_version = stamp();
        self.shown_version = stamp();
        self.version = stamp();
    }

    /// Whether companions are shown now (with hidden files).
    fn companions_shown(&self) -> bool {
        self.companions.as_ref().is_some_and(|c| c.shown())
    }

    /// What the order by `spec` waits to read of the entries shown, for
    /// the pane to ask of the location (`OpenLocation::read`, as much as
    /// `SortSpec::needs` says; ADR-121 amended): once the listing is
    /// whole, every entry that lacks what it reads (`Reads::lacks`);
    /// after, each that came since; every one again when what it reads
    /// changed, or what is shown did otherwise than by a change of the
    /// entry (a companion's file came). Empty when nothing is to be
    /// asked. An order that reads nothing forgets it.
    pub fn reading_wanted(&mut self, spec: SortSpec) -> Vec<EntryId> {
        let mut spec = spec;
        spec.show_hidden |= self.hidden_asked;
        if !spec.needs_metadata() {
            self.reading = None;
            return Vec::new();
        }
        if !self.complete || self.fill.is_some() {
            return Vec::new();
        }
        let reads = Reads::of(spec);
        let companions = self.companions_shown();
        let kept = self
            .reading
            .filter(|r| r.reads == reads && r.companions == companions);
        let counted = kept.filter(|r| r.order_version == self.order_version);
        let from = counted.map_or(0, |r| r.asked_to);
        if counted.is_some() && from == self.entries.len() {
            return Vec::new();
        }
        let ids: Vec<EntryId> = self.entries.as_slice()[from..]
            .values()
            .filter(|slot| self.reading_waits(reads, companions, slot))
            .map(|slot| slot.entry.id)
            .collect();
        // Counted again from the start: what was read stays read.
        let (asked, waiting) = match (counted, kept) {
            (Some(r), _) => (r.asked + ids.len(), r.waiting + ids.len()),
            (None, Some(r)) => (r.asked - r.waiting + ids.len(), ids.len()),
            (None, None) => (ids.len(), ids.len()),
        };
        self.reading = Some(Reading {
            reads,
            companions,
            order_version: self.order_version,
            asked_to: self.entries.len(),
            asked,
            waiting,
        });
        ids
    }

    /// Wait for no reading: the listing is no longer in the pane's order
    /// (a folder opened in place, closed). What moved meanwhile is placed
    /// when its order is made again.
    pub fn let_go_of_reading(&mut self) {
        self.reading = None;
    }

    /// How far the reading the order waits for went (`reading_wanted`):
    /// how many of those asked were read, and how many were asked; none
    /// once all were.
    pub fn reading(&self) -> Option<(usize, usize)> {
        self.reading
            .filter(|r| r.waiting > 0)
            .map(|r| (r.asked - r.waiting, r.asked))
    }

    /// Whether the order waits for its reading: what moves meanwhile is
    /// not placed, and no order that reads is made.
    fn reading_holds(&self) -> bool {
        self.reading.is_some_and(|r| r.waiting > 0)
    }

    /// Whether `slot` waits for what `reads` reads: shown, and lacking it.
    fn reading_waits(&self, reads: Reads, companions: bool, slot: &Slot) -> bool {
        let spec = SortSpec {
            show_hidden: reads.show_hidden,
            ..SortSpec::default()
        };
        reads.lacks(&slot.entry) && shown_with(spec, slot, companions, |owner| self.is_named(owner))
    }

    /// Whether the entry `id` is one the reading asked (`Some`), and
    /// whether it still waits.
    fn read_state(&self, id: EntryId) -> Option<bool> {
        let r = self.reading?;
        let (at, _, slot) = self.entries.get_full(&id)?;
        (at < r.asked_to).then(|| self.reading_waits(r.reads, r.companions, slot))
    }

    /// The entry `id` the reading asked, which waited when it was `was`,
    /// has changed: answered, it waits no more.
    fn note_read(&mut self, id: EntryId, was: Option<bool>) {
        let Some(was) = was else { return };
        let now = self.read_state(id).unwrap_or(false);
        if let Some(r) = self.reading.as_mut() {
            match (was, now) {
                (true, false) => r.waiting -= 1,
                (false, true) => r.waiting += 1,
                _ => {}
            }
        }
    }

    /// Apply one event. Returns whether the listing changed. While a sort
    /// on a worker holds its entries (`is_sorting`), the event is kept and
    /// applied by the next `drain` once the order is back: nothing then
    /// changed yet.
    pub fn apply(&mut self, event: ListingEvent) -> bool {
        if self.is_sorting() {
            self.direct.push(Direct::Event(event));
            return false;
        }
        self.apply_now(event)
    }

    /// Apply what was changed directly while a sort held the entries
    /// (`direct`), in the order it was: how many of them changed the
    /// listing.
    fn apply_direct(&mut self) -> usize {
        let mut n = 0;
        for change in std::mem::take(&mut self.direct) {
            n += usize::from(match change {
                Direct::Event(event) => self.apply_now(event),
                Direct::Fields(values) => self.set_fields_now(values),
            });
        }
        n
    }

    fn apply_now(&mut self, event: ListingEvent) -> bool {
        let mut delta = Delta::default();
        match event {
            ListingEvent::Added(batch) => {
                for e in batch {
                    self.upsert(e, true, &mut delta);
                }
            }
            ListingEvent::Updated(batch) => {
                for e in batch {
                    self.upsert(e, false, &mut delta);
                }
            }
            ListingEvent::Removed(ids) => {
                let before = self.entries.len();
                // A companion gone, or the file one belonged to: whether
                // the other is shown changed, so the order is made again.
                let companions = !self.owners.is_empty()
                    && ids.iter().any(|id| {
                        self.entries.get(id).is_some_and(|slot| {
                            slot.beside.is_some() || self.owners.contains(&slot.entry.name)
                        })
                    });
                if let Some(c) = self.sort_cache.get_mut().as_mut() {
                    // What the order placed leaves it; what it had not
                    // placed yet leaves the arrivals still to place. The
                    // indexes are those before any of the batch goes, so
                    // they are told against what was placed then.
                    let placed = c.seen;
                    for id in &ids {
                        if let Some(at) = self.entries.get_index_of(id)
                            && at < placed
                            && c.gone.insert(*id)
                        {
                            c.seen -= 1;
                        }
                    }
                }
                // What the reading asked that goes: answered, and no more
                // before where it asks from.
                if let Some(r) = self.reading {
                    let (mut before, mut waited) = (0, 0);
                    let mut told = crate::hashing::Set::<EntryId>::default();
                    for id in &ids {
                        if let Some(state) = self.read_state(*id)
                            && told.insert(*id)
                        {
                            before += 1;
                            waited += usize::from(state);
                        }
                    }
                    self.reading = Some(Reading {
                        asked_to: r.asked_to - before,
                        waiting: r.waiting - waited,
                        ..r
                    });
                }
                for id in &ids {
                    if let Some(slot) = self.entries.get(id) {
                        let hash = self.name_hasher.hash_one(slot.entry.name.as_os_str());
                        unname(&mut self.by_name, hash, *id);
                    }
                }
                if ids.len() > 1 {
                    // One pass instead of an O(n) shift per id: one id is
                    // one shift, as long as the pass.
                    let gone: crate::hashing::Set<EntryId> = ids.into_iter().collect();
                    Arc::make_mut(&mut self.entries).retain(|id, _| !gone.contains(id));
                } else {
                    let entries = Arc::make_mut(&mut self.entries);
                    for id in ids {
                        entries.shift_remove(&id);
                    }
                }
                if self.entries.len() != before {
                    delta = Delta::removal(companions);
                    self.removed_version = stamp();
                }
            }
            ListingEvent::Unreadable(ids) => {
                use crate::entry::{Provenance, Value, keys};
                for id in ids {
                    let was = self.reading.and_then(|_| self.read_state(id));
                    let Some(slot) = Arc::make_mut(&mut self.entries).get_mut(&id) else {
                        continue;
                    };
                    // What was known of it stands.
                    if slot.entry.metadata.is_hydrated() {
                        continue;
                    }
                    slot.entry.metadata.set(
                        keys::UNREAD,
                        Value::Bool(true),
                        Provenance::Filesystem,
                    );
                    self.note_read(id, was);
                    delta.touched.push(id);
                    delta.any = true;
                }
            }
            ListingEvent::Renamed(pairs) => {
                let (olds, news): (Vec<EntryId>, Vec<Entry>) = pairs.into_iter().unzip();
                let held: Vec<(EntryId, EntryId)> = olds
                    .iter()
                    .zip(&news)
                    .filter(|(old, new)| self.entries.contains_key(*old) && old != &&new.id)
                    .map(|(old, new)| (*old, new.id))
                    .collect();
                let gone: Vec<EntryId> = held.iter().map(|(old, _)| *old).collect();
                let removed = self.apply_now(ListingEvent::Removed(gone));
                let added = self.apply_now(ListingEvent::Added(news));
                self.renamed.extend(held);
                // A listing no holder asks (a test's, a tool's) keeps the
                // latest only.
                let over = self.renamed.len().saturating_sub(RENAMED_KEPT);
                self.renamed.drain(..over);
                return removed || added;
            }
            ListingEvent::Complete => {
                delta.any = !self.complete || self.error.is_some();
                self.complete = true;
                self.error = None;
            }
            ListingEvent::Error(e) => {
                delta.any = self.error.as_ref() != Some(&e);
                self.error = Some(e);
            }
            ListingEvent::Changed => {
                self.itself_version = stamp();
                delta.any = true;
            }
            ListingEvent::RestsOn(rests_on) => {
                delta.any = self.rests_on != rests_on;
                self.rests_on = rests_on;
            }
            ListingEvent::LeftOut(n) => {
                delta.any = self.left_out != n;
                self.left_out = n;
            }
            ListingEvent::SaysMatches => {
                delta.any = !self.says_matches;
                self.says_matches = true;
            }
            ListingEvent::WalkedWithout(absent) => {
                delta.any = self.walked_without != absent;
                self.walked_without = absent;
            }
            ListingEvent::Redirect(location) => {
                self.redirect = Some(location);
                delta.any = true;
            }
            ListingEvent::Moved(path) => {
                let now = Location::from_path(path);
                if self.moved.as_ref() != Some(&now) {
                    let before = match self.unfollowed.take() {
                        Some((before, _)) => before,
                        None => self.moved.clone(),
                    };
                    self.unfollowed = Some((before, now.clone()));
                    self.moved = Some(now);
                    delta.any = true;
                }
            }
        }
        for (moved, version) in [
            (delta.name, &mut self.names_version),
            (delta.order, &mut self.order_version),
            (delta.order || delta.gone, &mut self.shown_version),
            (delta.size, &mut self.size_version),
            (delta.modified, &mut self.modified_version),
            (delta.rewritten, &mut self.rewritten_version),
            (delta.rating, &mut self.rating_version),
            (delta.fields, &mut self.fields_version),
            (delta.any, &mut self.version),
        ] {
            if moved {
                *version = stamp();
            }
        }
        if !delta.touched.is_empty() {
            self.note_updates(delta.touched);
        }
        delta.any
    }

    /// Note `touched`, arrived or changed in place, under the version just
    /// stamped, letting go of the oldest batches past `UPDATES_KEPT`.
    fn note_updates(&mut self, touched: Vec<EntryId>) {
        self.updates_len += touched.len();
        self.updates.push_back((self.version, touched));
        let kept = UPDATES_KEPT.max(self.entries.len() / 4);
        while self.updates_len > kept {
            let Some((at, ids)) = self.updates.pop_front() else {
                break;
            };
            self.updates_len -= ids.len();
            self.updates_from = at;
        }
    }

    fn upsert(&mut self, e: Entry, insert: bool, delta: &mut Delta) {
        let was = self.reading.and_then(|_| self.read_state(e.id));
        let id = e.id;
        self.upsert_entry(e, insert, delta);
        self.note_read(id, was);
    }

    fn upsert_entry(&mut self, mut e: Entry, insert: bool, delta: &mut Delta) {
        use crate::entry::keys;
        let id = e.id;
        match Arc::make_mut(&mut self.entries).entry(id) {
            indexmap::map::Entry::Occupied(mut slot) => {
                let old = &slot.get().entry;
                // A re-listing (refresh, a watcher's rescan) sends bare
                // entries: keep what hydration found rather than blanking
                // every column until the rows are stat-ed again. What its
                // stat said is kept whole, its kind, its target and whether
                // it is hidden too (a Mac's UF_HIDDEN, which a listing may
                // not tell; it is stat-ed again after), so with the same
                // name nothing changes: told without a copy of each row's
                // metadata, the whole folder's on every refresh.
                if !e.metadata.is_hydrated() && old.metadata.is_hydrated() && old.name == e.name {
                    return;
                }
                // A stat alone (a search walked again) says less than what
                // was read of it: what the providers read stays under the
                // new stat, so its tags do not go until it is read again.
                // Not what could not be read: a stat that reads it now is
                // the first word on it.
                if !e.metadata.is_filled()
                    && old.metadata.is_filled()
                    && !old.metadata.is_unread()
                    && old.name == e.name
                {
                    let mut known = old.metadata.clone();
                    known.merge(std::mem::take(&mut e.metadata));
                    e.metadata = known;
                }
                // What was read of it on demand stays while its file is the
                // same; once the file changed, it is read again.
                let same_file = old.metadata.value(keys::SIZE) == e.metadata.value(keys::SIZE)
                    && old.metadata.value(keys::MODIFIED) == e.metadata.value(keys::MODIFIED);
                for key in keys::READ_ON_DEMAND {
                    if let Some(value) = old.metadata.value(key)
                        && e.metadata.value(key).is_none()
                    {
                        if same_file {
                            e.metadata.set(
                                key,
                                value.clone(),
                                crate::entry::Provenance::Filesystem,
                            );
                        } else {
                            delta.fields = true;
                        }
                    }
                }
                // What the version control said of it stays until it says
                // again (ADR-134): the pane asks it anew once a file was
                // written (`rewritten_version`).
                if let Some(value) = old.metadata.value(keys::VCS)
                    && e.metadata.value(keys::VCS).is_none()
                {
                    e.metadata.set(
                        keys::VCS,
                        value.clone(),
                        crate::entry::Provenance::Filesystem,
                    );
                }
                let d = Delta::between(old, &e);
                if !d.any {
                    return;
                }
                // One placed: what it was placed by, to find it again. One
                // not placed yet is an arrival, placed as one.
                if let Some(c) = self.sort_cache.get_mut().as_mut()
                    && slot.index() < c.seen
                    && c.moves(&d, old, &e)
                {
                    // While the order waits for its reading, it is made
                    // whole once read (`order_before`).
                    if self.reading.is_some_and(|r| r.waiting > 0) {
                        c.unplaced = true;
                    } else {
                        c.moved.push(Moved::of(Self::sort_key(&c.sort, slot.get())));
                    }
                }
                if d.name {
                    let before = self.name_hasher.hash_one(old.name.as_os_str());
                    let after = self.name_hasher.hash_one(e.name.as_os_str());
                    unname(&mut self.by_name, before, e.id);
                    name(&mut self.by_name, after, e.id);
                    let replaced = Slot::new(e, self.companions.as_deref());
                    if let Some(owner) = &replaced.beside {
                        self.owners.insert(owner.clone());
                        delta.order = true;
                    }
                    if self.owners.contains(&replaced.entry.name) {
                        delta.order = true;
                    }
                    *slot.get_mut() = replaced;
                } else {
                    // Its slot keeps the key it has.
                    e.name_key.0 = None;
                    slot.get_mut().entry = e;
                }
                delta.touched.push(id);
                delta.any = true;
                delta.name |= d.name;
                delta.order |= d.order;
                delta.size |= d.size;
                delta.modified |= d.modified;
                delta.rewritten |= d.rewritten;
                delta.rating |= d.rating;
            }
            indexmap::map::Entry::Vacant(_) => {
                if insert {
                    let new = self.slot(e);
                    // A companion, or the file one belongs to: whether a
                    // listed entry is shown changed, so the order is made
                    // again (rare: a Mac's `._` files, sidecars).
                    if new.beside.is_some() || self.owners.contains(&new.entry.name) {
                        delta.order = true;
                    }
                    let hash = self.name_hasher.hash_one(new.entry.name.as_os_str());
                    name(&mut self.by_name, hash, new.entry.id);
                    delta.touched.push(new.entry.id);
                    Arc::make_mut(&mut self.entries).insert(new.entry.id, new);
                    // A new name; nothing listed moved (see `order`).
                    delta.any = true;
                    delta.name = true;
                }
            }
        }
    }

    /// Changes so far; equal versions mean identical contents.
    /// Which listing this is: a pane that reopens its location, even the
    /// same one, holds a listing with another id.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Changes, unique across listings: see [`stamp`].
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Changes to the set of names so far; see the field.
    pub fn names_version(&self) -> u64 {
        self.names_version
    }

    /// Moves when what was read of an entry on demand went (its file
    /// changed): what reads it asks again.
    pub fn fields_version(&self) -> u64 {
        self.fields_version
    }

    /// Take what was read on demand of entries (ADR-131): each id, the
    /// field and what the file said (`Value::Bool(false)` where nothing),
    /// as an update of the entry, which moves it in an order by it. One
    /// not listed any more is let go. Whether anything changed: while a
    /// sort on a worker holds the entries (`is_sorting`), nothing yet, the
    /// values kept and taken by the next `drain` once the order is back
    /// (`has_result`), into the entries as they are then.
    pub fn set_fields(
        &mut self,
        values: Vec<(EntryId, &'static str, crate::entry::Value)>,
    ) -> bool {
        if self.is_sorting() {
            self.direct.push(Direct::Fields(values));
            return false;
        }
        self.set_fields_now(values)
    }

    fn set_fields_now(
        &mut self,
        values: Vec<(EntryId, &'static str, crate::entry::Value)>,
    ) -> bool {
        let mut updated = crate::hashing::IndexMap::<EntryId, Entry>::default();
        for (id, key, value) in values {
            let Some(slot) = self.entries.get(&id) else {
                continue;
            };
            if slot.entry.metadata.value(key) == Some(&value) {
                continue;
            }
            updated
                .entry(id)
                .or_insert_with(|| slot.entry.clone())
                .metadata
                .set(key, value, crate::entry::Provenance::Filesystem);
        }
        if updated.is_empty() {
            return false;
        }
        self.apply_now(ListingEvent::Updated(updated.into_values().collect()))
    }

    /// Changes to modification times so far, hydration's first ones
    /// included: work that depends on files' contents (where a picture was
    /// taken) looks again when it moves.
    pub fn modified_version(&self) -> u64 {
        self.modified_version
    }

    /// Files written again so far: a modification time known before that
    /// changed. Hydration learning one for the first time leaves it alone,
    /// so work that reads files' contents (where a picture was taken)
    /// looks again when a file changes, not when a row is first stat-ed.
    pub fn rewritten_version(&self) -> u64 {
        self.rewritten_version
    }

    /// Changes to sizes (and to the files a place counts) so far,
    /// hydration's first ones included.
    pub fn size_version(&self) -> u64 {
        self.size_version
    }

    /// Changes to the location itself (its folder's attributes, its tags)
    /// so far: what describes the folder shown reads it again when it moves.
    pub fn itself_version(&self) -> u64 {
        self.itself_version
    }

    /// Entries taken out so far: what remembers asking for an entry's
    /// metadata forgets those gone, which come back bare if they come back.
    pub fn removed_version(&self) -> u64 {
        self.removed_version
    }

    /// Changes to which entries already listed are shown so far; see the
    /// field. With `names_version` (entries that came, went or were
    /// renamed), what a cache of what is shown keys on when metadata does
    /// not change it.
    pub fn shown_version(&self) -> u64 {
        self.shown_version
    }

    /// The entries that arrived or changed in place since `version` (one
    /// of this listing's `version`s), each at least once: what a test of
    /// entries made at `version` tests again. `None` once the listing no
    /// longer keeps what changed that far back: test them all again.
    pub fn updated_since(&self, version: u64) -> Option<impl Iterator<Item = EntryId> + '_> {
        if version < self.updates_from {
            return None;
        }
        let first = self.updates.partition_point(|(at, _)| *at <= version);
        Some(
            self.updates
                .range(first..)
                .flat_map(|(_, ids)| ids.iter().copied()),
        )
    }

    /// The ids in `spec` order, directories first. Cached until something
    /// the order depends on changes: a metadata batch moves only what it
    /// changed under a sort by size, date or rating, so calling this every
    /// frame is cheap. Entries that arrived, moved or went since are put
    /// in their places in the cached order (`place`) rather than sorting
    /// again: a folder of 366 000 entries streams in hundreds of batches,
    /// and hydrated in as many more under a sort by size, and sorting it
    /// whole after each one cost a tenth of a second a time.
    /// Until the listing is complete, the order may leave out the latest
    /// arrivals (see the placement rule below); once it is, it holds every
    /// shown entry.
    pub fn sorted(&self, sort: impl Into<Sort>) -> Arc<[EntryId]> {
        let sort = sort.into();
        let made = sort.stamp();
        let companions_shown = self.companions_shown();
        let mut cache = self.sort_cache.lock();
        if let Some(c) = cache.as_mut()
            && c.stamp == self.order_version
            && c.holds(&made)
            && c.companions_shown == companions_shown
        {
            // While the listing streams in, arrivals are placed once they
            // are a quarter of what is placed: each placement copies the
            // order, so placing every batch of a folder of 366 000 entries
            // copied it hundreds of times. Growing by quarters, the copies
            // add up to a few times the final order; the order shown lags by
            // at most that much, and is whole once the listing completes.
            // What went is never left in it.
            let waiting = self.entries.len() - c.seen + c.moved.len();
            if !c.gone.is_empty() || waiting > 0 && (self.complete || waiting * 4 >= c.ranks.len())
            {
                self.place(c);
            }
            return Arc::clone(&c.ids);
        }
        let keyed = self.keyed(&sort);
        let ids: Arc<[EntryId]> = keyed.iter().map(|key| key.id).collect();
        let ranked = ranks_of(&sort, &keyed);
        *cache = Some(SortCache::new(
            self.order_version,
            sort,
            companions_shown,
            Arc::clone(&ids),
            ranked,
            self.entries.len(),
        ));
        ids
    }

    /// What an entry is sorted by under `sort` (ADR-130): its group first
    /// (after every group while it is not read yet), then files after
    /// folders while folders come first, then whether its value is still
    /// unknown (not stat-ed yet, or not to be read: after the rest,
    /// whichever the direction), then the value (a size, a date, a rating,
    /// or words: 0 and none for a name sort, or when the entry has none),
    /// then the name's collation key, then the id, so that no two entries
    /// tie: the order is one order, whether made whole or by placing
    /// arrivals, and equal names do not trade places from one sort to the
    /// next.
    fn sort_key<'a>(sort: &Sort, slot: &'a Slot) -> SortKeyOf<'a> {
        Self::key_answered(sort, slot, Self::answered(sort, slot))
    }

    /// What the sorter's keys answer for `slot` under `sort` (ADR-130, 8):
    /// its group, unless it is not read yet, and its value where only a
    /// plugin reads it. Nothing where they answer nothing.
    fn answered(sort: &Sort, slot: &Slot) -> Answered {
        let (grouping, value) = (sort.grouping(), sort.value());
        if grouping.is_none() && value.is_none() {
            return Answered::default();
        }
        let e = &slot.entry;
        // Where it is, asked only of a sort that needs it.
        let folder = sort.wants_folders().then(|| sort.folder_of(e)).flatten();
        let of = crate::grouping::Of {
            entry: e,
            folder: folder.as_deref(),
            collated: Some(&slot.key),
        };
        Answered {
            group: grouping
                .filter(|(key, _)| !unread(*key, e))
                .map(|(_, keyer)| keyer(&of)),
            value: value.map(|keyer| keyer(&of)),
        }
    }

    /// `slot`'s key under `sort`, with what the sorter's keys answered for
    /// it (`answered`).
    fn key_answered<'a>(sort: &Sort, slot: &'a Slot, answered: Answered) -> SortKeyOf<'a> {
        let spec = &sort.spec;
        let e = &slot.entry;
        let later = sort.grouping().is_some_and(|(key, _)| unread(key, e));
        let group = answered.group;
        let folder = (spec.key == SortKey::Folder)
            .then(|| sort.folder_of(e))
            .flatten();
        let of = crate::grouping::Of {
            entry: e,
            folder: folder.as_deref(),
            collated: Some(&slot.key),
        };
        let (num, words) = value_of(spec.key, answered.value.as_ref(), &of);
        SortKeyOf {
            later,
            extra: (group.is_some() || words.is_some()).then(|| Arc::new(Extra { group, words })),
            tier: (u8::from(spec.folders_first && !e.is_dir()) << 1)
                | spec.hidden_place.tier(e.is_hidden()),
            unknown: unread(spec.key, e),
            num,
            name: &slot.key,
            id: e.id,
        }
    }

    /// Where `a` stands against `b` under `spec`: by group in the groups'
    /// direction (a group of folders first while folders come first),
    /// then folders before files, then where hidden files go
    /// (`HiddenPlace`, the two as one tier), then by value in the sort's
    /// direction,
    /// then by name A to Z whichever the direction (ADR-130, 4), but for a
    /// sort by name, whose value it is.
    ///
    /// The group and the words are looked at only where either key has
    /// some (`Extra`): an order neither grouped nor by words compares as
    /// few fields as before groups were, and small enough to be inlined
    /// where every sort and merge calls it.
    #[inline]
    fn compare(spec: SortSpec, a: &SortKeyOf<'_>, b: &SortKeyOf<'_>) -> std::cmp::Ordering {
        let extra = a.extra.is_some() || b.extra.is_some();
        let o = a.later.cmp(&b.later);
        if o.is_ne() {
            return o;
        }
        if extra {
            let o = group_order(spec, a.group(), b.group());
            if o.is_ne() {
                return o;
            }
        }
        let o = a.tier.cmp(&b.tier).then(a.unknown.cmp(&b.unknown));
        if o.is_ne() {
            return o;
        }
        let mut o = a.num.cmp(&b.num);
        if o.is_eq() && extra {
            o = a.words().cmp(&b.words());
        }
        if o.is_eq() && spec.key == SortKey::Name {
            o = a.name.cmp(b.name);
        }
        let o = if spec.ascending { o } else { o.reverse() };
        o.then_with(|| a.name.cmp(b.name))
            .then_with(|| a.id.cmp(&b.id))
    }

    /// Whether `slot` is shown under `spec`: a hidden file only with hidden
    /// files; a companion whose file is listed (`is_named`) only with
    /// hidden files and companions both; one whose file is gone, an
    /// orphan, as any file.
    fn shown(&self, spec: SortSpec, slot: &Slot, companions: bool) -> bool {
        let mut spec = spec;
        spec.show_hidden |= self.hidden_asked;
        shown_with(spec, slot, companions, |owner| self.is_named(owner))
    }

    /// `sort`, hidden files shown where the location asked for them
    /// ([`LocationProvider::shows_hidden`]).
    fn as_asked(&self, sort: &Sort) -> Sort {
        let mut sort = sort.clone();
        sort.spec.show_hidden |= self.hidden_asked;
        sort
    }

    /// Whether an entry is listed and shown under `spec`: not a hidden file
    /// while hidden files are not shown, nor a companion hidden beside its
    /// file.
    pub fn shows(&self, spec: SortSpec) -> impl Fn(EntryId) -> bool + '_ {
        let companions = self.companions_shown();
        move |id| {
            self.entries
                .get(&id)
                .is_some_and(|slot| self.shown(spec, slot, companions))
        }
    }

    /// Why the entries listed and not shown under `spec` are not: hidden
    /// files among them, which Show hidden files shows, or only
    /// companions beside their file, which need companions shown too
    /// (ADR-028). Ends at the first hidden file: what a pane showing
    /// nothing asks once a change, with hidden files the first way out.
    pub fn unshown(&self, spec: SortSpec) -> Unshown {
        let companions = self.companions_shown();
        let mut beside = false;
        for slot in self.entries.values() {
            if self.shown(spec, slot, companions) {
                continue;
            }
            // Companions shown, hidden files alone hide one.
            if companions || !beside_its_file(slot, |owner| self.is_named(owner)) {
                return Unshown::Hidden;
            }
            beside = true;
        }
        if beside {
            Unshown::Companions
        } else {
            Unshown::Nothing
        }
    }

    /// The shown entries' sort keys, in order.
    fn keyed(&self, sort: &Sort) -> Vec<SortKeyOf<'_>> {
        let companions = self.companions_shown();
        keyed_of(sort, &self.entries, |slot| {
            self.shown(sort.spec, slot, companions)
        })
    }

    #[cfg(test)]
    fn compute_sorted(&self, sort: impl Into<Sort>) -> Arc<[EntryId]> {
        self.keyed(&sort.into()).iter().map(|key| key.id).collect()
    }

    /// Where `placed` (a rank of the cached order, pointing into `extras`)
    /// stands against `key` (`rank`), as `compare` says: by the ranks, and
    /// by the full names when they tie.
    #[inline]
    fn compare_rank(
        &self,
        spec: SortSpec,
        extras: &Extras,
        placed: &Rank,
        key: &SortKeyOf<'_>,
        rank: &Rank,
    ) -> std::cmp::Ordering {
        // As `compare`, the group and the words only where either has some.
        let extra = placed.extra != 0 || key.extra.is_some();
        let o = placed.later.cmp(&rank.later);
        if o.is_ne() {
            return o;
        }
        if extra {
            let o = group_order(spec, extras.group(placed.extra), key.group());
            if o.is_ne() {
                return o;
            }
        }
        let o = placed
            .tier
            .cmp(&rank.tier)
            .then(placed.unknown.cmp(&rank.unknown));
        if o.is_ne() {
            return o;
        }
        let mut o = placed.num.cmp(&rank.num);
        if o.is_eq() && extra {
            o = extras.words(placed.extra).cmp(&key.words());
        }
        if o.is_eq() && spec.key == SortKey::Name {
            o = self.names_against(placed, key, rank);
        }
        let o = if spec.ascending { o } else { o.reverse() };
        o.then_with(|| self.names_against(placed, key, rank))
            .then_with(|| placed.id.cmp(&rank.id))
    }

    /// Where `placed`'s name stands against `key`'s (`rank`'s): by their
    /// first sixteen bytes, and in full when those tie.
    #[inline]
    fn names_against(&self, placed: &Rank, key: &SortKeyOf<'_>, rank: &Rank) -> std::cmp::Ordering {
        placed.prefix.cmp(&rank.prefix).then_with(|| {
            let slot = self.entries.get(&placed.id).expect("a ranked id is listed");
            (*slot.key).cmp(key.name)
        })
    }

    /// The cached order with what changed put in its place: the entries
    /// that went taken out, those that moved taken out and placed again
    /// with the arrivals (the entries after its first `seen`), which are
    /// sorted among themselves. A new name or kind never comes here; it
    /// changes `order_version`, and the order is made again.
    ///
    /// The order is never walked rank by rank against what is placed: a
    /// hydrated batch of a thousand sizes in a folder of 100 000 entries
    /// would compare and look up every rank, a thousand times over while
    /// the folder is read. What moved is found by what it was placed by
    /// (`Moved`), in a search each; what is placed by galloping back from
    /// where the one after it goes: about two comparisons for each
    /// doubling of the gap between two. Then the ranks are moved once,
    /// each with those beside it in a block (`shift`), which, with the ids
    /// made from them, costs what reading and writing the order once costs,
    /// as the order shared as one list (`ids`) does anyway. What went is
    /// found by its id, in one pass over the ranks told apart by a bit
    /// (`Taken`), taking out what moved with it, and what is placed then
    /// placed in a second, from the end: going costs the listing a pass
    /// already.
    fn place(&self, cache: &mut SortCache) {
        let sort = cache.sort.clone();
        let spec = sort.spec;
        cache.spans = None;
        let companions = self.companions_shown();
        let shown = |slot: &&Slot| self.shown(spec, slot, companions);
        let mut out = std::mem::take(&mut cache.gone);
        // Where what moved is, found by what it was placed by; while
        // nothing went, whose ranks only a pass finds (going costs the
        // listing a pass anyway).
        let mut drops = out.is_empty().then(Vec::new);
        let mut again: Vec<SortKeyOf<'_>> = Vec::new();
        for moved in std::mem::take(&mut cache.moved) {
            // One moved twice is found by what it was first.
            if let Some((at, _, slot)) = self.entries.get_full(&moved.id)
                && at < cache.seen
                && out.insert(moved.id)
                && shown(&slot)
            {
                let now = Self::sort_key(&sort, slot);
                if let Some(found) = drops.as_mut() {
                    let was = moved.placed(&now);
                    match self.placed_at(spec, &cache.ranks, &cache.extras, &was) {
                        Some(at) => found.push(at),
                        None => drops = None,
                    }
                }
                again.push(now);
            }
        }
        again.extend(keys_of(
            &sort,
            &self.entries,
            cache.seen,
            |slot| shown(&slot),
            &CancelToken::new(),
        ));
        again.sort_unstable_by(|a, b| Self::compare(spec, a, b));
        // Compared with, what they point at kept once what is taken out
        // let go of its own.
        let mut new: Vec<Rank> = again.iter().map(|key| Rank::with(key, 0)).collect();
        let ranks = &mut cache.ranks;
        let extras = &mut cache.extras;
        // Each group's count, one fewer for each taken out, one more for
        // each placed.
        let runs = &mut cache.runs;
        if let Some(runs) = runs.as_mut() {
            for key in &again {
                runs.add(spec, key.extra.as_ref().and_then(|e| e.group.as_ref()));
            }
        }
        let keep = |new: &mut [Rank], extras: &mut Extras| {
            for (rank, key) in new.iter_mut().zip(&again) {
                rank.extra = extras.add(key.extra.as_ref());
            }
        };
        if let Some(mut drops) = drops {
            // Where each goes among the ranks as they stand, what moved
            // still there: then everything moved in one pass.
            drops.sort_unstable();
            let mut ins = vec![0; new.len()];
            let mut end = ranks.len();
            for (j, (key, rank)) in again.iter().zip(&new).enumerate().rev() {
                end = gallop_back(&ranks[..end], |p| {
                    self.compare_rank(spec, extras, p, key, rank).is_gt()
                });
                ins[j] = end;
            }
            for &at in &drops {
                if let Some(runs) = runs.as_mut() {
                    runs.take(spec, extras.group(ranks[at].extra));
                }
                extras.free(ranks[at].extra);
            }
            keep(&mut new, extras);
            shift(ranks, &drops, &ins, &new);
        } else {
            // What went is told by its id in one pass, most ranks by a
            // bit, what moved with it; then what is placed is placed from
            // the end, the ranks after each moved up in one block.
            let taken = Taken::new(&out);
            ranks.retain(|r| {
                let kept = !taken.holds(r.id);
                if !kept {
                    if let Some(runs) = runs.as_mut() {
                        runs.take(spec, extras.group(r.extra));
                    }
                    extras.free(r.extra);
                }
                kept
            });
            keep(&mut new, extras);
            let mut end = ranks.len();
            if let Some(&first) = new.first() {
                ranks.resize(end + new.len(), first);
            }
            for (j, (key, rank)) in again.iter().zip(&new).enumerate().rev() {
                let at = gallop_back(&ranks[..end], |p| {
                    self.compare_rank(spec, extras, p, key, rank).is_gt()
                });
                // Those before it in `new` go before them too.
                ranks.copy_within(at..end, at + j + 1);
                ranks[at + j] = *rank;
                end = at;
            }
        }
        let ids = ids_of(ranks, cache.spare.take());
        cache.spare = Some(std::mem::replace(&mut cache.ids, ids));
        cache.seen = self.entries.len();
    }

    /// Where `was` (an entry that moved, as it was placed) stands among
    /// `ranks`, found by a search. None when it is not there, which only a
    /// change `SortCache::moves` missed leaves (a bug the tests catch):
    /// then it is taken out by its id.
    fn placed_at(
        &self,
        spec: SortSpec,
        ranks: &[Rank],
        extras: &Extras,
        was: &SortKeyOf<'_>,
    ) -> Option<usize> {
        let rank = Rank::with(was, 0);
        let at = ranks.partition_point(|p| self.compare_rank(spec, extras, p, was, &rank).is_lt());
        let here = ranks.get(at).is_some_and(|p| p.id == was.id);
        debug_assert!(here, "{:?} where it was placed", was.id);
        here.then_some(at)
    }

    /// Apply what was queued when called, until `budget` has passed, without
    /// blocking; at least one event. Returns how many events changed the
    /// listing. What is left waits for the next call: a location still
    /// streaming never keeps the caller (the UI thread) here, and a backlog
    /// is applied a slice at a time, with frames drawn in between.
    ///
    /// A listing filled elsewhere (ADR-120) applies nothing: its events are
    /// its jobs'. Once done it is taken whole and sorted, a change, and
    /// what came after is applied here; before, a change is its count
    /// having moved, for "Loading…" to say it. One whose order asked anew
    /// is made on a worker (ADR-121) applies nothing until the order is
    /// back; taken, it is a change.
    pub fn drain(&mut self, rx: &Receiver<ListingEvent>, budget: std::time::Duration) -> usize {
        if self.fill.is_some() {
            if let Some(filled) = self.take_filled() {
                *self = filled;
                return 1 + self.drain(rx, budget);
            }
            let count = self.filling_count().unwrap_or(0);
            return usize::from(std::mem::replace(&mut self.counted, count) != count);
        }
        // An order asked anew, made on a worker: taken, it is shown; until
        // it is back, the listing's events wait (ADR-121).
        let sorted = self.take_sorted();
        if self.is_sorting() {
            return usize::from(sorted);
        }
        let started = std::time::Instant::now();
        // What was changed directly while the sort ran, before what the
        // location sent since: in the order it came.
        let mut n = usize::from(sorted) + self.apply_direct();
        for _ in 0..rx.len() {
            let Ok(ev) = rx.try_recv() else { break };
            n += usize::from(self.apply_now(ev));
            if started.elapsed() >= budget {
                break;
            }
        }
        n
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// What its failure says, the system's message or its provider's.
    pub fn error(&self) -> Option<&Words> {
        self.error.as_ref().map(|error| &error.message)
    }

    /// The way out its failure's provider offers (`ListingError::way_out`).
    pub fn way_out(&self) -> Option<&(Words, crate::command::Invocation)> {
        self.error.as_ref()?.way_out.as_ref()
    }

    /// What kind of failure it was, which what shows it reads (a
    /// placeholder's words and its way out), never its message.
    pub fn failure(&self) -> Option<Failure> {
        self.error.as_ref().map(|error| error.kind)
    }

    /// What the answer rests on when an index gave it: which, and how far
    /// it is proven.
    pub fn rests_on(&self) -> Option<&RestsOn> {
        self.rests_on.as_ref()
    }

    /// The names index the folders were walked for want of, where one
    /// would have answered (`ListingEvent::WalkedWithout`): why it is
    /// missing, in its words.
    pub fn walked_without(&self) -> Option<&crate::names::Absent> {
        self.walked_without.as_ref()
    }

    /// Whether some of its entries say where a search matched in them
    /// (`keys::MATCHED`) though its trail does not say they may
    /// (`ListingEvent::SaysMatches`): the Matched detail applies then too.
    pub fn says_matches(&self) -> bool {
        self.says_matches
    }

    /// How many folders below the root the walk left out.
    pub fn left_out(&self) -> usize {
        self.left_out
    }

    pub fn get(&self, id: EntryId) -> Option<&Entry> {
        self.entries.get(&id).map(|s| &s.entry)
    }

    pub fn get_index(&self, i: usize) -> Option<&Entry> {
        self.entries.get_index(i).map(|(_, s)| &s.entry)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.entries.values().map(|s| &s.entry)
    }

    pub fn ids(&self) -> impl Iterator<Item = EntryId> + '_ {
        self.entries.keys().copied()
    }

    /// The first entry listed named `name`.
    pub fn find_by_name(&self, name: &OsStr) -> Option<&Entry> {
        self.named(name)
            .min_by_key(|e| self.entries.get_index_of(&e.id))
    }

    /// The entries named `name`, found by the name, in no order: one in a
    /// folder, any number where a search lists the same name from several.
    pub fn named<'a>(&'a self, name: &OsStr) -> impl Iterator<Item = &'a Entry> {
        self.named_in(name, None)
    }

    /// The entries named `name` of the file `file`: found at once, however
    /// many others have that name.
    pub fn named_file<'a>(&'a self, name: &OsStr, file: FileId) -> impl Iterator<Item = &'a Entry> {
        self.named_in(name, Some(file))
    }

    /// Whether an entry is named `name`.
    pub fn is_named(&self, name: &OsStr) -> bool {
        self.named(name).next().is_some()
    }

    fn named_in<'a>(
        &'a self,
        name: &OsStr,
        file: Option<FileId>,
    ) -> impl Iterator<Item = &'a Entry> {
        self.by_name
            .get(&self.name_hasher.hash_one(name))
            .into_iter()
            .flat_map(move |named| named.ids(file))
            .filter_map(|id| self.entries.get(&id))
            .map(|slot| &slot.entry)
            // Two names may share a hash.
            .filter(move |e| e.name == name)
    }

    /// The entries renamed since this was last asked, each id before and
    /// after (`ListingEvent::Renamed`): what keeps them by id (a
    /// selection) follows them.
    pub fn take_renamed(&mut self) -> Vec<(EntryId, EntryId)> {
        std::mem::take(&mut self.renamed)
    }

    /// Where the location said it is reached, once (`ListingEvent::Redirect`).
    pub fn take_redirect(&mut self) -> Option<Location> {
        self.redirect.take()
    }

    /// Where the folder it lists is reached since it moved
    /// (`ListingEvent::Moved`): the address a path location shows from
    /// then on ([`Listing::address`]).
    pub fn moved_to(&self) -> Option<&Location> {
        self.moved.as_ref()
    }

    /// The address `open`, listed by this listing, is reached at: where
    /// its folder moved for a path location, else where it was opened. A
    /// location of another scheme that lists a folder through a path's
    /// listing (a trashed folder's) keeps its own.
    pub fn address<'a>(&'a self, open: &'a dyn OpenLocation) -> &'a Location {
        let opened = open.location();
        match &self.moved {
            Some(moved) if opened.is_path() => moved,
            _ => opened,
        }
    }

    /// The folder it lists is now at `now`, moved with a folder above it,
    /// which its holder followed: no event says so, a watch seeing only
    /// the folder it watches move.
    pub(crate) fn relocate(&mut self, now: Location) {
        self.moved = Some(now);
    }

    /// The move its holder has not followed yet, once: where the folder
    /// was reached before (`None`: where it was opened) and now.
    pub(crate) fn take_moved(&mut self) -> Option<(Option<Location>, Location)> {
        self.unfollowed.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::EntryKind;

    /// Where a search matched orders a hit (ADR-178): the earliest part
    /// first, then the one matched most.
    #[test]
    fn where_a_search_matched_orders_its_earliest_part_first_then_its_most() {
        use crate::fields::{Matched, Part};
        let at = |part, parts| {
            let mut e = Entry::new(
                EntryId {
                    file: crate::FileId::new(1, u64::from(part * 100 + parts)),
                    at: 0,
                },
                "x",
                EntryKind::File,
            );
            e.metadata.set(
                crate::entry::keys::MATCHED,
                Matched {
                    part,
                    parts,
                    kind: Part::Page,
                    name: None,
                }
                .value(),
                crate::entry::Provenance::Filesystem,
            );
            matched_rank(&e)
        };
        let none = matched_rank(&Entry::new(
            EntryId {
                file: crate::FileId::new(1, 1),
                at: 0,
            },
            "plain",
            EntryKind::File,
        ));
        assert!(none < at(1, 1));
        assert!(at(1, 9) < at(1, 2), "among a part's, the most parts first");
        assert!(at(1, 2) < at(2, 9));
        assert!(at(9, 1) < at(87, 1));
    }

    /// A name arriving or renamed is keyed by its sender, on the provider's
    /// thread, never on the window's as the listing takes it (ADR-139,
    /// 15); an update, whose name is mostly the one keyed, is not.
    #[test]
    fn names_arriving_or_renamed_are_keyed_by_their_sender() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let sink = EventSink {
            out: Arc::new(Out::new(tx, None)),
            keyers: None,
        };
        let entry = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let old = entry(1, "a").id;
        sink.send(ListingEvent::Added(vec![entry(1, "a")]));
        sink.send(ListingEvent::Renamed(vec![(old, entry(1, "b"))]));
        sink.send(ListingEvent::Updated(vec![entry(1, "b")]));
        let keyed =
            |e: &Entry| e.name_key.0.as_deref() == Some(&*crate::collate::sort_key(e.shown_name()));
        match rx.try_recv() {
            Ok(ListingEvent::Added(batch)) => assert!(keyed(&batch[0])),
            other => panic!("{other:?}"),
        }
        match rx.try_recv() {
            Ok(ListingEvent::Renamed(pairs)) => assert!(keyed(&pairs[0].1)),
            other => panic!("{other:?}"),
        }
        match rx.try_recv() {
            Ok(ListingEvent::Updated(batch)) => assert!(batch[0].name_key.0.is_none()),
            other => panic!("{other:?}"),
        }
    }

    /// A folder's names arrive keyed for the order, its batches of many
    /// keyed on the scheduler's workers (ADR-139, 15), and so does a name
    /// it renames: the listing that takes them, on the window's thread or
    /// a worker's, keys none of them.
    #[test]
    fn a_folder_s_names_arrive_keyed_and_so_do_its_renames() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = tmp.path().join("folder");
        std::fs::create_dir(&dir).expect("folder");
        for i in 0..300 {
            std::fs::write(dir.join(format!("file {i}.txt")), b"").expect("file");
        }
        let app = crate::App::new(crate::app::AppConfig::ephemeral(tmp.path().join("state")))
            .expect("app");
        let open = app.open_location(&Location::from_path(&dir)).expect("open");
        let keyed =
            |e: &Entry| e.name_key.0.as_deref() == Some(&*crate::collate::sort_key(e.shown_name()));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let next = || {
            open.events()
                .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                .expect("an event before the deadline")
        };
        let mut arrived = 0;
        loop {
            match next() {
                ListingEvent::Added(batch) => {
                    assert!(batch.iter().all(keyed), "every name keyed");
                    arrived += batch.len();
                }
                ListingEvent::Complete => break,
                _ => {}
            }
        }
        assert_eq!(arrived, 300);
        std::fs::rename(dir.join("file 7.txt"), dir.join("renamed.txt")).expect("rename");
        loop {
            match next() {
                ListingEvent::Renamed(pairs) => {
                    assert_eq!(pairs[0].1.name, "renamed.txt");
                    assert!(pairs.iter().all(|(_, e)| keyed(e)));
                    break;
                }
                ListingEvent::Added(batch) => assert!(batch.iter().all(keyed)),
                _ => {}
            }
        }
        open.close();
    }

    /// The fonts drawing the characters a batch brings, of its names and of
    /// their metadata's texts, are made ready before it is passed on
    /// (`glyphs`), each character once a run. A few names bringing none
    /// never handed over are passed on where they are sent; a few bringing
    /// one wait for it on a worker while the sender goes on (it may hold a
    /// lock the window waits for, a folder's names), and what is sent after
    /// waits for them; many on a worker; renamed names and an update's
    /// texts too; nothing asked for ASCII (ADR-120, 9).
    #[test]
    fn the_fonts_of_what_is_sent_are_made_ready_before_it_is_passed_on() {
        use crate::entry::{Provenance, Value};
        use std::sync::Mutex;
        use std::time::Duration;
        // What was handed to make ready, with how many events had been
        // passed on then; while `HOLD` is set, the preparer waits for it.
        static SEEN: Mutex<Vec<(String, usize)>> = Mutex::new(Vec::new());
        static PASSED: Mutex<Option<Receiver<ListingEvent>>> = Mutex::new(None);
        static HOLD: Mutex<Option<Receiver<()>>> = Mutex::new(None);
        crate::locale::alone_in_process("what makes the fonts ready");
        crate::glyphs::set_preparer(Box::new(|characters: &[char]| {
            if let Some(hold) = HOLD.lock().unwrap().as_ref() {
                let _ = hold.recv_timeout(Duration::from_secs(10));
            }
            let passed = PASSED.lock().unwrap().as_ref().map_or(0, Receiver::len);
            SEEN.lock()
                .unwrap()
                .push((characters.iter().collect(), passed));
        }));
        let entry = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name.to_owned(),
                EntryKind::File,
            )
        };
        let seen = || std::mem::take(&mut *SEEN.lock().unwrap());
        let next = |rx: &Receiver<ListingEvent>| rx.recv_timeout(Duration::from_secs(10));

        // A sink made without workers makes them ready where it sends.
        let (tx, rx) = crossbeam_channel::unbounded();
        *PASSED.lock().unwrap() = Some(rx.clone());
        let here = EventSink {
            out: Arc::new(Out::new(tx, None)),
            keyers: None,
        };
        assert!(here.send(ListingEvent::Added(vec![
            entry(1, "\u{3b1}\u{3b2}.txt"),
            entry(2, "plain.txt"),
            entry(3, "\u{e44}\u{e17}\u{e22} \u{3b2}"),
        ])));
        assert_eq!(rx.len(), 1);
        assert_eq!(
            seen(),
            [("\u{3b1}\u{3b2}\u{e44}\u{e17}\u{e22}".to_owned(), 0)]
        );
        assert!(here.send(ListingEvent::Added(vec![entry(4, "ascii.md")])));
        assert!(here.send(ListingEvent::Renamed(vec![(
            entry(4, "").id,
            entry(4, "\u{65e5}\u{672c}.md")
        )])));
        assert_eq!(seen(), [("\u{65e5}\u{672c}".to_owned(), 2)]);

        let (tx, rx) = crossbeam_channel::unbounded();
        *PASSED.lock().unwrap() = Some(rx.clone());
        let sink = EventSink {
            out: Arc::new(Out::new(tx, None)),
            keyers: Some(Scheduler::new(2)),
        };
        // A few whose characters were handed over: passed on at once.
        assert!(sink.send(ListingEvent::Added(vec![entry(
            10,
            "\u{65e5}\u{672c} \u{3b2}.txt"
        )])));
        assert_eq!(rx.len(), 1);
        assert!(seen().is_empty());
        // A few bringing new ones: the sender goes on while a worker makes
        // them ready, and what it sends after waits for them.
        let (release, hold) = crossbeam_channel::bounded(1);
        *HOLD.lock().unwrap() = Some(hold);
        assert!(sink.send(ListingEvent::Added(vec![entry(
            11,
            "\u{395}\u{3bb}\u{3b1}.txt"
        )])));
        assert!(sink.send(ListingEvent::Removed(vec![entry(10, "").id])));
        assert_eq!(rx.len(), 1);
        release.send(()).unwrap();
        assert!(matches!(next(&rx), Ok(ListingEvent::Added(added)) if added[0].id.file.ino == 10));
        assert!(matches!(next(&rx), Ok(ListingEvent::Added(added)) if added[0].id.file.ino == 11));
        assert!(matches!(next(&rx), Ok(ListingEvent::Removed(_))));
        *HOLD.lock().unwrap() = None;
        assert_eq!(seen(), [("\u{395}\u{3bb}".to_owned(), 0)]);
        // An update's texts: a title under a name, in a column.
        let mut updated = entry(11, "\u{395}\u{3bb}\u{3b1}.txt");
        updated.metadata.set(
            "audio.title",
            Value::Text("\u{591c}\u{66f2}".into()),
            Provenance::Filesystem,
        );
        assert!(sink.send(ListingEvent::Updated(vec![updated])));
        assert!(matches!(next(&rx), Ok(ListingEvent::Updated(_))));
        assert_eq!(seen(), [("\u{591c}\u{66f2}".to_owned(), 0)]);

        // Many, on a worker.
        let batch = (0..u64::try_from(KEYED_APART).unwrap() * 2)
            .map(|i| entry(100 + i, &format!("\u{5d0}{i}")))
            .collect();
        assert!(sink.send(ListingEvent::Added(batch)));
        assert!(matches!(next(&rx), Ok(ListingEvent::Added(_))));
        assert_eq!(seen(), [("\u{5d0}".to_owned(), 0)]);
    }

    /// A batch of many names is keyed on a worker while its sender goes on;
    /// what is sent after it waits for it, so that events arrive keyed and
    /// in the order they were sent.
    #[test]
    fn a_batch_keyed_on_a_worker_arrives_in_its_place() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let sink = EventSink {
            out: Arc::new(Out::new(tx, None)),
            keyers: Some(Scheduler::new(2)),
        };
        let entry = |ino, name: String| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let rounds: u64 = 30;
        for round in 0..rounds {
            let many = (0..500)
                .map(|i| entry(round * 1000 + i, format!("f{i}")))
                .collect();
            assert!(sink.send(ListingEvent::Added(many)));
            assert!(sink.send(ListingEvent::Added(vec![entry(
                round * 1000 + 999,
                format!("few {round}")
            )])));
            assert!(sink.send(ListingEvent::Removed(vec![entry(round, String::new()).id])));
        }
        assert!(sink.send(ListingEvent::Complete));
        let next = || {
            rx.recv_timeout(std::time::Duration::from_secs(30))
                .expect("every event passed on")
        };
        let keyed =
            |e: &Entry| e.name_key.0.as_deref() == Some(&*crate::collate::sort_key(e.shown_name()));
        for round in 0..rounds {
            match next() {
                ListingEvent::Added(batch) => {
                    assert_eq!(batch.len(), 500);
                    assert_eq!(batch[0].id.file, crate::FileId::new(1, round * 1000));
                    assert!(batch.iter().all(keyed));
                }
                other => panic!("{other:?}"),
            }
            match next() {
                ListingEvent::Added(batch) => {
                    assert_eq!(batch[0].name, format!("few {round}").as_str());
                    assert!(keyed(&batch[0]));
                }
                other => panic!("{other:?}"),
            }
            assert!(matches!(next(), ListingEvent::Removed(_)));
        }
        assert!(matches!(next(), ListingEvent::Complete));
    }

    /// What `escape` writes reads back; a `%` not followed by two hex
    /// digits (a sign among them) is itself.
    #[test]
    fn an_escape_is_a_percent_and_two_hex_digits() {
        let name = "l'été 100% #1?\u{7}".as_bytes();
        assert_eq!(unescape(&escape(name)), name);
        assert_eq!(unescape("%41%e9%E9"), [b'A', 0xe9, 0xe9]);
        for kept in ["%+1", "%-1", "% 1", "%4", "%", "%zz"] {
            assert_eq!(unescape(kept), kept.as_bytes(), "{kept}");
        }
    }

    /// A galloping search from any place before the answer finds it, as a
    /// search from the start does.
    #[test]
    fn a_galloping_search_finds_what_a_search_from_the_start_finds() {
        for len in 0..40 {
            for answer in 0..=len {
                for from in 0..=answer {
                    assert_eq!(super::gallop(len, from, |i| i < answer), answer);
                }
            }
        }
    }

    /// Where entries the listing does not hold would stand in its order
    /// (ADR-135): by name, folders first, among themselves as the order
    /// would have them; by size, where their size puts them, one not sized
    /// after the rest; the order searched as ranked, and as made again.
    #[test]
    fn what_arrives_stands_where_the_order_would_place_it() {
        let entry = |ino, name: &str, kind, size: Option<u64>| {
            let mut e = Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                kind,
            );
            if let Some(size) = size {
                e.metadata.set(
                    crate::entry::keys::SIZE,
                    crate::entry::Value::UInt(size),
                    crate::entry::Provenance::Filesystem,
                );
            }
            e
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            entry(1, "b.txt", EntryKind::File, Some(30)),
            entry(2, "d.txt", EntryKind::File, Some(10)),
            entry(3, "Photos", EntryKind::Directory, None),
        ]));
        let by_name = SortSpec::default();
        let order: Vec<String> = listing
            .order_shown(by_name)
            .iter()
            .map(|id| listing.get(*id).unwrap().name_str().into_owned())
            .collect();
        assert_eq!(order, ["Photos", "b.txt", "d.txt"]);
        let c = entry(10, "c.txt", EntryKind::File, Some(20));
        let a = entry(11, "a folder", EntryKind::Directory, None);
        let e = entry(12, "l'été.txt", EntryKind::File, None);
        let likes = [&c, &a, &e];
        let (at, among) = listing.standing(by_name, &likes);
        assert_eq!(at, [2, 0, 3], "between b and d; first; last");
        assert_eq!(among, [1, 0, 2]);
        // By size: 10, 20 (c), 30; not sized, after them all.
        let by_size = SortSpec {
            key: SortKey::Size,
            ..by_name
        };
        if let Some(job) = listing.sort_job(by_size) {
            job.run();
        }
        listing.drain(
            &crossbeam_channel::never(),
            std::time::Duration::from_secs(1),
        );
        let (at, _) = listing.standing(by_size, &[&c, &e]);
        assert_eq!(at, [2, 3]);
    }

    /// A folder opened is filled on a worker (ADR-120): what stands for it
    /// holds nothing, its count moving as the jobs apply what comes, until
    /// it is taken whole and sorted, under its id; what comes after is
    /// applied as ever. A failure shows what came, an address sent
    /// elsewhere goes at once, and a folder left is filled no further.
    #[test]
    fn a_folder_is_filled_elsewhere_and_shown_whole() {
        let file = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let names = |listing: &Listing| -> Vec<String> {
            listing
                .sorted(SortSpec::default())
                .iter()
                .map(|id| {
                    listing
                        .get(*id)
                        .unwrap()
                        .name
                        .to_string_lossy()
                        .into_owned()
                })
                .collect()
        };
        let spec = SortSpec::default();
        let long = std::time::Duration::from_secs(60);
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut listing = Listing::default().filled_elsewhere();
        let id = listing.id();
        assert!(listing.is_held() && !listing.is_complete());
        assert!(listing.fill_job(&rx, spec).is_none(), "nothing waits");
        tx.send(ListingEvent::Added(vec![file(1, "b"), file(2, "a")]))
            .unwrap();
        let job = listing
            .fill_job(&rx, spec)
            .expect("what came, for a worker");
        assert!(listing.fill_job(&rx, spec).is_none(), "one job at a time");
        assert_eq!(listing.drain(&rx, long), 0, "its events are its jobs'");
        job.run();
        assert_eq!(listing.drain(&rx, long), 1, "the count moved");
        assert_eq!(listing.drain(&rx, long), 0);
        assert_eq!(listing.filling_count(), Some(2));
        assert!(listing.is_held() && listing.is_empty() && listing.sorted(spec).is_empty());
        tx.send(ListingEvent::Complete).unwrap();
        tx.send(ListingEvent::Added(vec![file(3, "c")])).unwrap();
        listing.fill_job(&rx, spec).unwrap().run();
        assert_eq!(rx.len(), 1, "what came after is left to the window");
        assert!(listing.fill_job(&rx, spec).is_none(), "done: no job more");
        assert_eq!(listing.drain(&rx, long), 2, "taken whole, then what came");
        assert!(!listing.is_held() && listing.is_complete());
        assert_eq!(listing.id(), id, "the same listing to whoever holds it");
        assert_eq!(names(&listing), ["a", "b", "c"]);

        // Sorted on the worker: the order is in its cache when it is taken.
        let mut sorted = Listing::default().filled_elsewhere();
        tx.send(ListingEvent::Added(vec![file(1, "b"), file(2, "a")]))
            .unwrap();
        tx.send(ListingEvent::Complete).unwrap();
        sorted.fill_job(&rx, spec).unwrap().run();
        sorted.drain(&rx, long);
        assert!(
            sorted
                .sort_cache
                .lock()
                .as_ref()
                .is_some_and(|c| c.sort.spec == spec && c.ids.len() == 2)
        );

        let mut failed = Listing::default().filled_elsewhere();
        tx.send(ListingEvent::Added(vec![file(1, "a")])).unwrap();
        tx.send(ListingEvent::Error(ListingError::new(Words::as_written(
            "gone",
        ))))
        .unwrap();
        failed.fill_job(&rx, spec).unwrap().run();
        failed.drain(&rx, long);
        assert!(!failed.is_held() && failed.error().map(Words::english).as_deref() == Some("gone"));
        assert_eq!(names(&failed), ["a"], "a failure shows what came");

        let mut elsewhere = Listing::default().filled_elsewhere();
        let to = Location::from_path("/elsewhere");
        tx.send(ListingEvent::Redirect(to.clone())).unwrap();
        elsewhere.fill_job(&rx, spec).unwrap().run();
        elsewhere.drain(&rx, long);
        assert!(!elsewhere.is_held());
        assert_eq!(elsewhere.take_redirect(), Some(to));

        let left = Listing::default().filled_elsewhere();
        tx.send(ListingEvent::Added(vec![file(1, "a")])).unwrap();
        let job = left.fill_job(&rx, spec).unwrap();
        drop(left);
        job.run();
        assert_eq!(rx.len(), 1, "a folder left is filled no further");
        rx.try_recv().unwrap();

        let mut streams = Listing::default();
        tx.send(ListingEvent::Added(vec![file(1, "a")])).unwrap();
        assert!(streams.fill_job(&rx, spec).is_none());
        assert_eq!(streams.drain(&rx, long), 1);
        assert_eq!(names(&streams), ["a"], "a search's results as they come");
    }

    /// An order asked anew is made on a worker (ADR-121): the order before
    /// is shown meanwhile, kept current, the listing's events waiting;
    /// once it is back it is shown, what waited placed in it. A sort asked
    /// for another order before is let go, one changed under is made
    /// again, one never run is asked again.
    #[test]
    fn an_order_asked_anew_is_made_elsewhere_the_one_before_shown() {
        let file = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let names = |listing: &Listing, spec| -> Vec<String> {
            listing
                .order_shown(spec)
                .iter()
                .map(|id| {
                    listing
                        .get(*id)
                        .unwrap()
                        .name
                        .to_string_lossy()
                        .into_owned()
                })
                .collect()
        };
        let by_name = SortSpec::default();
        let backwards = SortSpec {
            ascending: false,
            ..by_name
        };
        let with_hidden = SortSpec {
            show_hidden: true,
            ..by_name
        };
        let long = std::time::Duration::from_secs(60);
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            file(1, "b"),
            file(2, ".a"),
            file(3, "c"),
        ]));
        assert_eq!(
            names(&listing, by_name),
            ["b", "c"],
            "no order before: sorted here"
        );
        assert!(listing.sort_job(by_name).is_none(), "its own order");

        assert_eq!(names(&listing, backwards), ["b", "c"], "the order before");
        let job = listing.sort_job(backwards).expect("for a worker");
        assert!(listing.sort_job(backwards).is_none(), "one at a time");
        tx.send(ListingEvent::Added(vec![file(4, "d")])).unwrap();
        assert_eq!(listing.drain(&rx, long), 0, "its events wait");
        assert!(listing.is_sorting());
        let version = listing.version();
        job.run();
        assert!(listing.has_result(), "its order waits to be taken");
        assert_eq!(listing.drain(&rx, long), 2, "the order, then what waited");
        assert!(!listing.has_result());
        assert!(!listing.is_sorting());
        assert_ne!(listing.version(), version);
        assert_eq!(names(&listing, backwards), ["d", "c", "b"]);

        // Asked for one order, then another: the first is let go.
        let first = listing.sort_job(by_name).unwrap();
        let second = listing.sort_job(with_hidden).unwrap();
        first.run();
        second.run();
        listing.drain(&rx, long);
        assert_eq!(names(&listing, with_hidden), [".a", "b", "c", "d"]);
        assert!(
            listing.sort_job(by_name).is_some(),
            "the first is asked again"
        );
        // Dropped unrun: let go of by the next drain.
        listing.drain(&rx, long);

        // Changed directly while it runs (an event applied by hand, what was
        // read on demand): the changes wait for the order, the entries it
        // reads never copied, then are placed in it.
        let job = listing.sort_job(backwards).unwrap();
        let entries = Arc::as_ptr(&listing.entries);
        assert!(!listing.apply(ListingEvent::Added(vec![file(5, "e")])));
        let b = listing.find_by_name(OsStr::new("b")).unwrap().id;
        let pixels = crate::entry::Value::List(vec![
            crate::entry::Value::UInt(4),
            crate::entry::Value::UInt(3),
        ]);
        assert!(!listing.set_fields(vec![(b, crate::entry::keys::DIMENSIONS, pixels.clone())]));
        assert_eq!(Arc::as_ptr(&listing.entries), entries, "nothing copied");
        assert!(!listing.has_result(), "the sort holds the entries");
        job.run();
        assert!(listing.has_result());
        assert_eq!(
            listing.drain(&rx, long),
            3,
            "the order, then what was changed meanwhile"
        );
        assert!(!listing.is_sorting());
        assert!(!listing.has_result());
        assert_eq!(names(&listing, backwards), ["e", "d", "c", "b"]);
        assert_eq!(
            listing
                .get(b)
                .unwrap()
                .metadata
                .value(crate::entry::keys::DIMENSIONS),
            Some(&pixels)
        );

        // Never run: asked again.
        drop(listing.sort_job(by_name));
        assert_eq!(listing.drain(&rx, long), 0);
        assert!(!listing.is_sorting());
        assert!(listing.sort_job(by_name).is_some());
    }

    #[test]
    fn a_sort_asked_back_to_the_order_held_lets_the_other_go() {
        let file = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let (tx, rx) = crossbeam_channel::unbounded();
        let long = std::time::Duration::from_secs(60);
        let by_name = SortSpec::default();
        let backwards = SortSpec {
            ascending: false,
            ..by_name
        };
        let names = |listing: &Listing, spec| -> Vec<String> {
            listing
                .order_shown(spec)
                .iter()
                .map(|id| listing.get(*id).unwrap().name_str().into_owned())
                .collect()
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![file(1, "b"), file(2, "c")]));
        assert_eq!(names(&listing, by_name), ["b", "c"]);

        let job = listing.sort_job(backwards).expect("for a worker");
        // Asked back to the order it holds, while the sort runs.
        assert!(listing.sort_job(by_name).is_none(), "its own order");
        tx.send(ListingEvent::Added(vec![file(3, "d")])).unwrap();
        assert_eq!(names(&listing, by_name), ["b", "c"]);
        assert_eq!(
            listing.drain(&rx, long),
            0,
            "its events wait for the sort to let go of the entries"
        );
        job.run();
        assert_eq!(listing.drain(&rx, long), 1, "what waited");
        assert_eq!(
            names(&listing, by_name),
            ["b", "c", "d"],
            "A's rows, A's header"
        );
    }

    #[test]
    fn what_an_answer_rests_on_is_kept_until_a_run_says_otherwise() {
        let mut listing = Listing::default();
        assert_eq!(listing.rests_on(), None, "the files as they are");
        let as_of = RestsOn {
            by: Words::as_written("an index"),
            proof: crate::coverage::Proof::AsOf {
                at: Some(std::time::SystemTime::UNIX_EPOCH),
            },
            unread: 0,
            nearest: None,
        };
        let before = listing.version();
        assert!(listing.apply(ListingEvent::RestsOn(Some(as_of.clone()))));
        assert_eq!(listing.rests_on(), Some(&as_of));
        assert_ne!(listing.version(), before, "who draws it sees it");
        let said = listing.version();
        assert!(!listing.apply(ListingEvent::RestsOn(Some(as_of.clone()))));
        assert_eq!(listing.version(), said, "said again, nothing changed");
        assert!(listing.apply(ListingEvent::Complete));
        assert_eq!(listing.rests_on(), Some(&as_of), "complete keeps it");
        let checked = RestsOn {
            proof: crate::coverage::Proof::Checked {
                at: std::time::SystemTime::UNIX_EPOCH,
            },
            ..as_of
        };
        assert!(
            listing.apply(ListingEvent::RestsOn(Some(checked.clone()))),
            "a proof replaces a snapshot"
        );
        assert_eq!(listing.rests_on(), Some(&checked));
        assert!(
            listing.apply(ListingEvent::RestsOn(None)),
            "a walk takes it back"
        );
        assert_eq!(listing.rests_on(), None);
    }

    #[test]
    fn the_index_a_walk_was_for_want_of_is_kept_until_a_run_says_otherwise() {
        let mut listing = Listing::default();
        assert_eq!(listing.walked_without(), None);
        let absent = crate::names::Absent {
            why: Words::as_written("an index is not installed"),
            label: Words::as_written("Get it"),
            url: "https://example.org/download".to_owned(),
        };
        let before = listing.version();
        assert!(listing.apply(ListingEvent::WalkedWithout(Some(absent.clone()))));
        assert_eq!(listing.walked_without(), Some(&absent));
        assert_ne!(listing.version(), before, "who draws it sees it");
        let said = listing.version();
        assert!(!listing.apply(ListingEvent::WalkedWithout(Some(absent.clone()))));
        assert_eq!(listing.version(), said, "said again, nothing changed");
        assert!(listing.apply(ListingEvent::Complete));
        assert_eq!(listing.walked_without(), Some(&absent), "complete keeps it");
        assert!(
            listing.apply(ListingEvent::WalkedWithout(None)),
            "a run an index answered takes it back"
        );
        assert_eq!(listing.walked_without(), None);
    }

    #[test]
    fn a_folder_is_the_same_place_by_its_path_anything_else_as_written() {
        let home = Location::parse("~").path().unwrap();
        assert!(Location::same_place(
            &Location::parse("~/a b"),
            &Location::from_path(home.join("a b"))
        ));
        assert!(!Location::same_place(
            &Location::from_path("/a"),
            &Location::from_path("/b")
        ));
        assert!(Location::same_place(
            &Location::parse("query:ext:pdf in:/x"),
            &Location::new("query", "ext:pdf in:/x")
        ));
        assert!(!Location::same_place(
            &Location::parse("query:ext:pdf"),
            &Location::parse("query:ext:png")
        ));
        assert!(!Location::same_place(
            &Location::parse("/query"),
            &Location::parse("query:/")
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_location_argument_reads_back_as_the_location() {
        use std::os::unix::ffi::OsStrExt;
        let odd = Path::new(OsStr::from_bytes(b"/x/caf\xe9"));
        for location in [
            Location::new("tags", "/Places"),
            Location::from_path("/x/y"),
            Location::from_path(odd),
        ] {
            let arg = location.arg();
            assert_eq!(Location::parse_os(arg.as_os_str()), location);
            let json = serde_json::to_value(&arg).unwrap();
            let back: PathArg = serde_json::from_value(json).unwrap();
            assert_eq!(back, arg, "exact through JSON");
        }
        assert_eq!(
            Location::new("tags", "/Places").arg(),
            PathArg::from(Path::new("tags:/Places"))
        );
    }

    #[test]
    fn names_version_ignores_hydration() {
        let file = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            file(1, "a.txt"),
            file(2, "b.txt"),
        ]));
        let (names, version) = (listing.names_version(), listing.version());

        // The same entries again, as a metadata batch sends them.
        listing.apply(ListingEvent::Updated(vec![file(1, "a.txt")]));
        listing.apply(ListingEvent::Complete);
        assert_eq!(listing.names_version(), names);
        assert!(listing.version() > version);

        // A rename keeps the inode, so the id: only the name tells.
        listing.apply(ListingEvent::Updated(vec![file(1, "renamed.txt")]));
        let renamed = listing.names_version();
        assert!(renamed > names);
        listing.apply(ListingEvent::Removed(vec![EntryId {
            file: crate::FileId::new(1, 9),
            at: 0,
        }]));
        assert_eq!(listing.names_version(), renamed, "nothing was removed");
        listing.apply(ListingEvent::Removed(vec![EntryId {
            file: crate::FileId::new(1, 2),
            at: 0,
        }]));
        assert!(listing.names_version() > renamed);
    }

    #[test]
    fn a_reopened_location_never_repeats_a_version() {
        // A pane that reopens the folder it shows gets a fresh listing of the
        // same entries. Work keyed on the old one's versions (the hydration
        // it asked for, its sorted order) must see the change.
        let file = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let mut old = Listing::default();
        old.apply(ListingEvent::Added(vec![file(1, "a"), file(2, "b")]));
        let mut new = Listing::default();
        assert_ne!(new.id(), old.id());
        new.apply(ListingEvent::Added(vec![file(1, "a"), file(2, "b")]));
        for (a, b) in [
            (old.version(), new.version()),
            (old.names_version(), new.names_version()),
        ] {
            assert_ne!(a, b);
        }
        assert_ne!(Listing::default().version(), Listing::default().version());
    }

    /// The index of names finds what a walk of the listing finds, whatever
    /// arrives, is renamed or goes, with names shared as a search shares
    /// them (`README.md` from every folder) and one file listed under one
    /// name in several folders (two names of it, ADR-049).
    #[test]
    fn the_names_found_are_those_a_walk_finds() {
        const NAMES: [&str; 5] = ["README.md", "a", "b", "c d", "é"];
        const FILES: u64 = 40;
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = move |below: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % below
        };
        let entry = |file: u64, at: u64, name: &str| {
            Entry::new(
                EntryId {
                    file: FileId::new(1, file),
                    at,
                },
                name,
                EntryKind::File,
            )
        };
        let mut listing = Listing::default();
        for step in 0..1000 {
            let listed: Vec<EntryId> = listing.ids().collect();
            let len = listed.len() as u64;
            match next(5) {
                0 | 1 => {
                    let batch = (0..=next(4))
                        .map(|_| entry(next(FILES), next(3), NAMES[next(5) as usize]))
                        .collect();
                    listing.apply(ListingEvent::Added(batch));
                }
                // Renamed in place: the same id under another name.
                2 if len > 0 => {
                    let mut e = listing.get(listed[next(len) as usize]).unwrap().clone();
                    e.name = NAMES[next(5) as usize].into();
                    listing.apply(ListingEvent::Updated(vec![e]));
                }
                // One gone, or several (the same twice too).
                3 if len > 0 => {
                    let ids = (0..=next(3)).map(|_| listed[next(len) as usize]).collect();
                    listing.apply(ListingEvent::Removed(ids));
                }
                4 if len > 0 => {
                    let old = listed[next(len) as usize];
                    let new = entry(next(FILES), next(3), NAMES[next(5) as usize]);
                    listing.apply(ListingEvent::Renamed(vec![(old, new)]));
                }
                _ => {}
            }
            for name in NAMES.map(OsStr::new) {
                let walked: Vec<EntryId> = listing
                    .iter()
                    .filter(|e| e.name == name)
                    .map(|e| e.id)
                    .collect();
                let sorted = |mut ids: Vec<EntryId>| {
                    ids.sort();
                    ids
                };
                assert_eq!(
                    sorted(listing.named(name).map(|e| e.id).collect()),
                    sorted(walked.clone()),
                    "step {step}"
                );
                assert_eq!(
                    listing.find_by_name(name).map(|e| e.id),
                    walked.first().copied(),
                    "the first listed, step {step}"
                );
                assert_eq!(listing.is_named(name), !walked.is_empty());
                for file in (0..FILES).map(|ino| FileId::new(1, ino)) {
                    assert_eq!(
                        sorted(listing.named_file(name, file).map(|e| e.id).collect()),
                        sorted(
                            walked
                                .iter()
                                .copied()
                                .filter(|id| id.file == file)
                                .collect()
                        ),
                        "step {step}"
                    );
                }
            }
            let indexed: usize = listing.by_name.values().map(|n| n.ids(None).count()).sum();
            assert_eq!(indexed, listing.len(), "every entry once, step {step}");
        }
    }

    /// What arrived or changed in place since a version is said, until the
    /// listing no longer keeps that far back; what is shown moves for an
    /// entry gone, renamed to a dot name or hidden, never for metadata.
    #[test]
    fn what_changed_since_is_said_and_metadata_moves_nothing_shown() {
        let file = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let mut listing = Listing::default();
        let start = listing.version();
        listing.apply(ListingEvent::Added(vec![file(1, "a"), file(2, "b")]));
        let listed = listing.version();
        let shown = listing.shown_version();
        listing.apply(ListingEvent::Updated(vec![stat(file(1, "a"), 7)]));
        let since = |listing: &Listing, v| {
            let mut ids: Vec<u64> = listing
                .updated_since(v)
                .expect("kept")
                .map(|id| id.file.ino)
                .collect();
            ids.sort_unstable();
            ids
        };
        assert_eq!(since(&listing, listed), [1]);
        assert_eq!(since(&listing, start), [1, 1, 2]);
        assert!(since(&listing, listing.version()).is_empty());
        assert_eq!(listing.shown_version(), shown, "metadata");

        listing.apply(ListingEvent::Updated(vec![file(2, ".b")]));
        assert_ne!(listing.shown_version(), shown, "a dot name");
        let shown = listing.shown_version();
        let mut hidden = stat(file(1, "a"), 7);
        hidden.hidden = true;
        listing.apply(ListingEvent::Updated(vec![hidden]));
        assert_ne!(listing.shown_version(), shown, "hidden");
        let shown = listing.shown_version();
        listing.apply(ListingEvent::Removed(vec![file(2, ".b").id]));
        assert_ne!(listing.shown_version(), shown, "gone");

        // Past what it keeps, it says so.
        let late = listing.version();
        for size in 0..=UPDATES_KEPT as u64 {
            listing.apply(ListingEvent::Updated(vec![stat(file(1, "a"), size)]));
        }
        assert!(listing.updated_since(late).is_none());
        assert!(listing.updated_since(listing.version()).is_some());
    }

    fn stat(mut e: Entry, size: u64) -> Entry {
        use crate::entry::{Provenance, Value, keys};
        e.metadata
            .set(keys::SIZE, Value::UInt(size), Provenance::Filesystem);
        e
    }

    /// A stat alone (a search walked again) does not take back what was
    /// read of a file: the providers' fields stay under the new stat, and
    /// it stays read whole, so its tags do not go until it is read again.
    #[test]
    fn a_stat_alone_keeps_what_was_read_of_a_file() {
        use crate::entry::{Provenance, Value, keys};
        let file = || {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, 1),
                    at: 0,
                },
                "it's a.txt",
                EntryKind::File,
            )
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![file()]));
        let mut read = stat(file(), 7);
        read.metadata.set(
            keys::TAGS,
            Value::List(vec![Value::Text("work".into())]),
            Provenance::Filesystem,
        );
        read.metadata.mark_filled();
        listing.apply(ListingEvent::Updated(vec![read]));
        listing.apply(ListingEvent::Added(vec![stat(file(), 8)]));
        let e = listing.get(file().id).unwrap();
        assert_eq!(
            e.metadata.value(keys::SIZE),
            Some(&Value::UInt(8)),
            "the new stat"
        );
        assert!(
            e.metadata.value(keys::TAGS).is_some(),
            "what was read stays"
        );
        assert!(e.metadata.is_filled());
    }

    /// What cannot be read is answered without facts: an entry known
    /// nothing of is read, unread; one known before keeps what was known;
    /// a re-listing keeps it answered, and a stat that succeeds replaces it.
    #[test]
    fn what_cannot_be_read_is_hydrated_without_facts() {
        let file = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![file(1, "a"), file(2, "b")]));
        listing.apply(ListingEvent::Updated(vec![stat(file(1, "a"), 7)]));
        let (a, b) = (file(1, "a").id, file(2, "b").id);
        let version = listing.version();
        assert!(!listing.apply(ListingEvent::Unreadable(vec![a])), "known");
        assert_eq!(listing.version(), version);
        assert!(listing.apply(ListingEvent::Unreadable(vec![b])));
        let unread = |listing: &Listing| listing.get(b).unwrap().metadata.is_unread();
        assert!(listing.get(b).unwrap().metadata.is_hydrated() && unread(&listing));
        assert!(!listing.get(a).unwrap().metadata.is_unread());
        listing.apply(ListingEvent::Added(vec![file(2, "b")]));
        assert!(unread(&listing), "a re-listing keeps it answered");
        listing.apply(ListingEvent::Updated(vec![stat(file(2, "b"), 3)]));
        assert!(!unread(&listing));
    }

    #[test]
    fn a_relisting_keeps_what_hydration_found() {
        let file = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![file(1, "a"), file(2, "b")]));
        listing.apply(ListingEvent::Updated(vec![stat(file(1, "a"), 7)]));
        let version = listing.version();

        // A refresh sends the same entries bare: nothing changes.
        assert!(!listing.apply(ListingEvent::Added(vec![file(1, "a"), file(2, "b")])));
        assert_eq!(listing.version(), version);
        assert!(
            listing
                .get(EntryId {
                    file: crate::FileId::new(1, 1),
                    at: 0
                })
                .unwrap()
                .metadata
                .is_hydrated()
        );

        // A stat that finds the same thing again changes nothing either, so
        // work keyed on the version cannot loop on it.
        assert!(!listing.apply(ListingEvent::Updated(vec![stat(file(1, "a"), 7)])));
        assert_eq!(listing.version(), version);

        // An inode reused under another name is another file.
        listing.apply(ListingEvent::Added(vec![file(1, "c")]));
        assert!(
            !listing
                .get(EntryId {
                    file: crate::FileId::new(1, 1),
                    at: 0
                })
                .unwrap()
                .metadata
                .is_hydrated()
        );
    }

    /// A file the system comes to hide (a Mac's `UF_HIDDEN` its stat finds,
    /// `attrib +h`) leaves what is drawn as it leaves what is shown, and a
    /// re-listing that cannot tell keeps it hidden.
    #[test]
    fn a_file_hidden_while_listed_leaves_the_order() {
        let file = |ino, name: &str, hidden: bool| {
            let mut e = Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            );
            e.hidden = hidden;
            e
        };
        let spec = SortSpec::default();
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            file(1, "Library", false),
            file(2, "it's shown", false),
        ]));
        assert_eq!(listing.sorted(spec).len(), 2);
        let mut hidden = stat(file(1, "Library", true), 7);
        hidden.hidden = true;
        listing.apply(ListingEvent::Updated(vec![hidden.clone()]));
        assert_eq!(&*listing.sorted(spec), [file(2, "", false).id]);
        assert!(!listing.shows(spec)(hidden.id));
        // Listed again bare, as a listing says it (no UF_HIDDEN): still
        // hidden until stat-ed again.
        listing.apply(ListingEvent::Added(vec![file(1, "Library", false)]));
        assert_eq!(listing.sorted(spec).len(), 1);
        // No longer hidden: shown again.
        let mut shown = hidden;
        shown.hidden = false;
        listing.apply(ListingEvent::Updated(vec![shown]));
        assert_eq!(listing.sorted(spec).len(), 2);
    }

    #[test]
    fn a_late_update_does_not_resurrect_a_removed_entry() {
        let file = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![file(1, "a")]));
        listing.apply(ListingEvent::Removed(vec![EntryId {
            file: crate::FileId::new(1, 1),
            at: 0,
        }]));
        assert!(!listing.apply(ListingEvent::Updated(vec![stat(file(1, "a"), 1)])));
        assert!(listing.is_empty());
    }

    #[test]
    fn hydration_re_sorts_only_the_sorts_that_depend_on_it() {
        let file = |ino, name: &str| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            file(1, "f10"),
            file(2, "f2"),
            file(3, "É"),
            file(4, "z"),
        ]));
        let by_name = SortSpec::default();
        let by_size = SortSpec {
            key: SortKey::Size,
            ..SortSpec::default()
        };
        let names = listing.sorted(by_name);
        let ino: Vec<u64> = names.iter().map(|id| id.file.ino).collect();
        assert_eq!(ino, [3, 2, 1, 4], "natural and case-folded");
        listing.apply(ListingEvent::Updated(vec![stat(file(4, "z"), 1)]));
        assert!(
            Arc::ptr_eq(&names, &listing.sorted(by_name)),
            "not sorted again"
        );
        // What is not stat-ed yet comes after what is, by name.
        let sizes: Vec<u64> = listing
            .sorted(by_size)
            .iter()
            .map(|id| id.file.ino)
            .collect();
        assert_eq!(sizes, [4, 3, 2, 1]);
        listing.apply(ListingEvent::Updated(vec![stat(file(2, "f2"), 9)]));
        let sizes: Vec<u64> = listing
            .sorted(by_size)
            .iter()
            .map(|id| id.file.ino)
            .collect();
        assert_eq!(sizes, [4, 2, 3, 1]);
        let largest_first = SortSpec {
            ascending: false,
            ..by_size
        };
        let sizes: Vec<u64> = listing
            .sorted(largest_first)
            .iter()
            .map(|id| id.file.ino)
            .collect();
        // Still after it the other way, A to Z among themselves: a direction
        // reverses the size, never the names (ADR-130, 4).
        assert_eq!(sizes, [2, 4, 3, 1], "and still after it the other way");
    }

    /// Folders come before files, or are sorted with them: by date the
    /// newest first whatever it is; by size a folder has none, so it sorts
    /// below every file, an empty one included, and never waits for its
    /// stat; by name they mix as their names do.
    #[test]
    fn folders_first_or_sorted_with_the_files() {
        use crate::entry::{Provenance, Value, keys};
        let entry = |ino, name: &str, kind, size: Option<u64>, secs: u64| {
            let mut e = Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                kind,
            );
            if let Some(size) = size {
                e = stat(e, size);
                e.metadata.set(
                    keys::MODIFIED,
                    Value::Time(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs)),
                    Provenance::Filesystem,
                );
            }
            e
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            entry(1, "b folder", EntryKind::Directory, Some(4096), 30),
            entry(2, "a file", EntryKind::File, Some(10), 40),
            entry(3, "c folder", EntryKind::Directory, Some(4096), 10),
            entry(4, "d empty", EntryKind::File, Some(0), 20),
            // Not stat-ed yet: by size, a folder still has none.
            entry(5, "e folder", EntryKind::Directory, None, 0),
        ]));
        listing.apply(ListingEvent::Complete);
        let order = |key, ascending, folders_first| -> Vec<u64> {
            let spec = SortSpec {
                key,
                ascending,
                folders_first,
                ..SortSpec::default()
            };
            listing.sorted(spec).iter().map(|id| id.file.ino).collect()
        };
        assert_eq!(order(SortKey::Name, true, true), [1, 3, 5, 2, 4]);
        assert_eq!(order(SortKey::Name, true, false), [2, 1, 3, 4, 5]);
        // The newest first, whatever it is; the one not stat-ed last.
        assert_eq!(order(SortKey::Modified, false, true), [1, 3, 5, 2, 4]);
        assert_eq!(order(SortKey::Modified, false, false), [2, 1, 4, 3, 5]);
        // By size, folders by name among themselves, before the files
        // smallest first, after them largest first, A to Z still: a
        // direction reverses the size, never the names (ADR-130, 4).
        assert_eq!(order(SortKey::Size, true, true), [1, 3, 5, 4, 2]);
        assert_eq!(order(SortKey::Size, true, false), [1, 3, 5, 4, 2]);
        assert_eq!(order(SortKey::Size, false, false), [2, 4, 1, 3, 5]);
        let folder = listing
            .get(EntryId {
                file: crate::FileId::new(1, 5),
                at: 0,
            })
            .unwrap();
        assert!(!SortKey::Size.applies_to(folder), "nothing to wait for");
        assert!(SortKey::Modified.applies_to(folder));
    }

    /// Hidden entries go among the others, first or last whatever the sort
    /// and its direction, within folders and within files while folders
    /// come first; a name without a dot the system marks hidden goes with
    /// them (issue #45).
    #[test]
    fn hidden_entries_go_among_the_others_first_or_last() {
        use crate::entry::{Provenance, Value, keys};
        use HiddenPlace::{Among, First, Last};
        let entry = |ino, name: &str, kind, secs: u64| {
            let mut e = stat(
                Entry::new(
                    EntryId {
                        file: crate::FileId::new(1, ino),
                        at: 0,
                    },
                    name,
                    kind,
                ),
                1,
            );
            e.metadata.set(
                keys::MODIFIED,
                Value::Time(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs)),
                Provenance::Filesystem,
            );
            e
        };
        let mut marked = entry(6, "marked", EntryKind::File, 60);
        marked.hidden = true;
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            entry(1, "Documents", EntryKind::Directory, 10),
            entry(2, ".config", EntryKind::Directory, 20),
            entry(3, "notes.txt", EntryKind::File, 30),
            entry(4, ".bashrc", EntryKind::File, 40),
            entry(5, "zebra.txt", EntryKind::File, 50),
            marked,
        ]));
        listing.apply(ListingEvent::Complete);
        let order = |key, ascending, folders_first, hidden_place| -> Vec<u64> {
            let spec = SortSpec {
                key,
                ascending,
                show_hidden: true,
                folders_first,
                hidden_place,
                ..SortSpec::default()
            };
            listing.sorted(spec).iter().map(|id| id.file.ino).collect()
        };
        // Among: by name A to Z, a dot happens to come first; a name the
        // system hides stands where its name does.
        assert_eq!(order(SortKey::Name, true, true, Among), [2, 1, 4, 6, 3, 5]);
        assert_eq!(order(SortKey::Name, true, true, First), [2, 1, 4, 6, 3, 5]);
        assert_eq!(order(SortKey::Name, true, true, Last), [1, 2, 3, 5, 4, 6]);
        // Z to A: first stays first.
        assert_eq!(order(SortKey::Name, false, true, Among), [1, 2, 5, 3, 6, 4]);
        assert_eq!(order(SortKey::Name, false, true, First), [2, 1, 6, 4, 5, 3]);
        assert_eq!(order(SortKey::Name, false, true, Last), [1, 2, 5, 3, 6, 4]);
        // The newest first, the hidden ones before or after the others.
        assert_eq!(
            order(SortKey::Modified, false, true, First),
            [2, 1, 6, 4, 5, 3]
        );
        assert_eq!(
            order(SortKey::Modified, false, false, First),
            [6, 4, 2, 5, 3, 1]
        );
        assert_eq!(
            order(SortKey::Modified, false, false, Last),
            [5, 3, 1, 6, 4, 2]
        );
    }

    #[test]
    fn a_rating_changed_on_disk_sorts_the_listing_again() {
        use crate::entry::{Provenance, Value, keys};
        let rated = |ino, name: &str, rating: Option<u64>| {
            let mut e = stat(
                Entry::new(
                    EntryId {
                        file: crate::FileId::new(1, ino),
                        at: 0,
                    },
                    name,
                    EntryKind::File,
                ),
                1,
            );
            if let Some(r) = rating {
                e.metadata
                    .set(keys::RATING, Value::UInt(r), Provenance::User);
            }
            e
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            rated(1, "a", Some(4)),
            rated(2, "b", None),
            rated(3, "c", Some(10)),
        ]));
        let best_first = SortSpec {
            key: SortKey::Rating,
            ascending: false,
            ..SortSpec::default()
        };
        let order = |l: &Listing| {
            l.sorted(best_first)
                .iter()
                .map(|id| id.file.ino)
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&listing), [3, 1, 2], "unrated last");
        listing.apply(ListingEvent::Updated(vec![rated(2, "b", Some(6))]));
        assert_eq!(order(&listing), [3, 2, 1]);
    }

    #[test]
    fn large_removals_keep_the_order_of_what_remains() {
        let file = |ino| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                format!("n{ino}"),
                EntryKind::File,
            )
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added((0..100).map(file).collect()));
        listing.apply(ListingEvent::Removed(
            (0..100)
                .filter(|i| i % 3 != 0)
                .map(|ino| EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                })
                .collect(),
        ));
        let left: Vec<u64> = listing.ids().map(|id| id.file.ino).collect();
        assert_eq!(left, (0..100).filter(|i| i % 3 == 0).collect::<Vec<_>>());
    }

    #[cfg(unix)]
    #[test]
    fn path_locations_keep_names_that_are_not_utf8() {
        use std::os::unix::ffi::OsStrExt;
        let raw = Path::new(OsStr::from_bytes(b"/example/caf\xe9"));
        let loc = Location::from_path(raw);
        assert_eq!(loc.path().as_deref(), Some(raw));
        let json = serde_json::to_value(&loc).unwrap();
        let back: Location = serde_json::from_value(json).unwrap();
        assert_eq!(back, loc);
        assert_eq!(Location::parse_os(raw.as_os_str()), loc);
        assert_eq!(
            Location::from_path("/example/a"),
            Location::parse("/example/a")
        );
    }

    /// Arrivals placed in the cached order give the order a full sort
    /// gives, under every sort, hidden or not, folders first or not,
    /// however the batches fall;
    /// a removal or a rename in between is sorted again, and the complete
    /// listing's order holds everything.
    #[test]
    fn arrivals_are_placed_where_a_full_sort_puts_them() {
        use crate::entry::{Provenance, Value, keys};
        let entry = |ino: u64| {
            // Names that repeat and differ in case, some hidden, some
            // folders, sizes that tie: the orders' tie-breaks are exercised.
            let name = match ino % 5 {
                0 => format!(".hidden-{}", ino % 7),
                1 => format!("Name {}", ino % 11),
                2 => format!("name {}", ino % 11),
                _ => format!("é{:03}", ino.wrapping_mul(37) % 101),
            };
            let kind = if ino.is_multiple_of(3) {
                EntryKind::Directory
            } else {
                EntryKind::File
            };
            let mut e = Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                &name,
                kind,
            );
            e.metadata
                .set(keys::SIZE, Value::UInt(ino % 4), Provenance::Filesystem);
            e
        };
        // Folders first and sorted with the files.
        let ways = [
            (true, false, true),
            (false, true, true),
            (true, true, true),
            (true, false, false),
            (false, true, false),
            (true, true, false),
        ];
        for key in [SortKey::Name, SortKey::Size, SortKey::Modified] {
            for (ascending, show_hidden, folders_first) in ways {
                let spec = SortSpec {
                    key,
                    ascending,
                    show_hidden,
                    folders_first,
                    ..SortSpec::default()
                };
                let mut listing = Listing::default();
                let mut next = 0;
                for batch in [1, 7, 0, 30, 2, 64, 5] {
                    let arrivals = (next..next + batch).map(entry).collect();
                    next += batch;
                    listing.apply(ListingEvent::Added(arrivals));
                    // While it streams, the order may leave arrivals out
                    // but never misplaces what it holds.
                    let shown = listing.sorted(spec);
                    let held: std::collections::HashSet<_> = shown.iter().collect();
                    let whole: Vec<_> = listing
                        .compute_sorted(spec)
                        .iter()
                        .filter(|id| held.contains(id))
                        .copied()
                        .collect();
                    assert_eq!(*shown, *whole, "{spec:?}");
                    if batch == 30 {
                        listing.apply(ListingEvent::Removed(vec![EntryId {
                            file: crate::FileId::new(1, 3),
                            at: 0,
                        }]));
                        listing.apply(ListingEvent::Updated(vec![Entry::new(
                            EntryId {
                                file: crate::FileId::new(1, 4),
                                at: 0,
                            },
                            "aaa renamed",
                            EntryKind::File,
                        )]));
                        assert_eq!(*listing.sorted(spec), *listing.compute_sorted(spec));
                    }
                }
                listing.apply(ListingEvent::Complete);
                assert_eq!(
                    *listing.sorted(spec),
                    *listing.compute_sorted(spec),
                    "{spec:?}"
                );
            }
        }
    }

    /// Keys for the tests: a sort by size grouped by `grouped`, each entry
    /// in group `size % 3` (`Low`, `Mid`, `High`), a folder in Folders, as
    /// by size; a sort by kind valued by the name's last letter.
    fn test_keys(sort: SortKey, grouped: Option<SortKey>) -> crate::grouping::Keys {
        use crate::entry::{Value, keys};
        use crate::grouping::Group;
        let groups: Vec<Arc<Group>> = ["Low", "Mid", "High"]
            .iter()
            .zip(1..)
            .map(|(label, rank)| Arc::new(Group::ranked(rank, label)))
            .collect();
        let folders = Arc::new(Group::ranked(0, "Folders").of_folders());
        let mut k = crate::grouping::Keys::new(sort, grouped);
        k.group = Some(Arc::new(move |e: &crate::grouping::Of<'_>| {
            if e.is_dir() {
                return Arc::clone(&folders);
            }
            let size = e
                .metadata
                .value(keys::SIZE)
                .and_then(Value::as_u64)
                .unwrap_or(0);
            Arc::clone(&groups[usize::try_from(size % 3).unwrap()])
        }));
        k.value = Some(Arc::new(|e: &crate::grouping::Of<'_>| {
            let last = e.name.to_string_lossy().chars().last().unwrap_or(' ');
            Arc::new(Group::new(1, &last.to_string()))
        }));
        k
    }

    fn sized_entry(ino: u64, name: &str, kind: EntryKind, size: u64) -> Entry {
        stat(
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                name,
                kind,
            ),
            size,
        )
    }

    /// A direction reverses what is sorted by, never the names: entries of
    /// one size are listed A to Z whichever the direction; sorted by name,
    /// the name is what is reversed (ADR-130, 4).
    #[test]
    fn ties_are_listed_a_to_z_whichever_the_direction() {
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            sized_entry(1, "b", EntryKind::File, 5),
            sized_entry(2, "c", EntryKind::File, 7),
            sized_entry(3, "a", EntryKind::File, 5),
            sized_entry(4, "d", EntryKind::File, 5),
        ]));
        listing.apply(ListingEvent::Complete);
        let order = |key, ascending| -> Vec<u64> {
            let spec = SortSpec {
                key,
                ascending,
                ..SortSpec::default()
            };
            listing.sorted(spec).iter().map(|id| id.file.ino).collect()
        };
        assert_eq!(order(SortKey::Size, true), [3, 1, 4, 2]);
        assert_eq!(order(SortKey::Size, false), [2, 3, 1, 4]);
        assert_eq!(order(SortKey::Name, false), [4, 2, 1, 3]);
    }

    /// Grouped, an order lists each group whole, the groups in their own
    /// direction and the entries within in the sort's, folders first within
    /// each, a group of folders first whatever the groups' direction while
    /// folders come first; the spans say where each starts.
    #[test]
    fn groups_come_first_in_their_own_direction() {
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            sized_entry(1, "a", EntryKind::File, 3), // Low
            sized_entry(2, "b", EntryKind::File, 4), // Mid
            sized_entry(3, "c", EntryKind::File, 5), // High
            sized_entry(4, "d", EntryKind::File, 6), // Low
            sized_entry(5, "e", EntryKind::Directory, 0),
            sized_entry(6, "f", EntryKind::File, 7), // Mid
        ]));
        listing.apply(ListingEvent::Complete);
        let keys = test_keys(SortKey::Size, Some(SortKey::Size));
        let order =
            |ascending, group_ascending, folders_first| -> (Vec<u64>, Vec<(String, usize)>) {
                let sort = Sort {
                    spec: SortSpec {
                        key: SortKey::Size,
                        ascending,
                        folders_first,
                        group: crate::grouping::GroupBy::Key(SortKey::Size),
                        group_ascending,
                        ..SortSpec::default()
                    },
                    keys: Some(keys.clone()),
                    folders: None,
                };
                let ids = listing.sorted(&sort).iter().map(|id| id.file.ino).collect();
                let spans = listing
                    .spans_shown(&sort)
                    .iter()
                    .map(|s| (s.group.as_ref().unwrap().label.to_string(), s.len))
                    .collect();
                (ids, spans)
            };
        let (ids, spans) = order(true, true, true);
        assert_eq!(ids, [5, 1, 4, 2, 6, 3]);
        assert_eq!(
            spans,
            [
                ("Folders".into(), 1),
                ("Low".into(), 2),
                ("Mid".into(), 2),
                ("High".into(), 1)
            ]
        );
        // The groups reversed, the entries within as the sort says, the
        // folders still first.
        assert_eq!(order(false, false, true).0, [5, 3, 6, 2, 4, 1]);
        assert_eq!(order(true, false, true).0, [5, 3, 2, 6, 1, 4]);
        // Folders sorted with the files: their group where its rank puts it.
        assert_eq!(order(true, false, false).0, [3, 2, 6, 1, 4, 5]);
    }

    /// An order's groups are one `Arc` while the order stands, and every
    /// order not grouped has the same one (`no_spans`), listed or not yet:
    /// what a view makes of them is kept by their identity (a column
    /// beside the pane's places what arrives once, not at each frame).
    #[test]
    fn groups_are_one_arc_while_they_stand() {
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            sized_entry(1, "a", EntryKind::File, 3), // Low
            sized_entry(2, "b", EntryKind::File, 4), // Mid
        ]));
        listing.apply(ListingEvent::Complete);
        let plain = SortSpec::default();
        let none = listing.spans_shown(plain);
        assert!(Arc::ptr_eq(&none, &listing.spans_shown(plain)));
        assert!(Arc::ptr_eq(&none, &no_spans()));
        let held = Listing::default().filled_elsewhere();
        assert!(Arc::ptr_eq(&held.spans_shown(plain), &none));
        let sort = Sort {
            spec: SortSpec {
                key: SortKey::Size,
                group: crate::grouping::GroupBy::Key(SortKey::Size),
                ..SortSpec::default()
            },
            keys: Some(test_keys(SortKey::Size, Some(SortKey::Size))),
            folders: None,
        };
        // Sorted here, as a worker sorts it (`sort_job`).
        listing.sorted(&sort);
        let spans = listing.spans_shown(&sort);
        assert_eq!(spans.len(), 2, "grouped");
        assert!(Arc::ptr_eq(&spans, &listing.spans_shown(&sort)));
    }

    /// Same as sort draws groups over the order as it stands: where the
    /// groups follow the sort's values, nothing moves, whichever the
    /// direction, folders first or not.
    #[test]
    fn same_as_sort_moves_nothing() {
        use crate::grouping::{Group, GroupBy};
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(
            (1..40)
                .map(|ino: u64| {
                    let kind = if ino.is_multiple_of(7) {
                        EntryKind::Directory
                    } else {
                        EntryKind::File
                    };
                    sized_entry(ino, &format!("n{}", ino % 9), kind, ino * 37 % 23)
                })
                .collect(),
        ));
        listing.apply(ListingEvent::Complete);
        let tens: Vec<Arc<Group>> = (0..4)
            .map(|r| Arc::new(Group::ranked(r + 1, "tens")))
            .collect();
        let folders = Arc::new(Group::ranked(0, "Folders").of_folders());
        let mut keys = crate::grouping::Keys::new(SortKey::Size, Some(SortKey::Size));
        keys.group = Some(Arc::new(move |e: &crate::grouping::Of<'_>| {
            use crate::entry::{Value, keys};
            if e.is_dir() {
                return Arc::clone(&folders);
            }
            let size = e
                .metadata
                .value(keys::SIZE)
                .and_then(Value::as_u64)
                .unwrap_or(0);
            Arc::clone(&tens[usize::try_from(size / 10).unwrap()])
        }));
        for ascending in [true, false] {
            for folders_first in [true, false] {
                let spec = SortSpec {
                    key: SortKey::Size,
                    ascending,
                    folders_first,
                    ..SortSpec::default()
                };
                let grouped = Sort {
                    spec: SortSpec {
                        group: GroupBy::SameAsSort,
                        ..spec
                    },
                    keys: Some(keys.clone()),
                    folders: None,
                };
                assert_eq!(*listing.sorted(spec), *listing.sorted(&grouped), "{spec:?}");
                assert!(!listing.spans_shown(&grouped).is_empty());
            }
        }
    }

    /// Sorted by Folder, entries are in their folders' order, by path, A
    /// to Z within, as the location says where each is; a file of the
    /// trash by where it was put there from. Grouped by Folder, each folder
    /// a group, its keys asked with the folder.
    #[test]
    fn folders_sort_and_group_by_where_the_location_has_them() {
        use crate::entry::{Provenance, Value, keys};
        use crate::grouping::{Folders, Group, GroupBy, Keys, Of};
        let folder_of = |ino: u64| {
            PathBuf::from(match ino % 3 {
                0 => "/w/b",
                1 => "/w/a",
                _ => "/w/a/z",
            })
        };
        let mut listing = Listing::default();
        let mut entries: Vec<Entry> = (1..=8)
            .map(|ino| sized_entry(ino, &format!("f{}", 10 - ino), EntryKind::File, 1))
            .collect();
        let mut trashed = sized_entry(9, "f1", EntryKind::File, 1);
        trashed.metadata.set(
            keys::TRASHED_FROM,
            Value::Text("/w/0".into()),
            Provenance::Filesystem,
        );
        entries.push(trashed);
        listing.apply(ListingEvent::Added(entries));
        listing.apply(ListingEvent::Complete);
        let folders = Folders(Arc::new(move |id: EntryId| Some(folder_of(id.file.ino))));
        let inos = |order: &[EntryId]| order.iter().map(|id| id.file.ino).collect::<Vec<_>>();
        let by_folder = Sort {
            spec: SortSpec {
                key: SortKey::Folder,
                ..SortSpec::default()
            },
            keys: None,
            folders: Some(folders.clone()),
        };
        // /w/0 (9), /w/a (1 f9, 4 f6, 7 f3), /w/a/z (2 f8, 5 f5, 8 f2), /w/b (3 f7, 6 f4).
        assert_eq!(
            inos(&listing.sorted(&by_folder)),
            [9, 7, 4, 1, 8, 5, 2, 6, 3]
        );
        assert_eq!(
            *listing.sorted(&by_folder),
            *listing.compute_sorted(&by_folder)
        );
        let mut keys = Keys::new(SortKey::Name, Some(SortKey::Folder));
        keys.group = Some(Arc::new(|e: &Of<'_>| {
            Arc::new(Group::new(
                1,
                &e.folder
                    .map_or_else(String::new, |f| f.display().to_string()),
            ))
        }));
        let grouped = Sort {
            spec: SortSpec {
                group: GroupBy::Key(SortKey::Folder),
                ..SortSpec::default()
            },
            keys: Some(keys),
            folders: Some(folders),
        };
        listing.sorted(&grouped);
        let spans: Vec<(String, usize)> = listing
            .spans_shown(&grouped)
            .iter()
            .map(|s| (s.group.as_ref().unwrap().label.to_string(), s.len))
            .collect();
        assert_eq!(
            spans,
            [
                ("/w/0".to_owned(), 1),
                ("/w/a".to_owned(), 3),
                ("/w/a/z".to_owned(), 3),
                ("/w/b".to_owned(), 2)
            ]
        );
        // Not asked where nothing sorts or groups by it.
        assert!(!Sort::from(SortSpec::default()).wants_folders());
    }

    /// Galloping back finds where a run that holds to the end starts,
    /// wherever it starts, in a slice of any length.
    #[test]
    fn galloping_back_finds_where_a_run_starts() {
        for len in 0..70 {
            let s: Vec<usize> = (0..len).collect();
            for start in 0..=len {
                assert_eq!(gallop_back(&s, |x| *x >= start), start, "{start} of {len}");
            }
        }
    }

    /// An order made again around what moved is written over the order
    /// before last once no one holds it, never over one someone holds,
    /// which stays as it was.
    #[test]
    fn an_order_no_one_holds_is_written_over() {
        let spec = SortSpec {
            key: SortKey::Size,
            ..SortSpec::default()
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(
            (0..50)
                .map(|ino| sized_entry(ino, &format!("f{ino}"), EntryKind::File, ino))
                .collect(),
        ));
        listing.apply(ListingEvent::Complete);
        let grow = |listing: &mut Listing, ino: u64, size: u64| {
            listing.apply(ListingEvent::Updated(vec![sized_entry(
                ino,
                &format!("f{ino}"),
                EntryKind::File,
                size,
            )]));
            let order = listing.sorted(spec);
            assert_eq!(*order, *listing.compute_sorted(spec));
            order
        };
        let first = Arc::as_ptr(&listing.sorted(spec));
        grow(&mut listing, 3, 90);
        // The first, held by no one: written over.
        let third = grow(&mut listing, 7, 95);
        assert_eq!(Arc::as_ptr(&third), first);
        // Held (the first by `third`, the second here), an order is not
        // written over: those after are lists of their own, and what is
        // held stays as it was.
        let held = grow(&mut listing, 9, 99);
        let before = held.to_vec();
        let fifth = grow(&mut listing, 11, 120);
        let sixth = grow(&mut listing, 12, 130);
        assert_ne!(Arc::as_ptr(&sixth), Arc::as_ptr(&held));
        assert_eq!(*held, *before);
        drop(fifth);
    }

    /// Taking out and putting in in one pass gives what doing each in turn
    /// gives: at the ends, at one place, at a place taken out, more taken
    /// out than put in and the reverse.
    #[test]
    fn shifting_takes_out_and_puts_in_as_one_by_one() {
        let rank = |n: u64| Rank {
            later: false,
            extra: 0,
            tier: 0,
            unknown: false,
            num: n,
            prefix: 0,
            id: EntryId {
                file: crate::FileId::new(1, n),
                at: 0,
            },
        };
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = |bound: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % bound
        };
        for case in 0..3_000 {
            let n = usize::try_from(next(40)).unwrap();
            let old: Vec<Rank> = (0..n as u64).map(rank).collect();
            let drops: Vec<usize> = (0..n).filter(|_| next(4) == 0).collect();
            let mut ins: Vec<usize> = (0..next(12))
                .map(|_| usize::try_from(next(n as u64 + 1)).unwrap())
                .collect();
            ins.sort_unstable();
            let new: Vec<Rank> = (0..ins.len() as u64).map(|j| rank(1_000 + j)).collect();
            // One by one: each old rank, after the new ones put before it.
            let mut want = Vec::new();
            let mut j = 0;
            for (at, r) in old.iter().enumerate() {
                while j < ins.len() && ins[j] == at {
                    want.push(new[j].num);
                    j += 1;
                }
                if !drops.contains(&at) {
                    want.push(r.num);
                }
            }
            want.extend(new[j..].iter().map(|r| r.num));
            let mut ranks = old.clone();
            shift(&mut ranks, &drops, &ins, &new);
            let got: Vec<u64> = ranks.iter().map(|r| r.num).collect();
            assert_eq!(
                got, want,
                "case {case}: {n} ranks, out {drops:?}, in at {ins:?}"
            );
        }
    }

    /// An order big enough for placing to gallop far, of names alike in
    /// far more than the sixteen bytes a rank holds, grouped or not, by
    /// words or numbers: what moves, goes and arrives, round after round,
    /// is placed where a full sort puts it, and the groups' spans with it;
    /// what the ranks taken out pointed at is let go of.
    #[test]
    fn a_big_order_placed_in_blocks_is_a_full_sorts() {
        use crate::grouping::GroupBy;
        let name = |ino: u64| {
            if ino.is_multiple_of(4) {
                format!("short {}", ino % 97)
            } else {
                format!(
                    "a name much longer than sixteen bytes, number {:05}",
                    ino * 7 % 5003
                )
            }
        };
        let entry = |ino: u64, size: u64| {
            let kind = if ino.is_multiple_of(9) {
                EntryKind::Directory
            } else {
                EntryKind::File
            };
            sized_entry(ino, &name(ino), kind, size)
        };
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        for (key, group, ascending, folders_first) in [
            (SortKey::Size, GroupBy::None, true, true),
            (SortKey::Size, GroupBy::None, false, false),
            (SortKey::Name, GroupBy::None, false, true),
            (SortKey::Size, GroupBy::SameAsSort, false, true),
            (SortKey::Kind, GroupBy::Key(SortKey::Size), true, false),
        ] {
            let keys =
                (group != GroupBy::None || key.keyed()).then(|| test_keys(key, group.key(key)));
            let sort = Sort {
                spec: SortSpec {
                    key,
                    ascending,
                    folders_first,
                    group,
                    group_ascending: !ascending,
                    ..SortSpec::default()
                },
                keys,
                folders: None,
            };
            let mut listing = Listing::default();
            let mut next = 3_000;
            listing.apply(ListingEvent::Added(
                (0..next).map(|ino| entry(ino, ino % 13)).collect(),
            ));
            listing.apply(ListingEvent::Complete);
            assert_eq!(*listing.sorted(&sort), *listing.compute_sorted(&sort));
            let moved = |listing: &mut Listing, count: u64, round: u64, next: u64| {
                let moved = (0..count).map(|i| (i * 11 + round * 131) % next);
                let batch = moved
                    .filter(|ino| listing.entries.contains_key(&id(*ino)))
                    .map(|ino| entry(ino, (ino * 31 + round) % 17))
                    .collect();
                listing.apply(ListingEvent::Updated(batch));
            };
            for round in 0..24u64 {
                // Moved and arrived, nothing gone: found by what they were
                // placed by, all moved in one pass.
                moved(&mut listing, 250, round, next);
                listing.apply(ListingEvent::Added(
                    (next..next + 15).map(|ino| entry(ino, ino % 5)).collect(),
                ));
                next += 15;
                assert_eq!(
                    *listing.sorted(&sort),
                    *listing.compute_sorted(&sort),
                    "{:?}, round {round}",
                    sort.spec
                );
                // Gone with what moved: told by their ids.
                listing.apply(ListingEvent::Removed(
                    (0..20).map(|i| id((i * 149 + round * 7) % next)).collect(),
                ));
                moved(&mut listing, 40, round + 7, next);
                assert_eq!(
                    *listing.sorted(&sort),
                    *listing.compute_sorted(&sort),
                    "{:?}, round {round}, gone",
                    sort.spec
                );
            }
            // Its spans are those of the same entries sorted whole, and it
            // keeps what its ranks point at, no more.
            let mut whole = Listing::default();
            whole.apply(ListingEvent::Added(
                listing
                    .entries
                    .values()
                    .map(|slot| slot.entry.clone())
                    .collect(),
            ));
            whole.apply(ListingEvent::Complete);
            let spans = |l: &Listing| -> Vec<(Option<Arc<str>>, usize, usize)> {
                l.spans_shown(&sort)
                    .iter()
                    .map(|s| (s.group.as_ref().map(|g| g.label.clone()), s.start, s.len))
                    .collect()
            };
            assert_eq!(spans(&listing), spans(&whole), "{:?}", sort.spec);
            let c = listing.sort_cache.lock();
            let c = c.as_ref().unwrap();
            let pointed = c.ranks.iter().filter(|r| r.extra != 0).count();
            let kept = c.extras.kept.iter().filter(|e| e.is_some()).count();
            assert_eq!(kept, pointed, "{:?}", sort.spec);
            assert_eq!(pointed > 0, group != GroupBy::None || key.keyed());
        }
    }

    /// Grouped and sorted by a value only keys say, what arrives, moves or
    /// goes is placed where a full sort puts it.
    #[test]
    fn grouped_arrivals_are_placed_where_a_full_sort_puts_them() {
        use crate::grouping::GroupBy;
        let entry = |ino: u64| {
            let kind = if ino.is_multiple_of(5) {
                EntryKind::Directory
            } else {
                EntryKind::File
            };
            sized_entry(ino, &format!("x{}", ino * 13 % 17), kind, ino % 11)
        };
        for (key, group) in [
            (SortKey::Name, GroupBy::Key(SortKey::Size)),
            (SortKey::Kind, GroupBy::Key(SortKey::Size)),
            (SortKey::Kind, GroupBy::SameAsSort),
            (SortKey::Size, GroupBy::SameAsSort),
        ] {
            for (ascending, group_ascending, folders_first) in [
                (true, true, true),
                (false, true, false),
                (true, false, true),
                (false, false, false),
            ] {
                let mut keys = test_keys(key, group.key(key));
                if group == GroupBy::SameAsSort && key == SortKey::Kind {
                    keys.group.clone_from(&keys.value);
                }
                let sort = Sort {
                    spec: SortSpec {
                        key,
                        ascending,
                        folders_first,
                        group,
                        group_ascending,
                        ..SortSpec::default()
                    },
                    keys: Some(keys),
                    folders: None,
                };
                let mut listing = Listing::default();
                let mut next = 0;
                for batch in [1, 9, 0, 3, 40, 2] {
                    listing.apply(ListingEvent::Added(
                        (next..next + batch).map(entry).collect(),
                    ));
                    next += batch;
                    let shown = listing.sorted(&sort);
                    let held: std::collections::HashSet<_> = shown.iter().collect();
                    let whole: Vec<_> = listing
                        .compute_sorted(&sort)
                        .iter()
                        .filter(|id| held.contains(id))
                        .copied()
                        .collect();
                    assert_eq!(*shown, *whole, "{:?}", sort.spec);
                }
                listing.apply(ListingEvent::Complete);
                let whole = |listing: &Listing| {
                    assert_eq!(
                        *listing.sorted(&sort),
                        *listing.compute_sorted(&sort),
                        "{:?}",
                        sort.spec
                    );
                    assert_eq!(
                        said(&listing.spans_shown(&sort)),
                        said(&spans_whole(listing, &sort)),
                        "{:?}",
                        sort.spec
                    );
                };
                whole(&listing);
                // Once whole, what grows into another group is placed there
                // at once: one at a time, and many.
                let grown = |ino: u64, size| {
                    sized_entry(ino, &format!("x{}", ino * 13 % 17), EntryKind::File, size)
                };
                for (ino, size) in [(1, 6), (2, 7), (12, 0), (13, 4)] {
                    listing.apply(ListingEvent::Updated(vec![grown(ino, size)]));
                    whole(&listing);
                }
                listing.apply(ListingEvent::Updated(
                    (21..40)
                        .filter(|ino| ino % 5 != 0)
                        .map(|ino| grown(ino, ino % 4))
                        .collect(),
                ));
                whole(&listing);
            }
        }
    }

    /// The groups of `listing`'s whole order under `sort`, told by a pass
    /// over it: what the counts kept as it changes must say.
    fn spans_whole(listing: &Listing, sort: &Sort) -> Vec<Span> {
        let order = listing.compute_sorted(sort);
        crate::grouping::spans_of(&order, |_, id| {
            let slot = listing.entries.get(&id).expect("listed");
            Some(Listing::answered(sort, slot).group)
        })
    }

    /// Spans as words, to compare.
    fn said(spans: &[Span]) -> Vec<(usize, usize, usize, Option<String>)> {
        spans
            .iter()
            .map(|s| {
                let group = s.group.as_ref().map(|g| g.label.to_string());
                (s.start, s.len, s.count, group)
            })
            .collect()
    }

    /// A large order asks costly keys on every core: the order, and its
    /// groups, are those asked one entry after the other.
    #[test]
    fn keys_asked_on_every_core_make_the_order_one_thread_makes() {
        use crate::grouping::GroupBy;
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(
            (0..20_000)
                .map(|ino| {
                    let kind = if ino % 7 == 0 {
                        EntryKind::Directory
                    } else {
                        EntryKind::File
                    };
                    sized_entry(ino, &format!("n{}", ino * 7_919 % 20_000), kind, ino % 13)
                })
                .collect(),
        ));
        listing.apply(ListingEvent::Complete);
        let mut keys = test_keys(SortKey::Kind, Some(SortKey::Size));
        keys.costly = true;
        let sort = Sort {
            spec: SortSpec {
                key: SortKey::Kind,
                group: GroupBy::Key(SortKey::Size),
                ..SortSpec::default()
            },
            keys: Some(keys),
            folders: None,
        };
        let one_by_one: Vec<EntryId> = {
            let mut keyed: Vec<_> = listing
                .entries
                .values()
                .map(|slot| Listing::sort_key(&sort, slot))
                .collect();
            keyed.sort_unstable_by(|a, b| Listing::compare(sort.spec, a, b));
            keyed.iter().map(|key| key.id).collect()
        };
        // Sorted in a job, the keys asked of its pool's workers too.
        let scheduler = Scheduler::without_stand_ins(4);
        let (tx, rx) = crossbeam_channel::bounded(1);
        let asked = sort.clone();
        scheduler.spawn(Priority::Visible, "test", CancelToken::new(), move || {
            let order = listing.sorted(&asked);
            tx.send((listing, order)).unwrap();
        });
        let (listing, order) = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
        assert_eq!(*order, *one_by_one);
        assert_eq!(
            Arc::strong_count(&listing.entries),
            1,
            "let go of by every part"
        );
        assert_eq!(
            said(&listing.spans_shown(&sort)),
            said(&spans_whole(&listing, &sort))
        );
        // A sort cancelled asks no more of them.
        let cancel = CancelToken::new();
        cancel.cancel();
        let entries = Arc::clone(&listing.entries);
        assert!(keys_of(&sort, &entries, 0, |_| true, &cancel).is_empty());
    }

    /// An order that reads what its entries lack waits for all of it: the
    /// order before stays shown, the reading counts what was asked as each
    /// is answered (read, unreadable, gone), what came since is asked next,
    /// what is not shown is not; once all is read, the order is made whole
    /// on a worker (ADR-121, amended).
    #[test]
    fn an_order_that_reads_is_made_once_its_entries_are_read() {
        let bare = |ino: u64| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                format!("f{ino:02}"),
                EntryKind::File,
            )
        };
        let sized = |ino: u64| sized_entry(ino, &format!("f{ino:02}"), EntryKind::File, 50 - ino);
        let id = |ino: u64| bare(ino).id;
        let mut listing = Listing::default();
        let mut hidden = bare(99);
        hidden.name = ".hidden".into();
        listing.apply(ListingEvent::Added(
            (1..=10).map(bare).chain([hidden]).collect(),
        ));
        listing.apply(ListingEvent::Complete);
        let by_name = Sort::from(SortSpec::default());
        let before = listing.sorted(&by_name);
        let by_size = Sort::from(SortSpec {
            key: SortKey::Size,
            ..SortSpec::default()
        });
        let mut asked = listing.reading_wanted(by_size.spec);
        asked.sort();
        assert_eq!(asked, (1..=10).map(id).collect::<Vec<_>>());
        assert!(
            listing.reading_wanted(by_size.spec).is_empty(),
            "asked once"
        );
        assert!(listing.sort_job(&by_size).is_none(), "it waits");
        assert_eq!(*listing.order_shown(&by_size), *before);
        listing.apply(ListingEvent::Updated((1..=5).map(sized).collect()));
        listing.apply(ListingEvent::Removed(vec![id(6)]));
        listing.apply(ListingEvent::Unreadable(vec![id(7)]));
        assert_eq!(listing.reading(), Some((7, 10)));
        assert!(listing.sort_job(&by_size).is_none(), "it still waits");
        // What comes meanwhile is asked at the next look.
        listing.apply(ListingEvent::Added(vec![bare(11)]));
        assert_eq!(listing.reading_wanted(by_size.spec), vec![id(11)]);
        assert_eq!(listing.reading(), Some((7, 11)));
        listing.apply(ListingEvent::Updated([8, 9, 10, 11].map(sized).to_vec()));
        assert_eq!(listing.reading(), None);
        let job = listing.sort_job(&by_size).expect("made once read");
        job.run();
        assert!(listing.take_sorted());
        assert_eq!(
            *listing.order_shown(&by_size),
            *listing.compute_sorted(&by_size)
        );
        // An order that reads nothing forgets it.
        assert!(listing.reading_wanted(by_name.spec).is_empty());
        assert!(listing.reading.is_none());
    }

    /// What moves in an order while it waits for its reading stays where it
    /// was; once all is read, the order is made whole on a worker.
    #[test]
    fn what_moves_while_its_order_reads_stays_until_read() {
        let bare = |ino: u64| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                format!("f{ino}"),
                EntryKind::File,
            )
        };
        let sized = |ino: u64| sized_entry(ino, &format!("f{ino}"), EntryKind::File, ino * 3 % 7);
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added((1..=6).map(bare).collect()));
        listing.apply(ListingEvent::Complete);
        let by_size = Sort::from(SortSpec {
            key: SortKey::Size,
            ..SortSpec::default()
        });
        let first = listing.sorted(&by_size);
        assert_eq!(listing.reading_wanted(by_size.spec).len(), 6);
        listing.apply(ListingEvent::Updated((1..=3).map(sized).collect()));
        assert_eq!(*listing.sorted(&by_size), *first, "left where they were");
        assert!(listing.sort_job(&by_size).is_none());
        listing.apply(ListingEvent::Updated((4..=6).map(sized).collect()));
        let job = listing.sort_job(&by_size).expect("made once read");
        job.run();
        assert!(listing.take_sorted());
        assert_eq!(
            *listing.order_shown(&by_size),
            *listing.compute_sorted(&by_size)
        );
        assert!(listing.sort_job(&by_size).is_none(), "made");
    }

    /// Keys whose answers changed (a type's name read on a worker) leave
    /// the order made with them behind: shown until a worker makes the new
    /// one, as any order asked anew.
    #[test]
    fn keys_that_changed_make_the_order_again() {
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            sized_entry(1, "a", EntryKind::File, 1),
            sized_entry(2, "b", EntryKind::File, 2),
        ]));
        listing.apply(ListingEvent::Complete);
        let keys = test_keys(SortKey::Kind, None);
        let sort = Sort {
            spec: SortSpec {
                key: SortKey::Kind,
                ..SortSpec::default()
            },
            keys: Some(keys.clone()),
            folders: None,
        };
        listing.sorted(&sort);
        assert!(listing.sort_job(&sort).is_none(), "its order is made");
        keys.changed
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        let job = listing.sort_job(&sort).expect("made again");
        job.run();
        listing.take_sorted();
        assert!(listing.order_before(&sort).is_none());
    }

    /// An entry placed before what its order reads was read (a search's
    /// hit, stat-ed by the walk, its tags not read) goes among the others
    /// once read, though what was read is none: its tags none, its rating
    /// none, the lowest, in the order and in the groups.
    #[test]
    fn an_entry_read_as_having_none_moves_among_those_that_have_none() {
        use crate::entry::{Provenance, Value, keys};
        use crate::grouping::GroupBy;
        let read = |ino, name: &str, tags: &[&str]| {
            let mut e = sized_entry(ino, name, EntryKind::File, 1);
            if !tags.is_empty() {
                e.metadata.set(
                    keys::TAGS,
                    Value::List(tags.iter().map(|t| Value::Text(Arc::from(*t))).collect()),
                    Provenance::User,
                );
            }
            e.metadata.mark_filled();
            e
        };
        let unread = |ino, name: &str| sized_entry(ino, name, EntryKind::File, 1);
        for group in [GroupBy::None, GroupBy::SameAsSort] {
            let mut listing = Listing::default();
            listing.apply(ListingEvent::Added(vec![
                read(1, "a", &["x"]),
                read(2, "b", &[]),
                unread(3, "c"),
                unread(4, "d"),
            ]));
            listing.apply(ListingEvent::Complete);
            let spec = SortSpec {
                key: SortKey::Tags,
                group,
                ..SortSpec::default()
            };
            let sort = Sort {
                spec,
                keys: (group != GroupBy::None).then(|| tags_keys(SortKey::Tags)),
                folders: None,
            };
            let inos = |listing: &Listing| -> Vec<u64> {
                listing.sorted(&sort).iter().map(|id| id.file.ino).collect()
            };
            assert_eq!(inos(&listing), [2, 1, 3, 4], "what is not read last");
            // Its tags read: none.
            listing.apply(ListingEvent::Updated(vec![read(3, "c", &[])]));
            assert_eq!(inos(&listing), [2, 3, 1, 4], "{group:?}");
            assert_eq!(
                *listing.sorted(&sort),
                *listing.compute_sorted(&sort),
                "as a full sort puts it"
            );
            if group != GroupBy::None {
                assert_eq!(
                    said(&listing.spans_shown(&sort)),
                    said(&spans_whole(&listing, &sort))
                );
            }
        }
    }

    /// Keys that group by a file's tags as the query plugin does: none,
    /// then each set of tags.
    fn tags_keys(sort: SortKey) -> crate::grouping::Keys {
        use crate::grouping::Group;
        let none = Arc::new(Group::ranked(0, "No tags"));
        let mut k = crate::grouping::Keys::new(sort, Some(SortKey::Tags));
        k.group = Some(Arc::new(move |e: &crate::grouping::Of<'_>| {
            match tags_of(e) {
                Some(tags) => Arc::new(Group::new(1, &tags)),
                None => Arc::clone(&none),
            }
        }));
        k
    }

    /// One rule says where an extension starts, for a sort and a bulk
    /// rename alike: after the last dot, none for a folder, a name that
    /// only starts with a dot or one that ends with it.
    #[test]
    fn an_extension_starts_after_the_last_dot() {
        fn ext(name: &str, is_dir: bool) -> Option<&str> {
            extension_start(name.as_bytes(), is_dir).map(|at| &name[at..])
        }
        assert_eq!(ext("photo.jpg", false), Some("jpg"));
        assert_eq!(ext("archive.tar.gz", false), Some("gz"));
        assert_eq!(ext(".config.bak", false), Some("bak"));
        for none in [".bashrc", "notes", "notes.", "a.b.", ".", "..", "", "été"] {
            assert_eq!(ext(none, false), None, "{none}");
        }
        assert_eq!(ext("v1.2", true), None, "a folder has none");
        assert_eq!(ext("café.txt", false), Some("txt"));
    }

    /// An extension and a set of tags sort as words, case folded, none the
    /// lowest; a folder has no extension.
    #[test]
    fn extensions_and_tags_sort_as_words() {
        use crate::entry::{Provenance, Value, keys};
        let tagged = |ino, name: &str, tags: &[&str]| {
            let mut e = sized_entry(ino, name, EntryKind::File, 1);
            e.metadata.set(
                keys::TAGS,
                Value::List(tags.iter().map(|t| Value::Text(Arc::from(*t))).collect()),
                Provenance::User,
            );
            e.metadata.mark_filled();
            e
        };
        let mut listing = Listing::default();
        listing.apply(ListingEvent::Added(vec![
            tagged(1, "z.PNG", &["print"]),
            tagged(2, "y.doc", &["draft", "print"]),
            tagged(3, "x", &[]),
            tagged(4, "w.png", &["print", "draft"]),
            sized_entry(5, "v.d", EntryKind::Directory, 0),
        ]));
        listing.apply(ListingEvent::Complete);
        let order = |key| -> Vec<u64> {
            let spec = SortSpec {
                key,
                folders_first: false,
                ..SortSpec::default()
            };
            listing.sorted(spec).iter().map(|id| id.file.ino).collect()
        };
        assert_eq!(order(SortKey::Extension), [5, 3, 2, 4, 1]);
        // The folder's tags are not read: after the rest.
        assert_eq!(order(SortKey::Tags), [3, 4, 2, 1, 5]);
        assert_eq!(
            tags_of(
                listing
                    .get(EntryId {
                        file: crate::FileId::new(1, 4),
                        at: 0
                    })
                    .unwrap()
            )
            .as_deref(),
            Some("draft, print")
        );
    }

    /// A listing hydrated in batches once complete, as a sort by size asks
    /// for every entry's metadata, keeps the order a full sort gives: what
    /// a batch stat-ed moves from among the unknown to its place, what
    /// went leaves, whichever the direction, folders first or not.
    #[test]
    fn hydration_and_removals_are_placed_where_a_full_sort_puts_them() {
        use crate::entry::{Provenance, Value, keys};
        let bare = |ino: u64| {
            let kind = if ino.is_multiple_of(7) {
                EntryKind::Directory
            } else {
                EntryKind::File
            };
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                format!("n{}", ino % 13),
                kind,
            )
        };
        let stated = |ino: u64| {
            let mut e = bare(ino);
            e.metadata.set(
                keys::SIZE,
                Value::UInt(ino.wrapping_mul(2_654_435_761) % 9),
                Provenance::Filesystem,
            );
            e.metadata.set(
                keys::MODIFIED,
                Value::Time(std::time::UNIX_EPOCH + std::time::Duration::from_secs(ino % 5)),
                Provenance::Filesystem,
            );
            e
        };
        for key in [SortKey::Size, SortKey::Modified, SortKey::Name] {
            for (ascending, folders_first) in
                [(true, true), (false, true), (true, false), (false, false)]
            {
                let spec = SortSpec {
                    key,
                    ascending,
                    show_hidden: false,
                    folders_first,
                    ..SortSpec::default()
                };
                let mut listing = Listing::default();
                listing.apply(ListingEvent::Added((0..200).map(bare).collect()));
                listing.apply(ListingEvent::Complete);
                assert_eq!(*listing.sorted(spec), *listing.compute_sorted(spec));
                for (n, batch) in (0..200).collect::<Vec<u64>>().chunks(23).enumerate() {
                    listing.apply(ListingEvent::Updated(
                        batch.iter().map(|i| stated(*i)).collect(),
                    ));
                    if n % 3 == 1 {
                        listing.apply(ListingEvent::Removed(vec![
                            EntryId {
                                file: crate::FileId::new(1, batch[0]),
                                at: 0,
                            },
                            EntryId {
                                file: crate::FileId::new(1, 199 - batch[1]),
                                at: 0,
                            },
                        ]));
                    }
                    if n == 4 {
                        listing.apply(ListingEvent::Added(vec![stated(500), bare(501)]));
                    }
                    assert_eq!(
                        *listing.sorted(spec),
                        *listing.compute_sorted(spec),
                        "{spec:?} after batch {n}"
                    );
                }
                // One at a time, as a watcher's changes come: put in place
                // by a search each.
                for ino in [10, 11, 600, 12] {
                    if ino == 600 {
                        listing.apply(ListingEvent::Added(vec![stated(ino)]));
                    } else {
                        let mut e = stated(ino);
                        e.metadata
                            .set(keys::SIZE, Value::UInt(ino % 4), Provenance::Filesystem);
                        listing.apply(ListingEvent::Updated(vec![e]));
                    }
                    assert_eq!(*listing.sorted(spec), *listing.compute_sorted(spec));
                }
                listing.apply(ListingEvent::Removed(vec![EntryId {
                    file: crate::FileId::new(1, 11),
                    at: 0,
                }]));
                assert_eq!(*listing.sorted(spec), *listing.compute_sorted(spec));
            }
        }
    }

    /// A location that keeps sending never keeps the drain: it applies
    /// what was queued when called, and leaves the rest for the next call.
    #[test]
    fn a_drain_leaves_what_arrives_during_it_for_the_next() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let file = |ino: u64| {
            Entry::new(
                EntryId {
                    file: crate::FileId::new(1, ino),
                    at: 0,
                },
                ino.to_string(),
                EntryKind::File,
            )
        };
        for ino in 0..3 {
            tx.send(ListingEvent::Added(vec![file(ino)])).unwrap();
        }
        let mut listing = Listing::default();
        let long = std::time::Duration::from_secs(60);
        assert_eq!(listing.drain(&rx, long), 3);
        tx.send(ListingEvent::Added(vec![file(9)])).unwrap();
        tx.send(ListingEvent::Added(vec![file(10)])).unwrap();
        // No time at all: one event, the other waits.
        assert_eq!(listing.drain(&rx, std::time::Duration::ZERO), 1);
        assert_eq!(rx.len(), 1);
        assert_eq!(listing.drain(&rx, long), 1);
        assert_eq!(listing.len(), 5);
    }

    /// What a provider may send, in any order, read between any two of its
    /// events: the order kept is the one sorting it whole gives once the
    /// listing is complete, holds only what is listed before, and never
    /// panics. Empty Trash found an order
    /// kept past the entries it held (2026-10-10).
    #[test]
    fn the_kept_order_follows_any_events() {
        use crate::entry::{Provenance, Value, keys};
        use proptest::prelude::*;

        #[derive(Clone, Debug)]
        enum Event {
            Add(Vec<u64>),
            Grow(u64, u64),
            Remove(Vec<u64>),
            Rename(u64, u64),
            Complete,
            Sort(bool),
        }
        let id = |ino| EntryId {
            file: crate::FileId::new(1, ino),
            at: 0,
        };
        let entry = |ino: u64, size: u64| {
            let mut e = Entry::new(id(ino), format!("n{:02}", (ino * 7) % 23), EntryKind::File);
            e.metadata
                .set(keys::SIZE, Value::UInt(size), Provenance::Filesystem);
            e
        };
        let event = prop_oneof![
            3 => proptest::collection::vec(0..24u64, 0..12).prop_map(Event::Add),
            2 => (0..24u64, 0..5u64).prop_map(|(ino, size)| Event::Grow(ino, size)),
            2 => proptest::collection::vec(0..24u64, 0..12).prop_map(Event::Remove),
            1 => (0..24u64, 0..24u64).prop_map(|(old, new)| Event::Rename(old, new)),
            1 => Just(Event::Complete),
            3 => any::<bool>().prop_map(Event::Sort),
        ];
        proptest!(|(events in proptest::collection::vec(event, 1..60))| {
            let mut listing = Listing::default();
            for event in events {
                match event {
                    Event::Add(inos) => {
                        listing.apply(ListingEvent::Added(
                            inos.into_iter().map(|ino| entry(ino, 1)).collect(),
                        ));
                    }
                    Event::Grow(ino, size) => {
                        listing.apply(ListingEvent::Updated(vec![entry(ino, size)]));
                    }
                    Event::Remove(inos) => {
                        listing.apply(ListingEvent::Removed(inos.into_iter().map(id).collect()));
                    }
                    Event::Rename(old, new) => {
                        listing.apply(ListingEvent::Renamed(vec![(id(old), entry(new, 1))]));
                    }
                    Event::Complete => {
                        listing.apply(ListingEvent::Complete);
                    }
                    Event::Sort(by_size) => {
                        let spec = SortSpec {
                            key: if by_size { SortKey::Size } else { SortKey::Name },
                            ..SortSpec::default()
                        };
                        let shown = listing.sorted(spec);
                        if listing.complete {
                            prop_assert_eq!(&*shown, &*listing.compute_sorted(spec));
                        } else {
                            // While it streams, what arrived or moved is
                            // placed by quarters: the order lags, but holds
                            // only what is listed, once each.
                            let held: std::collections::HashSet<_> = shown.iter().collect();
                            prop_assert_eq!(held.len(), shown.len());
                            prop_assert!(shown.iter().all(|id| listing.entries.contains_key(id)));
                        }
                    }
                }
            }
        });
    }
}
