//! Keep playing: an audio preview pinned so that it outlives the selection.
//!
//! A preview dies with the selection, and its media session with it. Pinned,
//! the session belongs to the window instead: browsing goes on, the music
//! (or the film) too, and the pin is drawn in one place, always one
//! (`PinPlace`): the preview when it shows the pin's file, there being
//! never a second player for one file; else the dock at the panel's foot
//! (`dock.rs`: cover or picture, visualizer, transport), under the preview
//! or under Properties alone; with the panel closed, a strip of the
//! controls in the last pane's footer. Never two play at once. What shows
//! the track (`Shell::player_reveal`) turns Preview on, the one place it is
//! seen as it plays.
//!
//! Whichever plays, pinned or previewed, is published as core's
//! `playing::NowPlaying`, and what others ask of it (`PlayerRequest`: the
//! desktop's media keys through a plugin, a script, an agent) is taken here
//! when the shell wakes. Nothing calls into the UI from another thread.
use crate::sides::Sides;
use crate::sizes::sized;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use gpui::{AnyElement, Context, RenderImage, Window, div, prelude::*};
use skwir_core::media::{Control, MediaSession, Playback};
use skwir_core::playing::{NowPlaying, PlayerRequest};
use skwir_core::preview::PreviewRequest;
use skwir_core::words;
use skwir_core::words::Words;
use skwir_core::{
    CancelToken,
    op::{EntryRef, PlanId},
    scheduler::Priority,
};

use crate::shell::Shell;
use crate::theme::Theme;
use crate::toolbar::Button;

/// What follows a track that plays to its end (`media.continue`,
/// set with `ui.media_continue`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Continue {
    /// Nothing: the player stops.
    #[default]
    Stop,
    /// The next file of the same kind in the pane's order, or of the playlist.
    Next,
    /// One of them at random. The pin draws an order once and walks it, so
    /// Previous goes back the way Next came.
    Shuffle,
}

impl Continue {
    pub const ALL: [Self; 3] = [Self::Stop, Self::Next, Self::Shuffle];

    /// The setting's value.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Stop => "off",
            Self::Next => "next",
            Self::Shuffle => "shuffle",
        }
    }

    pub fn label(self) -> Words {
        match self {
            Self::Stop => words!(
                player_continue_stop = "Stop",
                note = "What the player does when a track ends: it stops."
            ),
            Self::Next => words!(
                player_continue_next = "Play next",
                note =
                    "What the player does when a track ends: it plays the next file of the folder."
            ),
            Self::Shuffle => words!(
                player_continue_shuffle = "Shuffle",
                note = "What the player does when a track ends: it plays another file of the folder, chosen at random."
            ),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Shuffle => "shuffle",
            Self::Stop | Self::Next => "play-next",
        }
    }

    pub fn parse(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|mode| mode.key() == key)
            .unwrap_or_default()
    }

    /// The one after, for a command given no mode: Stop, Next, Shuffle.
    pub fn next(self) -> Self {
        match self {
            Self::Stop => Self::Next,
            Self::Next => Self::Shuffle,
            Self::Shuffle => Self::Stop,
        }
    }
}

/// The player's preferences (`Shell::prefs`), declared by the audio and
/// video plugin and read with the others when the settings change.
#[derive(Clone, Copy, Debug)]
pub struct PlayerPrefs {
    /// `media.keep_playing`: a track that starts to play is pinned.
    pub keep_playing: bool,
    /// `media.autoplay`: audio and video play once selected.
    pub autoplay: bool,
    /// `media.continue`: what follows a track that ends.
    pub continue_with: Continue,
}

impl Default for PlayerPrefs {
    fn default() -> Self {
        Self {
            keep_playing: crate::settings::KEEP_PLAYING_DEFAULT,
            autoplay: crate::settings::AUTOPLAY_DEFAULT,
            continue_with: Continue::Stop,
        }
    }
}

/// A number below `bound`, which must not be 0. `RandomState` draws fresh
/// keys for every instance, so a hash of nothing under them is random
/// enough to shuffle a folder without a dependency for it.
pub(crate) fn random_below(bound: usize) -> usize {
    use std::hash::BuildHasher;
    let draw = std::hash::RandomState::new().hash_one(());
    usize::try_from(draw % bound as u64).unwrap_or(0)
}

/// The indices `0..len` in a random order that starts with `first`.
fn shuffled(len: usize, first: usize) -> Vec<usize> {
    let mut rest: Vec<usize> = (0..len).filter(|index| *index != first).collect();
    for end in (1..rest.len()).rev() {
        rest.swap(end, random_below(end + 1));
    }
    (first < len)
        .then_some(first)
        .into_iter()
        .chain(rest)
        .collect()
}

/// The track `delta` steps from `index` in a queue of `len`: along `order`
/// while shuffling (when it is drawn over the whole queue), otherwise along
/// the queue.
fn step(len: usize, order: &[usize], index: usize, delta: i64, mode: Continue) -> Option<usize> {
    let delta = delta.signum() as isize;
    if mode == Continue::Shuffle && order.len() == len {
        let at = order.iter().position(|track| *track == index)?;
        return at
            .checked_add_signed(delta)
            .and_then(|at| order.get(at).copied());
    }
    index.checked_add_signed(delta).filter(|index| *index < len)
}

/// Where, under the cache and this process's id, the covers of what plays
/// are written for others to show (the desktop's media widget).
pub const COVERS: &str = "player-covers";

pub struct Pinned {
    pub session: Arc<dyn MediaSession>,
    /// The track the session was last asked to go on with, whether or not
    /// it could: it is asked again only when the queue changes, not on
    /// every wake after a refusal.
    queued: Option<usize>,
    /// Ends the worker when the pin goes.
    lifetime: CancelToken,
    pub state: Playback,
    pub path: PathBuf,
    /// The tracks Next and Previous walk: the folder's, or the playlist's.
    /// Shared with what follows them through plans (`Watched`).
    pub queue: Arc<[PathBuf]>,
    pub index: usize,
    /// The order a shuffle walks `queue` in, as indices; empty unless
    /// shuffling (`Continue::Shuffle`).
    order: Vec<usize>,
    /// A film rather than music: the dock shows its frames, not a cover.
    pub video: bool,
    /// The cover of the track, for the dock: the panel's picture when
    /// pinned, then whatever the cover worker finds for each track.
    pub cover: Option<Arc<RenderImage>>,
    /// The film's last frame, with its size.
    pub frame: Option<(Arc<RenderImage>, u32, u32)>,
    /// The frames it replaced, until their buffers go back to the session.
    recycled: crate::media::Recycled,
    /// Where the seek bar's knob is being dragged to, in seconds.
    pub scrub: Option<f64>,
    /// The track's file icon, in the place of a cover it has none of: the
    /// icon of the track it was looked up for, so it follows the track.
    pub icon: Option<(PathBuf, Option<crate::icons::Pic>)>,
    /// A plan took the track's file (ADR-136), and its session ended:
    /// where it stood, until the plan's end says where the file went.
    taken: Option<Taken>,
    /// The session ended under it, a plan having taken its file: a track
    /// that then fails to open leaves no pin of a dead session.
    ended: bool,
    /// The volumes about to be let go of (`App::letting_go_now`): their
    /// tracks stay in the queue but are stepped over meanwhile, so nothing
    /// is opened there; there again once the volume stays (ADR-149).
    held_back: Vec<PathBuf>,
}

/// Where the track a plan took stood, to take it up again there once the
/// plan has left it, or moved it (on Windows, what moves an open file
/// closes it first).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Taken {
    plan: PlanId,
    at: f64,
    playing: bool,
}

impl Taken {
    /// Taken by `plan` where `state` stood.
    fn of(plan: PlanId, state: &Playback) -> Self {
        Taken {
            plan,
            at: state.position,
            playing: state.playing(),
        }
    }
}

/// What a pin whose session `plan` took does, by what that plan's end did
/// to it where the end was followed first (`PlayerState::finished`): the
/// session's word and the plan's end arrive in either order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterTaken {
    /// Its end not followed yet: it waits where it stood.
    Waits,
    /// Its end left the track, or moved it: taken up again there now.
    TakenUp,
    /// Its end took the track away: the pin went on past it already, and
    /// the session that ended is the one it left.
    WentOn,
}

fn after_taken(finished: &VecDeque<Finished>, plan: PlanId) -> AfterTaken {
    match finished.iter().find(|finished| finished.plan == plan) {
        None => AfterTaken::Waits,
        Some(Finished {
            pin: Some(Fate::Next(_) | Fate::Gone),
            ..
        }) => AfterTaken::WentOn,
        Some(_) => AfterTaken::TakenUp,
    }
}

/// A plan that ended, as the window followed it: what it did to the pin
/// (`None`: there was none) and to the file the panel's own player plays.
#[derive(Clone, Debug, PartialEq)]
struct Finished {
    plan: PlanId,
    pin: Option<Fate>,
    panel: PanelWent,
}

/// What a plan did to the file the panel's own player plays.
#[derive(Clone, Debug, PartialEq)]
enum PanelWent {
    /// Left where it was, or none played.
    Left,
    Gone,
    Moved(PathBuf),
}

/// The panel's own player (not the pin's) whose session a plan ended,
/// taking its file (ADR-136): where it stood, taken up there once the plan
/// has ended, as the pin is. Left where it was, the panel asks for its
/// preview again; moved (on Windows), the panel follows it to its new
/// name; either way the player opened next for that file starts where it
/// stood (`Shell::panel_resume`). Gone, the panel shows what follows.
#[derive(Clone, Debug)]
struct PanelTaken {
    taken: Taken,
    /// Where it was, then where the plan moved it.
    path: PathBuf,
    file: skwir_core::FileId,
    /// The plan's end was followed: the next player for the file takes
    /// it up.
    ended: bool,
}

/// What `entry`, the name the pin's file was listed as, was last renamed
/// to among `renames` (each entry before and after): the name, never
/// another name of its file (a hard link renamed beside it), which a
/// reference follows only where it knew the file had one name.
fn renamed_to(
    entry: skwir_core::EntryId,
    renames: impl Iterator<Item = (skwir_core::EntryId, skwir_core::EntryId)>,
) -> Option<skwir_core::EntryId> {
    renames
        .filter(|(before, _)| *before == entry)
        .map(|(_, after)| after)
        .last()
}

/// What became of the track played, through a plan or another program's
/// change (`Pinned::follow`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    /// Where it was.
    Same,
    /// Moved or renamed: the pin's path is where it went.
    Moved,
    /// Taken away, and the track at this index of the queue follows it, as
    /// it would have had it played to its end.
    Next(usize),
    /// Taken away, and nothing follows it.
    Gone,
}

impl Drop for Pinned {
    fn drop(&mut self) {
        self.lifetime.cancel();
    }
}

impl Pinned {
    /// Show `cover`, the one it replaces given back (`PlayerState::retired`).
    fn set_cover(&mut self, cover: Option<Arc<RenderImage>>, retired: &mut Vec<Arc<RenderImage>>) {
        retired.extend(std::mem::replace(&mut self.cover, cover));
    }

    /// Show `frame`, the one it replaces given back: its texture, and its
    /// buffer to the session once nothing draws it.
    fn set_frame(
        &mut self,
        frame: Option<(Arc<RenderImage>, u32, u32)>,
        retired: &mut Vec<Arc<RenderImage>>,
    ) {
        if let Some((image, ..)) = std::mem::replace(&mut self.frame, frame) {
            self.recycled.keep(Arc::clone(&image));
            retired.push(image);
        }
    }

    /// The track `delta` steps away in the order played: the shuffle's
    /// while shuffling, otherwise the queue's own; the tracks of a volume
    /// about to be let go of stepped over (`held_back`). One walk.
    pub fn step_target(&self, delta: i64, mode: Continue) -> Option<usize> {
        if delta == 0 || self.held_back.is_empty() {
            return step(self.queue.len(), &self.order, self.index, delta, mode);
        }
        let free = |track: &usize| !self.is_held_back(&self.queue[*track]);
        if mode == Continue::Shuffle && self.order.len() == self.queue.len() {
            let at = self.order.iter().position(|track| *track == self.index)?;
            return if delta > 0 {
                self.order[at + 1..].iter().copied().find(free)
            } else {
                self.order[..at].iter().rev().copied().find(free)
            };
        }
        if delta > 0 {
            (self.index + 1..self.queue.len()).find(free)
        } else {
            (0..self.index).rev().find(free)
        }
    }

    /// Whether `track` is on a volume about to be let go of (`held_back`).
    fn is_held_back(&self, track: &Path) -> bool {
        self.held_back.iter().any(|point| track.starts_with(point))
    }

    pub fn can_step(&self, delta: i64, mode: Continue) -> bool {
        self.step_target(delta, mode).is_some()
    }

    /// The track to go on with when this one ends.
    fn upcoming(&self, mode: Continue) -> Option<usize> {
        self.step_target(1, mode).filter(|_| mode != Continue::Stop)
    }

    /// Draw a shuffle that starts with the track playing, or forget it.
    fn reorder(&mut self, mode: Continue) {
        self.order = if mode == Continue::Shuffle {
            shuffled(self.queue.len(), self.index)
        } else {
            Vec::new()
        };
    }

    /// A shuffle drawn while shuffling and only then, over the queue as it is.
    fn keep_order(&mut self, mode: Continue) {
        let shuffling = mode == Continue::Shuffle;
        if shuffling == self.order.is_empty() || (shuffling && self.order.len() != self.queue.len())
        {
            self.reorder(mode);
        }
    }

