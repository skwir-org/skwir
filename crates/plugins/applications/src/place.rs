//! The Applications place (`applications:`): the applications installed,
//! each with its icon and its name, read when the place is shown and again
//! as their folders change, for as long as it is shown.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

use parking_lot::Mutex;
use skwir_core::cancel::CancelToken;
use skwir_core::command::Invocation;
use skwir_core::entry::{Entry, EntryId, EntryKind, Provenance, Value, keys};
use skwir_core::fs::Settled;
use skwir_core::location::{
    EmptyState, EventSink, ListingError, ListingEvent, Location, LocationProvider, OpenContext,
    OpenLocation, Verb, Verbs,
};
use skwir_core::scheduler::Priority;
use skwir_core::words;
use skwir_core::words::Words;

use crate::catalog::{self, Applications, Installed};
#[cfg(target_os = "linux")]
use crate::record::{Home, Whose};

pub const SCHEME: &str = "applications";

/// How long the folders are let settle before they are read again.
const SETTLE: Duration = Duration::from_millis(400);

pub fn location() -> Location {
    Location::parse("applications:")
}

pub fn title() -> Words {
    words!(
        applications_title = "Applications",
        noun,
        note = "The place that lists the applications installed on this computer, in the sidebar and as its title."
    )
}

/// What Delete does on an application, and its menu item.
pub fn uninstall_words() -> Words {
    words!(
        applications_uninstall_verb = "Uninstall…",
        note = "A menu item, and what Delete does, on an application: the plan to uninstall it is shown first."
    )
}

/// What a listing shown last read, for the commands and the menus, which
/// answer from memory. Let go of with the listing.
#[derive(Default)]
pub struct Shown(Mutex<Weak<Applications>>);

impl Shown {
    pub fn get(&self) -> Option<Arc<Applications>> {
        self.0.lock().upgrade()
    }

    /// What is shown, else what is read now: a worker's.
    pub fn or_read(&self) -> Arc<Applications> {
        self.get().unwrap_or_else(|| Arc::new(Applications::read()))
    }
}

pub struct Provider {
    pub shown: Arc<Shown>,
}

impl LocationProvider for Provider {
    fn scheme(&self) -> &str {
        SCHEME
    }

    fn open(&self, location: &Location, ctx: OpenContext) -> anyhow::Result<Arc<dyn OpenLocation>> {
        Ok(Open::start(location.clone(), &ctx, &self.shown))
    }

    fn title(&self, _location: &Location) -> Option<Words> {
        Some(title())
    }

    fn icon(&self, _location: &Location) -> Option<&'static str> {
        Some("applications")
    }

    /// Applications are known by their icons.
    fn view(&self, _location: &Location) -> Option<&'static str> {
        Some("grid")
    }

    fn gives_files(&self, _location: &Location) -> bool {
        false
    }

    fn empty_state(&self, _location: &Location) -> Option<EmptyState> {
        Some(EmptyState::new(
            words!(applications_empty = "No applications"),
            if cfg!(target_os = "linux") {
                words!(
                    applications_empty_detail = "Drop an application's file here to install it. You see what it does before anything is changed.",
                    note = "Under \"No applications\", in the Applications place where none is installed."
                )
            } else {
                words!(
                    applications_empty_detail_lists =
                        "The applications you install are listed here",
                    note = "Under \"No applications\", in the Applications place where none is installed, on a Mac and on Windows, where Skwir installs none."
                )
            },
        ))
    }

    /// Opening starts one, Delete uninstalls it, a file dropped or pasted
    /// is installed.
    fn verbs(&self, _location: &Location) -> Verbs {
        Verbs {
            drop: Some(Invocation::new("applications.install")),
            open: Some(Invocation::new("applications.open")),
            remove: Some(Verb::new(
                uninstall_words(),
                Invocation::new("applications.uninstall"),
            )),
            ..Verbs::default()
        }
    }
}

struct Open {
    location: Location,
    events: crossbeam_channel::Receiver<ListingEvent>,
    cancel: CancelToken,
    again: crossbeam_channel::Sender<()>,
    listed: Arc<Mutex<Arc<Applications>>>,
}

impl Open {
    fn start(location: Location, ctx: &OpenContext, shown: &Arc<Shown>) -> Arc<Self> {
        let (sink, events) = ctx.channel();
        let cancel = ctx.cancel.child();
        // One asked while one waits is that one.
        let (again, asked) = crossbeam_channel::bounded(1);
        let listed: Arc<Mutex<Arc<Applications>>> = Arc::default();
        let open = Arc::new(Open {
            location,
            events,
            cancel: cancel.clone(),
            again: again.clone(),
            listed: Arc::clone(&listed),
        });
        let shown = Arc::clone(shown);
        let failed = sink.clone();
        let started = std::thread::Builder::new()
            .name("skwir-applications".into())
            .spawn(move || listing(&sink, &listed, &shown, &cancel, &again, &asked));
        if let Err(error) = started {
            failed.send(ListingEvent::Error(ListingError::new(Words::of_error(
                error.into(),
            ))));
        }
        open
    }
}

impl OpenLocation for Open {
    fn location(&self) -> &Location {
        &self.location
    }

    fn events(&self) -> &crossbeam_channel::Receiver<ListingEvent> {
        &self.events
    }

    fn hydrate(&self, _ids: &[EntryId], _priority: Priority) {}

