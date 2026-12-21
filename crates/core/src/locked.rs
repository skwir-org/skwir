//! Where a tab on an encrypted volume is kept (ADR-172, 4): an address
//! saying the volume alone, the place in it sealed with the volume's key.
//! Opened, it is the place (`ListingEvent::Redirect`, as a remote's
//! address is, ADR-077); locked, it says its volume and how to unlock it,
//! and is the place by itself once the volume is mounted.
//!
//! What Skwir records by itself of where the user went goes through here
//! ([`App::kept_as`]), or is not recorded ([`App::is_unrecorded`]). What
//! the user adds (a bookmark, a pinned place, a folder told to remember
//! its order) is theirs to name, and written as asked.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, Weak};

use crossbeam_channel::Receiver;
use parking_lot::Mutex;

use crate::App;
use crate::cancel::CancelToken;
use crate::entry::EntryId;
use crate::fs::reach::Reads;
use crate::location::{
    EventSink, ListingError, ListingEvent, Location, LocationProvider, OpenContext, OpenLocation,
};
use crate::scheduler::Priority;
use crate::sealed::{How, Keeping, Key};
use crate::words;
use crate::words::Words;

/// The scheme of these addresses.
pub const SCHEME: &str = "locked";

/// What names the sealed part among all a key seals.
const SLOT: &str = "places";

/// An address read: its volume, and what is sealed of the place.
#[derive(Debug, PartialEq, Eq)]
struct Address {
    /// The volume's id (`confidential::Volume::id`).
    id: String,
    /// Empty where no key was at hand: the volume's own folder.
    sealed: Vec<u8>,
    /// What the volume was called: its mount point's name.
    name: String,
}

/// What is sealed: the place, and where its volume was mounted, as it may
/// be mounted elsewhere the next time.
#[derive(serde::Serialize, serde::Deserialize)]
struct Place {
    point: crate::os_path::PathArg,
    location: Location,
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    let byte = |pair: &[u8; 2]| u8::try_from(digit(pair[0])? * 16 + digit(pair[1])?).ok();
    rest.is_empty()
        .then(|| pairs.iter().map(byte).collect())
        .flatten()
}

impl Address {
    fn read(location: &Location) -> Option<Self> {
        if &*location.scheme != SCHEME {
            return None;
        }
        let mut parts = location.rest.splitn(3, '/');
        Some(Address {
            id: String::from_utf8(unhex(parts.next()?)?).ok()?,
            sealed: unhex(parts.next()?)?,
            name: parts.next()?.to_owned(),
        })
    }

    fn location(&self) -> Location {
        let (id, sealed) = (hex(self.id.as_bytes()), hex(&self.sealed));
        Location::new(SCHEME, format!("{id}/{sealed}/{}", self.name))
    }

    /// The place sealed, its volume being mounted at `point` now.
    fn place(&self, key: &Key, point: &Path) -> Option<Location> {
        let name = key.name(SLOT, self.id.as_bytes());
        let place: Place = serde_json::from_slice(&key.open(&name, self.sealed.clone())?).ok()?;
        let was = place.point.into_inner();
        if was == point {
            return Some(place.location);
        }
        // Mounted elsewhere: a folder is found below it. What else names
        // the old place (a search's words) would look there.
        let path = place.location.path()?;
        let below = path.strip_prefix(&was).ok()?;
        Some(Location::from_path(point.join(below)))
    }
}

/// What this run knows of the places it keeps sealed.
#[derive(Default)]
pub(crate) struct Kept(Mutex<State>);

#[derive(Default)]
struct State {
    /// Where private volumes are or were mounted, each with its id: a tab
    /// left there once its volume is locked still names its folder.
    points: HashMap<PathBuf, String>,
    /// Each place's address, the same as long as this runs: sealed anew it
    /// would differ, and what did not change be written again. Each with
    /// the tag of the key that sealed it: another key now, it is sealed
    /// anew.
    sealed: HashMap<Location, (Location, String)>,
}

impl App {
    /// The private volume `location` is on or names, now or before it was
    /// locked: where it is mounted, and its id. From memory.
    fn private_volume(&self, location: &Location) -> Option<(PathBuf, String)> {
        let keeper = self.cache.keeper();
        let now = keeper.private_mounts();
        let mut kept = self.locked.0.lock();
        kept.points.extend(now);
        // One the user chose since to leave as any file's.
        kept.points
            .retain(|_, id| keeper.chosen(id) != Keeping::Open);
        let path = location.path();
        kept.points
            .iter()
            .filter(|(point, _)| match &path {
                Some(path) => path.starts_with(point),
                None => crate::permissions::holds_folder(&location.rest, point),
            })
            .max_by_key(|(point, _)| point.components().count())
            .map(|(point, id)| (point.clone(), id.clone()))
    }