    /// The session went on to `path` by itself.
    fn advance(&mut self, path: &std::path::Path) {
        if let Some(index) = self.queue.iter().position(|track| track == path) {
            self.index = index;
            self.path = self.queue[index].clone();
            self.queued = None;
        }
    }

    /// Follow where `went` says its tracks went (each path moved, or taken
    /// away: `None`): the queue goes with them and without those taken
    /// away, a shuffle keeping its order of those left, and the track to go
    /// on with is told again, by where it is now. The track played, taken
    /// away, ends as if it had played to its end: what `mode` says follows
    /// it is the next of those left.
    fn follow(&mut self, went: &HashMap<PathBuf, Option<PathBuf>>, mode: Continue) -> Fate {
        let gone = |path: &Path| matches!(went.get(path), Some(None));
        let playing_gone = gone(&self.path);
        // The first of those left after it in the order played: the
        // shuffle's, walked from where the track stands in it (found once),
        // else the queue's.
        let next = if !playing_gone || mode == Continue::Stop {
            None
        } else if mode == Continue::Shuffle && self.order.len() == self.queue.len() {
            let at = self.order.iter().position(|track| *track == self.index);
            at.and_then(|at| {
                self.order[at + 1..]
                    .iter()
                    .copied()
                    .find(|&track| !gone(&self.queue[track]))
            })
        } else {
            (self.index + 1..self.queue.len()).find(|&track| !gone(&self.queue[track]))
        };
        // Where each track of the queue stands in the new one, if anywhere.
        let mut kept_at = Vec::with_capacity(self.queue.len());
        let mut queue = Vec::with_capacity(self.queue.len());
        for track in self.queue.iter() {
            match went.get(track) {
                Some(None) => kept_at.push(None),
                Some(Some(to)) => {
                    kept_at.push(Some(queue.len()));
                    queue.push(to.clone());
                }
                None => {
                    kept_at.push(Some(queue.len()));
                    queue.push(track.clone());
                }
            }
        }
        let new_index = |old: usize| kept_at.get(old).copied().flatten();
        self.order = self
            .order
            .iter()
            .filter_map(|&old| new_index(old))
            .collect();
        let index = new_index(self.index);
        let next = next.and_then(new_index);
        self.queue = queue.into();
        self.queued = None;
        if playing_gone {
            return match next {
                Some(next) => {
                    self.index = next;
                    Fate::Next(next)
                }
                None => Fate::Gone,
            };
        }
        self.index = index.unwrap_or(self.index.min(self.queue.len().saturating_sub(1)));
        match went.get(&self.path) {
            Some(Some(to)) if *to != self.path => {
                self.path.clone_from(to);
                Fate::Moved
            }
            _ => Fate::Same,
        }
    }

    /// `gone`, a track the pin was going to and not the one it plays, is
    /// not there: it leaves the queue, and the track to go to instead is
    /// the one `delta` steps on from where it stood (along the shuffle's
    /// order while shuffling), as the queue is now.
    fn pass(&mut self, gone: &Path, delta: i64, mode: Continue) -> Option<usize> {
        let at = self.queue.iter().position(|track| track == gone)?;
        let instead = step(self.queue.len(), &self.order, at, delta, mode);
        self.follow(&HashMap::from([(gone.to_path_buf(), None)]), mode);
        instead.map(|index| if index > at { index - 1 } else { index })
    }
}

/// A track opened for the pin, back from its worker.
pub struct Opened {
    generation: u64,
    /// The track opened: the queue may have changed since it was asked for.
    path: PathBuf,
    lifetime: CancelToken,
    session: anyhow::Result<Option<Arc<dyn MediaSession>>>,
    /// Whether it is a film, by the type read where it was opened
    /// (`plays_video`), never by its name alone.
    video: bool,
    /// Started from the files (`Shell::start_pin`): the queue it was
    /// resolved to and where the track stands in it, a pin of its own.
    start: Option<(Vec<PathBuf>, usize)>,
    /// Taken up again where a plan took it (`Taken`).
    resume: Option<Taken>,
    /// It could not be opened, and is not there: removed since it was
    /// queued, where nothing told the pin (`Shell::pass_gone`).
    gone: bool,
}

/// What the preview registry plays `path` with, at `max_side`: the file it
/// leads to, a link's target, typed as a preview types it, by its name and,
/// where the name is not enough (an `.ogg`, music or a film), its bytes.
/// Reads the file: on a worker, in its remote's lane (`fs::reach::Reads`).
fn request_for(path: &std::path::Path, max_side: u32) -> anyhow::Result<PreviewRequest> {
    let (entry, content) = skwir_core::fs::content_path(path)
        .and_then(|content| Some((EntryRef::from_path(&*content)?, content)))
        .ok_or_else(|| {
            anyhow::Error::from(words!(
                player_no_file = "{ $path } is no file to play",
                path = path.display().to_string(),
                note = "The player was asked to play a path that leads to no file."
            ))
        })?;
    let mime = content
        .file_name()
        .and_then(|name| skwir_platform::mime::identify(name, &content))
        .map(|mime| mime.to_string());
    Ok(PreviewRequest {
        entry,
        mime,
        page: 1,
        seconds: None,
        max_side,
        text_size: None,
        fit: None,
        held: skwir_core::preview::HeldSlot::default(),
    })
}

/// Whether what `request` plays is a film: its type, as `request_for`
/// read it.
fn plays_video(request: &PreviewRequest) -> bool {
    request
        .mime
        .as_deref()
        .is_some_and(|mime| mime.starts_with("video/"))
}

/// A session playing `path`, opened on a worker, and whether it is a film
/// (`plays_video`); its `lifetime` is its own.
fn open_track(
    previews: &skwir_core::preview::Previews,
    path: &std::path::Path,
    accepts: skwir_core::media::Accepts,
    lifetime: &CancelToken,
    wake: skwir_core::location::Waker,
) -> (anyhow::Result<Option<Arc<dyn MediaSession>>>, bool) {
    match request_for(path, 0) {
        Ok(request) => (
            previews.open_media(&request, accepts, lifetime, wake),
            plays_video(&request),
        ),
        Err(error) => (Err(error), false),
    }
}

/// The tracks `wanted` plays, in order, a playlist's own tracks in its
/// place (its rows as its preview reads them, each a file of its own),
/// and where `index`'s first track stands among them; at most
/// `Shell::QUEUE_TRACKS`. On a worker.
fn resolve_queue(
    previews: &skwir_core::preview::Previews,
    wanted: Vec<(PathBuf, crate::media::Played)>,
    index: usize,
    members: &skwir_core::sealed::Scratch,
    job: &CancelToken,
) -> (Vec<PathBuf>, usize) {
    use crate::media::Played;
    // Only files of their own are taken, so nothing should be written; a
    // directory of its own, gone with the job, makes sure of it.
    let scratch = wanted
        .iter()
        .find(|(_, played)| *played == Played::Playlist)
        .and_then(|(playlist, _)| {
            tempfile::Builder::new()
                .prefix("queue-")
                .tempdir_in(members.of(playlist).ok()?)
                .ok()
        });
    let view = skwir_core::inspection::InspectRequest::default();
    let mut queue = Vec::new();
    let mut start = 0;
    for (at, (path, played)) in wanted.into_iter().enumerate() {
        if job.is_cancelled() || queue.len() >= Shell::QUEUE_TRACKS {
            break;
        }
        if at == index {
            start = queue.len();
        }
        if played != Played::Playlist {
            queue.push(path);
            continue;
        }
        let (Some(scratch), Ok(request)) = (&scratch, request_for(&path, 0)) else {
            continue;
        };
        let Ok(Some(list)) = previews.inspect(&request, &view, job) else {
            continue;
        };
        for target in list.rows.iter().filter_map(|row| row.target.as_deref()) {
            if job.is_cancelled() || queue.len() >= Shell::QUEUE_TRACKS {
                break;
            }
            let member = previews.extract(&request, &view, target, scratch.path(), job);
            if let Some(member) = member.ok().flatten().filter(|m| m.own_file) {
                queue.push(member.path);
            }
        }
    }
    (queue, start)
}

/// The shell's part of the pin that is not the pin itself.
pub struct PlayerState {
    /// Set and cleared through `Shell::set_pin` only, which starts a new
    /// generation: a track opened for one pin never lands on another.
    pub pinned: Option<Pinned>,
    generation: u64,
    tx: flume::Sender<Opened>,
    rx: flume::Receiver<Opened>,
    /// A playlist's tracks, resolved on a worker after the pin.
    queue_tx: flume::Sender<(PathBuf, Vec<PathBuf>)>,
    queue_rx: flume::Receiver<(PathBuf, Vec<PathBuf>)>,
    /// The track whose cover was asked for, and the file it was written to
    /// once a worker has done so.
    cover: Option<(PathBuf, Option<PathBuf>)>,
    cover_tx: flume::Sender<(PathBuf, PathBuf, skwir_core::thumbs::Image)>,
    cover_rx: flume::Receiver<(PathBuf, PathBuf, skwir_core::thumbs::Image)>,
    /// The dock's height, as dragged; `dock::COMPACT` until it is.
    pub height: f32,
    /// The colour of the cover shown, by image: worked out once per cover.
    pub tint: std::cell::Cell<Option<(gpui::ImageId, Option<gpui::Hsla>)>>,
    /// The dock's answer to a click on its picture (`media::surface`).
    pub flash: Option<(u64, bool)>,
    /// The dock asked for fullscreen, which is the panel's: granted once the
    /// panel shows the pinned film.
    pub fullscreen_wanted: bool,
    pub focus: Option<gpui::FocusHandle>,
    /// The volume's slider, the panel's popup's or the dock's
    /// (`media::volume_control`).
    pub volume: crate::media::Volume,
    /// What the volumes about to be let go of last moved with
    /// (`App::letting_go_now`): what plays from one ends.
    letting_seen: u64,
    /// Whether anything was published, to say once that nothing plays.
    published: bool,
    /// The previewed track that has actually played. Selecting a song is not
    /// playing it: a file manager announces itself as a player only once it
    /// is one, and stops being one when told to stop.
    engaged: Option<PathBuf>,
    /// What played when last looked at: it is starting to play that counts.
    seen: SeenPlaying,
    /// Pictures the dock drew and will not draw again (a cover, a film's
    /// frame, a pin let go of): given back to the atlas at the next sync,
    /// where a window is at hand (`drop_image` runs in update code, never
    /// while drawing). A film's frames would otherwise stay in it, a
    /// texture each, for as long as it plays.
    retired: Vec<Arc<RenderImage>>,
    /// The track being opened for the pin, and the cover being drawn: a
    /// newer one cancels them, where each track skipped started a player
    /// of its own and drew its cover.
    opening: Option<CancelToken>,
    covering: Option<CancelToken>,
    /// The file the views mark as playing (`Shell::plays`): the program's
    /// `NowPlaying`, read at each sync, so every window marks the one that
    /// plays, whichever window plays it.
    marked: Option<Marked>,
    /// What the pin plays and walks, for the plans' observer to follow
    /// (`Shell::observe_plans`), and what it found of each finished plan.
    watched: Arc<parking_lot::Mutex<Watched>>,
    follow_tx: flume::Sender<Followed>,
    follow_rx: flume::Receiver<Followed>,
    /// The observer's owner, once registered: withdrawn with the window.
    observing: Option<String>,
    /// The plans lately finished and what each did to the pin (`None`:
    /// there was none), for a session that says a plan took its file only
    /// after the plan's end was followed (`Shell::pin_taken`): the two are
    /// told apart, in either order.
    finished: VecDeque<Finished>,
    /// The panel's own player, its session ended by a plan (`PanelTaken`).
    panel_taken: Option<PanelTaken>,
    /// What another program did, as the panes showing the pin's folder
    /// tell it (`Shell::follow_outside`): the renames each pane followed
    /// that were read, and the entry the pin's name was last listed as:
    /// the name, not its file, which another name of it (a hard link)
    /// shares.
    renames_seen: HashMap<skwir_core::workspace::PaneId, u64>,
    listed_as: Option<(PathBuf, skwir_core::EntryId)>,
    /// The way the pin last went, to go on past a track it went to that is
    /// gone (`Shell::pass_gone`): 1 for Next and a track's end, -1 for
    /// Previous.
    stepping: i64,
    /// The pin's path and the panes' names as last looked at, and, while
    /// its name went with a plan still under way there, the plans' version
    /// then (`Executor::history_version`): looked at again only once a
    /// plan has started or ended since, never at each sync.
    outside_at: Option<(PathBuf, u64)>,
    outside_waits: Option<u64>,
}

/// What the pin plays and the queue it walks, as the plans' observer
/// follows them, on the executor's thread.
#[derive(Clone, Default)]
struct Watched {
    /// The pin's track and queue.
    pin: Option<(PathBuf, Arc<[PathBuf]>)>,
    /// The file the panel's own player plays, or played until a plan took
    /// it (`PanelTaken`).
    panel: Option<PathBuf>,
}

/// What a finished plan did to the pin's tracks: each it moved, and
/// where to, or took away (`None`).
struct Followed {
    plan: PlanId,
    went: Vec<(PathBuf, Option<PathBuf>)>,
}

/// The plans lately finished that a window remembers (`PlayerState::finished`).
const FINISHED_KEPT: usize = 16;

/// Numbers each window's observer of plans, its owner's name.
static OBSERVERS: AtomicU64 = AtomicU64::new(1);