    /// Where the system draws an application's icon from its file, that
    /// file; a desktop entry is no file to act on in its place.
    fn path_of(&self, id: EntryId) -> Option<PathBuf> {
        if cfg!(target_os = "linux") {
            return None;
        }
        let listed = Arc::clone(&self.listed.lock());
        listed.get(id).map(|app| app.file().to_owned())
    }

    fn refresh(&self) {
        let _ = self.again.try_send(());
    }

    fn close(&self) {
        self.cancel.cancel();
        let _ = self.again.try_send(());
    }
}

/// Let go of, it follows nothing more.
impl Drop for Open {
    fn drop(&mut self) {
        self.close();
    }
}

/// Read the applications, then again each time their folders change or it
/// is `asked`, until `cancel`.
fn listing(
    sink: &EventSink,
    listed: &Mutex<Arc<Applications>>,
    shown: &Shown,
    cancel: &CancelToken,
    again: &crossbeam_channel::Sender<()>,
    asked: &crossbeam_channel::Receiver<()>,
) {
    let told = (again.clone(), cancel.clone());
    let mut watched = Settled::start(
        "skwir-applications-watch",
        SETTLE,
        |_| true,
        move || {
            let _ = told.0.try_send(());
            !told.1.is_cancelled()
        },
    );
    let mut followed = HashSet::new();
    let mut first = true;
    while !cancel.is_cancelled() {
        // Followed before they are read: what changes meanwhile is told.
        if let Some(watched) = &mut watched {
            follow(watched, &mut followed);
        }
        let now = Arc::new(Applications::read());
        if cancel.is_cancelled() {
            return;
        }
        let before = std::mem::replace(&mut *listed.lock(), Arc::clone(&now));
        *shown.0.lock() = Arc::downgrade(&now);
        tell(sink, &before, &now);
        if std::mem::take(&mut first) {
            sink.send(ListingEvent::Complete);
        }
        drop((before, now));
        skwir_core::scheduler::release_now();
        if asked.recv().is_err() {
            return;
        }
    }
}

/// Follow the folders applications are in, those in them (a vendor's), and
/// the records': one that is new since is followed too, one gone let go.
fn follow(watched: &mut Settled, followed: &mut HashSet<PathBuf>) {
    fn below(folder: &Path, deep: usize, out: &mut HashSet<PathBuf>) {
        if !out.insert(folder.to_owned()) || deep == 0 {
            return;
        }
        let Ok(read) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in read.flatten() {
            let bundle = entry.path().extension().is_some_and(|ext| ext == "app");
            if !bundle && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                below(&entry.path(), deep - 1, out);
            }
        }
    }
    let mut wanted = HashSet::new();
    for folder in catalog::folders() {
        if folder.is_dir() {
            below(&folder, 4, &mut wanted);
        } else if let Some(above) = folder.parent().filter(|above| above.is_dir()) {
            // Not there yet: told when it is made.
            wanted.insert(above.to_owned());
        }
    }
    #[cfg(target_os = "linux")]
    for whose in [Whose::Own, Whose::Desktop] {
        wanted.extend(
            Home::of(whose)
                .map(|home| home.root)
                .filter(|root| root.is_dir()),
        );
    }
    let gone: Vec<PathBuf> = followed.difference(&wanted).cloned().collect();
    for folder in gone {
        watched.unwatch(&folder);
        followed.remove(&folder);
    }
    for folder in wanted {
        if !followed.contains(&folder) && watched.watch(&folder) {
            followed.insert(folder);
        }
    }
}

/// Tell what changed from `before` to `now`.
fn tell(sink: &EventSink, before: &Applications, now: &Applications) {
    let was: HashMap<EntryId, &Installed> = before.all.iter().map(|app| (app.id, app)).collect();
    let is: HashSet<EntryId> = now.all.iter().map(|app| app.id).collect();
    let gone: Vec<EntryId> = was.keys().filter(|id| !is.contains(id)).copied().collect();
    let changed: Vec<Entry> = now
        .all
        .iter()
        .filter(|app| was.get(&app.id).is_none_or(|was| !was.looks_like(app)))
        .map(entry_of)
        .collect();
    if !gone.is_empty() {
        sink.send(ListingEvent::Removed(gone));
    }
    if !changed.is_empty() {
        sink.send(ListingEvent::Added(changed));
    }
}

/// An application's entry: its name, its icon, what it is.
fn entry_of(app: &Installed) -> Entry {
    let mut entry = Entry::new(app.id, app.app.name.clone(), EntryKind::File);
    let by = || Provenance::Plugin {
        name: crate::ID.into(),
    };
    let kind = words!(
        applications_kind = "Application",
        note = "What an application is, in the Type column of the Applications place."
    );
    // What it is, in its own words, where it says ("Image Viewer").
    let kind = app
        .app
        .generic_name
        .clone()
        .filter(|said| !said.trim().is_empty())
        .unwrap_or_else(|| kind.say_plain());
    entry
        .metadata
        .set(keys::PLACE_KIND, Value::Text(kind.into()), by());
    if let Some(icon) = &app.icon {
        entry
            .metadata
            .set(keys::ICON, Value::Text(icon.as_str().into()), by());
    }
    if let Some(modified) = app.modified {
        entry
            .metadata
            .set(keys::MODIFIED, Value::Time(modified), by());
    }
    entry
}