    /// Whether nothing is to record `location` in the clear: it is on an
    /// encrypted volume, or names one. From memory.
    pub fn is_unrecorded(&self, location: &Location) -> bool {
        self.private_volume(location).is_some()
    }

    /// `location` as it may be written where anyone reading the user's
    /// files reads it: itself, or a sealed address for one on an encrypted
    /// volume. Where the volume's key is not at hand it is asked for, for
    /// the next time, and the address is the volume's alone. From memory.
    pub fn kept_as(&self, location: &Location) -> Location {
        let Some((point, id)) = self.private_volume(location) else {
            return location.clone();
        };
        let keeper = self.cache.keeper();
        let held = keeper.key_held(&id);
        if let Some((address, tag)) = self.locked.0.lock().sealed.get(location)
            && held.as_ref().is_none_or(|key| key.tag() == tag)
        {
            return address.clone();
        }
        let mut address = Address {
            name: point
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            sealed: Vec::new(),
            id,
        };
        let Some(key) = held else {
            if keeper.chosen(&address.id) != Keeping::Memory {
                let keeper = Arc::clone(keeper);
                self.scheduler.spawn_reading(
                    Reads::path(point.clone()),
                    Priority::Background,
                    "locked.key",
                    self.lifetime().child(),
                    move || {
                        // Gone meanwhile, the folder is another volume's.
                        if keeper.private_mounts().iter().any(|(at, _)| *at == point) {
                            keeper.of(&point, true);
                        }
                    },
                );
            }
            return address.location();
        };
        let place = Place {
            point: point.into(),
            location: location.clone(),
        };
        let name = key.name(SLOT, address.id.as_bytes());
        let sealed = serde_json::to_vec(&place)
            .ok()
            .and_then(|text| key.seal(&name, &text).ok());
        let Some(sealed) = sealed else {
            return address.location();
        };
        address.sealed = sealed;
        let address = address.location();
        let mut kept = self.locked.0.lock();
        if kept.sealed.len() >= PLACES {
            kept.sealed.clear();
        }
        let tag = key.tag().to_owned();
        kept.sealed.insert(location.clone(), (address.clone(), tag));
        address
    }

    /// The key `tag` is forgotten: so are the addresses it sealed, which
    /// nobody reads again.
    pub(crate) fn forget_sealed_by(&self, tag: &str) {
        self.locked.0.lock().sealed.retain(|_, (_, by)| by != tag);
    }

    /// `shown`, when it is the address of a place on the volume mounted at
    /// `location`: what a pane asked to show that volume shows instead, as
    /// it waited for it.
    pub(crate) fn waited_for(
        &self,
        shown: Option<Location>,
        location: &Location,
    ) -> Option<Location> {
        let (shown, point) = (shown?, location.path()?);
        let address = Address::read(&shown)?;
        let mounts = self.cache.keeper().confidential_mounts();
        mounts
            .iter()
            .any(|(at, id)| *at == point && *id == address.id)
            .then_some(shown)
    }
}

/// Places whose address is remembered: far more than tabs are open.
const PLACES: usize = 4096;

/// The provider of these addresses.
pub struct Provider {
    app: Weak<App>,
}

impl Provider {
    pub fn new(app: Weak<App>) -> Self {
        Provider { app }
    }
}

impl LocationProvider for Provider {
    fn scheme(&self) -> &str {
        SCHEME
    }

    fn open(&self, location: &Location, ctx: OpenContext) -> anyhow::Result<Arc<dyn OpenLocation>> {
        let address =
            Address::read(location).ok_or_else(|| anyhow::anyhow!("no such place: {location}"))?;
        let app = self
            .app
            .upgrade()
            .ok_or_else(|| anyhow::anyhow!("the app is gone"))?;
        let (sink, events) = ctx.channel();
        let open = Arc::new(Open {
            location: location.clone(),
            events,
            look: Arc::new(Look {
                address,
                app: self.app.clone(),
                sink,
                cancel: ctx.cancel.clone(),
            }),
            told: OnceLock::new(),
        });
        // Looked at again as its volume comes: it is the place by itself.
        let look = Arc::downgrade(&open.look);
        let told: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            if let Some(look) = look.upgrade() {
                look.start();
            }
        });
        app.cache.keeper().tell_of_mounts(&told);
        let _ = open.told.set(told);
        open.look.start();
        Ok(open)
    }

    fn title(&self, location: &Location) -> Option<Words> {
        let address = Address::read(location)?;
        Some(words!(
            locked_place_title = "A folder on { $volume }",
            volume = words::Named(Words::as_written(address.name)),
            note = "A tab's name while the encrypted drive its folder is on is locked: the folder's own name is not said. volume: the drive's name."
        ))
    }
}