/// What plays, as the views find it among their entries: by name first,
/// then by path, so a row that is not it costs a comparison of names.
#[derive(Debug, PartialEq)]
struct Marked {
    path: PathBuf,
    name: std::ffi::OsString,
    plays: crate::icons::Plays,
}

impl Marked {
    fn of(now: &NowPlaying) -> Option<Marked> {
        let plays = match now.status {
            skwir_core::media::PlaybackStatus::Playing => crate::icons::Plays::Playing,
            skwir_core::media::PlaybackStatus::Paused
            | skwir_core::media::PlaybackStatus::Ended => crate::icons::Plays::Paused,
        };
        Some(Marked {
            name: now.path.file_name()?.to_owned(),
            path: now.path.clone(),
            plays,
        })
    }
}

/// What played when the window last looked (`Shell::sync_player`), from
/// what the sessions say, never from what was asked: a pause asked is
/// still playing until its session says so, and the updates before then
/// are not a new start.
#[derive(Clone, Copy, Debug, Default)]
struct SeenPlaying {
    /// The preview's audio: starting to play engages it, so a Stop still
    /// being carried out does not undo itself.
    preview: bool,
    /// Anything of the window's, the pin or the panel: starting to play,
    /// however asked, makes the player this window's
    /// (`finishing::claim_player`).
    window: bool,
}

impl Default for PlayerState {
    fn default() -> Self {
        let (tx, rx) = flume::unbounded();
        let (queue_tx, queue_rx) = flume::unbounded();
        let (cover_tx, cover_rx) = flume::unbounded();
        let (follow_tx, follow_rx) = flume::unbounded();
        PlayerState {
            cover: None,
            cover_tx,
            cover_rx,
            retired: Vec::new(),
            pinned: None,
            generation: 0,
            tx,
            rx,
            queue_tx,
            queue_rx,
            published: false,
            letting_seen: 0,
            engaged: None,
            seen: SeenPlaying::default(),
            height: crate::dock::COMPACT,
            tint: std::cell::Cell::new(None),
            flash: None,
            fullscreen_wanted: false,
            focus: None,
            volume: crate::media::Volume::default(),
            opening: None,
            covering: None,
            marked: None,
            watched: Arc::default(),
            follow_tx,
            follow_rx,
            observing: None,
            finished: VecDeque::new(),
            panel_taken: None,
            renames_seen: HashMap::new(),
            listed_as: None,
            stepping: 1,
            outside_at: None,
            outside_waits: None,
        }
    }
}

fn same(a: &Arc<dyn MediaSession>, b: &Arc<dyn MediaSession>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

/// Where the pin is drawn: one place, whatever the panel's switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinPlace {
    /// The preview shows its session, or is on its way to: the pin went on
    /// to the next track and the selection follows, or a track about to
    /// take its place is selected (a step, Play on selection). The dock
    /// would only flash in between.
    Preview,
    /// The dock at the panel's foot, under the preview or under
    /// Properties alone, which plays nothing.
    Dock,
    /// The last pane's footer: the panel is closed.
    Strip,
}

impl PinPlace {
    /// `previews`: the preview is read (Preview on, or peek). `has_it`: the
    /// preview shows the pin's session or is on its way to it.
    pub fn of(panel_open: bool, previews: bool, has_it: bool) -> Self {
        if !panel_open {
            PinPlace::Strip
        } else if previews && has_it {
            PinPlace::Preview
        } else {
            PinPlace::Dock
        }
    }
}

impl Shell {
    /// Whether the entry named `name`, at `path` (asked only when the
    /// name is the one), is the file that plays, and how.
    pub(crate) fn plays(
        &self,
        name: &std::ffi::OsStr,
        path: impl FnOnce() -> Option<PathBuf>,
    ) -> Option<crate::icons::Plays> {
        let marked = self.player.marked.as_ref()?;
        (marked.name == name && path().as_ref() == Some(&marked.path)).then_some(marked.plays)
    }

    /// What the views mark as playing, read again from the core: drawn
    /// again where it changed.
    fn mark_playing(&mut self, cx: &mut Context<Self>) {
        let marked = self.app.player.get().and_then(|now| Marked::of(&now));
        if marked != self.player.marked {
            self.player.marked = marked;
            cx.notify();
        }
    }

    /// Where the pin is drawn, `None` without one.
    pub fn pin_place(&self) -> Option<PinPlace> {
        let pinned = self.player.pinned.as_ref()?;
        let has_it = self.preview_is_pinned()
            || self.preview.autoplay.is_some()
            || self.preview.playing_path().as_ref() == Some(&pinned.path);
        Some(PinPlace::of(
            self.preview.panel_open(),
            self.preview.previews(),
            has_it,
        ))
    }

    /// Pin `pin`, or let go of the pin: whatever was being opened for the
    /// old one is now late. Returns the pin that was.
    fn set_pin(&mut self, pin: Option<Pinned>) -> Option<Pinned> {
        self.player.generation += 1;
        // Full screen was asked for the film pinned, not whatever follows.
        self.player.fullscreen_wanted = false;
        let mut old = std::mem::replace(&mut self.player.pinned, pin);
        if let Some(old) = &mut old {
            old.set_cover(None, &mut self.player.retired);
            old.set_frame(None, &mut self.player.retired);
        }
        old
    }

    /// Let go of a pin whose session ended under it (`sync_media`).
    pub(crate) fn unpin_dead(&mut self) {
        if let Some(pinned) = self.set_pin(None) {
            pinned.lifetime.cancel();
        }
    }

    /// A track opened for a pin whose session a plan ended could not be
    /// played: no pin is left with a dead session.
    fn let_go_of_ended_pin(&mut self) {
        if self
            .player
            .pinned
            .as_ref()
            .is_some_and(|pinned| pinned.ended)
        {
            self.unpin_dead();
        }
    }

    /// A track the pin went to is not there: another program removed it
    /// where no pane showed its folder, and nothing told the pin. It leaves
    /// the queue, and the pin goes on past it the way it went, as past a
    /// track taken away (ADR-136). With none past it, the pin stays where
    /// it is, as at the end of its queue; one whose session a plan ended
    /// closes.
    fn pass_gone(&mut self, gone: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let mode = self.prefs.player.continue_with;
        let delta = self.player.stepping;
        let Some(pinned) = &mut self.player.pinned else {
            return;
        };
        if pinned.path == gone {
            let went = HashMap::from([(gone, None)]);
            self.pin_follows(&went, None, window, cx);
            return;
        }
        let instead = pinned.pass(&gone, delta, mode);
        let ended = pinned.ended;
        match instead {
            Some(index) => {
                self.player.generation += 1;
                self.pinned_open(index);
            }
            None if ended => self.unpin_dead(),
            None => {}
        }
        cx.notify();
    }

    /// The pin's session let go of its file for `plan` (ADR-136) and
    /// ended: the pin waits where it stood for the plan's end, which says
    /// where the file went, or has said it already.
    pub(crate) fn pin_taken(&mut self, plan: PlanId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pinned) = &mut self.player.pinned else {
            return;
        };
        // Where it stood, read before it reads as paused.
        let taken = Taken::of(plan, &pinned.state);
        pinned.ended = true;
        pinned.state.status = skwir_core::media::PlaybackStatus::Paused;
        cx.notify();
        match after_taken(&self.player.finished, plan) {
            AfterTaken::WentOn => {}
            AfterTaken::TakenUp => {
                pinned.taken = Some(taken);
                self.pin_follows(&HashMap::new(), Some(plan), window, cx);
            }
            AfterTaken::Waits => pinned.taken = Some(taken),
        }
    }

    /// The pin follows where its tracks went (`went`, from `plan`'s end, or
    /// from another program's change as a pane told it): the track moved
    /// plays on where it went; taken away, it ends as if it had played to
    /// its end, what Continue says following it, else the player closes.
    /// A track the plan took and left, or moved, is taken up again where
    /// it stood.
    fn pin_follows(
        &mut self,
        went: &HashMap<PathBuf, Option<PathBuf>>,
        plan: Option<PlanId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Fate> {
        let mode = self.prefs.player.continue_with;
        let pinned = self.player.pinned.as_mut()?;
        // A plan that took the track queued had it un-queued (the file
        // not opened yet): told again, by where it is now, once it ended.
        if plan.is_some() {
            pinned.queued = None;
        }
        let fate = if went.is_empty() {
            Fate::Same
        } else {
            pinned.follow(went, mode)
        };
        let resume = pinned.taken.filter(|taken| Some(taken.plan) == plan);
        let path = pinned.path.clone();
        match fate {
            Fate::Gone => self.pin_gone(),
            Fate::Next(index) => {
                if let Some(pinned) = &mut self.player.pinned {
                    pinned.taken = None;
                }
                // As a step does: what was opening is late.
                self.player.generation += 1;
                self.player.stepping = 1;
                self.pinned_open(index);
            }
            Fate::Moved | Fate::Same => {
                if let Some(resume) = resume {
                    if let Some(pinned) = &mut self.player.pinned {
                        pinned.taken = None;
                    }
                    self.player.generation += 1;
                    self.open_for_pin(path.clone(), Some(resume));
                }
                if fate == Fate::Moved {
                    // What the desktop shows of it follows it too.
                    if let Some((track, _)) = &mut self.player.cover
                        && let Some(Some(to)) = went.get(track.as_path())
                    {
                        track.clone_from(to);
                    }
                }
            }
        }
        let _ = window;
        cx.notify();
        Some(fate)
    }

    /// The pin's track is gone, and nothing follows it: the pin ends. The
    /// panel showing this very session keeps it as its own preview,
    /// stopped: its entry is gone, and so does it.
    fn pin_gone(&mut self) {
        if self.preview_is_pinned() {
            if let Some(session) = &self.preview.media.session {
                let _ = session.control(Control::Play(false));
            }
            self.unpin_preview();
        } else {
            self.unpin_dead();
        }
        self.player.listed_as = None;
    }

    /// Follow what the pin plays and walks through each plan that ends
    /// (ADR-136), whatever asked it (the files, an agent, an undo): an
    /// observer of the executor's, on its thread, follows them through the
    /// plan's changes there and sends what it moved or took away. Told of
    /// every plan while a pin is, so one that took the pin's file and
    /// changed nothing takes it up again. Registered as the window is made
    /// (`Shell::new`), so no plan that ends before its first pin's first
    /// sync goes unheard; a cheap look while nothing is pinned.
    pub(crate) fn observe_plans(&mut self) {
        if self.player.observing.is_some() {
            return;
        }
        let owner = format!("ui.player.{}", OBSERVERS.fetch_add(1, Ordering::Relaxed));
        let watched = Arc::clone(&self.player.watched);
        let tx = self.player.follow_tx.clone();
        let wake = self.waker();
        self.app.executor.observe_plans(
            &owner,
            Arc::new(move |plan, changes| {
                let Watched { pin, panel } = watched.lock().clone();
                if pin.is_none() && panel.is_none() {
                    return;
                }
                let follow = skwir_core::op::Follow::new(changes);
                let went = pin
                    .iter()
                    .flat_map(|(path, queue)| std::iter::once(path).chain(queue.iter()))
                    .chain(panel.iter())
                    .filter_map(|track| {
                        let through = follow.through(track);
                        (through.moved || through.at.is_none()).then(|| (track.clone(), through.at))
                    })
                    .collect();
                if tx.send(Followed { plan, went }).is_ok() {
                    wake();
                }
            }),
        );
        self.player.observing = Some(owner);
    }

    /// What the plans that ended did to the pin's tracks, as the observer
    /// sent it, followed in the order they ended.
    fn take_followed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Ok(Followed { plan, went }) = self.player.follow_rx.try_recv() {
            let went: HashMap<PathBuf, Option<PathBuf>> = went.into_iter().collect();
            // What it did to the file the panel's own player plays, or
            // played until a plan took it.
            let panel = match self.panel_watched().and_then(|path| went.get(&path)) {
                None => PanelWent::Left,
                Some(None) => PanelWent::Gone,
                Some(Some(to)) => PanelWent::Moved(to.clone()),
            };
            let pin = self.pin_follows(&went, Some(plan), window, cx);
            self.panel_follows(plan, &panel, window, cx);
            self.player
                .finished
                .push_back(Finished { plan, pin, panel });
            if self.player.finished.len() > FINISHED_KEPT {
                self.player.finished.pop_front();
            }
        }
    }

    /// The file the panel's own player plays (not the pin's, nor a
    /// playlist's member), or played until a plan took it.
    fn panel_watched(&self) -> Option<PathBuf> {
        if let Some(taken) = &self.player.panel_taken {
            return Some(taken.path.clone());
        }
        (self.preview.media.session.is_some()
            && self.preview.nested.is_empty()
            && !self.preview_is_pinned())
        .then(|| self.preview.playing_path())
        .flatten()
    }

    /// The panel's own player's session ended, a plan taking its file
    /// (ADR-136): where it stood is kept, to take it up there once the plan
    /// has ended, as the pin does (`PanelTaken`). Asked before the session
    /// is let go of, its state as it was.
    pub(crate) fn panel_taken(
        &mut self,
        plan: PlanId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(path), Some(file)) = (
            self.panel_watched(),
            self.preview.entry_id().map(|id| id.file),
        ) else {
            return;
        };
        self.player.panel_taken = Some(PanelTaken {
            taken: Taken::of(plan, &self.preview.media.state),
            path,
            file,
            ended: false,
        });
        // Its end followed first (the session's word came later).
        if let Some(went) = self
            .player
            .finished
            .iter()
            .find(|finished| finished.plan == plan)
            .map(|finished| finished.panel.clone())
        {
            self.panel_follows(plan, &went, window, cx);
        }
    }

    /// `plan` ended, having done `went` to the file the panel's own player
    /// played: gone, nothing is taken up (the panel shows what follows);
    /// moved, the panel follows the file to its new name, and its player
    /// starts where it stood; left, the panel asks for it again.
    fn panel_follows(
        &mut self,
        plan: PlanId,
        went: &PanelWent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(taken) = self
            .player
            .panel_taken
            .as_mut()
            .filter(|taken| taken.taken.plan == plan && !taken.ended)
        else {
            return;
        };
        taken.ended = true;
        let file = taken.file;
        match went {
            PanelWent::Gone => self.player.panel_taken = None,
            PanelWent::Moved(to) => taken.path.clone_from(to),
            PanelWent::Left => {
                // Still shown, with no player: asked again.
                if self.preview.media.session.is_none()
                    && self.preview.nested.is_empty()
                    && self.preview.entry_id().map(|id| id.file) == Some(file)
                {
                    self.cancel_preview(window, cx);
                    self.preview.phase = crate::preview::PreviewPhase::Queued;
                    cx.notify();
                } else {
                    self.player.panel_taken = None;
                }
            }
        }
    }

    /// A player opened for the panel (`show_media`): the file a plan took
    /// from its player, ended since, starts where it stood, playing or
    /// paused as it was; what `play` says otherwise. Another file's lets
    /// go of what waited.
    pub(crate) fn panel_resume(&mut self, play: bool, cx: &mut Context<Self>) -> bool {
        let Some(taken) = self.player.panel_taken.take() else {
            return play;
        };
        let same = self.preview.nested.is_empty()
            && self.preview.entry_id().map(|id| id.file) == Some(taken.file);
        if !same {
            return play;
        }
        if !taken.ended {
            // Shown again while the plan runs: it waits for its end.
            self.player.panel_taken = Some(taken);
            return play;
        }
        self.media_send(Control::Seek(taken.taken.at), cx);
        taken.taken.playing
    }

    /// What the plans' observer follows: the pin's track and queue, and the
    /// file the panel's own player plays, handed over when they change (the
    /// queue is shared, not copied).
    fn watch_pin(&mut self) {
        let panel = self.panel_watched();
        let wanted = self.player.pinned.as_ref();
        let mut watched = self.player.watched.lock();
        let same_pin = match (&watched.pin, wanted) {
            (Some((path, queue)), Some(pinned)) => {
                *path == pinned.path && Arc::ptr_eq(queue, &pinned.queue)
            }
            (None, None) => true,
            _ => false,
        };
        if !same_pin {
            watched.pin = wanted.map(|pinned| (pinned.path.clone(), Arc::clone(&pinned.queue)));
        }
        if watched.panel != panel {
            watched.panel = panel;
        }
    }

    /// What another program did to the pin's track, as a pane showing its
    /// folder tells it: renamed there, the pin follows it; gone from it,
    /// with no plan of Skwir's under way there (whose end says where it
    /// went), it was taken away, and ends as a track taken away does.
    /// Elsewhere no watch says: the track plays on (ADR-136).
    fn follow_outside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pinned) = self.player.pinned.as_ref().filter(|pinned| !pinned.ended) else {
            self.player.renames_seen.clear();
            return;
        };
        let path = pinned.path.clone();
        let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
            return;
        };
        // Its name went with a plan under way: looked at again once a plan
        // has started or ended since (the one under way, its end followed
        // first), whatever the panes' names do meanwhile.
        if let Some(since) = self.player.outside_waits {
            if self.app.executor.history_version() == since {
                return;
            }
            self.player.outside_waits = None;
            self.player.outside_at = None;
        }
        let app = Arc::clone(&self.app);
        let ws = app.workspace.read();
        // Looked at again only once a pane's names changed, or the pin
        // went elsewhere.
        let stamp = ws.panes().iter().fold(0u64, |stamp, pane| {
            stamp.rotate_left(7)
                ^ pane.listing.id()
                ^ pane.listing.names_version()
                ^ u64::from(pane.listing.is_complete())
        });
        if self
            .player
            .outside_at
            .as_ref()
            .is_some_and(|(at, seen)| *at == path && *seen == stamp)
        {
            return;
        }
        self.player.outside_at = Some((path.clone(), stamp));
        // The entry its name was last listed as. A name not listed yet (a
        // plan's end followed before the folder lists where it went) says
        // nothing: only a name listed, then gone, was taken away.
        let listed = self
            .player
            .listed_as
            .as_ref()
            .filter(|(at, _)| *at == path)
            .map(|(_, entry)| *entry);
        let mut moved_to = None;
        let mut missing = false;
        let mut seen_panes = Vec::new();
        for pane in ws.panes() {
            if pane
                .location()
                .and_then(skwir_core::Location::path)
                .as_deref()
                != Some(folder)
                || pane.listing.is_held()
                || !pane.listing.is_complete()
            {
                continue;
            }
            seen_panes.push(pane.id);
            // Renames before the pane was first looked at are not the pin's.
            let since = self
                .player
                .renames_seen
                .get(&pane.id)
                .copied()
                .unwrap_or(u64::MAX);
            let (now, renames) = pane.renames_since(since);
            if let Some(to) = listed
                .and_then(|entry| renamed_to(entry, renames))
                .and_then(|after| pane.path_of(after))
            {
                moved_to = Some(to);
            }
            self.player.renames_seen.insert(pane.id, now);
            match pane.listing.named(name).next() {
                Some(entry) => self.player.listed_as = Some((path.clone(), entry.id)),
                None => missing |= listed.is_some(),
            }
        }
        drop(ws);
        self.player
            .renames_seen
            .retain(|pane, _| seen_panes.contains(pane));
        if let Some(to) = moved_to {
            let went = HashMap::from([(path, Some(to))]);
            self.pin_follows(&went, None, window, cx);
            return;
        }
        if !missing {
            return;
        }
        // A plan of Skwir's moving or removing it says so as it ends: asked
        // before what ended is read, so none is missed between the two, and
        // the plans' version before both, so one that ends meanwhile has
        // it looked at again.
        let version = self.app.executor.history_version();
        let under_way = !self.app.executor.under_way_in(folder).is_empty();
        self.take_followed(window, cx);
        let still = self
            .player
            .pinned
            .as_ref()
            .is_some_and(|pinned| pinned.path == path && !pinned.ended);
        if still && under_way {
            self.player.outside_waits = Some(version);
        } else if still {
            let went = HashMap::from([(path, None)]);
            self.pin_follows(&went, None, window, cx);
        }
    }

    /// Whether the panel shows the pinned session itself.
    pub fn preview_is_pinned(&self) -> bool {
        match (&self.player.pinned, &self.preview.media.session) {
            (Some(pinned), Some(session)) => same(&pinned.session, session),
            _ => false,
        }
    }

    /// `ui.media_pin`: keep the track in the panel playing when the selection
    /// moves, or let go of it again.
    pub fn media_pin(&mut self, cx: &mut Context<Self>) {
        if self.preview_is_pinned() {
            self.unpin_preview();
            return cx.notify();
        }
        self.pin_preview(cx);
    }

    /// The panel keeps the pinned session; it is a preview again, and ends
    /// with the selection.
    fn unpin_preview(&mut self) {
        if let Some(mut pinned) = self.set_pin(None) {
            self.preview
                .media
                .adopt_lifetime(std::mem::take(&mut pinned.lifetime));
        }
    }

    /// Playback starts in the panel, and one player plays at a time: with
    /// Keep playing on, the track is pinned, which moves the pin from any
    /// other; off, another pinned track stops.
    pub(crate) fn media_started(&mut self, cx: &mut Context<Self>) {
        // One plays in the program: what another window plays pauses, the
        // player now this one's (ADR-122). At once, as asked; whatever
        // starts otherwise claims it as its session says so (`sync_player`).
        crate::finishing::claim_player(cx, self.window_id);
        if self.preview_is_pinned() {
            return;
        }
        // A dialog's window pins nothing (ADR-144, 2): what it plays ends
        // with its preview.
        if self.prefs.player.keep_playing
            && self.runs_here("ui.media_pin", &serde_json::Value::Null)
        {
            self.pin_preview(cx);
        } else if self.set_pin(None).is_some() {
            cx.notify();
        }
    }

    /// The window leaves: the desktop's controls let go of what it played,
    /// and the plans' ends are no longer followed for it.
    pub(crate) fn let_go_of_player(&mut self) {
        if self.player.published {
            self.player.published = false;
            self.app.player.publish(None);
        }
        if let Some(owner) = self.player.observing.take() {
            self.app.executor.remove_observers(&owner);
        }
        *self.player.watched.lock() = Watched::default();
    }

    /// Another window started playing (`finishing::claim_player`): what
    /// plays here pauses where it is, the pin and the panel alike, and
    /// plays on from there when started again, which takes the player back.
    /// The controls the desktop shows are the other window's meanwhile
    /// (`publish_now_playing`).
    pub(crate) fn pause_playing(&mut self, cx: &mut Context<Self>) {
        let pinned = self
            .player
            .pinned
            .as_ref()
            .filter(|pinned| pinned.state.playing())
            .map(|pinned| &pinned.session);
        let panel = self
            .preview
            .media
            .session
            .as_ref()
            .filter(|_| self.preview.media.state.playing());
        for session in pinned.into_iter().chain(panel) {
            if let Err(error) = session.control(Control::Play(false)) {
                tracing::debug!("what played did not pause: {error:#}");
            }
        }
        self.player.published = false;
        cx.notify();
    }

    /// The dock's height for what the pin plays: a film needs room to be
    /// seen; music is fine in a row.
    fn dock_for(&mut self, video: bool) {
        if video && self.player.height < crate::dock::TALL_FROM {
            self.player.height = crate::dock::VIDEO_HEIGHT;
        }
    }

    /// Whether anything of the window's plays: the pin, or the panel's
    /// session.
    fn plays_here(&self) -> bool {
        self.player
            .pinned
            .as_ref()
            .is_some_and(|pinned| pinned.state.playing())
            || (self.preview.media.session.is_some() && self.preview.media.state.playing())
    }

    /// Pin the track in the panel: its session belongs to the window now.
    fn pin_preview(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.preview.media.session.clone() else {
            return;
        };
        let Some(path) = self.preview.playing_path() else {
            return;
        };
        let video = !self.media_is_audio();
        let (queue, index) = self.pin_queue(&path, video);
        let picture = match &self.preview.content {
            Some(crate::preview::PreviewContent::Image {
                image,
                width,
                height,
                ..
            }) => Some((Arc::clone(image), *width, *height)),
            _ => None,
        };
        let mut pin = Pinned {
            session,
            queued: None,
            lifetime: self.preview.media.release_lifetime(),
            state: self.preview.media.state.clone(),
            path,
            queue: queue.into(),
            index,
            order: Vec::new(),
            video,
            cover: picture
                .as_ref()
                .filter(|_| !video)
                .map(|(image, ..)| Arc::clone(image)),
            frame: picture.filter(|_| video),
            recycled: crate::media::Recycled::default(),
            scrub: None,
            icon: None,
            taken: None,
            ended: false,
            held_back: Vec::new(),
        };
        // A step in the same folder keeps the shuffle it is walking.
        match self.player.pinned.as_ref() {
            Some(old) if old.queue == pin.queue && !old.order.is_empty() => {
                pin.order.clone_from(&old.order);
            }
            _ => pin.reorder(self.prefs.player.continue_with),
        }
        self.set_pin(Some(pin));
        self.dock_for(video);
        self.player.focus.get_or_insert_with(|| cx.focus_handle());
        self.remember_session();
        cx.notify();
    }

    /// `ui.media_keep_playing`: the preference, and the track shown follows
    /// it at once: pinned if it plays, a preview again otherwise.
    pub fn set_keep_playing(&mut self, on: bool, cx: &mut Context<Self>) {
        self.prefs.player.keep_playing = on;
        crate::settings::remember(self, crate::settings::KEEP_PLAYING_KEY, on.to_string(), cx);
        if on && self.preview.media.state.playing() {
            self.media_started(cx);
        } else if !on && self.preview_is_pinned() {
            self.unpin_preview();
        }
        cx.notify();
    }

    /// `ui.media_autoplay`: audio and video play once selected.
    pub fn set_autoplay(&mut self, on: bool, cx: &mut Context<Self>) {
        self.prefs.player.autoplay = on;
        crate::settings::remember(self, crate::settings::AUTOPLAY_KEY, on.to_string(), cx);
        cx.notify();
    }

    /// `ui.media_continue`: what follows a track that ends. Choosing Shuffle
    /// draws a new order; the popup closes on its choice.
    pub fn set_continue(&mut self, mode: Continue, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(popup) = self
            .preview
            .menu
            .take_if(|popup| popup.kind == crate::media::CONTINUE_POPUP)
        {
            popup.restore(window, cx);
        }
        self.prefs.player.continue_with = mode;
        crate::settings::remember(
            self,
            crate::settings::CONTINUE_KEY,
            mode.key().to_owned(),
            cx,
        );
        if let Some(pinned) = &mut self.player.pinned {
            pinned.reorder(mode);
        }
        cx.notify();
    }

    /// The player's preferences, from the settings or a change not saved yet.
    pub(crate) fn read_player_prefs(&mut self) {
        use crate::settings::{AUTOPLAY_KEY, CONTINUE_KEY, KEEP_PLAYING_KEY, preference};
        let defaults = PlayerPrefs::default();
        self.prefs.player.keep_playing =
            preference(self, KEEP_PLAYING_KEY).map_or(defaults.keep_playing, |on| on == "true");
        self.prefs.player.autoplay =
            preference(self, AUTOPLAY_KEY).map_or(defaults.autoplay, |on| on == "true");
        self.prefs.player.continue_with = preference(self, CONTINUE_KEY)
            .map_or_else(Continue::default, |mode| Continue::parse(&mode));
    }

    /// Select `path` in the pane the panel previews, when it is listed there:
    /// the panel then shows it, as it shows any selection.
    pub(crate) fn select_track(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.preview.nested.is_empty() {
            // Inside a playlist the panel shows its member, not the pane's.
            return;
        }
        let (Some(pane), Some(id)) = (self.preview.pane(), self.listed(path)) else {
            return;
        };
        self.with_pane(pane, |this| {
            if let Some(index) = this.ui().list.index_of(id) {
                this.cursor_to(index as isize, crate::list::Step::Select, window, cx);
            }
        });
    }

    /// The tracks a pin walks: the files of the same kind (music, or films)
    /// in the folder, known at once; a playlist's are resolved by its
    /// provider on a worker and arrive later.
    fn pin_queue(&mut self, path: &std::path::Path, video: bool) -> (Vec<PathBuf>, usize) {
        if let Some(queue) = &self.preview.queue
            && let Some(request) = self.preview.request_at(queue.depth)
        {
            let (previews, tx, wake) = (
                Arc::clone(&self.app.previews),
                self.player.queue_tx.clone(),
                self.waker(),
            );
            let (targets, current) = (queue.targets.clone(), path.to_owned());
            let members = crate::preview::members(&self.app);
            let cancel = self.app.lifetime().child();
            let job = cancel.clone();
            let reads = skwir_core::fs::reach::Reads::content(&request.entry);
            self.app.scheduler.spawn_reading(
                reads,
                Priority::Normal,
                "player-queue",
                cancel,
                move || {
                    // Only files of their own are taken, so nothing should be
                    // written; a directory of its own, gone with the job,
                    // makes sure of it.
                    let Ok(scratch) = members.of(&request.entry.path).and_then(|members| {
                        tempfile::Builder::new()
                            .prefix("queue-")
                            .tempdir_in(&members)
                    }) else {
                        return;
                    };
                    let paths = targets
                        .iter()
                        .map_while(|target| {
                            (!job.is_cancelled()).then(|| {
                                // A track, a file of its own: nothing is
                                // written, whatever the bounds.
                                let member = previews.extract(
                                    &request,
                                    &skwir_core::inspection::InspectRequest::default(),
                                    target,
                                    scratch.path(),
                                    &job,
                                );
                                member.ok().flatten().filter(|m| m.own_file).map(|m| m.path)
                            })
                        })
                        .flatten()
                        .collect();
                    if !job.is_cancelled() {
                        let _ = tx.send((current, paths));
                        wake();
                    }
                },
            );
            return (vec![path.to_owned()], 0);
        }
        match self.preview.pane() {
            Some(pane) => self.folder_queue(pane, path, video),
            None => (vec![path.to_owned()], 0),
        }
    }

    /// The files of the same kind as `path` (music, or films) in `pane`,
    /// in its order, and where `path` stands among them: what a pin walks.
    fn folder_queue(
        &self,
        pane: skwir_core::workspace::PaneId,
        path: &std::path::Path,
        video: bool,
    ) -> (Vec<PathBuf>, usize) {
        let kind = if video { "video/" } else { "audio/" };
        let kept = self.typed_in_order(
            pane,
            |_, _| true,
            |mime, _| mime.as_str().starts_with(kind).then_some(()),
        );
        let queue: Vec<PathBuf> = self
            .with_paths(pane, kept)
            .into_iter()
            .map(|(_, path, ())| path)
            .collect();
        match queue.iter().position(|track| track == path) {
            Some(index) => (queue, index),
            None => (vec![path.to_owned()], 0),
        }
    }

    /// The entries of `pane` that `wanted` picks, in the order shown, that
    /// `keep` takes by their type and name: at most `QUEUE_TRACKS`. What it
    /// needs is read under the workspace's lock and typed once it is let
    /// go, as a selection is (`mime::of_all`): a hundred thousand
    /// entries are a few hundred questions, never one each on the window's
    /// thread under the lock.
    pub(crate) fn typed_in_order<T>(
        &self,
        pane: skwir_core::workspace::PaneId,
        wanted: impl Fn(&skwir_core::workspace::Pane, skwir_core::EntryId) -> bool,
        keep: impl Fn(&skwir_platform::mime::Mime, &std::ffi::OsStr) -> Option<T>,
    ) -> Vec<(skwir_core::EntryId, T)> {
        let sorted = Arc::clone(&self.ui().list.sorted);
        let parts: Vec<(skwir_core::EntryId, skwir_core::Typed)> = {
            let ws = self.app.workspace.read();
            let Some(p) = ws.pane(pane) else {
                return Vec::new();
            };
            sorted
                .iter()
                .filter(|id| wanted(p, **id))
                .filter_map(|&id| Some((id, p.entry(id)?.typed())))
                .collect()
        };
        let types = skwir_platform::mime::of_all(parts.iter().map(|(_, typed)| typed));
        parts
            .iter()
            .zip(types)
            .filter_map(|((id, typed), mime)| {
                Some((*id, keep(&mime?, typed.name().unwrap_or_default())?))
            })
            .take(Self::QUEUE_TRACKS)
            .collect()
    }

    /// `kept`, each with the path `pane` lists it at: one taking of the
    /// workspace's lock.
    fn with_paths<T>(
        &self,
        pane: skwir_core::workspace::PaneId,
        kept: Vec<(skwir_core::EntryId, T)>,
    ) -> Vec<(skwir_core::EntryId, PathBuf, T)> {
        let ws = self.app.workspace.read();
        let Some(p) = ws.pane(pane) else {
            return Vec::new();
        };
        kept.into_iter()
            .filter_map(|(id, kept)| Some((id, p.path_of(id)?, kept)))
            .collect()
    }

    /// A queue is a folder's worth of music, not a disk's.
    pub(crate) const QUEUE_TRACKS: usize = 5000;

    /// Open track `index` of the pin's queue on a worker.
    fn pinned_open(&mut self, index: usize) {
        let Some(path) = self
            .player
            .pinned
            .as_ref()
            .and_then(|pinned| pinned.queue.get(index).cloned())
        else {
            return;
        };
        self.open_for_pin(path, None);
    }

    /// Open `path` for the pin, on a worker: taken up at `resume` where a
    /// plan took it, otherwise played from its start.
    fn open_for_pin(&mut self, path: PathBuf, resume: Option<Taken>) {
        let generation = self.player.generation;
        let (previews, tx, wake) = (
            Arc::clone(&self.app.previews),
            self.player.tx.clone(),
            self.waker(),
        );
        let accepts = self.media_accepts;
        let job = self.app.lifetime().child();
        if let Some(before) = self.player.opening.replace(job.clone()) {
            before.cancel();
        }
        // A remote's track is opened in its lane (ADR-077).
        let reads = skwir_core::fs::reach::Reads::path(&path);
        self.app.scheduler.spawn_reading(
            reads,
            Priority::Visible,
            "player-open",
            job.clone(),
            move || {
                // The session's own: it outlives this job once opened. A
                // link plays, and is typed as, what it leads to.
                let lifetime = CancelToken::new();
                let (session, video) =
                    open_track(&previews, &path, accepts, &lifetime, wake.clone());
                // Skipped while it opened: let go of at once.
                if job.is_cancelled() {
                    lifetime.cancel();
                    return;
                }
                let gone = session.is_err()
                    && std::fs::symlink_metadata(&path)
                        .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound);
                let _ = tx.send(Opened {
                    generation,
                    path,
                    lifetime,
                    session,
                    video,
                    start: None,
                    resume,
                    gone,
                });
                wake();
            },
        );
    }

    /// Play `wanted` in the pinned player from its `index`th: a
    /// playlist's tracks in its place, resolved and the track opened on a
    /// worker, then pinned in the place of any pin (`pin_started`). What
    /// was being opened for the pin is late from now.
    fn start_pin(&mut self, wanted: Vec<(PathBuf, crate::media::Played)>, index: usize) {
        self.player.generation += 1;
        let generation = self.player.generation;
        let (previews, tx, wake) = (
            Arc::clone(&self.app.previews),
            self.player.tx.clone(),
            self.waker(),
        );
        let members = crate::preview::members(&self.app);
        let accepts = self.media_accepts;
        let job = self.app.lifetime().child();
        if let Some(before) = self.player.opening.replace(job.clone()) {
            before.cancel();
        }
        // Read in the lane of the remote it is on (ADR-077): what Play is
        // given is a pane's, one folder's, or a search's, whose first file
        // names the lane; one that spans remotes is read in that one's.
        let reads = skwir_core::fs::reach::Reads::first(
            wanted
                .get(index)
                .or_else(|| wanted.first())
                .map(|(path, _)| path),
        );
        self.app.scheduler.spawn_reading(
            reads,
            Priority::Visible,
            "player-start",
            job.clone(),
            move || {
                let (queue, index) = resolve_queue(&previews, wanted, index, &members, &job);
                let lifetime = CancelToken::new();
                let (path, (session, video)) = match queue.get(index) {
                    Some(path) => (
                        path.clone(),
                        open_track(&previews, path, accepts, &lifetime, wake.clone()),
                    ),
                    None => (
                        PathBuf::new(),
                        (
                            Err(anyhow::Error::from(words!(
                                player_playlists_empty = "These playlists list no track to play here",
                                note = "The player was asked to play playlists whose tracks are none it can play."
                            ))),
                            false,
                        ),
                    ),
                };
                if job.is_cancelled() {
                    lifetime.cancel();
                    return;
                }
                let _ = tx.send(Opened {
                    generation,
                    path,
                    lifetime,
                    session,
                    video,
                    start: Some((queue, index)),
                    resume: None,
                    gone: false,
                });
                wake();
            },
        );
    }

    /// A track started from the files (`start_pin`) opened: it is pinned
    /// with its queue, in the place of any pin, and plays alone: what the
    /// preview plays pauses, and a pin it showed is its own again. `video`:
    /// a film, by the type read where it was opened.
    fn pin_started(
        &mut self,
        session: Arc<dyn MediaSession>,
        lifetime: CancelToken,
        path: PathBuf,
        (queue, index): (Vec<PathBuf>, usize),
        video: bool,
        cx: &mut Context<Self>,
    ) {
        let volume = self
            .player
            .pinned
            .as_ref()
            .map_or_else(|| Playback::default().volume, |pinned| pinned.state.volume);
        if self.preview_is_pinned() {
            self.unpin_preview();
        }
        if let Some(shown) = &self.preview.media.session
            && self.preview.media.state.playing()
        {
            let _ = shown.control(Control::Play(false));
        }
        let _ = session.control(Control::Volume(volume));
        // Opened while the window is not shown: no frames until it is.
        if !self.preview.window_shown {
            let _ = session.control(Control::Frames(false));
        }
        let _ = session.control(Control::Play(true));
        let mut pin = Pinned {
            session,
            queued: None,
            lifetime,
            state: Playback {
                volume,
                ..Playback::default()
            },
            path,
            queue: queue.into(),
            index,
            order: Vec::new(),
            video,
            cover: None,
            frame: None,
            recycled: crate::media::Recycled::default(),
            scrub: None,
            icon: None,
            taken: None,
            ended: false,
            held_back: Vec::new(),
        };
        pin.reorder(self.prefs.player.continue_with);
        self.set_pin(Some(pin));
        self.dock_for(video);
        self.player.focus.get_or_insert_with(|| cx.focus_handle());
        self.remember_session();
        cx.notify();
    }

    /// `ui.media_play` (Play, in the files' menu): what is selected plays
    /// without the preview opened for it. A film alone opens in the quick
    /// preview, as Space does, and plays there; music plays in the pinned
    /// player: the tracks selected in the pane's order, a playlist's in its
    /// place; a track alone with the folder's around it, as a pin walks
    /// them. What the preview shows, or is about to, plays there, and the
    /// pin's own track plays on: never two players for one file.
    pub fn media_play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::media::Played;
        let pane = self.pane;
        let picked = self.typed_in_order(
            pane,
            |p, id| p.selection.contains(id),
            crate::media::played_as,
        );
        let picked: Vec<(skwir_core::EntryId, PathBuf, Played)> = self.with_paths(pane, picked);
        let cursor = self.cursor_id();
        let film = picked
            .iter()
            .find(|(id, _, played)| *played == Played::Film && cursor == Some(*id))
            .or_else(|| picked.iter().find(|(_, _, played)| *played == Played::Film))
            .map(|(id, ..)| *id);
        let wanted: Vec<(skwir_core::EntryId, PathBuf, Played)> = picked
            .into_iter()
            .filter(|(_, _, played)| *played != Played::Film)
            .collect();
        match wanted.as_slice() {
            [] => match film {
                Some(id) => self.play_film(id, window, cx),
                None => self.set_status(
                    words!(
                        player_nothing_selected = "Nothing selected plays",
                        note = "Play was asked of a selection that holds no sound nor film."
                    ),
                    false,
                    cx,
                ),
            },
            [(id, path, Played::Track)] => {
                if self.preview_shows(pane, *id) {
                    self.play_shown(pane, *id, cx);
                } else if self
                    .player
                    .pinned
                    .as_ref()
                    .is_some_and(|pinned| pinned.path == *path)
                {
                    self.player_request(PlayerRequest::Play, window, cx);
                } else {
                    let (queue, index) = self.folder_queue(pane, path, false);
                    let queue = queue.into_iter().map(|path| (path, Played::Track));
                    self.start_pin(queue.collect(), index);
                }
            }
            _ => {
                let wanted = wanted.into_iter().map(|(_, path, played)| (path, played));
                self.start_pin(wanted.collect(), 0);
            }
        }
    }

    /// Whether the preview (the panel's Preview, or peek) shows entry `id`
    /// of `pane`, or is on its way to it, itself and not a member.
    fn preview_shows(&self, pane: skwir_core::workspace::PaneId, id: skwir_core::EntryId) -> bool {
        self.preview.previews()
            && self.preview.nested.is_empty()
            && self.preview.pane() == Some(pane)
            && self.preview.entry_id() == Some(id)
    }

    /// Play what the preview shows: at once where its player is open, else
    /// once it is (the wish a step makes, `Autoplay`).
    fn play_shown(
        &mut self,
        pane: skwir_core::workspace::PaneId,
        id: skwir_core::EntryId,
        cx: &mut Context<Self>,
    ) {
        if self.preview.media.session.is_some() {
            self.preview.media.take_up();
            self.media_send(Control::Play(true), cx);
        } else {
            self.preview.autoplay = Some(crate::preview::Autoplay {
                pane,
                id,
                member: None,
                asked: true,
            });
            cx.notify();
        }
    }

    /// A film plays in the quick preview, as Space opens it on the cursor:
    /// the cursor goes to it first where it is elsewhere.
    fn play_film(&mut self, id: skwir_core::EntryId, window: &mut Window, cx: &mut Context<Self>) {
        let pane = self.pane;
        if self.cursor_id() != Some(id)
            && let Some(index) = self.ui().list.index_of(id)
        {
            self.cursor_to(index as isize, crate::list::Step::Select, window, cx);
        }
        if self.preview_shows(pane, id) && self.preview.media.session.is_some() {
            self.preview.media.take_up();
            self.media_send(Control::Play(true), cx);
        } else {
            self.preview.autoplay = Some(crate::preview::Autoplay {
                pane,
                id,
                member: None,
                asked: true,
            });
        }
        if !self.preview.peek {
            self.open_peek(window, cx);
        }
        cx.notify();
    }

    /// Step the pin's queue. Without a pin, or while the panel shows it, the
    /// panel steps the selection: the list shows what plays, and the panel
    /// never holds a session the pin has let go of.
    pub fn player_step(&mut self, delta: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pinned) = self
            .player
            .pinned
            .as_ref()
            .filter(|_| !self.preview_is_pinned())
        else {
            return self.media_step(delta, window, cx);
        };
        if let Some(index) = pinned.step_target(delta, self.prefs.player.continue_with) {
            // A newer step supersedes one still opening.
            self.player.generation += 1;
            self.player.stepping = delta;
            self.pinned_open(index);
        }
    }

    /// Write the cover of `track` where others can read it, on a worker.
    fn request_cover(&mut self, track: PathBuf) {
        self.player.cover = Some((track.clone(), None));
        let (previews, tx, wake) = (
            Arc::clone(&self.app.previews),
            self.player.cover_tx.clone(),
            self.waker(),
        );
        let covers = self.app.cache.keeper().scratch(COVERS);
        let job = self.app.lifetime().child();
        if let Some(before) = self.player.covering.replace(job.clone()) {
            before.cancel();
        }
        // A remote's track is read in its lane (ADR-077).
        self.app.scheduler.spawn_reading(
            skwir_core::fs::reach::Reads::path(&track),
            Priority::Background,
            "player-cover",
            job.clone(),
            move || {
                let cover = || -> Option<(PathBuf, skwir_core::thumbs::Image)> {
                    let request = request_for(&track, 512).ok()?;
                    let image = previews.render(&request, &job).ok()??.image;
                    let picture =
                        image::RgbaImage::from_raw(image.width, image.height, image.rgba.to_vec())?;
                    let directory = covers.of(&track).ok()?;
                    // One file per track: a widget that caches by location
                    // must see a new one when the track changes.
                    let mut hasher = std::collections::hash_map::DefaultHasher::new();
                    track.hash(&mut hasher);
                    let file = directory.join(format!("{:016x}.png", hasher.finish()));
                    picture.save(&file).ok()?;
                    Some((file, image))
                };
                if let Some((file, image)) = cover().filter(|_| !job.is_cancelled()) {
                    let _ = tx.send((track, file, image));
                    wake();
                }
            },
        );
    }

    /// Once per wake: tracks that finished opening, the pin's state, what
    /// others asked for, and the record of what plays.
    pub fn sync_player(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for image in self.player.retired.drain(..) {
            cx.drop_image(image, Some(window));
        }
        // What plays from a volume about to be let go of ends, as at its
        // end: the file it holds open would keep the volume busy (ADR-149).
        // The queue keeps that volume's tracks, stepped over meanwhile, so
        // what follows is not opened there either, and they are there again
        // once the volume stays.
        let (letting, version) = self.app.letting_go_now();
        if self.player.letting_seen != version {
            self.player.letting_seen = version;
            let mode = self.prefs.player.continue_with;
            let ends = self.player.pinned.as_mut().and_then(|pinned| {
                pinned.held_back = letting;
                (!pinned.ended && pinned.is_held_back(&pinned.path)).then(|| pinned.upcoming(mode))
            });
            match ends {
                None => {}
                // As a step does: what was opening is late.
                Some(Some(next)) => {
                    self.player.generation += 1;
                    self.player.stepping = 1;
                    self.pinned_open(next);
                    cx.notify();
                }
                Some(None) => {
                    self.pin_gone();
                    cx.notify();
                }
            }
        }
        while let Ok((track, file, image)) = self.player.cover_rx.try_recv() {
            if let Some((wanted, cover)) = &mut self.player.cover
                && *wanted == track
            {
                *cover = Some(file);
            }
            if let Some(pinned) = &mut self.player.pinned
                && pinned.path == track
                && !pinned.video
            {
                pinned.set_cover(
                    crate::thumbs::to_render_image(&image),
                    &mut self.player.retired,
                );
                cx.notify();
            }
        }
        while let Ok((current, paths)) = self.player.queue_rx.try_recv() {
            if let Some(pinned) = &mut self.player.pinned
                && pinned.path == current
                && let Some(index) = paths.iter().position(|path| *path == current)
            {
                (pinned.queue, pinned.index) = (paths.into(), index);
                pinned.reorder(self.prefs.player.continue_with);
                cx.notify();
            }
        }
        let mut gone = Vec::new();
        while let Ok(opened) = self.player.rx.try_recv() {
            if opened.generation != self.player.generation {
                opened.lifetime.cancel();
                continue;
            }
            if let Some(start) = opened.start {
                match opened.session {
                    Ok(Some(session)) => {
                        self.pin_started(
                            session,
                            opened.lifetime,
                            opened.path,
                            start,
                            opened.video,
                            cx,
                        );
                    }
                    Ok(None) => {
                        opened.lifetime.cancel();
                        self.set_status(cannot_play(), true, cx);
                    }
                    Err(error) => {
                        opened.lifetime.cancel();
                        self.set_status(Words::of_error(error), true, cx);
                    }
                }
                continue;
            }
            let Some(pinned) = &mut self.player.pinned else {
                opened.lifetime.cancel();
                continue;
            };
            match opened.session {
                Ok(Some(session)) => {
                    let _ = session.control(Control::Volume(pinned.state.volume));
                    // Opened while the window is not shown: no frames until
                    // it is (`Shell::media_shown`).
                    if !self.preview.window_shown {
                        let _ = session.control(Control::Frames(false));
                    }
                    // Taken up where a plan took it, as it was: playing
                    // or paused.
                    match opened.resume {
                        Some(taken) => {
                            let _ = session.control(Control::Seek(taken.at));
                            let _ = session.control(Control::Play(taken.playing));
                        }
                        None => {
                            let _ = session.control(Control::Play(true));
                        }
                    }
                    let old = std::mem::replace(&mut pinned.lifetime, opened.lifetime);
                    old.cancel();
                    pinned.session = session;
                    pinned.queued = None;
                    pinned.taken = None;
                    pinned.ended = false;
                    if let Some(index) = pinned.queue.iter().position(|t| *t == opened.path) {
                        pinned.index = index;
                    }
                    pinned.path = opened.path;
                    // What it is, as read where it was opened: a queue made
                    // by names (`folder_queue`) may hold a film its name
                    // called music (a Theora `.ogg`).
                    let became_film = opened.video && !pinned.video;
                    pinned.video = opened.video;
                    pinned.state = Playback {
                        volume: pinned.state.volume,
                        ..Playback::default()
                    };
                    // Another track: its own cover comes when found.
                    pinned.set_cover(None, &mut self.player.retired);
                    pinned.set_frame(None, &mut self.player.retired);
                    if became_film {
                        self.dock_for(true);
                    }
                    // The panel shows the track with no session, its own
                    // taken by a plan: it asks again, and shows the pin's.
                    if self.preview.media.session.is_none()
                        && self.preview.playing_path().as_ref()
                            == self.player.pinned.as_ref().map(|pinned| &pinned.path)
                    {
                        self.cancel_preview(window, cx);
                        self.preview.phase = crate::preview::PreviewPhase::Queued;
                    }
                }
                Ok(None) => {
                    opened.lifetime.cancel();
                    self.let_go_of_ended_pin();
                    self.set_status(cannot_play(), true, cx);
                }
                Err(_) if opened.gone => {
                    opened.lifetime.cancel();
                    gone.push(opened.path);
                }
                Err(error) => {
                    opened.lifetime.cancel();
                    self.let_go_of_ended_pin();
                    self.set_status(Words::of_error(error), true, cx);
                }
            }
            cx.notify();
        }
        for track in gone {
            self.pass_gone(track, window, cx);
        }
        self.take_followed(window, cx);

        // The pin went on to the file the preview shows with a player of
        // its own (a start from the files, a step of the dock): the preview
        // asks again and shows the pin's (`show_pinned`), never a second
        // player for one file.
        if let Some(pinned) = &self.player.pinned
            && self.preview.media.session.is_some()
            && !self.preview_is_pinned()
            && self.preview.playing_path().as_ref() == Some(&pinned.path)
        {
            self.cancel_preview(window, cx);
            self.preview.phase = crate::preview::PreviewPhase::Queued;
            cx.notify();
        }

        // The panel pulls the updates of a session it shows; otherwise the
        // pin does. One reader, so no update is split between two.
        let shown = self.preview_is_pinned();
        let mode = self.prefs.player.continue_with;
        let mut finished = false;
        let mut failed = None;
        let mut taken = None;
        let mut follow = None;
        if let Some(pinned) = &mut self.player.pinned {
            pinned.keep_order(mode);
            // Gapless: the session is told the next track ahead of time and
            // switches to it at the sample boundary; the pin only follows.
            let next = pinned.upcoming(mode);
            if pinned.queued != next {
                pinned.queued = next;
                if let Err(error) = pinned
                    .session
                    .play_next(next.map(|index| pinned.queue[index].clone()))
                {
                    // It opens the next track itself at the end, with a gap.
                    tracing::debug!("no gapless hand-over: {error:#}");
                }
            }
            if shown {
                pinned.state = self.preview.media.state.clone();
                if let Some(path) = self.preview.media.advanced.take() {
                    pinned.advance(&path);
                    follow = Some(pinned.path.clone());
                }
            } else {
                pinned.recycled.give_back(&*pinned.session);
                let update = pinned.session.take_update();
                if let Some(state) = update.state {
                    finished = state.ended() && !pinned.state.ended();
                    pinned.state = state;
                    cx.notify();
                }
                if let Some(path) = update.advanced {
                    pinned.advance(&path);
                    pinned.set_frame(None, &mut self.player.retired);
                    cx.notify();
                }
                // A film's frames go to the dock while the panel shows
                // something else; the slot is bounded by the worker.
                if let Some(frame) = update
                    .frame
                    .filter(|_| pinned.video)
                    .and_then(crate::media::frame_image)
                {
                    pinned.set_frame(Some(frame), &mut self.player.retired);
                    cx.notify();
                }
                failed = update.error;
                taken = update.taken;
            }
        }
        if let Some(plan) = taken {
            self.pin_taken(plan, window, cx);
        }
        // The icon follows the track, whichever way the track changed.
        if let Some(pinned) = &mut self.player.pinned
            && pinned
                .icon
                .as_ref()
                .is_none_or(|(of, _)| *of != pinned.path)
        {
            let icon = pinned
                .path
                .file_name()
                .and_then(|name| self.icons.for_name(name, 48));
            pinned.icon = Some((pinned.path.clone(), icon));
        }
        if shown
            && std::mem::take(&mut self.player.fullscreen_wanted)
            && self.preview.fullscreen.is_none()
        {
            self.preview_fullscreen(window, cx);
        }
        // The panel showed the track that ended: it shows the next, as a
        // step would, and the list selects it.
        if let Some(path) = follow {
            self.select_track(&path, window, cx);
        }
        if let Some(error) = failed {
            self.set_pin(None);
            self.set_status(error, true, cx);
        } else if finished && mode != Continue::Stop {
            self.player_step(1, window, cx);
        }

        // Started here, however it was (a key, the dock, the desktop's
        // controls, the next track): the player is this window's, and what
        // another window plays pauses (ADR-122).
        let plays = self.plays_here();
        if plays && !self.player.seen.window {
            crate::finishing::claim_player(cx, self.window_id);
        }
        self.player.seen.window = plays;

        // The desktop's controls (media keys, MPRIS) steer the window that
        // played last, else the one in use.
        if crate::finishing::steers_player(cx, self.window_id) {
            for request in self.app.player.take_requests() {
                self.player_request(request, window, cx);
            }
        }
        // The dock's popups go with the dock: they steer the pin from there.
        if !self.dock_shown()
            && self
                .toolbar_menu
                .as_ref()
                .is_some_and(|menu| crate::dock::owns(menu.kind))
        {
            self.close_popup(window, cx);
            cx.notify();
        }
        self.follow_outside(window, cx);
        self.watch_pin();
        self.publish_now_playing(cx);
        self.mark_playing(cx);
    }

    /// ↑ and ↓ over the player: the volume, a step at a time, of whatever
    /// the transport keys steer (the pinned track, else the panel's audio).
    pub fn player_volume_by(&mut self, delta: f64, cx: &mut Context<Self>) {
        if let Some(of) = self.steered_volume() {
            self.step_volume(of, delta, cx);
        }
    }

    /// The dock's seek bar being dragged: the knob follows the pointer and
    /// the session is told where on release.
    pub fn player_scrub(&mut self, phase: &str, fraction: f32, cx: &mut Context<Self>) {
        let Some(pinned) = &mut self.player.pinned else {
            return;
        };
        let Some(duration) = pinned.state.duration.filter(|_| pinned.state.seekable) else {
            return;
        };
        let seconds = f64::from(fraction.clamp(0., 1.)) * duration;
        if let Some(seconds) = crate::media::scrub(&mut pinned.scrub, Some(phase), seconds) {
            pinned.state.position = seconds;
            let _ = pinned.session.control(Control::Seek(seconds));
        }
        cx.notify();
    }

    /// What plays, which requests go to (`ui.player`, the palette's Player
    /// rows, the desktop's media keys), and its state: the pin's, else the
    /// panel's, a film's as a track's (issue #36). What the desktop is told
    /// plays is the panel's track alone (`publish_now_playing`).
    fn playing(&self) -> Option<(Arc<dyn MediaSession>, &Playback)> {
        if let Some(pinned) = &self.player.pinned {
            return Some((Arc::clone(&pinned.session), &pinned.state));
        }
        let session = self.preview.media.session.as_ref()?;
        Some((Arc::clone(session), &self.preview.media.state))
    }

    pub fn player_request(
        &mut self,
        request: PlayerRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((session, state)) = self.playing() else {
            return;
        };
        let (position, playing, seekable) = (state.position, state.playing(), state.seekable);
        let muted = state.muted;
        // The player the preview shows, steered from elsewhere (the
        // palette, the desktop's media keys): the user is at it.
        let steers = matches!(
            request,
            PlayerRequest::Play
                | PlayerRequest::Pause
                | PlayerRequest::PlayPause
                | PlayerRequest::SeekBy(_)
                | PlayerRequest::SeekTo(_)
        );
        if steers && (self.player.pinned.is_none() || self.preview_is_pinned()) {
            self.preview.media.take_up();
        }
        let control = match request {
            PlayerRequest::Play => Some(Control::Play(true)),
            PlayerRequest::Pause => Some(Control::Play(false)),
            PlayerRequest::PlayPause => Some(Control::Play(!playing)),
            PlayerRequest::SeekBy(seconds) if seekable => {
                Some(Control::Seek((position + seconds).max(0.)))
            }
            PlayerRequest::SeekTo(seconds) if seekable => Some(Control::Seek(seconds)),
            // As every volume moves (`Shell::set_volume`): shown at once, and
            // heard, unmuted.
            PlayerRequest::Volume(volume) => {
                if let Some(of) = self.steered_volume() {
                    self.set_volume(of, volume, cx);
                }
                return;
            }
            PlayerRequest::Mute => Some(Control::Mute(!muted)),
            // Rate changes are seeks; a stream that cannot seek keeps 1×.
            PlayerRequest::Rate(rate) if seekable => Some(Control::Rate(rate)),
            PlayerRequest::Audio(track) => Some(Control::Audio(track)),
            PlayerRequest::Subtitle(track) => Some(Control::Subtitle(track)),
            PlayerRequest::SeekBy(_) | PlayerRequest::SeekTo(_) | PlayerRequest::Rate(_) => None,
            PlayerRequest::Fullscreen => return self.player_fullscreen(window, cx),
            PlayerRequest::Next => return self.player_step(1, window, cx),
            PlayerRequest::Previous => return self.player_step(-1, window, cx),
            PlayerRequest::Stop => {
                let _ = session.control(Control::Play(false));
                self.player.engaged = None;
                if self.preview_is_pinned() {
                    // The panel shows this very session: it goes back to
                    // being a preview rather than ending under the user.
                    self.unpin_preview();
                    return cx.notify();
                }
                self.set_pin(None);
                return cx.notify();
            }
            PlayerRequest::Raise => {
                window.activate_window();
                return self.player_reveal(window, cx);
            }
        };
        if let Some(control) = control.filter(Control::valid) {
            if self.player.pinned.is_none() {
                // The panel's player, the panel's way: starting pins it.
                return self.media_send(control, cx);
            }
            if let Err(error) = session.control(control) {
                self.set_status(skwir_core::words::Words::of_error(error), true, cx);
            }
            cx.notify();
        }
    }

    /// A film on the whole screen, which is the preview's: one the preview
    /// shows goes there at once; a pinned one elsewhere (the dock, the
    /// footer's strip) is shown in the preview first (`player_reveal`) and
    /// goes there once the preview shows it (`fullscreen_wanted`). Music
    /// has nothing to show.
    pub fn player_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview.fullscreen.is_some() || self.preview_is_pinned() {
            if !self.media_is_audio() {
                self.preview_fullscreen(window, cx);
            }
            return;
        }
        if self
            .player
            .pinned
            .as_ref()
            .is_some_and(|pinned| pinned.video)
        {
            self.player.fullscreen_wanted = true;
            self.player_reveal(window, cx);
        }
    }

    /// Show the playing track: Preview on, where it is seen as it plays,
    /// and in the pane its folder, the file selected. A press of the
    /// user's (the pin's title or picture, the footer's strip, the
    /// desktop's Raise), so it may turn the switch (ADR-058, decision 8).
    pub fn player_reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self
            .player
            .pinned
            .as_ref()
            .map(|pinned| pinned.path.clone())
        {
            self.preview_switch_on(window, cx);
            self.reveal_path(self.pane, &path, window, cx);
        }
    }

    fn publish_now_playing(&mut self, cx: &gpui::App) {
        let pinned = self.player.pinned.is_some();
        if !pinned {
            let path = self.preview.playing_path();
            let playing = self.preview.media.state.playing() && self.media_is_audio();
            if playing && !self.player.seen.preview {
                self.player.engaged = path;
            } else if self.player.engaged != path {
                self.player.engaged = None;
            }
            self.player.seen.preview = playing;
        }
        // One window speaks to the desktop's controls: the one they steer.
        // Another's paused track would cover what plays there.
        if !crate::finishing::steers_player(cx, self.window_id) {
            self.player.published = false;
            return;
        }
        let announced = pinned || self.player.engaged.is_some();
        let track = match &self.player.pinned {
            Some(pin) => Some(pin.path.clone()),
            None => self.player.engaged.clone(),
        };
        match (&track, &self.player.cover) {
            (Some(track), Some((known, _))) if track == known => {}
            (Some(track), _) => self.request_cover(track.clone()),
            (None, _) => self.player.cover = None,
        }
        let cover = self
            .player
            .cover
            .as_ref()
            .and_then(|(_, file)| file.clone());
        let now = self.playing().filter(|_| announced).map(|(_, state)| {
            let mode = self.prefs.player.continue_with;
            let (path, can_previous, can_next) = if let Some(pin) = &self.player.pinned {
                (
                    pin.path.clone(),
                    pin.can_step(-1, mode),
                    pin.can_step(1, mode),
                )
            } else {
                let (previous, next) = self.track_neighbours();
                (
                    self.preview.playing_path().unwrap_or_default(),
                    previous,
                    next,
                )
            };
            NowPlaying {
                title: crate::media::track_title(state, &path),
                path,
                artist: state.artist.clone(),
                album: state.album.clone(),
                status: state.status,
                position: state.position,
                at: Instant::now(),
                rate: state.rate,
                duration: state.duration,
                volume: state.volume,
                can_next,
                can_previous,
                can_seek: state.seekable,
                cover: cover.clone(),
                pinned,
            }
        });
        if now.is_some() || self.player.published {
            self.player.published = now.is_some();
            let before = self.app.player.revision();
            self.app.player.publish(now);
            // The other windows mark what plays too: a change they are
            // told of (a track, playing or paused, not the position
            // running on) wakes them.
            if self.app.player.revision() != before && crate::finishing::window_count(cx) > 1 {
                self.app.wake();
            }
        }
    }
}