/// An address being opened.
struct Open {
    location: Location,
    events: Receiver<ListingEvent>,
    look: Arc<Look>,
    told: OnceLock<Arc<dyn Fn() + Send + Sync>>,
}

struct Look {
    address: Address,
    app: Weak<App>,
    sink: EventSink,
    cancel: CancelToken,
}

impl Look {
    /// Look for the volume, on a worker, and for the key in its lane.
    fn start(self: &Arc<Self>) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let this = Arc::clone(self);
        app.scheduler.spawn(
            Priority::Visible,
            "locked.look",
            self.cancel.child(),
            move || this.find(),
        );
    }

    fn find(self: &Arc<Self>) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let mounts = app.cache.keeper().confidential_mounts();
        let point = mounts
            .iter()
            .find(|(_, id)| *id == self.address.id)
            .map(|(point, _)| point.clone());
        let Some(point) = point else {
            self.sink.send(ListingEvent::Error(self.is_locked(&app)));
            return;
        };
        let this = Arc::clone(self);
        app.scheduler.spawn_reading(
            Reads::path(point.clone()),
            Priority::Visible,
            "locked.open",
            self.cancel.child(),
            move || {
                let Some(app) = this.app.upgrade() else {
                    return;
                };
                let place = match app.cache.keeper().of(&point, false) {
                    How::Sealed(key) => this.address.place(&key, &point),
                    _ => None,
                };
                // Its key gone or another: the volume, which is something.
                let place = place.unwrap_or_else(|| Location::from_path(&point));
                this.sink.send(ListingEvent::Redirect(place));
            },
        );
    }

    /// What is said while it is not there, with the sidebar's own way to
    /// unlock it, where it is plugged in.
    fn is_locked(&self, app: &App) -> ListingError {
        let name = || words::Named(Words::as_written(self.address.name.clone()));
        let error = ListingError::left(words!(
            locked_place_locked = "{ $volume } is locked or not connected",
            volume = name(),
            note = "Shown in place of a folder's files when a tab of before was on an encrypted drive not unlocked yet. volume: the drive's name."
        ));
        let plain = |text: &str| text.replace('-', "").to_lowercase();
        let unlock = app.registry.places.all().iter().find_map(|place| {
            let uuid = place.key.as_deref()?.strip_prefix("volume:")?;
            let uuid = uuid.split('/').next()?;
            (plain(uuid) == plain(&self.address.id))
                .then(|| place.activate.clone())
                .flatten()
        });
        match unlock {
            Some(command) => error.with_way_out(
                words!(
                    locked_place_unlock = "Unlock { $volume }",
                    volume = name(),
                    note = "The button under \"… is locked or not connected\": unlock the drive and show the folder. volume: the drive's name."
                ),
                command,
            ),
            None => error,
        }
    }
}