/// The pin in the last pane's footer while the panel is closed and the dock
/// with it (`PinPlace::Strip`): what plays, and the three controls that
/// matter. Its title shows the track, in the preview.
pub fn render_status(shell: &Shell, theme: &Theme, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let pinned = shell
        .player
        .pinned
        .as_ref()
        .filter(|_| shell.pin_place() == Some(PinPlace::Strip))?;
    let state = &pinned.state;
    let title = crate::media::track_title(state, &pinned.path);
    let title = if state.artist.is_empty() {
        title
    } else {
        words!(
            player_title_artist = "{ $title } · { $artist }",
            title = title,
            artist = state.artist.clone(),
            note = "The player pinned to the window: the track's title, then who plays it, both as the file's tags say them."
        )
        .say()
    };
    Some(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .max_w(sized(420.))
            .text_color(theme.text)
            // Previous, play and next keep their order in every language,
            // as media's controls do (`sides`); the title follows them.
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .left_to_right()
                    .child(
                        request(
                            "pin-previous",
                            "skip-previous",
                            &crate::media::previous_track(),
                            "previous",
                        )
                        .enabled(pinned.can_step(-1, shell.prefs.player.continue_with))
                        .render(shell, cx),
                    )
                    .child(
                        request(
                            "pin-play",
                            if state.playing() { "pause" } else { "play" },
                            &crate::media::play_pause(),
                            "play_pause",
                        )
                        .render(shell, cx),
                    )
                    .child(
                        request("pin-next", "skip-next", &crate::media::next_track(), "next")
                            .enabled(pinned.can_step(1, shell.prefs.player.continue_with))
                            .render(shell, cx),
                    ),
            )
            .child(
                crate::elements::clip::clipped_with(
                    div()
                        .id("pin-title")
                        .min_w_0()
                        .px_1()
                        .rounded_md()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis_middle()
                        .cursor_pointer()
                        .hover(|d| d.bg(theme.hover)),
                    title,
                    Some(crate::dock::reveal_tip().say().into()),
                )
                .on_click(cx.listener(|this, _, window, cx| this.player_reveal(window, cx))),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(theme.text_muted)
                    .child(crate::media::time(state.position)),
            )
            .child(
                request(
                    "pin-stop",
                    "close",
                    &words!(
                        player_stop = "Stop and let go",
                        note = "A button of the player pinned to the window: stop playing and close it."
                    ),
                    "stop",
                )
                .render(shell, cx),
            )
            .into_any_element(),
    )
}

/// A button of the pin's transport: it sends `what` as a `PlayerRequest`,
/// the same the desktop's media keys send, from the dock and the footer's strip.
pub(crate) fn request(id: &'static str, icon: &'static str, tip: &Words, what: &str) -> Button {
    Button::new(id, icon, tip.clone(), "ui.player").args(serde_json::json!({ "request": what }))
}

/// A track nothing here plays.
fn cannot_play() -> Words {
    words!(
        player_cannot_play = "This track cannot be played here",
        note = "The player was asked to play a file no player of this system takes."
    )
}

#[cfg(test)]
mod tests {
    use super::{
        AfterTaken, Continue, Fate, Finished, PanelWent, PinPlace, Pinned, after_taken, renamed_to,
        shuffled, step,
    };
    use skwir_core::op::PlanId;
    use std::collections::{HashMap, VecDeque};
    use std::path::PathBuf;

    struct Silent;

    impl skwir_core::media::MediaSession for Silent {
        fn control(&self, _: skwir_core::media::Control) -> anyhow::Result<()> {
            Ok(())
        }
        fn take_update(&self) -> skwir_core::media::Update {
            skwir_core::media::Update::default()
        }
    }

    fn track(name: &str) -> PathBuf {
        PathBuf::from("/music/it's an album").join(name)
    }