impl OpenLocation for Open {
    fn location(&self) -> &Location {
        &self.location
    }
    fn events(&self) -> &Receiver<ListingEvent> {
        &self.events
    }
    fn hydrate(&self, _: &[EntryId], _: Priority) {}
    fn path_of(&self, _: EntryId) -> Option<PathBuf> {
        None
    }
    fn refresh(&self) {
        self.look.start();
    }
    fn close(&self) {
        self.look.cancel.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::AppConfig;
    use crate::location::Failure;
    use crate::tabs::SavedWindows;
    use std::time::{Duration, Instant};

    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    struct Drive {
        _tmp: tempfile::TempDir,
        at: PathBuf,
        diary: PathBuf,
        app: Arc<App>,
    }

    /// A drive standing in for an encrypted one, its key read.
    fn drive() -> Drive {
        let tmp = tempfile::tempdir().unwrap();
        let at = std::fs::canonicalize(tmp.path())
            .unwrap()
            .join("it's a drive");
        let diary = at.join("the diary");
        std::fs::create_dir_all(&diary).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        (app.cache.keeper()).stand_in_at([(at.clone(), "0011-22".to_owned())]);
        Drive {
            _tmp: tmp,
            at,
            diary,
            app,
        }
    }

    /// A key held, as reading one thumbnail leaves it.
    fn with_key(d: &Drive) {
        let key = d.app.cache.keeper().of(&d.at, true);
        assert!(matches!(key, How::Sealed(_)), "written on the drive");
    }

    #[test]
    fn an_address_is_read_back() {
        let address = Address {
            id: "fuse.gocryptfs:/a/b c.enc".into(),
            sealed: vec![0, 15, 255],
            name: "a/b".into(),
        };
        assert_eq!(Address::read(&address.location()), Some(address));
        for text in ["", "zz//a", "6/00/a", "é/00/a", "00"] {
            assert_eq!(Address::read(&Location::new(SCHEME, text)), None, "{text}");
        }
    }

    /// What is written of a folder there says the volume alone, the same
    /// each time, and is the folder again, wherever it is mounted then.
    #[test]
    fn a_folder_there_is_kept_sealed() {
        let d = drive();
        let place = Location::from_path(&d.diary);
        with_key(&d);
        let kept = d.app.kept_as(&place);
        assert_eq!(&*kept.scheme, SCHEME);
        assert!(!kept.rest.contains("diary"), "{kept}");
        assert_eq!(d.app.kept_as(&place), kept, "what did not change stays");
        let key = d.app.cache.keeper().key_held("0011-22").unwrap();
        let address = Address::read(&kept).unwrap();
        assert_eq!(address.place(&key, &d.at), Some(place));
        assert_eq!(
            address.place(&key, Path::new("/elsewhere")),
            Some(Location::from_path(
                Path::new("/elsewhere").join("the diary")
            ))
        );
        // A search there too; a folder elsewhere, as it is.
        let search = Location::new("query", format!("in:\"{}\" a", d.diary.display()));
        assert_eq!(&*d.app.kept_as(&search).scheme, SCHEME);
        let beside = Location::from_path(d.at.with_file_name("it's a drive too"));
        assert_eq!(d.app.kept_as(&beside), beside);
        // Locked: the tab left there names it still, and is kept as it was.
        d.app.cache.keeper().stand_in_at([]);
        d.app.cache.keeper().mounts_changed();
        assert_eq!(d.app.kept_as(&Location::from_path(&d.diary)), kept);
        let other = d.app.kept_as(&Location::from_path(d.at.join("other")));
        assert!(!other.rest.contains("other"), "no key any more: {other}");
        assert!(d.app.is_unrecorded(&Location::from_path(&d.diary)));
    }

    #[test]
    fn a_volume_left_unprotected_is_recorded_as_any_folder() {
        let d = drive();
        d.app.cache.keeper().choose_by(|_| Keeping::Open);
        let place = Location::from_path(&d.diary);
        assert_eq!(d.app.kept_as(&place), place);
        assert!(!d.app.is_unrecorded(&place));
    }

    /// The windows left open are written with no name of the volume's, and
    /// come back as it is unlocked: a pane says the volume meanwhile.
    #[test]
    fn a_tab_there_comes_back_with_its_volume() {
        let d = drive();
        with_key(&d);
        let pane = d.app.workspace.read().active().id;
        d.app
            .navigate(pane, &Location::from_path(&d.diary))
            .unwrap();
        let saved = d.app.saved_windows();
        let written = toml::to_string(&saved).unwrap();
        assert!(!written.contains("diary"), "{written}");
        let back: SavedWindows = toml::from_str(&written).unwrap();
        let address = back.windows[0].tabs[0].panes[0].clone();

        d.app.cache.keeper().stand_in_at([]);
        d.app.navigate(pane, &address).unwrap();
        let failure = |app: &App| {
            app.pump();
            app.workspace.read().pane(pane).unwrap().listing.failure()
        };
        until("it says it is locked", || {
            failure(&d.app) == Some(Failure::Left)
        });
        assert!(
            d.app
                .location_title(&address)
                .english()
                .contains("it's a drive")
        );

        // Unlocked, by whoever did it.
        (d.app.cache.keeper()).stand_in_at([(d.at.clone(), "0011-22".to_owned())]);
        d.app.cache.keeper().mounts_changed();
        until("the folder is shown", || {
            d.app.pump();
            d.app.pane_location(pane) == Some(Location::from_path(&d.diary))
        });
    }

    /// What unlocked it opens the volume: the pane waiting shows its place.
    #[test]
    fn a_pane_that_waited_shows_its_place_rather_than_the_volume() {
        let d = drive();
        with_key(&d);
        let kept = d.app.kept_as(&Location::from_path(&d.diary));
        let root = Location::from_path(&d.at);
        assert_eq!(
            d.app.waited_for(Some(kept.clone()), &root),
            Some(kept.clone())
        );
        assert_eq!(d.app.waited_for(Some(root.clone()), &root), None);
        let elsewhere = Location::from_path(&d.diary);
        assert_eq!(d.app.waited_for(Some(kept), &elsewhere), None);
    }
}