    /// A pin playing the `index`th of `names`, shuffled along `order`.
    fn pin(names: &[&str], index: usize, order: &[usize]) -> Pinned {
        let queue: Vec<PathBuf> = names.iter().map(|name| track(name)).collect();
        Pinned {
            session: std::sync::Arc::new(Silent),
            queued: Some(index + 1),
            lifetime: skwir_core::CancelToken::new(),
            state: skwir_core::media::Playback::default(),
            path: queue[index].clone(),
            queue: queue.into(),
            index,
            order: order.to_vec(),
            video: false,
            cover: None,
            frame: None,
            recycled: crate::media::Recycled::default(),
            scrub: None,
            icon: None,
            taken: None,
            ended: false,
            held_back: Vec::new(),
        }
    }

    fn went(moves: &[(&str, Option<&str>)]) -> HashMap<PathBuf, Option<PathBuf>> {
        moves
            .iter()
            .map(|(from, to)| (track(from), to.map(track)))
            .collect()
    }

    fn names(pin: &Pinned) -> Vec<String> {
        pin.queue
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    /// The pin follows its tracks through what a plan did: the one played,
    /// moved, plays on where it went; what was taken away leaves the queue;
    /// the track to go on with is told again by where it is now.
    #[test]
    fn the_pin_follows_its_tracks_where_they_went() {
        let mut moved = pin(&["a.ogg", "b.ogg", "c.ogg"], 1, &[]);
        let fate = moved.follow(
            &went(&[("b.ogg", Some("b é.ogg")), ("c.ogg", None)]),
            Continue::Next,
        );
        assert_eq!(fate, Fate::Moved);
        assert_eq!((moved.path.clone(), moved.index), (track("b é.ogg"), 1));
        assert_eq!(names(&moved), ["a.ogg", "b é.ogg"]);
        assert_eq!(moved.queued, None, "told again");

        let mut same = pin(&["a.ogg", "b.ogg"], 0, &[]);
        let fate = same.follow(&went(&[("b.ogg", Some("c.ogg"))]), Continue::Stop);
        assert_eq!((fate, same.path.clone()), (Fate::Same, track("a.ogg")));
        assert_eq!(names(&same), ["a.ogg", "c.ogg"]);
    }

    /// While a drive is about to be let go of (ADR-149), the pin steps
    /// over its tracks, Next and Previous, the queue's order and a
    /// shuffle's alike, so nothing is opened there; they stay in the
    /// queue, there again once the drive stays.
    #[test]
    fn a_pin_steps_over_a_volume_let_go_of_and_keeps_its_tracks() {
        let drive = PathBuf::from("/run/media/me/it's USB");
        let on_drive = |name: &str| drive.join(name);
        let pinned = |paths: Vec<PathBuf>, index: usize, order: &[usize]| {
            let mut pinned = pin(&["a.ogg"], 0, order);
            pinned.path = paths[index].clone();
            pinned.queue = paths.into();
            pinned.index = index;
            pinned
        };
        // An album on the drive: nothing follows its track there.
        let mut album = pinned(
            vec![on_drive("1.ogg"), on_drive("2.ogg"), on_drive("3.ogg")],
            0,
            &[],
        );
        assert_eq!(album.upcoming(Continue::Next), Some(1));
        album.held_back = vec![drive.clone()];
        assert!(album.is_held_back(&album.path.clone()));
        assert_eq!(album.upcoming(Continue::Next), None);
        assert_eq!(names(&album), ["1.ogg", "2.ogg", "3.ogg"], "kept");
        // Mixed: the next elsewhere, both ways.
        let mut mixed = pinned(
            vec![
                track("a.ogg"),
                on_drive("2.ogg"),
                track("b.ogg"),
                on_drive("4.ogg"),
                track("c.ogg"),
            ],
            2,
            &[],
        );
        mixed.held_back = vec![drive.clone()];
        assert!(!mixed.is_held_back(&mixed.path.clone()));
        assert_eq!(mixed.step_target(1, Continue::Next), Some(4));
        assert_eq!(mixed.step_target(-1, Continue::Next), Some(0));
        assert_eq!(mixed.upcoming(Continue::Stop), None);
        // A shuffle walks its own order, stepping over the drive alike.
        let mut shuffled = pinned(mixed.queue.to_vec(), 2, &[2, 3, 1, 4, 0]);
        shuffled.held_back = vec![drive.clone()];
        assert_eq!(shuffled.step_target(1, Continue::Shuffle), Some(4));
        assert_eq!(shuffled.step_target(-1, Continue::Shuffle), None);
        // The drive stays: its tracks follow again, none taken away.
        mixed.held_back.clear();
        assert_eq!(mixed.step_target(1, Continue::Next), Some(3));
        assert_eq!(names(&mixed).len(), 5);
    }

    /// Another program's rename moves the pin when it renames the name the
    /// pin was listed as, never another name of its file (a hard link).
    #[test]
    fn a_rename_of_another_name_of_the_file_leaves_the_pin() {
        use skwir_core::{EntryId, FileId};
        let file = FileId { dev: 1, ino: 7 };
        let folder = FileId { dev: 1, ino: 2 };
        let name = |name: &str| EntryId::in_folder(file, folder, name.as_ref());
        let (playing, link) = (name("it's a song.ogg"), name("a link's name.ogg"));
        let moved = name("it's the song.ogg");
        assert_eq!(playing.file, link.file, "one file, two names");
        let renames = [(link, name("another.ogg"))];
        assert_eq!(renamed_to(playing, renames.into_iter()), None);
        let renames = [(link, name("another.ogg")), (playing, moved)];
        assert_eq!(renamed_to(playing, renames.into_iter()), Some(moved));
    }

    /// A plan that took the track's file ends the session and the plan,
    /// told in either order (ADR-136): its end followed first, a track it
    /// took away has the pin go on past it, and the session's word that
    /// follows takes up nothing (the deleted track, or the one the pin went
    /// on to, from where the deleted one stood); a track it left or moved is
    /// taken up again; its end not followed yet, the pin waits for it.
    #[test]
    fn a_plan_s_end_and_its_taking_are_told_in_either_order() {
        let mut deleted = pin(&["a.ogg", "b.ogg", "c.ogg"], 1, &[]);
        let fate = deleted.follow(&went(&[("b.ogg", None)]), Continue::Next);
        let ended = |plan, pin| Finished {
            plan: PlanId(plan),
            pin,
            panel: PanelWent::Left,
        };
        let finished = VecDeque::from([ended(1, Some(fate)), ended(2, Some(Fate::Same))]);
        assert_eq!(after_taken(&finished, PlanId(1)), AfterTaken::WentOn);
        assert_eq!(after_taken(&finished, PlanId(2)), AfterTaken::TakenUp);
        let closed = VecDeque::from([ended(3, Some(Fate::Gone)), ended(4, None)]);
        assert_eq!(after_taken(&closed, PlanId(3)), AfterTaken::WentOn);
        assert_eq!(after_taken(&closed, PlanId(4)), AfterTaken::TakenUp);
        let moved = VecDeque::from([ended(5, Some(Fate::Moved))]);
        assert_eq!(after_taken(&moved, PlanId(5)), AfterTaken::TakenUp);
        assert_eq!(after_taken(&moved, PlanId(6)), AfterTaken::Waits);
    }

    /// The track played, taken away, ends as if it had played to its end:
    /// the next of those left follows it where Continue says one does,
    /// along the shuffle's order while shuffling; else nothing does.
    #[test]
    fn a_track_taken_away_ends_as_if_it_had_played_to_its_end() {
        let taken = went(&[("b.ogg", None), ("c.ogg", None)]);
        let mut next = pin(&["a.ogg", "b.ogg", "c.ogg", "d.ogg"], 1, &[]);
        assert_eq!(next.follow(&taken, Continue::Next), Fate::Next(1));
        assert_eq!(names(&next), ["a.ogg", "d.ogg"]);
        assert_eq!(next.index, 1);

        let mut stop = pin(&["a.ogg", "b.ogg", "c.ogg", "d.ogg"], 1, &[]);
        assert_eq!(stop.follow(&taken, Continue::Stop), Fate::Gone);

        let mut last = pin(&["a.ogg", "b.ogg", "c.ogg"], 1, &[]);
        assert_eq!(
            last.follow(&taken, Continue::Next),
            Fate::Gone,
            "none after"
        );

        // Shuffled b, d, a, c: b and d gone, a follows, the order kept.
        let mut shuffle = pin(&["a.ogg", "b.ogg", "c.ogg", "d.ogg"], 1, &[1, 3, 0, 2]);
        let taken = went(&[("b.ogg", None), ("d.ogg", None)]);
        assert_eq!(shuffle.follow(&taken, Continue::Shuffle), Fate::Next(0));
        assert_eq!(names(&shuffle), ["a.ogg", "c.ogg"]);
        assert_eq!(shuffle.order, [0, 1]);
    }

    /// A track the pin went to and found gone leaves the queue, and the
    /// pin goes on past it the way it went: Next past it, Previous before
    /// it, along the shuffle's order while shuffling; none past the end.
    #[test]
    fn a_track_found_gone_is_passed_the_way_the_pin_went() {
        let mut next = pin(&["a.ogg", "b.ogg", "c.ogg", "d.ogg"], 1, &[]);
        assert_eq!(next.pass(&track("c.ogg"), 1, Continue::Next), Some(2));
        assert_eq!(names(&next), ["a.ogg", "b.ogg", "d.ogg"]);
        assert_eq!((next.index, next.path.clone()), (1, track("b.ogg")));

        let mut back = pin(&["a.ogg", "b.ogg", "c.ogg", "d.ogg"], 2, &[]);
        assert_eq!(back.pass(&track("b.ogg"), -1, Continue::Stop), Some(0));
        assert_eq!(back.index, 1, "c, where it is now");

        let mut last = pin(&["a.ogg", "b.ogg", "c.ogg"], 1, &[]);
        assert_eq!(last.pass(&track("c.ogg"), 1, Continue::Next), None);
        assert_eq!(names(&last), ["a.ogg", "b.ogg"]);

        // Shuffled c, a, d, b: a gone, d follows c.
        let mut shuffle = pin(&["a.ogg", "b.ogg", "c.ogg", "d.ogg"], 2, &[2, 0, 3, 1]);
        assert_eq!(shuffle.pass(&track("a.ogg"), 1, Continue::Shuffle), Some(2));
        assert_eq!(names(&shuffle), ["b.ogg", "c.ogg", "d.ogg"]);
        assert_eq!(shuffle.order, [1, 2, 0]);
    }

    /// What the pin plays is a film by the type its bytes say where the
    /// name does not settle it: an `.ogg` holding Theora is a film, one
    /// holding Vorbis music, a link typed as what it leads to. The free
    /// desktops' reading (ADR-035): a Mac's and Windows' own types say an
    /// `.ogg` is audio, which comes first there (ADR-037), as Xiph names a
    /// film `.ogv`.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_film_is_told_by_its_bytes_where_its_name_is_ambiguous() {
        let dir = tempfile::tempdir().unwrap();
        let ogg = |name: &str, codec: &[u8]| {
            // An Ogg page's header, then the first packet's codec at 28.
            let mut bytes = b"OggS".to_vec();
            bytes.resize(28, 0);
            bytes.extend_from_slice(codec);
            bytes.resize(64, 0);
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let film = ogg("clip.ogg", b"\x80theora");
        let song = ogg("song.ogg", b"\x01vorbis");
        let video =
            |path: &std::path::Path| super::plays_video(&super::request_for(path, 0).unwrap());
        assert!(video(&film), "Theora in an .ogg is a film");
        assert!(!video(&song), "Vorbis in an .ogg is music");
        #[cfg(unix)]
        {
            let link = dir.path().join("trailer");
            std::os::unix::fs::symlink(&film, &link).unwrap();
            assert!(video(&link), "a link is what it leads to");
        }
    }

    #[test]
    fn the_pin_is_drawn_in_one_place_whatever_the_switches() {
        for has_it in [false, true] {
            // Both switches off: the footer's strip.
            assert_eq!(PinPlace::of(false, false, has_it), PinPlace::Strip);
            // Properties alone plays nothing: the dock under it, the
            // track selected or not.
            assert_eq!(PinPlace::of(true, false, has_it), PinPlace::Dock);
        }
        // Preview on: the preview's player for the track, else the dock.
        assert_eq!(PinPlace::of(true, true, true), PinPlace::Preview);
        assert_eq!(PinPlace::of(true, true, false), PinPlace::Dock);
    }

    #[test]
    fn a_shuffle_plays_every_track_once_starting_with_the_one_playing() {
        for first in [0, 3, 7] {
            let order = shuffled(8, first);
            assert_eq!(order[0], first);
            let mut sorted = order.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, (0..8).collect::<Vec<_>>());
        }
        assert_eq!(shuffled(1, 0), vec![0]);
        assert!(shuffled(0, 0).is_empty());
    }

    #[test]
    fn previous_goes_back_the_way_next_came() {
        let order = [2, 0, 3, 1];
        let shuffle = Continue::Shuffle;
        assert_eq!(step(4, &order, 2, 1, shuffle), Some(0));
        assert_eq!(step(4, &order, 0, 1, shuffle), Some(3));
        assert_eq!(step(4, &order, 3, -1, shuffle), Some(0));
        assert_eq!(step(4, &order, 2, -1, shuffle), None);
        assert_eq!(step(4, &order, 1, 1, shuffle), None);
    }

    #[test]
    fn without_a_shuffle_steps_follow_the_queue() {
        for mode in [Continue::Stop, Continue::Next] {
            assert_eq!(step(4, &[], 1, 1, mode), Some(2));
            assert_eq!(step(4, &[], 3, 1, mode), None);
            assert_eq!(step(4, &[], 0, -1, mode), None);
        }
        // An order drawn over another queue is not walked.
        assert_eq!(step(4, &[1, 0], 1, 1, Continue::Shuffle), Some(2));
    }

    #[test]
    fn modes_round_trip_through_the_setting() {
        for mode in Continue::ALL {
            assert_eq!(Continue::parse(mode.key()), mode);
        }
        assert_eq!(Continue::parse("unknown"), Continue::Stop);
    }
}
