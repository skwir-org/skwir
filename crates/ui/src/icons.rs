//! Icon lookup through the platform crate, resolved on a worker and cached
//! per (name, size), and a GPUI `AssetSource` serving absolute filesystem paths so `svg()` works.
//!
//! A theme's icon is one of three kinds (`Kind`), which the worker that
//! finds it reads (`kind_of`):
//!
//! - An icon drawn in KDE's color scheme (its `current-color-scheme`
//!   stylesheet: most of Breeze) names its colors by their part, text,
//!   accent, a state, and leaves them for whoever draws it to fill, as
//!   KDE's icon loader fills them from the palette. Skwir fills them from
//!   the theme (`Ink`) and draws it in full color: drawn as its file says,
//!   it stays dark gray on a dark theme, and drawn in one color, a large
//!   folder's layers (its body in the accent, a flap and a shadow over it)
//!   run into one shape in the text's color.
//! - A symbolic icon (GTK's, by its `-symbolic` name; current Adwaita and
//!   Breeze ship `folder-saved-search` only so) is a shape drawn in the
//!   text's color, as GTK draws it. A named icon the theme has only as one
//!   is used so. The worker keeps its bytes, so drawing it never touches
//!   the disk.
//! - Any other is a picture in its own colors.
//!
//! A full-color SVG icon is rasterized at the size it is drawn, in device
//! pixels rounded up to a few sides (`raster_side`), never at the size its
//! file declares: Adwaita's are 128 px, which `img()` drew at 256 by 256
//! for a 16 px row, filters and all.
//!
//! Where the system draws its own icons (macOS, Windows), a file may have
//! an icon of its own (an application, a shortcut): one picture per file,
//! which GPUI's asset cache and atlas would keep for good. The most drawn
//! lately are kept (`OwnIcons`); the window gives back the others' when a
//! frame begins (`let_go`).

use crate::sides::Sides;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use gpui::{
    AnyElement, Asset, AssetSource, Hsla, ImageCacheError, ImageSource, RenderImage, SharedString,
    Window, div, img, prelude::*, px, svg,
};
use skwir_core::registry::{self, Contributions};
use skwir_core::thumbs::Image;
use skwir_core::words::{Size, Words};
use skwir_core::{App, Entry, words};
use skwir_platform::system_icons::{self, SystemIcon};
use skwir_platform::{icons, mime};

/// Serves any absolute path on disk. Icon themes live outside the binary.
pub struct FsAssets;

/// Shapes read by the lookup worker, by the path `svg()` asks for.
fn preloaded() -> &'static Mutex<HashMap<String, Arc<[u8]>>> {
    static PRELOADED: std::sync::OnceLock<Mutex<HashMap<String, Arc<[u8]>>>> =
        std::sync::OnceLock::new();
    PRELOADED.get_or_init(Mutex::default)
}

/// Whether `path` is a symbolic icon: a shape drawn in the text color.
pub fn is_symbolic(path: &Path) -> bool {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| stem.ends_with("-symbolic"))
}

/// A named icon, or its symbolic variant when the theme has only that.
/// Blocks: call it from a worker.
fn lookup_named(name: &str, size: u16) -> Option<PathBuf> {
    icons::lookup(name, size).or_else(|| {
        (!name.ends_with("-symbolic"))
            .then(|| icons::lookup(&format!("{name}-symbolic"), size))
            .flatten()
    })
}

/// What a theme's icon file is, and so how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// In its own colors.
    Picture,
    /// In KDE's color scheme, filled from the theme (`Ink`).
    Scheme,
    /// One color: a symbolic icon.
    Shape,
}

/// What `kind_of` found each theme icon file to be.
fn kinds() -> &'static Mutex<HashMap<PathBuf, Kind>> {
    static KINDS: std::sync::OnceLock<Mutex<HashMap<PathBuf, Kind>>> = std::sync::OnceLock::new();
    KINDS.get_or_init(Mutex::default)
}

/// An icon file larger than this is read no further: drawn as a picture.
const ICON_BYTES: u64 = 1 << 20;

/// What a theme's icon file is (`Kind`): an SVG in KDE's color scheme (its
/// `current-color-scheme` stylesheet), a symbolic one (GTK's, by its name),
/// or a picture. Reads the file the first time, and keeps a shape's bytes
/// for `svg()`: a worker's.
fn kind_of(path: &Path) -> Kind {
    if let Some(known) = known_kind(path) {
        return known;
    }
    let bytes = (is_svg(path) && std::fs::metadata(path).is_ok_and(|m| m.len() <= ICON_BYTES))
        .then(|| std::fs::read(path).ok())
        .flatten();
    let kind = match bytes.as_deref() {
        Some(bytes)
            if bytes
                .windows(b"current-color-scheme".len())
                .any(|w| w == b"current-color-scheme") =>
        {
            Kind::Scheme
        }
        Some(_) if is_symbolic(path) => Kind::Shape,
        _ => Kind::Picture,
    };
    if kind == Kind::Shape
        && let Some(bytes) = bytes
        && let Ok(mut preloaded) = preloaded().lock()
    {
        preloaded.insert(path.to_string_lossy().into_owned(), bytes.into());
    }
    if let Ok(mut kinds) = kinds().lock() {
        kinds.insert(path.to_path_buf(), kind);
    }
    kind
}

/// What `kind_of` found `path` to be, if it has read it. Never blocks.
fn known_kind(path: &Path) -> Option<Kind> {
    kinds().lock().ok()?.get(path).copied()
}

impl AssetSource for FsAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = crate::toolbar::asset(path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        if let Some(bytes) = preloaded().lock().ok().and_then(|p| p.get(path).cloned()) {
            return Ok(Some(Cow::Owned(bytes.to_vec())));
        }
        if !Path::new(path).is_absolute() {
            return Ok(None);
        }
        match std::fs::read(path) {
            Ok(bytes) => Ok(Some(bytes.into())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(std::fs::read_dir(path)?
            .filter_map(|e| Some(e.ok()?.path().to_string_lossy().into_owned().into()))
            .collect())
    }
}

/// What an icon is drawn from: a file of the desktop's icon theme, or the
/// system's own picture, where skwir reads no theme (macOS, Windows:
/// `skwir_platform::system_icons`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Pic {
    /// A theme's icon, in its own colors.
    Theme(Arc<Path>),
    /// A theme's icon in KDE's color scheme, filled from the theme
    /// (`Kind::Scheme`).
    Scheme(Arc<Path>),
    /// A theme's icon drawn as a shape in one color (`Kind::Shape`).
    Shape(Arc<Path>),
    System(Arc<SystemIcon>),
    /// A picture an icon names by its path (a folder's own, ADR-156; an
    /// application's): read once, in its path's lane, and held drawn
    /// (`read_picture`), then drawn from memory at each side, never read
    /// where it is drawn.
    Picture(Arc<Picture>),
}

impl Pic {
    /// A theme's icon file, as `kind_of` read it: blocks the first time.
    fn of_theme(path: PathBuf) -> Pic {
        let kind = kind_of(&path);
        Pic::of_kind(path, kind)
    }

    fn of_kind(path: PathBuf, kind: Kind) -> Pic {
        match kind {
            Kind::Picture => Pic::Theme(path.into()),
            Kind::Scheme => Pic::Scheme(path.into()),
            Kind::Shape => Pic::Shape(path.into()),
        }
    }
}

/// The colors an icon is drawn in: a shape's (`Pic::Shape`) its text's,
/// and what an icon in KDE's color scheme (`Pic::Scheme`) names, filled as
/// KDE's icon loader fills them from the palette: its text (and buttons'
/// text) in the color the caller draws text in there, its background the
/// ground it is drawn on, its accent (and highlight) and states (positive,
/// neutral, negative) the theme's. Straight RGBA, so it keys what is drawn
/// in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ink {
    text: [u8; 4],
    ground: [u8; 4],
    accent: [u8; 4],
    positive: [u8; 4],
    neutral: [u8; 4],
    negative: [u8; 4],
}

impl Ink {
    /// Text in `text`, on the theme's ground.
    pub fn of(theme: &crate::theme::Theme, text: Hsla) -> Ink {
        Ink {
            text: rgba_bytes(text),
            ground: rgba_bytes(theme.bg),
            accent: rgba_bytes(theme.accent),
            positive: rgba_bytes(theme.success),
            neutral: rgba_bytes(theme.warning),
            negative: rgba_bytes(theme.error),
        }
    }

    /// An icon's ink beside text: muted, or on what is chosen the
    /// selection's text on its ground. A raster is drawn in the ink it was
    /// asked in, not the ink of the ground under it (`Chosen`), so a picture
    /// on a chosen row is asked in this one.
    pub fn beside(theme: &crate::theme::Theme, chosen: bool) -> Ink {
        if chosen {
            Ink::of(theme, theme.selection_text).on(theme.selection_bg)
        } else {
            Ink::of(theme, theme.text_muted)
        }
    }

    /// Drawn on `ground` (a chosen row's selection) instead.
    #[must_use]
    pub fn on(self, ground: Hsla) -> Ink {
        Ink {
            ground: rgba_bytes(ground),
            ..self
        }
    }

    /// What a shape is drawn in: the text's color.
    fn tint(&self) -> Hsla {
        let [r, g, b, a] = self.text.map(|c| f32::from(c) / 255.);
        gpui::Rgba { r, g, b, a }.into()
    }

    /// The stylesheet that fills KDE's color scheme with these colors, laid
    /// under the icon's own and winning over it (`!important`).
    fn style_sheet(&self) -> String {
        let css = |[r, g, b, a]: [u8; 4]| format!("rgba({r},{g},{b},{})", f32::from(a) / 255.);
        let rule = |classes: &[&str], color: [u8; 4]| {
            let selector: Vec<String> = classes
                .iter()
                .map(|c| format!(".ColorScheme-{c}"))
                .collect();
            format!("{}{{color:{} !important}}", selector.join(","), css(color))
        };
        [
            rule(&["Text", "ButtonText", "ViewText"], self.text),
            rule(
                &["Background", "ViewBackground", "ButtonBackground"],
                self.ground,
            ),
            rule(&["Accent", "Highlight", "ActiveText"], self.accent),
            rule(&["PositiveText"], self.positive),
            rule(&["NeutralText"], self.neutral),
            rule(&["NegativeText"], self.negative),
        ]
        .concat()
    }
}

/// A color as straight RGBA bytes.
fn rgba_bytes(color: Hsla) -> [u8; 4] {
    let rgba = color.to_rgb();
    let byte = |c: f32| (c.clamp(0., 1.) * 255.).round() as u8;
    [byte(rgba.r), byte(rgba.g), byte(rgba.b), byte(rgba.a)]
}

/// What the inks icons are drawn in read of a theme (`Ink::of`,
/// `Ink::on`): its accent and states, the grounds icons are drawn on (the
/// window's, a chosen row's) and the colors text is drawn in beside them.
/// Only these moving redraws what is drawn in KDE's color scheme
/// (`colors_now`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InkColors {
    accent: [u8; 4],
    positive: [u8; 4],
    neutral: [u8; 4],
    negative: [u8; 4],
    grounds: [[u8; 4]; 2],
    texts: [[u8; 4]; 3],
}

impl InkColors {
    pub fn of(theme: &crate::theme::Theme) -> Self {
        InkColors {
            accent: rgba_bytes(theme.accent),
            positive: rgba_bytes(theme.success),
            neutral: rgba_bytes(theme.warning),
            negative: rgba_bytes(theme.error),
            grounds: [theme.bg, theme.selection_bg].map(rgba_bytes),
            texts: [theme.text, theme.text_muted, theme.selection_text].map(rgba_bytes),
        }
    }
}

impl Ink {
    /// Whether it is one of `colors`' inks: a theme's that draws in them.
    fn is_of(&self, colors: &InkColors) -> bool {
        self.accent == colors.accent
            && self.positive == colors.positive
            && self.neutral == colors.neutral
            && self.negative == colors.negative
            && colors.grounds.contains(&self.ground)
            && colors.texts.contains(&self.text)
    }
}

/// What an icon is looked up by.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Want {
    /// A theme icon name (`user-home`).
    Named(String),
    /// A MIME type's icon; the empty type is the unknown file.
    Mime(String),
    Folder,
    /// A folder that is a place, by its place's icon name
    /// (`folder-download`, `drive-removable-media`): that icon, else a
    /// folder's where the theme or the system has none.
    Place(Arc<str>),
    /// What the system draws itself, where it does: a file's by its
    /// extension or its path.
    System(SystemIcon),
}

/// The icons of the places that are folders, by their folder: what a
/// folder that is a place is drawn with in every view and dialog, as its
/// tab draws it (`tabs::themed`). Built again only when the places change
/// (`IconCache::follow_places`); asked once per folder drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlaceIcons(Arc<HashMap<PathBuf, Arc<str>>>);

impl PlaceIcons {
    /// Of `places`, in their order: a place that stands for its folder
    /// (`Place::is_its_location`: a saved one, of a filter, does not), its
    /// icon, the first of a folder's places winning, as a tab's. A plain
    /// folder's icon (a bookmark's) counts last: it never hides another
    /// place's of the same folder, and still draws the folder as the
    /// sidebar does, before what its own `.directory` names (a server's
    /// folder bookmarked, whose own icon the places do not read).
    pub fn of(places: &[registry::Place]) -> Self {
        let mut by_folder: HashMap<PathBuf, Arc<str>> = HashMap::new();
        for place in places {
            let Some(icon) = place.icon.as_deref() else {
                continue;
            };
            if !place.is_its_location() {
                continue;
            }
            if let Some(folder) = place.location.path() {
                match by_folder.entry(folder) {
                    std::collections::hash_map::Entry::Vacant(at) => {
                        at.insert(Arc::from(icon));
                    }
                    std::collections::hash_map::Entry::Occupied(mut at)
                        if &**at.get() == "folder" && icon != "folder" =>
                    {
                        at.insert(Arc::from(icon));
                    }
                    std::collections::hash_map::Entry::Occupied(_) => {}
                }
            }
        }
        PlaceIcons(Arc::new(by_folder))
    }

    /// The icon of the place at `folder`.
    fn at(&self, folder: &Path) -> Option<Arc<str>> {
        self.0.get(folder).cloned()
    }

    /// The icon of the place `e`, a folder at `path`, is (`of_paths`).
    fn of_folder(&self, e: &Entry, path: Option<&Path>) -> Option<Arc<str>> {
        if !e.is_dir() || self.0.is_empty() {
            return None;
        }
        self.of_paths(path, leads_to(e))
    }

    /// The icon of the place at `own`, else at `leads_to`: a link that is
    /// a place itself (a user folder linked to another disk) is drawn as
    /// its place, else as the place it leads to, with its link's mark
    /// (`Link::of`).
    fn of_paths(&self, own: Option<&Path>, leads_to: Option<&Path>) -> Option<Arc<str>> {
        own.and_then(|own| self.at(own))
            .or_else(|| leads_to.and_then(|to| self.at(to)))
    }
}

/// Where the link `e` leads, resolved; `None` for what is no link.
fn leads_to(e: &Entry) -> Option<&Path> {
    e.target.as_ref()?.path.as_deref()
}

/// The side, in pixels, a picture an icon names by its path is held
/// drawn within: the largest an icon is rasterized at (`RASTER_SIDES`).
const PICTURE_HELD: u32 = RASTER_SIDES[RASTER_SIDES.len() - 1];

/// The file a picture was read from, as it was then: what its pixels
/// depend on, so one replaced (a better scan saved over it) is read again
/// once let go of, and drawn anew (`Picture`'s identity).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Stamp {
    file: Option<skwir_core::FileId>,
    len: u64,
    modified: Option<std::time::SystemTime>,
}

/// A picture an icon names by its path, read and held drawn
/// (`read_picture`): the file read, as it was, and its pixels within
/// `PICTURE_HELD`, straight RGBA. Two are one where they are of one file
/// as it was: what keys what GPUI rasterized of it (`SizedPicture`).
pub struct Picture {
    path: Arc<Path>,
    stamp: Stamp,
    width: u32,
    height: u32,
    rgba: Arc<[u8]>,
}

impl Picture {
    /// What it weighs held: its pixels.
    fn bytes(&self) -> usize {
        self.rgba.len()
    }
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path && self.stamp == other.stamp
    }
}

impl Eq for Picture {}

impl std::hash::Hash for Picture {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.path.hash(state);
        self.stamp.hash(state);
    }
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("path", &self.path)
            .field("stamp", &self.stamp)
            .field("side", &(self.width, self.height))
            .finish_non_exhaustive()
    }
}

/// How many bytes of pictures named by their paths a window keeps beyond
/// what the last two frames drew (`Pictures`): a library of covers
/// scrolled through keeps no more, each 256 KiB at most.
const PICTURES_KEPT: usize = 32 << 20;

/// What an answer that there is no picture weighs (`Pictures`): what
/// names it, about.
const NO_PICTURE: usize = 256;

/// The pictures named by their paths a window drew (`Pic::Picture`, or
/// none where there is none to read), by the path named, the most recent
/// kept within a budget of bytes, as files' own icons are (`OwnIcons`):
/// what this frame and the one before drew never let go of. What is let
/// go waits for the next frame to begin and is given back then (`let_go`):
/// drawn again, it is read again, and found replaced if it was. A picture
/// kept is never read again while kept: one replaced meanwhile is seen
/// once let go of.
struct Pictures {
    lru: skwir_core::lru::ByteLru<PathBuf, Seen>,
    retired: Vec<Arc<Picture>>,
    /// The recency clock when this frame and the one before began.
    frame: u64,
    before: u64,
}

impl Default for Pictures {
    fn default() -> Self {
        Pictures::within(PICTURES_KEPT)
    }
}

impl Pictures {
    fn within(budget: usize) -> Self {
        Pictures {
            lru: skwir_core::lru::ByteLru::new(budget),
            retired: Vec::new(),
            frame: 0,
            before: 0,
        }
    }

    /// What was read of `name`, now drawn: kept this frame and the next.
    fn drawn(&mut self, name: &Path) -> Option<Seen> {
        self.lru.get(&name.to_path_buf()).cloned()
    }

    /// What was read of `name`; what that lets go of waits for the next
    /// frame (`begin_frame`).
    fn read(&mut self, name: PathBuf, picture: Result<Arc<Picture>, Missed>) {
        let bytes = picture
            .as_ref()
            .map_or(NO_PICTURE, |picture| picture.bytes());
        let seen = match picture {
            Ok(picture) => Seen::Read(picture),
            Err(Missed::NoFile) => Seen::NoFile,
            Err(Missed::Unread) => Seen::Unread(std::time::Instant::now()),
        };
        let gone = self
            .lru
            .insert_keeping(name, seen, bytes, self.before.max(1));
        self.retired
            .extend(gone.into_iter().filter_map(|seen| match seen {
                Seen::Read(picture) => Some(picture),
                Seen::NoFile | Seen::Unread(_) => None,
            }));
    }

    /// A frame begins: what was let go since, and from now on what this
    /// frame draws is kept too.
    fn begin_frame(&mut self) -> Vec<Arc<Picture>> {
        self.before = self.frame;
        self.frame = self.lru.now() + 1;
        std::mem::take(&mut self.retired)
    }
}

/// What was read of a picture named by its path (`Pictures`).
#[derive(Clone)]
enum Seen {
    Read(Arc<Picture>),
    /// No file there: none drawn, and looked for again once let go of.
    NoFile,
    /// One there that could not be read when it was (an error, a remote's
    /// rule, what decodes as no picture): none drawn, and asked again once
    /// drawn after `PICTURE_RETRY`, never kept as none for good.
    Unread(std::time::Instant),
}

/// Why no picture was read (`read_picture`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Missed {
    /// No file there, or none that is a file.
    NoFile,
    /// One there not read now (`Seen::Unread`).
    Unread,
}

/// How long a picture that could not be read is drawn without, before a
/// window that draws it asks again: a read that failed is no answer for
/// good, nor asked at every frame.
const PICTURE_RETRY: std::time::Duration = std::time::Duration::from_secs(30);

/// A picture asked of a worker (`IconCache::request`): its job, dropped
/// once no frame drew what it names (`IconCache::begin_frame`), and the
/// last frame that did.
struct Reading {
    cancel: skwir_core::CancelToken,
    drawn: u64,
}

/// The pictures held by some window, by the path that names them: what
/// another window draws at once, and a picture leaving the window
/// (`IconPixels`) is drawn from. Weakly: a window lets go of its own.
fn alive() -> &'static Mutex<HashMap<PathBuf, Weak<Picture>>> {
    static ALIVE: std::sync::OnceLock<Mutex<HashMap<PathBuf, Weak<Picture>>>> =
        std::sync::OnceLock::new();
    ALIVE.get_or_init(Mutex::default)
}

/// The picture `name` names, if a window holds it. Never blocks.
fn held(name: &Path) -> Option<Arc<Picture>> {
    alive().lock().ok()?.get(name)?.upgrade()
}

/// The lane pictures of this machine are read in: a few at once, so a
/// folder of covers, a sleeping disk or large pictures take few workers
/// and little memory (`inspection::picture`'s bound, each) at a time. A
/// remote's are read in its own lane.
const PICTURES_LANE: skwir_core::scheduler::Lane =
    skwir_core::scheduler::Lane::keyed(u64::from_be_bytes(*b"pictures"));

/// Read the picture an icon names by its path `name`, held drawn
/// (`Picture`): in its lane (`PICTURES_LANE` on this machine), as a server that stopped
/// answering waits for good (ADR-077). On a remote, only where its
/// thumbnails are made unasked (`App::shows_thumbnail`), asked before
/// anything is read there. Only a regular file, never a pipe or a device
/// (which would wait or act), of at most a preview's bytes and a
/// picture's pixels (`inspection::picture`'s bounds), whatever its name
/// says it is. A name without an extension, as a desktop entry may write
/// one, is the file of that name with an icon's extension beside it
/// (`icons::lookup`), read as any picture is.
fn read_picture(app: &App, name: &Path) -> Result<Arc<Picture>, Missed> {
    use skwir_platform::inspection;
    // The folders on the way named once, for the name and the file read.
    let met = skwir_core::fs::reach::Met::default();
    if !app.shows_thumbnail_in(&skwir_core::fs::reach::Reads::path(name), Some(0), &met) {
        return Err(Missed::Unread);
    }
    let path = if name.extension().is_none() && !name.is_file() {
        let size = u16::try_from(PICTURE_HELD).unwrap_or(u16::MAX);
        name.to_str()
            .and_then(|name| icons::lookup(name, size))
            .ok_or(Missed::NoFile)?
    } else {
        name.to_path_buf()
    };
    let gone = |e: &std::io::Error| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Missed::NoFile
        } else {
            Missed::Unread
        }
    };
    let meta = std::fs::metadata(&path).map_err(|e| gone(&e))?;
    if !meta.is_file() {
        return Err(Missed::NoFile);
    }
    let limit = inspection::limits::BINARY_INPUT as u64;
    if meta.len() > limit
        || !app.shows_thumbnail_in(
            &skwir_core::fs::reach::Reads::path(&path),
            Some(meta.len()),
            &met,
        )
    {
        return Err(Missed::Unread);
    }
    let stamp = Stamp {
        file: skwir_core::fs::stat::identity(&path, &meta),
        len: meta.len(),
        modified: meta.modified().ok(),
    };
    let bytes = skwir_core::fs::file::read_regular(&path, limit).map_err(|e| gone(&e))?;
    let drawn = inspection::picture(&bytes, PICTURE_HELD).map_err(|_| Missed::Unread)?;
    let picture = Arc::new(Picture {
        path: path.into(),
        stamp,
        width: drawn.width,
        height: drawn.height,
        rgba: drawn.rgba.into(),
    });
    if let Ok(mut alive) = alive().lock() {
        alive.retain(|_, picture| picture.strong_count() > 0);
        alive.insert(name.to_path_buf(), Arc::downgrade(&picture));
    }
    Ok(picture)
}

/// `held` drawn within `side` pixels: shrunk to it, never enlarged.
fn held_within(held: &Picture, side: u32) -> Option<skwir_platform::inspection::Decoded> {
    let own = (held.width, held.height);
    let longer = held.width.max(held.height).max(1);
    if longer <= side {
        return Some(skwir_platform::inspection::Decoded {
            width: held.width,
            height: held.height,
            rgba: held.rgba.to_vec(),
            own,
        });
    }
    let scale = |n: u32| (u64::from(n) * u64::from(side) / u64::from(longer)).max(1) as u32;
    let picture = image::RgbaImage::from_raw(held.width, held.height, held.rgba.to_vec())?;
    let shrunk = image::imageops::resize(
        &picture,
        scale(held.width),
        scale(held.height),
        image::imageops::FilterType::Triangle,
    );
    Some(skwir_platform::inspection::Decoded {
        width: shrunk.width(),
        height: shrunk.height(),
        rgba: shrunk.into_raw(),
        own,
    })
}

impl Want {
    /// The picture this names by its path (a folder's own icon given as a
    /// picture, an application's): read apart from the theme's icons, in
    /// its path's lane (`IconCache::request`).
    fn picture(&self) -> Option<&Path> {
        let name = match self {
            Want::Named(name) => name.as_str(),
            Want::Place(name) => &**name,
            _ => return None,
        };
        Some(Path::new(name)).filter(|path| path.is_absolute())
    }

    /// What an entry's icon is looked up by: its place's for a place (a
    /// root of the Folders pane, by its own key; a folder that is one, by
    /// `places`), else the folder or the type it is shown as
    /// (`mime::of_entry`: a link's is what it leads to's); on a system
    /// that draws its own, its extension's, or its own (an application, a
    /// shortcut). The file at `path` is asked for only where that or a
    /// place needs it.
    fn of_entry(e: &Entry, path: impl FnOnce() -> Option<PathBuf>, places: &PlaceIcons) -> Want {
        // A folder that is a place, as its place first (issue #20), as the
        // sidebar and the tabs draw it: a drive as the drive, a server's
        // folder as the server, before what its own `.directory` names
        // (ADR-156). Home, the user's folders and the bookmarks of this
        // machine are given their own icons by the places themselves.
        let path = (system_icons::AVAILABLE || (e.is_dir() && !places.0.is_empty()))
            .then(path)
            .flatten();
        if let Some(icon) = places.of_folder(e, path.as_deref()) {
            return Want::Place(icon);
        }
        // A folder's own icon, or a place drawn as its place is (a root of
        // the Folders pane, by its own key).
        if let Some(icon) = e
            .metadata
            .value(skwir_core::entry::keys::ICON)
            .and_then(skwir_core::Value::as_str)
        {
            return Want::Place(Arc::from(icon));
        }
        if system_icons::AVAILABLE {
            return Want::System(match path {
                Some(path) => {
                    system_icons::for_file(&path, e.type_name(), system_icons::Drawn::of(e))
                }
                None if e.is_dir() => SystemIcon::Folder,
                None => system_icons::by_extension(e.type_name()),
            });
        }
        if e.is_dir() {
            return Want::Folder;
        }
        Want::Mime(mime::of_entry(e).map_or_else(String::new, |m| m.0))
    }

    /// A file known only by its name: its type's icon, or on a system
    /// that draws its own, its extension's.
    fn for_name(name: &std::ffi::OsStr) -> Want {
        if system_icons::AVAILABLE {
            Want::System(system_icons::by_extension(name))
        } else {
            Want::Mime(mime::by_name(name).map_or_else(String::new, |m| m.0))
        }
    }
}

/// What `want` is drawn from at `size`. Reads the icon theme: blocks, so a
/// worker's (`IconCache::request`, an inspection's rows).
fn resolve(want: &Want, size: u16) -> Option<Pic> {
    let system = |icon: SystemIcon| Some(Pic::System(Arc::new(icon)));
    let theme = |path: Option<PathBuf>| path.map(Pic::of_theme);
    // A picture by its path: as a window holds it (`read_picture`), never
    // read here; a place's that is not held is a folder.
    if let Some(name) = want.picture() {
        return match (held(name), want) {
            (Some(picture), _) => Some(Pic::Picture(picture)),
            (None, Want::Place(_)) => resolve(&Want::Folder, size),
            (None, _) => None,
        };
    }
    match want {
        Want::System(icon) => system(icon.clone()),
        Want::Named(name) if system_icons::AVAILABLE => {
            system_icons::for_name(name).and_then(system)
        }
        Want::Folder if system_icons::AVAILABLE => system(SystemIcon::Folder),
        Want::Place(name) if system_icons::AVAILABLE => {
            system(system_icons::for_name(name).unwrap_or(SystemIcon::Folder))
        }
        Want::Named(name) => theme(lookup_named(name, size)),
        Want::Place(name) => theme(lookup_named(name, size).or_else(|| icons::folder(size))),
        Want::Folder => theme(icons::folder(size)),
        Want::Mime(m) if m.is_empty() => theme(icons::unknown(size)),
        Want::Mime(m) => theme(icons::for_mime(&mime::Mime(m.clone()), size)),
    }
}

/// A folder's icon, resolved where it may block (a worker).
pub fn folder_now(size: u16) -> Option<Pic> {
    resolve(&Want::Folder, size)
}

/// The icon of a file known only by its name, resolved where it may block
/// (a worker): an archive's member, an attachment.
pub fn for_name_now(name: &std::ffi::OsStr, size: u16) -> Option<Pic> {
    resolve(&Want::for_name(name), size)
}

type Resolved = Vec<((Want, u16), Option<Pic>)>;

/// What the cache answers of an icon: its picture; none, the theme having
/// none for it, so that its stand-in is what it is drawn as, for good; or
/// not known yet, asked of a worker, its stand-in drawn meanwhile. Only
/// the last is a picture still to come (`frames`, what a folder gone to
/// waits for, `Shell::next_icons_ready`, and what the next file's preview
/// waits for, `PreviewState::next_whole`): what waits for an icon asks
/// this, never whether it has a picture, which none from a theme lacking
/// it never gives (a machine with no icon theme at all, as GitHub's
/// runner, waited out every hold). Nothing asked yet is not known yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Found {
    Pic(Pic),
    Lacks,
    #[default]
    NotYet,
}

impl Found {
    pub fn pic(&self) -> Option<&Pic> {
        match self {
            Found::Pic(pic) => Some(pic),
            Found::Lacks | Found::NotYet => None,
        }
    }

    fn into_pic(self) -> Option<Pic> {
        match self {
            Found::Pic(pic) => Some(pic),
            Found::Lacks | Found::NotYet => None,
        }
    }

    fn of(answer: Option<Pic>) -> Self {
        answer.map_or(Found::Lacks, Found::Pic)
    }
}

/// How often a job of lookups hands over what it found so far.
const PUBLISH: std::time::Duration = std::time::Duration::from_millis(16);

/// Icons of the desktop's theme, or the system's, per size. Looking one up
/// may read the theme from disk, so a miss is answered not known yet
/// (`Found::NotYet`) and resolved on a worker with the others this frame
/// missed (`request`); `absorb` takes the answers and the next frame draws
/// them. Drawing only ever reads this map.
#[derive(Default)]
pub struct IconCache {
    /// Answers, per size then per name or type: `None` where the theme has
    /// none.
    known: HashMap<u16, HashMap<Want, Option<Pic>>>,
    /// Missed this frame, to ask (`request`); asked, the answer on its way.
    wanted: HashSet<(Want, u16)>,
    asking: HashSet<(Want, u16)>,
    results: Arc<Mutex<Resolved>>,
    /// The theme the setting names (`ui.icon_theme`); `None`: the
    /// desktop's.
    theme: Option<String>,
    /// Files' own icons, the most drawn lately.
    own: OwnIcons,
    /// What a picker of icons drew of the theme's (`element_apart`).
    apart: Apart,
    /// The pictures named by their paths, the most drawn lately, those
    /// missed to ask (`request`), those being read, and their answers.
    pictures: Pictures,
    pictures_wanted: HashSet<PathBuf>,
    reading: HashMap<PathBuf, Reading>,
    pictures_read: Arc<Mutex<Vec<(PathBuf, Result<Arc<Picture>, Missed>)>>>,
    /// Frames begun: what a read is dropped by (`Reading::drawn`).
    frames: u64,
    /// The places that are folders, and the places' revision they were
    /// read at (`follow_places`).
    places: PlaceIcons,
    places_revision: Option<u64>,
}

/// How many files' own icons are kept beyond what the last two frames
/// drew: a folder of applications scrolled through keeps no more.
const OWN_KEPT: usize = 512;

/// The files whose own icons were drawn (`SystemIcon::Path`), the most
/// recent kept: what this frame and the one before drew never let go of,
/// the others once more than `OWN_KEPT` are (`ThumbCache` keeps its
/// pictures so). What is let go waits for the next frame to begin.
struct OwnIcons {
    lru: skwir_core::lru::ByteLru<SystemIcon, SystemIcon>,
    retired: Vec<SystemIcon>,
    /// The recency clock when this frame and the one before began.
    frame: u64,
    before: u64,
}

impl Default for OwnIcons {
    fn default() -> Self {
        OwnIcons {
            // Each counts one: the budget is a count of files.
            lru: skwir_core::lru::ByteLru::new(OWN_KEPT),
            retired: Vec::new(),
            frame: 0,
            before: 0,
        }
    }
}

impl OwnIcons {
    /// `icon` drawn now. What that lets go of is returned, and waits for
    /// the next frame (`begin_frame`).
    fn drawn(&mut self, icon: &SystemIcon) -> Vec<SystemIcon> {
        if self.lru.get(icon).is_some() {
            return Vec::new();
        }
        let gone = self
            .lru
            .insert_keeping(icon.clone(), icon.clone(), 1, self.before.max(1));
        self.retired.extend(gone.iter().cloned());
        gone
    }

    /// A frame begins: what was let go since, and from now on what this
    /// frame draws is kept too.
    fn begin_frame(&mut self) -> Vec<SystemIcon> {
        self.before = self.frame;
        self.frame = self.lru.now() + 1;
        // One let go of and drawn again since (later in the same frame) is
        // kept: it is drawn.
        self.retired.retain(|icon| !self.lru.contains(icon));
        std::mem::take(&mut self.retired)
    }
}

/// How many pictures a picker of icons keeps beyond what the last two
/// frames drew (`IconCache::element_apart`): paging through a theme's tens
/// of thousands keeps no more.
const APART_KEPT: usize = 512;

/// A picture drawn apart: the theme's name it was found by, at a size (its
/// `IconCache::known` entry), the side of device pixels it is rasterized
/// within, and the ink it is drawn in (a highlighted cell's, the others').
type ApartKey = (Want, u16, u32, Ink);

/// Who draws apart, one a window's `IconCache`: its pictures are its own.
static APART_OWNERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The theme's pictures a picker drew (a form's grid of icons,
/// `IconCache::element_apart`), rasterized for it alone (`ApartPicture`),
/// the most recent kept: what this frame and the one before drew never
/// let go of, the others once more than `APART_KEPT` are, and all of them
/// once the picker folds (`forget_apart`). What is let go waits for the
/// next frame to begin, as files' own icons do (`OwnIcons`).
struct Apart {
    lru: skwir_core::lru::ByteLru<ApartKey, (ApartKey, Pic)>,
    retired: Vec<(ApartKey, Pic)>,
    /// The recency clock when this frame and the one before began.
    frame: u64,
    before: u64,
    /// Whose they are (`APART_OWNERS`): what keys their rasters apart from
    /// another window's picker's.
    owner: u64,
}

impl Default for Apart {
    fn default() -> Self {
        Apart {
            // Each counts one: the budget is a count of pictures.
            lru: skwir_core::lru::ByteLru::new(APART_KEPT),
            retired: Vec::new(),
            frame: 0,
            before: 0,
            owner: APART_OWNERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        }
    }
}

impl Apart {
    /// `key` drawn now, as `pic`: kept, what that lets go of retired.
    fn drawn(&mut self, key: ApartKey, pic: &Pic) {
        if self.lru.get(&key).is_some() {
            return;
        }
        let gone = self
            .lru
            .insert_keeping(key.clone(), (key, pic.clone()), 1, self.before.max(1));
        self.retired.extend(gone);
    }

    /// The picker folded: everything it drew retired.
    fn forget(&mut self) {
        if self.lru.is_empty() {
            return;
        }
        self.retired.extend(self.lru.set_budget(0));
        self.lru.set_budget(APART_KEPT);
    }

    /// A frame begins: what was let go since, and from now on what this
    /// frame draws is kept too.
    fn begin_frame(&mut self) -> Vec<(ApartKey, Pic)> {
        self.before = self.frame;
        self.frame = self.lru.now() + 1;
        // One let go of and drawn again since (later in the same frame) is
        // kept: it is drawn.
        self.retired.retain(|(key, _)| !self.lru.contains(key));
        std::mem::take(&mut self.retired)
    }
}

/// What a frame begins with: the pictures let go of since, for the window
/// to give back (`let_go`).
pub struct LetGo {
    own: Vec<SystemIcon>,
    /// A picker's pictures, as they were rasterized for it alone.
    apart: Vec<ApartSource>,
    /// Pictures named by their paths (`Pictures`).
    pictures: Vec<Arc<Picture>>,
}

/// The pictures drawn of files' own icons (`SystemPicture`), by icon and
/// side, as long as GPUI keeps them: what `let_go` gives back to the atlas.
fn own_drawn() -> &'static Mutex<HashMap<(SystemIcon, u32), Weak<RenderImage>>> {
    static DRAWN: std::sync::OnceLock<Mutex<HashMap<(SystemIcon, u32), Weak<RenderImage>>>> =
        std::sync::OnceLock::new();
    DRAWN.get_or_init(Mutex::default)
}

/// Give back what the window drew of files' own icons that `icons` lets go
/// of (`IconCache::begin_frame`): GPUI's asset cache keeps a picture until
/// told to forget it, and the atlas its texture until it is dropped. At
/// every side it was drawn at. What a picker drew apart too (`let_go_apart`).
pub fn let_go(icons: LetGo, window: &mut Window, cx: &mut gpui::App) {
    let_go_apart(icons.apart, window, cx);
    let_go_pictures(icons.pictures, window, cx);
    let icons = icons.own;
    if icons.is_empty() {
        return;
    }
    let drawn: Vec<(SystemIcon, u32, Option<Arc<RenderImage>>)> = {
        let Ok(mut kept) = own_drawn().lock() else {
            return;
        };
        icons
            .into_iter()
            .flat_map(|icon| RASTER_SIDES.map(|side| (icon.clone(), side)))
            .filter_map(|key| {
                let image = kept.remove(&key)?;
                Some((key.0, key.1, image.upgrade()))
            })
            .collect()
    };
    for (icon, side, image) in drawn {
        cx.remove_asset::<SystemPicture>(&(Arc::new(icon), side));
        if let Some(image) = image {
            cx.drop_image(image, Some(&mut *window));
        }
    }
}

/// What GPUI rasterized of pictures named by their paths (`SizedPicture`),
/// by picture and side, as long as it keeps them: what `let_go_pictures`
/// gives back.
fn pictures_drawn() -> &'static Mutex<HashMap<(Arc<Picture>, u32), Weak<RenderImage>>> {
    static DRAWN: std::sync::OnceLock<Mutex<HashMap<(Arc<Picture>, u32), Weak<RenderImage>>>> =
        std::sync::OnceLock::new();
    DRAWN.get_or_init(Mutex::default)
}

/// Give back what the window drew of the pictures named by their paths it
/// let go of (`Pictures`): what GPUI's asset cache keeps of each at every
/// side it was rasterized at, and its texture in the atlas.
fn let_go_pictures(pictures: Vec<Arc<Picture>>, window: &mut Window, cx: &mut gpui::App) {
    if pictures.is_empty() {
        return;
    }
    let drawn: Vec<((Arc<Picture>, u32), Option<Arc<RenderImage>>)> = {
        let Ok(mut kept) = pictures_drawn().lock() else {
            return;
        };
        pictures
            .into_iter()
            .flat_map(|picture| RASTER_SIDES.map(|side| (Arc::clone(&picture), side)))
            .filter_map(|key| {
                let image = kept.remove(&key)?;
                Some((key, image.upgrade()))
            })
            .collect()
    };
    for (key, image) in drawn {
        cx.remove_asset::<SizedPicture>(&key);
        if let Some(image) = image {
            cx.drop_image(image, Some(&mut *window));
        }
    }
}

/// A picture a picker draws apart (`IconCache::element_apart`): a theme's
/// file as it is drawn (`Pic`), within a side of device pixels, in an ink,
/// for one window's picker (`Apart::owner`). No view draws by these keys,
/// in this window or another: giving them back takes nothing of theirs.
type ApartSource = (Pic, u32, Ink, u64);

/// The ink a full-colour picture drawn apart is keyed by, whatever it is
/// drawn beside: its raster takes none (`ApartPicture::load`), so a cell
/// highlighted or not draws the one raster, at once.
const IN_ITS_OWN_COLORS: Ink = Ink {
    text: [0; 4],
    ground: [0; 4],
    accent: [0; 4],
    positive: [0; 4],
    neutral: [0; 4],
    negative: [0; 4],
};

/// What GPUI rasterized of the pictures drawn apart, as long as it keeps
/// them: what `let_go_apart` gives back to the atlas.
fn apart_drawn() -> &'static Mutex<HashMap<ApartSource, Weak<RenderImage>>> {
    static DRAWN: std::sync::OnceLock<Mutex<HashMap<ApartSource, Weak<RenderImage>>>> =
        std::sync::OnceLock::new();
    DRAWN.get_or_init(Mutex::default)
}

/// A picture drawn apart at a side for a picker, in whatever ink: where
/// `apart_last` keeps the last rasterized.
type ApartPlace = (Pic, u32, u64);

/// The last raster of each picture drawn apart, in whatever ink, as long as
/// GPUI keeps it: drawn while the picture is rasterized in another ink (a
/// cell highlighted, or no longer), never blank meanwhile, as `drawn_last`
/// stands in for a view's picture in KDE's colors.
fn apart_last() -> &'static Mutex<HashMap<ApartPlace, Weak<RenderImage>>> {
    static LAST: std::sync::OnceLock<Mutex<HashMap<ApartPlace, Weak<RenderImage>>>> =
        std::sync::OnceLock::new();
    LAST.get_or_init(Mutex::default)
}

/// `image` rasterized for `source`: kept to give back (`apart_drawn`), and
/// its picture's last in any ink (`apart_last`).
fn apart_loaded(source: ApartSource, image: &Arc<RenderImage>) {
    let (pic, side, _, owner) = &source;
    if let Ok(mut last) = apart_last().lock() {
        last.insert((pic.clone(), *side, *owner), Arc::downgrade(image));
    }
    if let Ok(mut drawn) = apart_drawn().lock() {
        drawn.insert(source, Arc::downgrade(image));
    }
}

/// What stands in for `source` while it is rasterized: its picture as it
/// was drawn last, in another ink, if GPUI still keeps it.
fn apart_stand_in(source: &ApartSource) -> Option<Arc<RenderImage>> {
    let (pic, side, _, owner) = source;
    apart_last()
        .lock()
        .ok()?
        .get(&(pic.clone(), *side, *owner))?
        .upgrade()
}

/// A theme's icon rasterized for a picker alone (`ApartSource`) on GPUI's
/// background executor, as `IconPixels` draws one: a picture fitted to
/// its side, a scheme's filled in its ink, a shape in its ink's text
/// color (its coverage, as `svg()` paints it).
enum ApartPicture {}

impl Asset for ApartPicture {
    type Source = ApartSource;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    // As `SizedSvg::load`: the work stays in the future.
    #[allow(clippy::manual_async_fn)]
    fn load(
        source: Self::Source,
        _cx: &mut gpui::App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        async move {
            let (pic, side, ink, _) = &source;
            let drawn = match pic {
                Pic::Theme(path) => icon_file(path, *side),
                Pic::Scheme(path) => {
                    icons::rasterize_styled(path, *side, Some(&ink.style_sheet())).ok()
                }
                Pic::Shape(path) => icon_file(path, *side).map(|mut drawn| {
                    tint(&mut drawn.rgba, ink.text);
                    drawn
                }),
                _ => None,
            };
            let image =
                render_image(drawn.ok_or_else(|| anyhow::anyhow!("a theme's icon not drawn")))?;
            apart_loaded(source, &image);
            Ok(image)
        }
    }
}

/// Give back what a picker drew apart and let go of: what GPUI's asset
/// cache keeps of each, and its texture in the atlas. They are the
/// picker's alone (`ApartSource`): no view blinks.
fn let_go_apart(apart: Vec<ApartSource>, window: &mut Window, cx: &mut gpui::App) {
    if apart.is_empty() {
        return;
    }
    let images: Vec<Option<Arc<RenderImage>>> = {
        let Ok(mut drawn) = apart_drawn().lock() else {
            return;
        };
        let images = apart
            .iter()
            .map(|source| drawn.remove(source).and_then(|image| image.upgrade()))
            .collect();
        // One rasterized as it was let go of, its asset gone: nothing holds it.
        drawn.retain(|_, image| image.strong_count() > 0);
        images
    };
    if let Ok(mut last) = apart_last().lock() {
        last.retain(|_, image| image.strong_count() > 0);
    }
    for (source, image) in apart.iter().zip(images) {
        cx.remove_asset::<ApartPicture>(source);
        if let Some(image) = image {
            cx.drop_image(image, Some(&mut *window));
        }
    }
}

impl IconCache {
    /// Use the icon theme the setting names (`None`: the desktop's). What
    /// was looked up is forgotten and asked again, and answers still on
    /// their way, for the theme before, are dropped. Whether it changed.
    pub fn set_theme(&mut self, theme: Option<String>) -> bool {
        if self.theme == theme {
            return false;
        }
        icons::choose_theme(theme.as_deref());
        self.theme = theme;
        self.known.clear();
        self.wanted.clear();
        self.asking.clear();
        self.results = Arc::default();
        true
    }

    /// A frame begins: the files' own icons let go of since, and what a
    /// picker drew apart, for the window to give back (`let_go`).
    pub fn begin_frame(&mut self) -> LetGo {
        // A picker's let go of is forgotten here too: drawn again, it is
        // found again from memory (`icons::try_cached`).
        let apart = self.apart.begin_frame();
        let owner = self.apart.owner;
        for ((want, size, _, _), _) in &apart {
            if let Some(known) = self.known.get_mut(size) {
                known.remove(want);
            }
        }
        // A picture asked of a worker that neither this frame nor the one
        // before drew (scrolled past) is not read: its job, still queued,
        // never runs, and an answer on its way is left out (`absorb`).
        self.frames += 1;
        let frames = self.frames;
        self.reading.retain(|_, reading| {
            let drawn = frames - reading.drawn <= 2;
            if !drawn {
                reading.cancel.cancel();
            }
            drawn
        });
        LetGo {
            own: self.own.begin_frame(),
            apart: apart
                .into_iter()
                .map(|((_, _, side, ink), pic)| (pic, side, ink, owner))
                .collect(),
            pictures: self.pictures.begin_frame(),
        }
    }

    /// The theme's icon `named` at `size` px in `ink`, at the window's
    /// `scale`, as a picker that shows many once each draws it (a form's
    /// grid of icons): found as `named` finds it (from memory, asked of a
    /// worker the first time), and rasterized for this picker alone
    /// (`ApartPicture`), never by a view's keys. Kept while drawn lately,
    /// the others given back past `APART_KEPT`, all of them once it folds
    /// (`forget_apart`): paging through a theme keeps none of it for the
    /// program's life, and giving it back takes nothing a view draws, in
    /// this window or another. Nothing until it is found.
    pub fn element_apart(
        &mut self,
        named: &str,
        size: u16,
        ink: Ink,
        scale: f32,
    ) -> Option<AnyElement> {
        let drawn_px = f32::from(size);
        let Some(source) = self.draw_apart(named, size, ink, scale) else {
            // The system's picture (macOS, Windows) is drawn as anywhere.
            return self
                .named(named, size)
                .map(|pic| element(&pic, drawn_px, ink));
        };
        Some(
            img(ImageSource::Custom(Arc::new(
                move |window: &mut Window, cx: &mut gpui::App| match window
                    .use_asset::<ApartPicture>(&source, cx)
                {
                    // Rasterized in this ink: meanwhile as drawn last, in
                    // the other, never blank.
                    None => apart_stand_in(&source).map(Ok),
                    drawn => drawn,
                },
            )))
            .size(px(drawn_px))
            .flex_none()
            .into_any_element(),
        )
    }

    /// `named`'s picture drawn apart now (`element_apart`): noted, and what
    /// it is rasterized by. `None` until found, or where it is no theme's
    /// file.
    fn draw_apart(&mut self, named: &str, size: u16, ink: Ink, scale: f32) -> Option<ApartSource> {
        let pic = self.named(named, size)?;
        if !matches!(pic, Pic::Theme(_) | Pic::Scheme(_) | Pic::Shape(_)) {
            return None;
        }
        let within = raster_side(f32::from(size) * scale);
        // A picture in its own colors is one raster, lit or not.
        let ink = if matches!(pic, Pic::Theme(_)) {
            IN_ITS_OWN_COLORS
        } else {
            ink
        };
        let key = (Want::Named(named.to_owned()), size, within, ink);
        self.apart.drawn(key, &pic);
        Some((pic, within, ink, self.apart.owner))
    }

    /// The picker folded: what it drew apart is given back as the next
    /// frame begins (`let_go`).
    pub fn forget_apart(&mut self) {
        self.apart.forget();
    }

    /// The window goes: what its picker drew apart is given back now, with
    /// what else this frame lets go of (`let_go`). GPUI's asset cache is
    /// the program's, and would keep it past the window.
    pub fn let_go_of_all_apart(&mut self) -> LetGo {
        self.apart.forget();
        self.begin_frame()
    }

    fn lookup(&mut self, want: Want, size: u16) -> Option<Pic> {
        self.answer(want, size).into_pic()
    }

    /// What the cache has of `want` at `size` (`Found`): asked of a worker
    /// when it is not known yet.
    fn answer(&mut self, want: Want, size: u16) -> Found {
        if let Some(name) = want.picture() {
            return self.picture(&want, name, size);
        }
        // A file's own icon is kept while drawn lately; one let go is
        // forgotten here too, and asked again if drawn again.
        if let Want::System(icon @ SystemIcon::Path(_)) = &want {
            for gone in self.own.drawn(icon) {
                let gone = Want::System(gone);
                for known in self.known.values_mut() {
                    known.remove(&gone);
                }
                self.wanted.retain(|(want, _)| *want != gone);
                self.asking.retain(|(want, _)| *want != gone);
            }
        }
        if let Some(found) = self.known.get(&size).and_then(|known| known.get(&want)) {
            return Found::of(found.clone());
        }
        // Resolved by an earlier worker, or by anyone else who asked.
        let cached = match &want {
            // Or its symbolic variant, which `lookup_named` tries next.
            Want::Named(name) if !system_icons::AVAILABLE => match icons::try_cached(name, size) {
                Some(None) if !name.ends_with("-symbolic") => {
                    icons::try_cached(&format!("{name}-symbolic"), size)
                }
                other => other,
            },
            // Found by name; one the theme lacks is a folder's, which the
            // worker finds.
            Want::Place(name) if !system_icons::AVAILABLE => {
                icons::try_cached(name, size).filter(Option::is_some)
            }
            _ => None,
        };
        // What a file is, is known once a worker read it.
        let found = match cached {
            Some(None) => Some(None),
            Some(Some(path)) => known_kind(&path).map(|kind| Some(Pic::of_kind(path, kind))),
            None => None,
        };
        let Some(found) = found else {
            // Asked once: on its way, not asked again.
            let want = (want, size);
            if !self.asking.contains(&want) {
                self.wanted.insert(want);
            }
            return Found::NotYet;
        };
        self.known
            .entry(size)
            .or_default()
            .insert(want, found.clone());
        Found::of(found)
    }

    /// The picture `want` names by its path `name`, whatever the size: as
    /// this window read it, or another holds it; else asked of a worker
    /// (`request`), meanwhile none, and a place's a folder (as it stays
    /// where there is none to read).
    fn picture(&mut self, want: &Want, name: &Path, size: u16) -> Found {
        let found = match self.pictures.drawn(name) {
            Some(Seen::Read(picture)) => Found::Pic(Pic::Picture(picture)),
            Some(Seen::NoFile) => Found::Lacks,
            // Read again once `PICTURE_RETRY` is past: none until then.
            Some(Seen::Unread(at)) if at.elapsed() < PICTURE_RETRY => Found::Lacks,
            Some(Seen::Unread(_)) | None => self
                .picture_missed(name)
                .map_or(Found::NotYet, |picture| Found::Pic(Pic::Picture(picture))),
        };
        match found {
            Found::Pic(_) => found,
            _ if matches!(want, Want::Place(_)) => self.answer(Want::Folder, size),
            _ => found,
        }
    }

    /// The picture `name` names, not read in this window: as another
    /// holds it, else asked of a worker (`request`) unless it is already.
    fn picture_missed(&mut self, name: &Path) -> Option<Arc<Picture>> {
        if let Some(picture) = held(name) {
            self.pictures
                .read(name.to_path_buf(), Ok(Arc::clone(&picture)));
            return Some(picture);
        }
        if let Some(reading) = self.reading.get_mut(name) {
            reading.drawn = self.frames;
        } else {
            self.pictures_wanted.insert(name.to_path_buf());
        }
        None
    }

    /// An icon by the name the desktop's themes give it (`user-home`,
    /// `drive-harddisk`): the theme's, or the system's for it. A whole
    /// path is a picture's, or a Mac's application's (as Open With names
    /// one, issue #39), drawn as the system draws it.
    pub fn named(&mut self, name: &str, size: u16) -> Option<Pic> {
        let path = Path::new(name);
        if system_icons::AVAILABLE
            && path.is_absolute()
            && path.file_name().is_some_and(mime::is_application)
        {
            return self.lookup(Want::System(SystemIcon::Path(path.to_path_buf())), size);
        }
        self.lookup(Want::Named(name.to_owned()), size)
    }

    /// The icon for an entry (`Want::of_entry`), its file at `path` asked
    /// for only where the system draws its own, as a row or the preview's
    /// header draws it (`Found`): whether none is to come, the theme having
    /// none, or it is not known yet.
    pub fn entry_icon(
        &mut self,
        e: &Entry,
        path: impl FnOnce() -> Option<PathBuf>,
        size: u16,
    ) -> Found {
        self.answer(Want::of_entry(e, path, &self.places), size)
    }

    /// `shown`, the icon a header keeps of `e` (`entry_icon`), asked for
    /// again: a folder stands for a picture until it is read, which is an
    /// icon already. One no longer known (another theme's, on its way)
    /// stays as it was drawn. From memory, so asked at each sync.
    pub fn follow_entry_icon(
        &mut self,
        shown: &mut Found,
        e: &Entry,
        path: impl FnOnce() -> Option<PathBuf>,
        size: u16,
    ) {
        let now = self.entry_icon(e, path, size);
        if now != Found::NotYet {
            *shown = now;
        }
    }

    /// The icon `entry_icon` gives, as pixels `side` wide, in `ink`: what
    /// `pixels` draws, for a picture that leaves the window.
    pub fn pixels_for_entry(
        &self,
        e: &Entry,
        path: impl FnOnce() -> Option<PathBuf>,
        side: u32,
        ink: Ink,
    ) -> IconPixels {
        IconPixels {
            want: Want::of_entry(e, path, &self.places),
            side,
            ink,
            theme: self.theme.clone(),
        }
    }

    pub fn folder(&mut self, size: u16) -> Option<Pic> {
        self.lookup(Want::Folder, size)
    }

    /// Follow `places` (the registry's): a folder that is one is drawn
    /// with its icon (`PlaceIcons`). Read again only when they changed;
    /// no I/O, so called at each sync.
    pub fn follow_places(&mut self, places: &Contributions<registry::Place>) {
        // Read before them: a change while they are read is read again.
        let revision = places.revision();
        if self.places_revision == Some(revision) {
            return;
        }
        self.places_revision = Some(revision);
        self.places = PlaceIcons::of(&places.all());
    }

    /// The icon of a file by its name: its type's, the unknown-file icon
    /// when the name says nothing; its extension's on a system that draws
    /// its own.
    pub fn for_name(&mut self, name: &std::ffi::OsStr, size: u16) -> Option<Pic> {
        self.lookup(Want::for_name(name), size)
    }

    /// Resolve what this frame missed, in one job, handing over what it
    /// has every `PUBLISH` (a cold theme answers a frame's first types in
    /// a hundred milliseconds or more: each shows as it is found, not with
    /// the last). Call after drawing.
    pub fn request(&mut self, app: &Arc<App>) {
        if self.wanted.is_empty() && self.pictures_wanted.is_empty() {
            return;
        }
        self.request_pictures(app);
        let wanted: Vec<(Want, u16)> = self.wanted.drain().collect();
        // In flight: not known yet until the answer, and not asked again.
        self.asking.extend(wanted.iter().cloned());
        if wanted.is_empty() {
            return;
        }
        let results = Arc::clone(&self.results);
        let weak = app.weak();
        app.scheduler.spawn(
            skwir_core::scheduler::Priority::Visible,
            "icons",
            app.lifetime().child(),
            move || {
                let publish = |resolved: &mut Resolved| {
                    if let Ok(mut slot) = results.lock() {
                        slot.extend(resolved.drain(..));
                    }
                    if let Some(app) = weak.upgrade() {
                        app.wake();
                    }
                };
                let mut resolved: Resolved = Vec::new();
                let mut since = std::time::Instant::now();
                for (want, size) in wanted {
                    let pic = resolve(&want, size);
                    resolved.push(((want, size), pic));
                    if since.elapsed() >= PUBLISH {
                        publish(&mut resolved);
                        since = std::time::Instant::now();
                    }
                }
                publish(&mut resolved);
            },
        );
    }

    /// Read the pictures this frame missed, each in a job of its own, once
    /// whatever sizes it is drawn at (`read_picture`), in its lane
    /// (`PICTURES_LANE` here): a server that stopped answering holds its own
    /// pictures alone, never the theme's icons, nor a sleeping disk or a
    /// large picture more than a few workers. Dropped once no frame draws
    /// what it names (`begin_frame`).
    fn request_pictures(&mut self, app: &Arc<App>) {
        for name in std::mem::take(&mut self.pictures_wanted) {
            if self.reading.contains_key(&name) {
                continue;
            }
            let cancel = app.lifetime().child();
            self.reading.insert(
                name.clone(),
                Reading {
                    cancel: cancel.clone(),
                    drawn: self.frames,
                },
            );
            let (read, weak) = (Arc::clone(&self.pictures_read), app.weak());
            app.scheduler.spawn_reading_or(
                skwir_core::fs::reach::Reads::path(&name),
                PICTURES_LANE,
                skwir_core::scheduler::Priority::Visible,
                "icon-picture",
                cancel,
                move || {
                    let Some(app) = weak.upgrade() else { return };
                    let picture = read_picture(&app, &name);
                    if let Ok(mut read) = read.lock() {
                        read.push((name, picture));
                    }
                    app.wake();
                },
            );
        }
    }

    /// Take finished lookups. Returns whether an icon arrived.
    pub fn absorb(&mut self) -> bool {
        let Ok(mut slot) = self.results.lock() else {
            return false;
        };
        let found = std::mem::take(&mut *slot);
        drop(slot);
        let mut changed = found.iter().any(|(_, pic)| pic.is_some());
        for (asked, pic) in found {
            self.asking.remove(&asked);
            let (want, size) = asked;
            self.known.entry(size).or_default().insert(want, pic);
        }
        let read = self
            .pictures_read
            .lock()
            .map(|mut read| std::mem::take(&mut *read))
            .unwrap_or_default();
        for (name, picture) in read {
            // Asked still: one no frame drew since was dropped.
            if self.reading.remove(&name).is_some() {
                changed |= picture.is_ok();
                self.pictures.read(name, picture);
            }
        }
        changed
    }
}

/// An icon as a menu's item or a submenu names it
/// (`skwir_core::registry::Icon`): one of Skwir's own, by its name, or a
/// theme's, as its picture once a worker found it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Named {
    Own(String),
    Pic(Pic),
}

impl Named {
    /// What `named` names, as far as it is drawn now: an own icon Skwir
    /// has, or a theme's the cache found (asked of a worker, and drawn
    /// once found, until then none).
    pub fn of(cache: &mut IconCache, named: &str, size: u16) -> Option<Named> {
        match skwir_core::registry::Icon::read(named)? {
            skwir_core::registry::Icon::Own(name) => {
                crate::toolbar::asset(&format!("toolbar/{name}.svg"))
                    .is_some()
                    .then_some(Named::Own(name))
            }
            skwir_core::registry::Icon::Theme(name) => cache.named(&name, size).map(Named::Pic),
        }
    }

    /// Drawn `size` px: an own icon in `color` (mirrored where it points,
    /// `sides::symbol`), a theme's in `ink`.
    pub fn element(&self, size: f32, color: Hsla, ink: Ink) -> AnyElement {
        match self {
            Named::Own(name) => crate::sides::symbol(name)
                .size(px(size))
                .flex_none()
                .text_color(color)
                .into_any_element(),
            Named::Pic(pic) => element(pic, size, ink),
        }
    }
}

/// The icons the menus open and a form's icon fields name, found for the
/// frames that draw them (`Shell::named_icons`): the menus draw while the
/// window is held, and a theme's icon is asked of a worker the first
/// time. Found again only when what they name changes (hashed as they
/// stand, with the theme chosen's `icons::generation`), or once an icon
/// arrives or the theme changes (`forget`): a frame that changes neither
/// (a scroll, a wake, an icon the theme lacks) clones and asks nothing.
#[derive(Default)]
pub struct NamedIcons {
    found: HashMap<String, Named>,
    /// What `found` was found for, kept until that changes or `forget`.
    key: Option<u64>,
}

impl NamedIcons {
    /// What `name` names, as far as it is drawn now.
    pub fn get(&self, name: &str) -> Option<&Named> {
        self.found.get(name)
    }

    /// Whether `name` names an icon drawn now.
    pub fn contains_key(&self, name: &str) -> bool {
        self.found.contains_key(name)
    }

    /// Find what `names` name at `size` (`Named::of`), unless it is what
    /// was found for them last; `names` is asked again as often as needed.
    /// Whether it was found anew.
    pub fn gather<'a, I: Iterator<Item = &'a str>>(
        &mut self,
        cache: &mut IconCache,
        size: u16,
        names: impl Fn() -> I,
    ) -> bool {
        use std::hash::{Hash as _, Hasher as _};
        let mut hasher = std::hash::DefaultHasher::new();
        icons::generation().hash(&mut hasher);
        for name in names() {
            name.hash(&mut hasher);
        }
        let key = hasher.finish();
        if self.key == Some(key) {
            return false;
        }
        let mut found = HashMap::new();
        for name in names() {
            if !found.contains_key(name)
                && let Some(icon) = Named::of(cache, name, size)
            {
                found.insert(name.to_owned(), icon);
            }
        }
        self.found = found;
        self.key = Some(key);
        true
    }

    /// An icon arrived (`IconCache::absorb`) or the theme changed
    /// (`IconCache::set_theme`): found again as the next frame begins. An
    /// answer that a theme lacks one changes nothing, and asks nothing.
    pub fn forget(&mut self) {
        self.key = None;
    }
}

/// Render an icon at `size` px: a theme's file in its own colors or in
/// `ink` (KDE's color scheme filled, a shape in its text's color), the
/// system's picture, a picture an icon names by its path, from memory.
pub fn element(pic: &Pic, size: f32, ink: Ink) -> AnyElement {
    match pic {
        Pic::Theme(path) => file_element(path, size),
        Pic::Picture(path) => picture_element(path, size),
        Pic::Scheme(path) => {
            let path = Arc::clone(path);
            img(ImageSource::Custom(Arc::new(
                move |window: &mut Window, cx: &mut gpui::App| {
                    scheme_image(&path, size, ink, window, cx)
                },
            )))
            .size(px(size))
            .flex_none()
            .into_any_element()
        }
        Pic::Shape(path) => svg()
            .path(SharedString::from(path.to_string_lossy().into_owned()))
            .size(px(size))
            .flex_none()
            .text_color(ink.tint())
            .into_any_element(),
        Pic::System(icon) => {
            let icon = Arc::clone(icon);
            img(ImageSource::Custom(Arc::new(
                move |window: &mut Window, cx: &mut gpui::App| {
                    let pixels = raster_side(size * window.scale_factor());
                    counted(window.use_asset::<SystemPicture>(&(Arc::clone(&icon), pixels), cx))
                },
            )))
            .size(px(size))
            .flex_none()
            .into_any_element()
        }
    }
}

/// Whether `pic` can be drawn at `size` px as [`element`] draws it: its
/// pixels read already (gpui's assets, read on a worker the first time
/// they are drawn at a size). Where they are not, they are asked for, and
/// what shows an icon with something else (a preview's header switching,
/// `preview::Showing`) waits for it rather than draw its place empty for
/// a frame; drawn meanwhile out of sight ([`element`] in a place of no
/// size), it wakes the window once read. Asks no view to be woken: callable
/// outside drawing. A shape is drawn at once.
pub fn ready(pic: &Pic, size: f32, ink: Ink, window: &mut Window, cx: &mut gpui::App) -> bool {
    let pixels = raster_side(size * window.scale_factor());
    match pic {
        Pic::Theme(path) if is_svg(path) => window
            .get_asset::<SizedSvg>(&(Arc::clone(path), pixels), cx)
            .is_some(),
        Pic::Theme(path) => window
            .get_asset::<gpui::ImgResourceLoader>(&gpui::Resource::Path(Arc::clone(path)), cx)
            .is_some(),
        Pic::Picture(picture) => window
            .get_asset::<SizedPicture>(&(Arc::clone(picture), pixels), cx)
            .is_some(),
        Pic::Scheme(path) => window
            .get_asset::<SchemeSvg>(&(Arc::clone(path), pixels, ink), cx)
            .is_some(),
        Pic::Shape(_) => true,
        Pic::System(icon) => window
            .get_asset::<SystemPicture>(&(Arc::clone(icon), pixels), cx)
            .is_some(),
    }
}

/// What an icon's loader got, an icon not read yet counted for the
/// frame's record (`frames`).
fn counted<T>(got: Option<T>) -> Option<T> {
    if got.is_none() {
        crate::frames::icon_waiting();
    }
    got
}

/// A theme's icon file at `size` px, in full color (`svg()` would render a
/// monochrome mask). An SVG is rasterized for the side it is drawn at
/// (`SizedSvg`); any other picture is decoded by `img()` as it is.
fn file_element(path: &Path, size: f32) -> AnyElement {
    let source: ImageSource = if is_svg(path) {
        let path: Arc<Path> = path.into();
        ImageSource::Custom(Arc::new(move |window: &mut Window, cx: &mut gpui::App| {
            let pixels = raster_side(size * window.scale_factor());
            counted(window.use_asset::<SizedSvg>(&(Arc::clone(&path), pixels), cx))
        }))
    } else {
        path.to_path_buf().into()
    };
    img(source).size(px(size)).flex_none().into_any_element()
}

/// A picture an icon names by its path at `size` px, from what was read
/// of it (`SizedPicture`).
fn picture_element(picture: &Arc<Picture>, size: f32) -> AnyElement {
    let picture = Arc::clone(picture);
    img(ImageSource::Custom(Arc::new(
        move |window: &mut Window, cx: &mut gpui::App| {
            let pixels = raster_side(size * window.scale_factor());
            counted(window.use_asset::<SizedPicture>(&(Arc::clone(&picture), pixels), cx))
        },
    )))
    .size(px(size))
    .flex_none()
    .into_any_element()
}

/// `pic` drawn as [`element`] draws it in `ink`, and in `chosen` where it
/// is painted on the selection's ground (`selection_text` its ink there):
/// a popup's row the pointer or the keys are on, which gpui's hover and
/// focus styles choose, not the code that builds it. A raster is drawn in
/// the ink it was asked in, never the ground's (`Ink::beside`); a shape
/// takes the ground's by itself.
pub fn element_on_ground(
    pic: &Pic,
    size: f32,
    ink: Ink,
    chosen: Ink,
    selection_text: Hsla,
) -> AnyElement {
    let Pic::Scheme(path) = pic else {
        return element(pic, size, ink);
    };
    let path = Arc::clone(path);
    img(ImageSource::Custom(Arc::new(
        move |window: &mut Window, cx: &mut gpui::App| {
            let ink = ink_on(window.element_ink(), selection_text, ink, chosen);
            scheme_image(&path, size, ink, window, cx)
        },
    )))
    .size(px(size))
    .flex_none()
    .into_any_element()
}

/// The ink a picture is drawn in where it is painted in `ground_ink` (the
/// ground's, `Window::element_ink`): `chosen` on the selection's ground
/// (`selection_text` its ink), else `ink`.
fn ink_on(ground_ink: Option<Hsla>, selection_text: Hsla, ink: Ink, chosen: Ink) -> Ink {
    if ground_ink == Some(selection_text) {
        chosen
    } else {
        ink
    }
}

/// An icon in KDE's color scheme `size` px wide in `ink`, as it is painted
/// (`Pic::Scheme`): rasterized at the window's scale, what other colors
/// drew there given back once it is; meanwhile as it was drawn last, in
/// other colors, never blank.
fn scheme_image(
    path: &Arc<Path>,
    size: f32,
    ink: Ink,
    window: &mut Window,
    cx: &mut gpui::App,
) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
    let pixels = raster_side(size * window.scale_factor());
    match counted(window.use_asset::<SchemeSvg>(&(Arc::clone(path), pixels, ink), cx)) {
        Some(Ok(image)) => {
            // Drawn in the colors now: what was drawn there before it,
            // given back, leaves the atlas.
            if RETIRING.load(std::sync::atomic::Ordering::Acquire) {
                let place = (Arc::clone(path), pixels);
                let retired = scheme_drawn().replaced(&place, &image);
                if let Some(retired) = retired {
                    cx.drop_image(retired, Some(&mut *window));
                }
            }
            Some(Ok(image))
        }
        None => drawn_last(path, pixels).map(Ok),
        failed => failed,
    }
}

/// skwir's own icon, the one its packages install
/// (`assets/org.skwir.skwir.svg`).
pub(crate) const APP_ICON: &[u8] = include_bytes!("../assets/org.skwir.skwir.svg");

/// skwir's icon at `size` px, rasterized for the side it is drawn at, as
/// a theme's SVG is.
pub fn app_icon(size: f32) -> AnyElement {
    img(ImageSource::Custom(Arc::new(
        move |window: &mut Window, cx: &mut gpui::App| {
            let pixels = raster_side(size * window.scale_factor());
            window.use_asset::<AppIcon>(&pixels, cx)
        },
    )))
    .size(px(size))
    .flex_none()
    .into_any_element()
}

/// Whether an icon file is an SVG drawing (`.svgz` compressed).
fn is_svg(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("svgz"))
}

/// The sides, in device pixels, an SVG icon is rasterized at: the drawn
/// side rounded up to one of these, so a zoom that moves the size a little
/// draws from the same bitmap, and at most the last, the largest any icon
/// was drawn from before (the grid's largest icon is enlarged past it).
const RASTER_SIDES: [u32; 9] = [16, 24, 32, 48, 64, 96, 128, 192, 256];

/// The side an icon drawn `device` pixels wide is rasterized at.
fn raster_side(device: f32) -> u32 {
    let device = device.ceil().max(1.) as u32;
    RASTER_SIDES
        .into_iter()
        .find(|side| *side >= device)
        .unwrap_or(RASTER_SIDES[RASTER_SIDES.len() - 1])
}

/// An SVG icon rasterized within a side of device pixels, loaded by GPUI's
/// asset system on its background executor and kept by it per (file,
/// side), as `img()` keeps a picture per file.
enum SizedSvg {}

impl Asset for SizedSvg {
    type Source = (Arc<Path>, u32);
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    // An `async fn` would hold `cx`, and GPUI wants a future that outlives
    // the call; the work stays in the future, on the background executor.
    #[allow(clippy::manual_async_fn)]
    fn load(
        (path, side): Self::Source,
        _cx: &mut gpui::App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        async move { render_image(icons::rasterize(&path, side)) }
    }
}

/// A picture an icon names by its path (`Pic::Picture`) within a side of
/// device pixels, from what was read of it (`read_picture`): kept per
/// (file, side) as `SizedSvg` keeps a file's, the file never read again.
enum SizedPicture {}

impl Asset for SizedPicture {
    type Source = (Arc<Picture>, u32);
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    // As `SizedSvg::load`: the work stays in the future.
    #[allow(clippy::manual_async_fn)]
    fn load(
        (picture, side): Self::Source,
        _cx: &mut gpui::App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        async move {
            let drawn = held_within(&picture, side)
                .ok_or_else(|| anyhow::anyhow!("a picture's pixels do not fill its size"));
            let image = render_image(drawn)?;
            // What the window gives back once it lets go of the picture
            // (`let_go_pictures`).
            if let Ok(mut drawn) = pictures_drawn().lock() {
                drawn.insert((picture, side), Arc::downgrade(&image));
            }
            Ok(image)
        }
    }
}

/// An SVG icon in KDE's color scheme (`Pic::Scheme`) rasterized within a
/// side of device pixels in an `Ink`, kept per (file, side, ink) as
/// `SizedSvg` keeps a file's. What other colors drew is given back once
/// the theme's are settled (`colors_now`).
enum SchemeSvg {}

type SchemeKey = (Arc<Path>, u32, Ink);

/// A file at a side of device pixels: where `SchemeDrawn` keeps what it
/// was drawn as last.
type Place = (Arc<Path>, u32);

/// What was drawn of icons in KDE's color scheme.
#[derive(Default)]
struct SchemeDrawn {
    /// Each raster, as long as GPUI keeps it: what `colors_now` gives back.
    drawn: HashMap<SchemeKey, Weak<RenderImage>>,
    /// The last rasterized of each file at each side, drawn while it is
    /// rasterized in other colors (`element`): at most one a file and
    /// side, the one GPUI keeps for the colors now once they are drawn.
    last: HashMap<Place, Arc<RenderImage>>,
    /// Rasters given back while still the last of their place, waiting
    /// for it in the colors now: dropped from the atlas once that is drawn
    /// (`element`), else at the next settling (`settle`).
    retiring: HashMap<Place, Arc<RenderImage>>,
    /// The colors given back to last (`colors_now`), and whether a value
    /// was shown before it was taken since.
    settled: Option<InkColors>,
    previewed: bool,
}

/// What a settling gives back: the rasters GPUI's asset cache forgets,
/// and those the atlas drops now.
#[derive(Default)]
struct GivenBack {
    forgotten: Vec<SchemeKey>,
    dropped: Vec<Arc<RenderImage>>,
}

/// Whether `SchemeDrawn::retiring` holds any: what `element` asks each
/// time it draws, without the lock.
static RETIRING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl SchemeDrawn {
    /// `image` rasterized for `key`: kept, and its place's last.
    fn loaded(&mut self, key: SchemeKey, image: &Arc<RenderImage>) {
        self.last
            .insert((Arc::clone(&key.0), key.1), Arc::clone(image));
        self.drawn.insert(key, Arc::downgrade(image));
    }

    /// The colors are `now`'s: every raster in other colors is given back.
    /// One that is the last of its place gives way there to its place's
    /// raster in the colors now, else stays its last, drawn until there
    /// is one (`retiring`); no raster given back is drawn from `last`
    /// after the atlas let go of it.
    fn settle(&mut self, now: &InkColors) -> GivenBack {
        let current: HashMap<Place, Arc<RenderImage>> = self
            .drawn
            .iter()
            .filter(|((_, _, ink), _)| ink.is_of(now))
            .filter_map(|((path, side, _), image)| {
                Some(((Arc::clone(path), *side), image.upgrade()?))
            })
            .collect();
        let mut given = GivenBack::default();
        // What waited from the settling before goes now: colors moved
        // twice while its place was not drawn again.
        for (place, image) in self.retiring.drain() {
            if self
                .last
                .get(&place)
                .is_some_and(|last| Arc::ptr_eq(last, &image))
            {
                match current.get(&place) {
                    Some(now) => self.last.insert(place, Arc::clone(now)),
                    None => self.last.remove(&place),
                };
            }
            given.dropped.push(image);
        }
        let gone: Vec<SchemeKey> = self
            .drawn
            .keys()
            .filter(|(_, _, ink)| !ink.is_of(now))
            .cloned()
            .collect();
        for key in gone {
            let image = self.drawn.remove(&key).and_then(|weak| weak.upgrade());
            let place = (Arc::clone(&key.0), key.1);
            given.forgotten.push(key);
            let Some(image) = image else { continue };
            if self
                .last
                .get(&place)
                .is_some_and(|last| Arc::ptr_eq(last, &image))
            {
                if let Some(now) = current.get(&place) {
                    self.last.insert(place, Arc::clone(now));
                } else {
                    self.retiring.insert(place, image);
                    continue;
                }
            }
            given.dropped.push(image);
        }
        RETIRING.store(
            !self.retiring.is_empty(),
            std::sync::atomic::Ordering::Release,
        );
        given
    }

    /// `place` is drawn in the colors now, as `image`: what retired there
    /// goes, and `image` is its last.
    fn replaced(&mut self, place: &Place, image: &Arc<RenderImage>) -> Option<Arc<RenderImage>> {
        let retired = self.retiring.remove(place)?;
        if self
            .last
            .get(place)
            .is_some_and(|last| Arc::ptr_eq(last, &retired))
        {
            self.last.insert(place.clone(), Arc::clone(image));
        }
        RETIRING.store(
            !self.retiring.is_empty(),
            std::sync::atomic::Ordering::Release,
        );
        Some(retired)
    }
}

fn scheme_drawn() -> std::sync::MutexGuard<'static, SchemeDrawn> {
    static DRAWN: std::sync::OnceLock<Mutex<SchemeDrawn>> = std::sync::OnceLock::new();
    DRAWN
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What `path` was rasterized in last at `side`, in whatever colors.
fn drawn_last(path: &Arc<Path>, side: u32) -> Option<Arc<RenderImage>> {
    scheme_drawn().last.get(&(Arc::clone(path), side)).cloned()
}

impl Asset for SchemeSvg {
    type Source = SchemeKey;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    // As `SizedSvg::load`: the work stays in the future.
    #[allow(clippy::manual_async_fn)]
    fn load(
        (path, side, ink): Self::Source,
        _cx: &mut gpui::App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        async move {
            let sheet = ink.style_sheet();
            let image = render_image(icons::rasterize_styled(&path, side, Some(&sheet)))?;
            scheme_drawn().loaded((path, side, ink), &image);
            Ok(image)
        }
    }
}

/// The theme's colors are `theme`'s, or `previewing`: a value shown
/// before it is taken (Colors from's list, `settings::previewed`). Once
/// they are settled, what icons in KDE's color scheme were drawn in other
/// colors is given back (GPUI's asset cache keeps a picture until told to
/// forget it, the atlas its texture until it is dropped): while values
/// are shown, every one's is kept, so going back to one draws it at once.
/// Only the colors an ink reads count (`InkColors`). A file drawn in new
/// colors shows as it was last drawn until it is rasterized in them.
pub fn colors_now(
    theme: &crate::theme::Theme,
    previewing: bool,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let given = {
        let mut drawn = scheme_drawn();
        if previewing {
            drawn.previewed = true;
            return;
        }
        let now = InkColors::of(theme);
        if !drawn.previewed && drawn.settled == Some(now) {
            return;
        }
        drawn.settled = Some(now);
        drawn.previewed = false;
        drawn.settle(&now)
    };
    for key in given.forgotten {
        cx.remove_asset::<SchemeSvg>(&key);
    }
    for image in given.dropped {
        cx.drop_image(image, Some(&mut *window));
    }
}

/// skwir's icon (`APP_ICON`) rasterized within a side of device pixels,
/// kept per side as `SizedSvg` keeps a file's.
enum AppIcon {}

impl Asset for AppIcon {
    type Source = u32;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    // As `SizedSvg::load`: the work stays in the future.
    #[allow(clippy::manual_async_fn)]
    fn load(side: u32, _cx: &mut gpui::App) -> impl Future<Output = Self::Output> + Send + 'static {
        async move { render_image(skwir_platform::inspection::drawing_within(APP_ICON, side)) }
    }
}

/// A rasterized SVG as GPUI draws it.
fn render_image(
    drawn: anyhow::Result<skwir_platform::inspection::Decoded>,
) -> Result<Arc<RenderImage>, ImageCacheError> {
    let drawn = drawn.map_err(|e| ImageCacheError::Other(Arc::new(e)))?;
    crate::thumbs::owned_render_image(drawn.width, drawn.height, drawn.rgba).ok_or_else(|| {
        ImageCacheError::Other(Arc::new(anyhow::anyhow!(
            "an icon's pixels do not fill its size"
        )))
    })
}

/// A system icon drawn within a side of device pixels
/// (`skwir_platform::system_icons::picture`), loaded by GPUI's asset
/// system on its background executor and kept per (icon, side).
enum SystemPicture {}

impl Asset for SystemPicture {
    type Source = (Arc<SystemIcon>, u32);
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    // As `SizedSvg::load`: the work stays in the future.
    #[allow(clippy::manual_async_fn)]
    fn load(
        (icon, side): Self::Source,
        _cx: &mut gpui::App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        async move {
            let none =
                || ImageCacheError::Other(Arc::new(anyhow::anyhow!("the system has no such icon")));
            let picture = system_icons::picture(&icon, side)
                .map_err(|e| ImageCacheError::Other(Arc::new(e)))?
                .ok_or_else(none)?;
            let image = crate::thumbs::to_render_image(&picture).ok_or_else(none)?;
            // A file's own, one per file: what the window gives back once
            // it is no longer drawn (`let_go`).
            if matches!(*icon, SystemIcon::Path(_))
                && let Ok(mut drawn) = own_drawn().lock()
            {
                drawn.insert(((*icon).clone(), side), Arc::downgrade(&image));
            }
            Ok(image)
        }
    }
}

/// An entry's icon as straight RGBA pixels, for a picture that leaves the
/// window and must be pixels of its own (a drag's, which the compositor
/// shows once it leaves): what it is looked up by, the side it is drawn
/// within, the colors it is drawn in, and the theme it was asked of.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct IconPixels {
    want: Want,
    side: u32,
    ink: Ink,
    theme: Option<String>,
}

impl IconPixels {
    /// Looked up and drawn: blocks on the theme and the icon's file.
    fn draw(&self) -> Option<Image> {
        let decoded = |drawn: skwir_platform::inspection::Decoded| Image {
            width: drawn.width,
            height: drawn.height,
            rgba: drawn.rgba.into(),
        };
        match resolve(&self.want, u16::try_from(self.side).unwrap_or(u16::MAX))? {
            Pic::Theme(path) => icon_file(&path, self.side).map(decoded),
            Pic::Scheme(path) => {
                icons::rasterize_styled(&path, self.side, Some(&self.ink.style_sheet()))
                    .ok()
                    .map(decoded)
            }
            Pic::Shape(path) => icon_file(&path, self.side).map(|mut drawn| {
                tint(&mut drawn.rgba, self.ink.text);
                decoded(drawn)
            }),
            Pic::System(icon) => system_icons::picture(&icon, self.side).ok()?,
            Pic::Picture(picture) => held_within(&picture, self.side).map(decoded),
        }
    }
}

/// A shape's pixels (straight RGBA) in `color`, as `svg()` draws one: its
/// coverage, in one color.
fn tint(rgba: &mut [u8], color: [u8; 4]) {
    let [r, g, b, a] = color;
    for p in rgba.as_chunks_mut::<4>().0 {
        *p = [r, g, b, (u16::from(p[3]) * u16::from(a) / 255) as u8];
    }
}

/// A theme's icon file drawn within `side` pixels: an SVG fitted to it, a
/// picture shrunk to it.
fn icon_file(path: &Path, side: u32) -> Option<skwir_platform::inspection::Decoded> {
    use skwir_platform::inspection;
    if is_svg(path) {
        return icons::rasterize(path, side).ok();
    }
    let cancel = skwir_core::CancelToken::new();
    let bounds = inspection::limits::Bounds::QUICK;
    let refusal = words!(
        icons_too_large = "Icon exceeds { $size } preview limit",
        size = Size(bounds.binary_input() as u64),
        note = "Why a theme's icon is not drawn: its file is larger than a preview reads. size: that bound."
    );
    let bytes = inspection::read_file(path, bounds, refusal, &cancel).ok()?;
    inspection::picture(&bytes, side).ok()
}

/// `icon`'s pixels once looked up and drawn on GPUI's background executor,
/// and kept by its asset cache; until then `None`, and the view drawing
/// is drawn again when they arrive. `Some(None)`: no icon to draw.
pub fn pixels(icon: &IconPixels, window: &mut Window, cx: &mut gpui::App) -> Option<Option<Image>> {
    window.use_asset::<EntryPixels>(icon, cx)
}

enum EntryPixels {}

impl Asset for EntryPixels {
    type Source = IconPixels;
    type Output = Option<Image>;

    // As `SizedSvg::load`: the work stays in the future.
    #[allow(clippy::manual_async_fn)]
    fn load(
        icon: IconPixels,
        _cx: &mut gpui::App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        async move { icon.draw() }
    }
}

/// What an entry's picture says of a link: nothing, that it is one, or
/// that it leads nowhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Link {
    #[default]
    None,
    Leads,
    Broken,
}

impl Link {
    pub fn of(e: &Entry) -> Self {
        if !e.is_link() {
            Link::None
        } else if e.is_broken_link() {
            Link::Broken
        } else {
            Link::Leads
        }
    }
}

/// What an entry's picture is marked with on its corner: a link, leading
/// somewhere or nowhere, or a place that is a tag's, in its color (a place
/// is a folder holding files kept elsewhere). Every view marks entries
/// this one way (`marked`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    Link(Link),
    /// A tag's place, the tag's color.
    Tag(usize),
}

/// What a picture is marked with (`marked`): what the entry is, a mark on
/// its bottom-right corner, and whether it is hidden though its name does
/// not say so (`Entry::hidden_unsaid`), one on its bottom-left. Marks say
/// what a file is, in any view; what it is to the view (cut, only the way
/// to what a filter keeps) is said by fading it whole, never by a mark
/// (docs/invariants/views.md). What plays (`plays`) is a badge of its own
/// in the middle of the picture, the player's, which a click steers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub mark: Mark,
    pub hidden: bool,
    /// Hidden, drawn paler (`entry::HiddenLook::Dimmed`): the picture
    /// under the marks, never the marks nor the name.
    pub dimmed: bool,
    pub plays: Option<Plays>,
    /// What its repository says of it (ADR-134): a mark on its top-right
    /// corner (`vcs_mark`), none for what is ignored.
    pub vcs: Option<skwir_core::vcs::State>,
}

impl From<Mark> for Marks {
    fn from(mark: Mark) -> Self {
        Marks {
            mark,
            ..Marks::default()
        }
    }
}

/// The file the player plays (`playing::NowPlaying`), as its picture says
/// it: playing, or paused where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plays {
    Playing,
    Paused,
}

impl Plays {
    /// What a screen reader hears of it with the entry's name.
    pub fn said(self) -> Words {
        match self {
            Plays::Playing => words!(
                icons_plays_playing = "playing",
                note = "What a screen reader hears after a file's name: the player plays it."
            ),
            Plays::Paused => words!(
                icons_plays_paused = "paused",
                note = "What a screen reader hears after a file's name: the player paused it."
            ),
        }
    }
}

impl Mark {
    /// An entry's: the tag of a place that is a tag's, else its link.
    pub fn of(link: Link, tag: Option<usize>) -> Mark {
        match (tag, link) {
            (Some(color), _) => Mark::Tag(color),
            (None, Link::None) => Mark::None,
            (None, link) => Mark::Link(link),
        }
    }
}

/// The glyph and the color of the mark a state of its repository puts on
/// an entry's picture (ADR-134), each its own shape, so no state is told
/// by its color alone: a sign in the error color for a conflict, a dot in
/// the warning color for a change, a check for what is staged and a plus
/// for what is new, in the success color. What is ignored is not marked.
pub fn vcs_mark(
    state: skwir_core::vcs::State,
    theme: &crate::theme::Theme,
) -> Option<(&'static str, gpui::Hsla)> {
    use skwir_core::vcs::State;
    match state {
        State::Conflict => Some(("warning", theme.error)),
        State::Changed => Some(("dot", theme.warning)),
        State::Staged => Some(("check", theme.success)),
        State::New => Some(("plus", theme.success)),
        State::Ignored => None,
    }
}

/// How opaque a hidden entry's picture is drawn while hidden files are
/// dimmed (`entry::HiddenLook::Dimmed`, issue #46): its name left whole,
/// where a cut entry fades whole (`list::CUT_OPACITY`), so the two read
/// apart.
pub const HIDDEN_OPACITY: f32 = 0.5;

/// `picture` (an icon or a thumbnail about `size` px) with its marks on
/// badges: on its bottom-right corner a bent arrow for a link (in the error
/// color for one that leads nowhere), the tag's mark in its color for a
/// tag's place; on its bottom-left, a crossed eye for a hidden entry
/// (`Marks::hidden`: one whose name does not say so, or every one where
/// the user chose so); on its top-right, what its repository says of it
/// (`vcs_mark`); in its middle, round, a speaker while it plays and the
/// pause bars while it is paused (`playing_badge`). A hidden one dimmed
/// (`Marks::dimmed`) is drawn paler under its marks, which stay whole.
/// Unmarked, it is returned as it is.
pub fn marked(
    picture: AnyElement,
    size: f32,
    marks: impl Into<Marks>,
    theme: &crate::theme::Theme,
) -> AnyElement {
    let marks = marks.into();
    let corner = match marks.mark {
        Mark::None | Mark::Link(Link::None) => None,
        Mark::Link(Link::Leads) => Some(("link", theme.text)),
        Mark::Link(Link::Broken) => Some(("link", theme.error)),
        Mark::Tag(color) => Some(("tag", theme.tag(color))),
    };
    let vcs = marks.vcs.and_then(|state| vcs_mark(state, theme));
    let picture = if marks.dimmed {
        div()
            .flex_none()
            .opacity(HIDDEN_OPACITY)
            .child(picture)
            .into_any_element()
    } else {
        picture
    };
    if corner.is_none() && !marks.hidden && marks.plays.is_none() && vcs.is_none() {
        return picture;
    }
    // Large enough to read on a list's 16 px icons, and growing slower
    // than the picture: a corner, never a cover.
    let badge = (size * 0.3 + 6.).round().clamp(11., 22.);
    let on = |glyph: &str, color: gpui::Hsla| {
        div()
            .absolute()
            .size(px(badge))
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .bg(theme.bg)
            .border_1()
            .border_color(theme.border)
            .child(crate::controls::glyph(glyph, color, badge - 2.))
    };
    div()
        .relative()
        .flex_none()
        .child(picture)
        .when_some(corner, |d, (glyph, color)| {
            d.child(on(glyph, color).bottom(px(-1.)).inset_end(px(-1.)))
        })
        .when(marks.hidden, |d| {
            d.child(
                on("eye-off", theme.text)
                    .bottom(px(-1.))
                    .inset_start(px(-1.)),
            )
        })
        .when_some(vcs, |d, (glyph, color)| {
            d.child(on(glyph, color).top(px(-1.)).inset_end(px(-1.)))
        })
        .when_some(marks.plays, |d, plays| {
            d.child(playing_badge(plays, size, theme))
        })
        .into_any_element()
}

/// The side of the badge saying what plays on a picture of `size` px: a
/// share of a large picture (a tile's), which is seen around it, and the
/// whole of a small one (a list's icon), where a share would be a glyph
/// too small to read; between 12 and 32 px.
pub(crate) fn playing_side(size: f32) -> f32 {
    (size * 0.4 + 4.).max(size.min(20.)).clamp(12., 32.).round()
}

/// A round badge in the middle of a picture: a speaker while its file
/// plays, the pause bars while it is paused, in the accent on its own
/// ground, chosen or not. A click on it pauses or plays on (the core's
/// `player.request`, which the window that plays carries out, ADR-122);
/// the press is its own, so the entry under it is neither selected nor
/// dragged.
fn playing_badge(plays: Plays, size: f32, theme: &crate::theme::Theme) -> gpui::Div {
    let disc = playing_side(size);
    // What a click does is its name: the badge is a button of its own,
    // the entry's description saying what plays (`entry::said`).
    let (glyph, tip, name) = match plays {
        Plays::Playing => (
            "volume",
            words!(
                icons_badge_playing_tip = "Playing · click to pause",
                note = "Pointing at the badge on the picture of the file the player plays."
            ),
            words!(
                icons_badge_pause = "Pause",
                note = "The name a screen reader hears of the badge on the picture of the file the player plays: a button that pauses it."
            ),
        ),
        Plays::Paused => (
            "pause",
            words!(
                icons_badge_paused_tip = "Paused · click to play",
                note = "Pointing at the badge on the picture of the file the player paused."
            ),
            words!(
                icons_badge_play = "Play",
                note = "The name a screen reader hears of the badge on the picture of the file the player paused: a button that plays it on."
            ),
        ),
    };
    let tip: gpui::SharedString = tip.say().into();
    // The picture around it answers as the entry does: only the disc is
    // the player's.
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .id("playing-badge")
                .role(gpui::Role::Button)
                .aria_label(name.say())
                .size(px(disc))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme.bg)
                .border_1()
                .border_color(theme.border)
                .child(crate::controls::glyph(
                    glyph,
                    theme.accent,
                    (disc * 0.7).round(),
                ))
                .cursor_pointer()
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(|_, window, cx| {
                    cx.stop_propagation();
                    window.dispatch_action(
                        Box::new(crate::keymap::RunCommand {
                            name: "player.request".into(),
                            args: serde_json::json!({ "request": "play_pause" }),
                        }),
                        cx,
                    );
                })
                .tooltip(move |_, cx| crate::toolbar::tooltip(tip.clone(), cx)),
        )
}

/// An entry's picture at `size` px when it has no thumbnail: its theme
/// icon, else a square (a folder's in the accent) until the theme answers;
/// marked (`marked`). The one every view draws, `chosen` where the entry is
/// (on the selection, `Ink::beside`).
pub fn entry_picture(
    icon: &Found,
    is_dir: bool,
    size: f32,
    marks: impl Into<Marks>,
    chosen: bool,
    theme: &crate::theme::Theme,
) -> AnyElement {
    let picture = if let Found::Pic(icon) = icon {
        element(icon, size, Ink::beside(theme, chosen))
    } else {
        // Its stand-in: for now where its icon is not known yet, for good
        // where the theme has none.
        if *icon == Found::NotYet {
            crate::frames::icon_unknown();
        }
        div()
            .size(px(size))
            .flex_none()
            .rounded_sm()
            .bg(if chosen {
                theme.selection_text
            } else if is_dir {
                theme.accent
            } else {
                theme.text_muted
            })
            .into_any_element()
    };
    marked(picture, size, marks, theme)
}

/// The own icon (ADR-156) the panes listing `e`, at `path`, have of it
/// from the providers' pass: `Some(None)` where one lists it without one,
/// `None` where none lists it. Found by the file `e` is and its name
/// (`Pane::entry_at`), never by walking a name's entries (a search lists
/// thousands under one name): what a dialog lists is linear in its rows.
/// From memory, the workspace's lock taken for the lookup alone: a
/// dialog's worker asks it of each folder as it reads it.
pub fn listed_icon(app: &App, e: &Entry, path: &Path) -> Option<Option<Arc<str>>> {
    let workspace = app.workspace.read();
    let listed = workspace
        .panes()
        .iter()
        .find_map(|pane| pane.entry_at(e.file(), path))?;
    Some(
        listed
            .metadata
            .value(skwir_core::entry::keys::ICON)
            .and_then(skwir_core::Value::as_str)
            .map(Arc::from),
    )
}

/// An entry's picture kept without the entry: what a dialog lists by path
/// (the question before a deletion, the names a plan found taken) is read
/// on a worker, and each item drawn as the views draw it (`entry_picture`,
/// docs/invariants/views.md), its icon looked up as theirs are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pictured {
    want: Want,
    /// A folder's path, and where it leads for a link: where its place
    /// is looked for as it is drawn, the window's places at hand
    /// (`PlaceIcons::of_paths`).
    folder: Option<(PathBuf, Option<PathBuf>)>,
    is_dir: bool,
    link: Link,
    /// Hidden (`Entry::is_hidden`), and whether its name does not say so
    /// (`Entry::hidden_unsaid`): what the user's look draws of it
    /// (`HiddenLook`), as the views do.
    hidden: bool,
    unsaid: bool,
}

impl Pictured {
    /// `e` as the views picture it, its file at `path` (read where the
    /// system draws a file's own icon: an application, a shortcut). A
    /// folder's place is looked up as it is drawn, before its own icon.
    pub fn of(e: &Entry, path: &Path) -> Self {
        let want = Want::of_entry(e, || Some(path.to_path_buf()), &PlaceIcons::default());
        Pictured {
            folder: e
                .is_dir()
                .then(|| (path.to_path_buf(), leads_to(e).map(Path::to_path_buf))),
            want,
            is_dir: e.is_dir(),
            link: Link::of(e),
            hidden: e.is_hidden(),
            unsaid: e.hidden_unsaid(),
        }
    }

    /// `e`, stat-ed at `path` for a dialog, as the views picture it: a
    /// folder with the icon its user gave it (ADR-156), which a stat alone
    /// does not say, as the pane listing it has it from the providers'
    /// pass (`listed_icon`). One no pane lists is pictured from its stat
    /// alone: its place's, or a folder. On a dialog's worker.
    pub fn listed(app: &App, e: &Entry, path: &Path) -> Self {
        let icon = e
            .is_dir()
            .then(|| listed_icon(app, e, path))
            .flatten()
            .flatten();
        Pictured::given(e, path, icon)
    }

    /// `e` at `path` as the views picture it, a folder with the own icon
    /// `icon` where it has one (`listed`).
    pub fn given(e: &Entry, path: &Path, icon: Option<Arc<str>>) -> Self {
        match icon {
            Some(icon) if e.is_dir() => {
                let mut e = e.clone();
                e.metadata.set(
                    skwir_core::entry::keys::ICON,
                    skwir_core::Value::Text(icon),
                    skwir_core::Provenance::User,
                );
                Pictured::of(&e, path)
            }
            _ => Pictured::of(e, path),
        }
    }

    /// What is not there yet (what a step makes: an archive's member),
    /// known by its name alone.
    pub fn named(name: &std::ffi::OsStr, folder: bool) -> Self {
        Pictured {
            want: if folder {
                Want::Folder
            } else {
                Want::for_name(name)
            },
            folder: None,
            is_dir: folder,
            link: Link::None,
            hidden: false,
            unsaid: false,
        }
    }

    /// Marked as a link leading somewhere: what comes where a plan makes a
    /// link to it.
    #[must_use]
    pub fn linked(self) -> Self {
        Pictured {
            link: Link::Leads,
            ..self
        }
    }

    /// Drawn `size` px, its icon looked up in `icons` (asked for on a
    /// worker when not known yet: `IconCache::request` after drawing), a
    /// hidden one as `look` draws it in the views.
    pub fn picture(
        &self,
        icons: &mut IconCache,
        size: u16,
        look: crate::views::entry::HiddenLook,
        theme: &crate::theme::Theme,
    ) -> AnyElement {
        let place = self.folder.as_ref().and_then(|(own, leads_to)| {
            icons
                .places
                .of_paths(Some(own.as_path()), leads_to.as_deref())
        });
        let icon = icons.answer(place.map_or_else(|| self.want.clone(), Want::Place), size);
        let marks = Marks {
            mark: Mark::Link(self.link),
            hidden: look.marks_of(self.hidden, self.unsaid),
            dimmed: look.dims_of(self.hidden),
            ..Marks::default()
        };
        entry_picture(&icon, self.is_dir, f32::from(size), marks, false, theme)
    }
}

/// A named icon at `size` px: in its own colors, or in `ink` (`element`).
pub fn themed(pic: &Pic, size: f32, ink: Ink) -> AnyElement {
    element(pic, size, ink)
}

#[cfg(test)]
mod tests {
    use super::{
        APP_ICON, IconCache, Ink, OWN_KEPT, OwnIcons, Pic, Pictured, PlaceIcons, SystemIcon, Want,
        is_svg, is_symbolic, preloaded, raster_side, tint,
    };
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    /// What a picker draws apart is kept while drawn lately, the oldest
    /// given back past `APART_KEPT` (never what this frame drew), and all
    /// of it once the picker folds.
    #[test]
    fn what_a_picker_draws_apart_is_given_back() {
        let pic = |n: usize| Pic::Theme(Arc::from(Path::new(&format!("/icons/{n}.svg"))));
        let key = |n: usize| (Want::Named(n.to_string()), 20, 24, ink());
        let kept = super::APART_KEPT;
        let mut apart = super::Apart::default();
        apart.begin_frame();
        for n in 0..kept {
            apart.drawn(key(n), &pic(n));
        }
        assert!(apart.begin_frame().is_empty(), "within the bound");
        apart.begin_frame();
        for n in kept..kept + 10 {
            apart.drawn(key(n), &pic(n));
        }
        let gone = apart.begin_frame();
        assert_eq!(gone.len(), 10);
        assert!(gone.iter().all(|((want, _, _, _), _)| {
            matches!(want, Want::Named(n) if n.parse::<usize>().is_ok_and(|n| n < 10))
        }));
        apart.forget();
        assert_eq!(apart.begin_frame().len(), kept);
        apart.forget();
        assert!(apart.begin_frame().is_empty(), "nothing left to give back");

        // One let go of and drawn again in that frame stays: only the
        // one after it goes.
        let mut apart = super::Apart::default();
        apart.begin_frame();
        for n in 0..kept {
            apart.drawn(key(n), &pic(n));
        }
        apart.begin_frame();
        apart.begin_frame();
        apart.drawn(key(kept), &pic(kept));
        apart.drawn(key(0), &pic(0));
        let gone: Vec<ApartKeyOf> = apart
            .begin_frame()
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        assert_eq!(gone, [key(1)]);
    }

    type ApartKeyOf = (Want, u16, u32, Ink);

    /// A picture painted on the selection's ground takes the chosen ink,
    /// anywhere else (no ground, another's) its own.
    #[test]
    fn a_picture_on_the_chosen_ground_takes_its_ink() {
        let selection_text: gpui::Hsla = gpui::rgb(0x0a_2a_6b).into();
        let other: gpui::Hsla = gpui::rgb(0x66_66_66).into();
        let chosen = Ink {
            text: [10, 42, 107, 255],
            ..ink()
        };
        let ink_on = |ground| super::ink_on(ground, selection_text, ink(), chosen);
        assert_eq!(ink_on(Some(selection_text)), chosen);
        assert_eq!(ink_on(None), ink());
        assert_eq!(ink_on(Some(other)), ink());
    }

    /// The menus' named icons are found again only when what they name
    /// changes, or once forgotten (an icon arrived, the theme changed):
    /// never at each frame for a name nothing draws.
    #[test]
    fn named_icons_are_found_again_only_when_asked_anew() {
        let mut cache = IconCache::default();
        let mut found = super::NamedIcons::default();
        let names = ["archive", "not-one-of-skwir-s", "theme:skwir-test-absent"];
        assert!(found.gather(&mut cache, 16, || names.iter().copied()));
        assert!(found.contains_key("archive"));
        assert!(!found.contains_key("not-one-of-skwir-s"));
        assert!(
            !found.gather(&mut cache, 16, || names.iter().copied()),
            "the same names, one not found: kept"
        );
        found.forget();
        assert!(found.gather(&mut cache, 16, || names.iter().copied()));
        assert!(found.gather(&mut cache, 16, || ["archive"].into_iter()));
        assert!(!found.contains_key("theme:skwir-test-absent"));
    }

    /// An ink to draw in, for what a test draws.
    fn ink() -> Ink {
        Ink {
            text: [1, 2, 3, 255],
            ground: [250, 250, 250, 255],
            accent: [0, 0, 255, 255],
            positive: [0, 255, 0, 255],
            neutral: [255, 255, 0, 255],
            negative: [255, 0, 0, 255],
        }
    }

    /// An icon is not known yet from the frame that misses it until its
    /// answer arrives, asked once meanwhile; then it is known, the theme's
    /// picture or none, which the theme lacks for good: a row drawn with
    /// its stand-in for that is no picture still to come, which a frame
    /// counts and a folder gone to waits for (GitHub's runner has no icon
    /// theme: every row was counted not known, every step waited its
    /// hold out).
    #[test]
    fn an_icon_the_theme_lacks_is_known_not_to_come() {
        use super::Found;
        let mut cache = IconCache::default();
        let answer = |cache: &mut IconCache, want: Want| cache.answer(want, 20);
        assert_eq!(answer(&mut cache, Want::Folder), Found::NotYet, "missed");
        assert!(cache.wanted.contains(&(Want::Folder, 20)));
        // Asked (`request`): on its way, not asked again.
        let asked: Vec<_> = cache.wanted.drain().collect();
        cache.asking.extend(asked);
        assert_eq!(answer(&mut cache, Want::Folder), Found::NotYet);
        assert!(cache.wanted.is_empty(), "not asked twice");
        // Answered: none in the theme, and a picture for another.
        let pic = Pic::Theme(Arc::from(Path::new("/icons/text.svg")));
        let text = Want::Named("text-x-generic".into());
        cache.asking.insert((text.clone(), 20));
        if let Ok(mut results) = cache.results.lock() {
            results.push(((Want::Folder, 20), None));
            results.push(((text.clone(), 20), Some(pic.clone())));
        }
        assert!(cache.absorb(), "a picture arrived");
        assert!(cache.asking.is_empty());
        assert_eq!(answer(&mut cache, Want::Folder), Found::Lacks);
        assert_eq!(answer(&mut cache, text), Found::Pic(pic));
        assert!(cache.wanted.is_empty(), "known: asked no more");
        // Another theme: not known again.
        cache.set_theme(Some("Another".into()));
        assert_eq!(answer(&mut cache, Want::Folder), Found::NotYet);
        cache.set_theme(None);
    }

    /// A row's stand-in is counted as an icon still to come only where it
    /// is (`frames`): not where the theme has none.
    #[test]
    fn a_stand_in_for_good_is_no_icon_to_come() {
        use super::{Found, entry_picture};
        let theme = crate::theme::Theme::light();
        crate::frames::begin(true);
        let _ = entry_picture(&Found::Lacks, false, 16., super::Mark::None, false, &theme);
        assert_eq!(crate::frames::unknown(), 0);
        let _ = entry_picture(&Found::NotYet, true, 16., super::Mark::None, true, &theme);
        assert_eq!(crate::frames::unknown(), 1);
        crate::frames::begin(false);
    }

    /// What a picker draws apart is its own, keyed by its window's cache
    /// and the ink: let go of, it takes its own answer from `known`, never
    /// another's for the same file (a view's), and gives back only its
    /// own rasters.
    #[test]
    fn what_a_picker_draws_apart_is_its_own() {
        let mut cache = IconCache::default();
        let pic = Pic::Theme(Arc::from(Path::new("/icons/folder.svg")));
        let known = cache.known.entry(20).or_default();
        known.insert(Want::Named("folder".into()), Some(pic.clone()));
        known.insert(Want::Folder, Some(pic.clone()));
        let owner = cache.apart.owner;
        let own_colors = super::IN_ITS_OWN_COLORS;
        assert_eq!(
            cache.draw_apart("folder", 20, ink(), 1.),
            Some((pic.clone(), 24, own_colors, owner))
        );
        assert_eq!(cache.draw_apart("absent", 20, ink(), 1.), None);
        assert_ne!(IconCache::default().apart.owner, owner, "another window's");
        cache.forget_apart();
        let let_go = cache.begin_frame();
        assert_eq!(let_go.apart, [(pic.clone(), 24, own_colors, owner)]);
        let known = &cache.known[&20];
        assert!(!known.contains_key(&Want::Named("folder".into())));
        assert_eq!(
            known.get(&Want::Folder),
            Some(&Some(pic)),
            "a view's answer stays"
        );
        assert!(cache.begin_frame().apart.is_empty());
    }

    /// A cell lit or not draws a picture in its own colors from one raster,
    /// at once; one in an ink (a scheme's, a shape) from one each, and
    /// while the other ink's is rasterized, from the last drawn in any ink.
    #[test]
    fn a_highlight_moving_never_blanks_a_cell() {
        let mut cache = IconCache::default();
        let picture = Pic::Theme(Arc::from(Path::new("/icons/gimp.png")));
        let scheme = Pic::Scheme(Arc::from(Path::new("/icons/edit.svg")));
        let known = cache.known.entry(20).or_default();
        known.insert(Want::Named("gimp".into()), Some(picture));
        known.insert(Want::Named("edit".into()), Some(scheme));
        let lit = Ink {
            text: [10, 42, 107, 255],
            ..ink()
        };
        let plain = cache.draw_apart("gimp", 20, ink(), 1.);
        assert_eq!(cache.draw_apart("gimp", 20, lit, 1.), plain, "one raster");
        let unlit = cache.draw_apart("edit", 20, ink(), 1.).unwrap();
        let chosen = cache.draw_apart("edit", 20, lit, 1.).unwrap();
        assert_ne!(unlit, chosen, "a raster each ink");
        assert!(
            super::apart_stand_in(&chosen).is_none(),
            "nothing drawn yet"
        );
        let image = crate::thumbs::owned_render_image(1, 1, vec![0, 0, 0, 255]).unwrap();
        super::apart_loaded(unlit.clone(), &image);
        let stand_in = super::apart_stand_in(&chosen).expect("the unlit, meanwhile");
        assert!(Arc::ptr_eq(&stand_in, &image));
        let mut elsewhere = chosen.clone();
        elsewhere.3 += 1;
        assert!(
            super::apart_stand_in(&elsewhere).is_none(),
            "another picker's"
        );
        drop((stand_in, image));
        assert!(
            super::apart_stand_in(&chosen).is_none(),
            "gone with its raster"
        );
    }

    /// What plays is said on a list's icon whole, its glyph readable, and
    /// on a tile's picture by a share of it, the picture seen around.
    #[test]
    fn the_playing_badge_is_a_small_picture_whole_and_a_large_one_s_share() {
        assert_eq!(super::playing_side(16.), 16.);
        assert_eq!(super::playing_side(24.), 20.);
        assert_eq!(super::playing_side(64.), 30.);
        assert_eq!(super::playing_side(256.), 32.);
        assert_eq!(super::playing_side(8.), 12.);
    }

    #[test]
    fn skwirs_icon_is_drawn_at_the_side_asked() {
        let drawn = skwir_platform::inspection::drawing_within(APP_ICON, 64).unwrap();
        assert_eq!((drawn.width, drawn.height), (64, 64));
        let pixel = |x: usize, y: usize| &drawn.rgba[(y * 64 + x) * 4..][..4];
        assert_eq!(pixel(0, 0)[3], 0, "a rounded corner shows what is behind");
        assert_eq!(pixel(32, 3), [0x20, 0x30, 0x42, 0xff], "the ink tile");
    }

    #[test]
    fn a_shape_drawn_for_a_drag_takes_its_tint_by_its_coverage() {
        let mut rgba = vec![46, 52, 54, 255, 46, 52, 54, 128, 0, 0, 0, 0];
        tint(&mut rgba, [200, 210, 220, 255]);
        assert_eq!(
            rgba,
            [200, 210, 220, 255, 200, 210, 220, 128, 200, 210, 220, 0]
        );
        let mut half = vec![0, 0, 0, 255];
        tint(&mut half, [10, 20, 30, 128]);
        assert_eq!(half, [10, 20, 30, 128]);
    }

    #[test]
    fn a_file_drawn_lately_keeps_its_own_icon() {
        let icon = |n: usize| SystemIcon::Path(PathBuf::from(format!("/apps/app {n}.exe")));
        let mut own = OwnIcons::default();
        own.begin_frame();
        // More than are kept, all in one frame: none let go while drawn.
        for n in 0..OWN_KEPT + 10 {
            assert!(own.drawn(&icon(n)).is_empty());
        }
        assert!(own.begin_frame().is_empty(), "drawn this frame");
        // Drawn again in the next frame, the first ten only: the oldest of
        // the rest go once this frame and the one before no longer hold
        // them.
        for n in 0..10 {
            own.drawn(&icon(n));
        }
        own.begin_frame();
        let mut gone = Vec::new();
        for n in 0..3 {
            gone.extend(own.drawn(&icon(OWN_KEPT + 100 + n)));
        }
        assert_eq!(gone.len(), 13, "back to the budget");
        assert!(gone.iter().all(|g| *g != icon(0)), "drawn last frame: kept");
        assert_eq!(own.begin_frame(), gone, "given back when the next begins");
        // One drawn again is no news.
        assert!(own.drawn(&icon(0)).is_empty());
    }

    #[test]
    fn another_theme_forgets_the_icons_and_what_was_on_its_way() {
        let mut cache = IconCache::default();
        let folder = Pic::Theme(Path::new("/icons/breeze/places/16/folder.svg").into());
        cache
            .known
            .entry(16)
            .or_default()
            .insert(Want::Folder, Some(folder.clone()));
        assert_eq!(cache.folder(16), Some(folder.clone()));
        let on_its_way = Arc::clone(&cache.results);
        assert!(cache.set_theme(Some("Adwaita".into())));
        assert!(
            !cache.set_theme(Some("Adwaita".into())),
            "the same theme again"
        );
        // An answer for the theme before arrives: it is not taken.
        on_its_way
            .lock()
            .unwrap()
            .push(((Want::Folder, 16), Some(folder)));
        assert!(!cache.absorb());
        assert_eq!(cache.folder(16), None, "asked again");
        cache.set_theme(None);
    }

    #[test]
    fn an_icon_in_the_color_schemes_colors_is_filled_and_a_symbolic_one_is_a_shape() {
        let dir = tempfile::tempdir().unwrap();
        // Breeze's: a stylesheet whose colors KDE fills.
        let recolored = dir.path().join("user-home.svg");
        std::fs::write(
            &recolored,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><defs><style type="text/css" id="current-color-scheme">.ColorScheme-Text { color:#232629; }</style></defs><path style="fill:currentColor" d="M2 2h12v12H2z" class="ColorScheme-Text"/></svg>"#,
        )
        .unwrap();
        let picture = dir.path().join("folder.svg");
        std::fs::write(
            &picture,
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path fill="#3daee9" d="M2 2h12v12H2z"/></svg>"##,
        )
        .unwrap();
        let symbolic = dir.path().join("folder-saved-search-symbolic.svg");
        std::fs::write(&symbolic, r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#).unwrap();
        let png = dir.path().join("folder.png");
        std::fs::write(&png, b"not read").unwrap();

        assert_eq!(
            Pic::of_theme(recolored.clone()),
            Pic::Scheme(recolored.clone().into())
        );
        assert_eq!(Pic::of_theme(picture.clone()), Pic::Theme(picture.into()));
        assert_eq!(
            Pic::of_theme(symbolic.clone()),
            Pic::Shape(symbolic.clone().into())
        );
        assert_eq!(Pic::of_theme(png.clone()), Pic::Theme(png.into()));
        // A shape's bytes are kept for `svg()`, which draws it; an icon
        // filled is read where it is drawn.
        let kept = preloaded().lock().unwrap();
        assert!(kept.contains_key(&*symbolic.to_string_lossy()));
        assert!(!kept.contains_key(&*recolored.to_string_lossy()));
    }

    #[test]
    fn a_raster_given_back_leaves_the_last_drawn_once_its_place_is_drawn_anew() {
        use super::{InkColors, SchemeDrawn};
        use crate::theme::Theme;
        use std::sync::Arc;
        let image = || crate::thumbs::owned_render_image(1, 1, vec![0; 4]).unwrap();
        let (light, dark) = (Theme::light(), Theme::dark());
        let in_light = Ink::of(&light, light.text_muted);
        let in_dark = Ink::of(&dark, dark.text_muted);
        let folder: Arc<Path> = Path::new("/icons/folder.svg").into();
        let place = (Arc::clone(&folder), 32);
        let key = |ink| (Arc::clone(&folder), 32, ink);
        let mut drawn = SchemeDrawn::default();

        // Light, then dark shown before it is taken, then light again: the
        // light raster is still GPUI's, so the dark one leaves at once,
        // `last` included.
        let (lit, darkened) = (image(), image());
        drawn.loaded(key(in_light), &lit);
        drawn.loaded(key(in_dark), &darkened);
        assert!(Arc::ptr_eq(&drawn.last[&place], &darkened));
        let given = drawn.settle(&InkColors::of(&light));
        assert_eq!(given.forgotten, [key(in_dark)]);
        assert!(given.dropped.iter().any(|i| Arc::ptr_eq(i, &darkened)));
        assert!(
            Arc::ptr_eq(&drawn.last[&place], &lit),
            "the light one is last"
        );
        assert!(drawn.retiring.is_empty());

        // Dark taken at once: the light raster stays the last, drawn until
        // the dark one is, then leaves the atlas.
        let given = drawn.settle(&InkColors::of(&dark));
        assert_eq!(given.forgotten, [key(in_light)]);
        assert!(given.dropped.is_empty(), "still drawn while dark is made");
        assert!(Arc::ptr_eq(&drawn.retiring[&place], &lit));
        let dark_again = image();
        drawn.loaded(key(in_dark), &dark_again);
        let retired = drawn.replaced(&place, &dark_again).unwrap();
        assert!(Arc::ptr_eq(&retired, &lit));
        assert!(Arc::ptr_eq(&drawn.last[&place], &dark_again));
        assert!(drawn.replaced(&place, &dark_again).is_none());

        // Retired and never drawn again: gone at the next settling.
        let given = drawn.settle(&InkColors::of(&light));
        assert!(given.dropped.is_empty());
        assert!(Arc::ptr_eq(&drawn.retiring[&place], &dark_again));
        let given = drawn.settle(&InkColors::of(&dark));
        assert!(given.dropped.iter().any(|i| Arc::ptr_eq(i, &dark_again)));
        assert!(!drawn.last.contains_key(&place));
        assert!(drawn.retiring.is_empty());
    }

    #[test]
    fn an_ink_is_of_the_colors_of_the_theme_that_draws_it() {
        use super::InkColors;
        use crate::theme::Theme;
        let (light, dark) = (Theme::light(), Theme::dark());
        let colors = InkColors::of(&light);
        for ink in [
            Ink::of(&light, light.text_muted),
            Ink::of(&light, light.text),
            Ink::of(&light, light.selection_text).on(light.selection_bg),
        ] {
            assert!(ink.is_of(&colors), "{ink:?}");
        }
        assert!(!Ink::of(&dark, dark.text_muted).is_of(&colors));
        assert_ne!(InkColors::of(&dark), colors);
        // Fonts and sizes are no colors an ink reads; nor is code's theme.
        let mut written = light.clone();
        written.font = "Another Sans".into();
        written.code_bg = dark.code_bg;
        assert_eq!(InkColors::of(&written), colors);
    }

    #[test]
    fn a_folder_in_the_color_scheme_keeps_its_layers_in_the_themes_colors() {
        // Breeze's 32 px folder, cut down: its body in the accent, a flap
        // darkened over it, an edge in the text's color, faint.
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder.svg");
        std::fs::write(
            &folder,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><defs><style type="text/css" id="current-color-scheme">.ColorScheme-Text { color:#31363b; } .ColorScheme-Accent { color:#3daee9; }</style></defs><path style="fill:currentColor" d="M0 0h4v4H0z" class="ColorScheme-Accent"/><path style="fill-opacity:0.5" d="M0 0h4v1H0z"/><path style="fill:currentColor;fill-opacity:0.5" d="M0 3h4v1H0z" class="ColorScheme-Text"/></svg>"#,
        )
        .unwrap();
        let ink = Ink {
            text: [255, 255, 255, 255],
            ground: [0, 0, 0, 255],
            accent: [200, 0, 0, 255],
            positive: [0, 200, 0, 255],
            neutral: [200, 200, 0, 255],
            negative: [200, 0, 200, 255],
        };
        let drawn =
            skwir_platform::icons::rasterize_styled(&folder, 4, Some(&ink.style_sheet())).unwrap();
        let pixel = |y: usize| &drawn.rgba[y * 4 * 4..][..4];
        assert_eq!(pixel(2), [200, 0, 0, 255], "the body in the theme's accent");
        assert_eq!(pixel(0), [100, 0, 0, 255], "the flap darkened over it");
        assert_eq!(
            pixel(3),
            [228, 128, 128, 255],
            "the edge in the text's color, faint"
        );
    }

    #[test]
    fn an_ink_fills_every_part_kdes_scheme_names() {
        let ink = Ink {
            text: [1, 2, 3, 255],
            ground: [4, 5, 6, 255],
            accent: [7, 8, 9, 255],
            positive: [10, 11, 12, 255],
            neutral: [13, 14, 15, 255],
            negative: [16, 17, 18, 128],
        };
        let sheet = ink.style_sheet();
        for (part, color) in [
            ("Text", "rgba(1,2,3,1)"),
            ("ButtonText", "rgba(1,2,3,1)"),
            ("Background", "rgba(4,5,6,1)"),
            ("Accent", "rgba(7,8,9,1)"),
            ("Highlight", "rgba(7,8,9,1)"),
            ("PositiveText", "rgba(10,11,12,1)"),
            ("NeutralText", "rgba(13,14,15,1)"),
            ("NegativeText", "rgba(16,17,18,0.5019608)"),
        ] {
            let rule = sheet
                .split('}')
                .find(|rule| {
                    rule.split('{')
                        .next()
                        .unwrap()
                        .split(',')
                        .any(|s| s == format!(".ColorScheme-{part}"))
                })
                .unwrap_or_else(|| panic!("{part} filled: {sheet}"));
            assert!(
                rule.ends_with(&format!("color:{color} !important")),
                "{rule}"
            );
        }
        assert_eq!(
            ink.tint(),
            gpui::Hsla::from(gpui::Rgba {
                r: 1. / 255.,
                g: 2. / 255.,
                b: 3. / 255.,
                a: 1.
            })
        );
    }

    #[test]
    fn an_svg_icon_is_rasterized_at_a_side_at_least_as_large_as_drawn() {
        // A sidebar row's 16 px at scale 1 and 2, a list's, the grid's.
        assert_eq!(raster_side(16.), 16);
        assert_eq!(raster_side(32.), 32);
        assert_eq!(raster_side(16.5), 24);
        assert_eq!(raster_side(20. * 1.5), 32);
        assert_eq!(raster_side(33.), 48);
        assert_eq!(raster_side(0.), 16);
        // Never larger than an icon was drawn from before.
        assert_eq!(raster_side(512.), 256);
        assert!(is_svg(Path::new(
            "/icons/Adwaita/scalable/places/user-trash.svg"
        )));
        assert!(is_svg(Path::new("/icons/x/folder.SVGZ")));
        assert!(!is_svg(Path::new("/icons/hicolor/16x16/places/folder.png")));
    }

    #[test]
    fn a_symbolic_icon_is_known_by_its_name() {
        assert!(is_symbolic(Path::new(
            "/icons/Adwaita/symbolic/places/folder-saved-search-symbolic.svg"
        )));
        assert!(!is_symbolic(Path::new(
            "/icons/hicolor/16x16/places/folder.png"
        )));
        assert!(!is_symbolic(Path::new("/icons/x/symbolic-folder.svg")));
    }

    /// Places at synthetic folders: a bookmark's plain folder before
    /// Pictures' own icon, two places of Downloads, a saved filter's and
    /// the trash, which name no folder of their own.
    fn places_at(home: &Path) -> Vec<skwir_core::registry::Place> {
        use skwir_core::Location;
        use skwir_core::registry::{Opens, Place};
        let place = |icon: &str, location: Location| {
            Place::new(
                "places",
                skwir_core::words::Words::as_written("a place"),
                icon,
                location,
            )
        };
        vec![
            place("folder", Location::from_path(home.join("Pictures"))),
            place(
                "folder-download",
                Location::from_path(home.join("Downloads")),
            ),
            place(
                "folder-pictures",
                Location::from_path(home.join("Pictures")),
            ),
            place(
                "drive-removable-media",
                Location::from_path(home.join("Downloads")),
            ),
            Place {
                opens: Opens::AsKept(Some("type:image".into())),
                ..place(
                    "folder-saved-search",
                    Location::from_path(home.join("Saved")),
                )
            },
            place("user-trash", Location::parse("trash:")),
        ]
    }

    fn folder_at(path: &Path, ino: u64) -> skwir_core::Entry {
        use skwir_core::{Entry, EntryId, EntryKind, FileId};
        Entry::new(
            EntryId::at_path(FileId::new(1, ino), path),
            path.file_name().unwrap(),
            EntryKind::Directory,
        )
    }

    /// A link at `path` to the folder at `to`.
    fn link_at(path: &Path, to: &Path) -> skwir_core::Entry {
        use skwir_core::{Entry, EntryId, EntryKind, FileId, LinkTarget};
        let mut link = Entry::new(
            EntryId::at_path(FileId::new(1, 90), path),
            path.file_name().unwrap(),
            EntryKind::Symlink,
        );
        link.target = Some(LinkTarget {
            kind: EntryKind::Directory,
            id: FileId::new(1, 91),
            path: Some(to.to_path_buf()),
        });
        link
    }

    /// A folder that is a place is drawn with its place's icon, as its
    /// tab is (issue #20), the first of its places winning; a bookmark's
    /// plain folder hides no other's, and what stands for no folder of its
    /// own (a saved filter, the trash) draws none.
    #[test]
    fn a_folder_that_is_a_place_is_drawn_as_its_place() {
        let home = std::env::temp_dir().join("skwir-places home");
        let places = PlaceIcons::of(&places_at(&home));
        assert_eq!(places.0.len(), 2, "{places:?}");
        let want = |e: &skwir_core::Entry, path: &Path| {
            Want::of_entry(e, || Some(path.to_path_buf()), &places)
        };
        let place = |icon: &str| Want::Place(Arc::from(icon));

        let downloads = home.join("Downloads");
        assert_eq!(
            want(&folder_at(&downloads, 2), &downloads),
            place("folder-download")
        );
        let pictures = home.join("Pictures");
        assert_eq!(
            want(&folder_at(&pictures, 3), &pictures),
            place("folder-pictures")
        );
        let saved = home.join("Saved");
        assert!(!matches!(
            want(&folder_at(&saved, 4), &saved),
            Want::Place(_)
        ));
        let other = home.join("Projects");
        assert!(!matches!(
            want(&folder_at(&other, 5), &other),
            Want::Place(_)
        ));
        // A file at a place's folder is no folder.
        let file = skwir_core::Entry::new(
            skwir_core::EntryId::at_path(skwir_core::FileId::new(1, 6), &downloads),
            "Downloads",
            skwir_core::EntryKind::File,
        );
        assert!(!matches!(want(&file, &downloads), Want::Place(_)));

        // A link leading to a place is drawn as it; a link that is a place
        // (a user folder on another disk) as its own.
        let elsewhere = home.join("To downloads");
        assert_eq!(
            want(&link_at(&elsewhere, &downloads), &elsewhere),
            place("folder-download")
        );
        let disk = std::env::temp_dir()
            .join("skwir-places disk")
            .join("Pictures");
        assert_eq!(
            want(&link_at(&pictures, &disk), &pictures),
            place("folder-pictures")
        );

        // A root of the Folders pane is drawn by its own key, places or not.
        let mut root = folder_at(&home, 7);
        root.metadata.set(
            skwir_core::entry::keys::ICON,
            skwir_core::Value::Text("user-home".into()),
            skwir_core::Provenance::Plugin {
                name: "core".into(),
            },
        );
        assert_eq!(
            Want::of_entry(&root, || None, &PlaceIcons::default()),
            place("user-home")
        );
    }

    /// A folder that is a place is drawn as its place before what its own
    /// `.directory` names (ADR-156), as the sidebar draws it: a drive as
    /// the drive, a folder bookmarked as a folder; one that is no place,
    /// with its own icon. A dialog's too, as it is drawn.
    #[test]
    fn a_place_is_drawn_before_a_folders_own_icon() {
        use skwir_core::Location;
        use skwir_core::registry::Place;
        let home = std::env::temp_dir().join("skwir-places home");
        let shared = std::env::temp_dir().join("skwir-server").join("shared");
        let mut places = places_at(&home);
        places.push(Place::new(
            "bookmarks",
            skwir_core::words::Words::as_written("shared"),
            "folder",
            Location::from_path(&shared),
        ));
        let places = PlaceIcons::of(&places);
        let own = |path: &Path, ino: u64| {
            let mut folder = folder_at(path, ino);
            folder.metadata.set(
                skwir_core::entry::keys::ICON,
                skwir_core::Value::Text("folder-red".into()),
                skwir_core::Provenance::User,
            );
            folder
        };
        let want = |e: &skwir_core::Entry, path: &Path| {
            Want::of_entry(e, || Some(path.to_path_buf()), &places)
        };
        let place = |icon: &str| Want::Place(Arc::from(icon));
        let downloads = home.join("Downloads");
        assert_eq!(
            want(&own(&downloads, 2), &downloads),
            place("folder-download"),
            "its place's"
        );
        assert_eq!(
            want(&own(&shared, 3), &shared),
            place("folder"),
            "bookmarked: a folder, as the sidebar draws it"
        );
        let other = home.join("Projects");
        assert_eq!(
            want(&own(&other, 4), &other),
            place("folder-red"),
            "its own"
        );

        let read = Pictured::of(&own(&downloads, 2), &downloads);
        assert_eq!(read.want, place("folder-red"));
        let (folder, leads_to) = read.folder.clone().unwrap();
        assert_eq!(
            places.of_paths(Some(&folder), leads_to.as_deref()),
            Some(Arc::from("folder-download")),
            "a dialog's, its place's as it is drawn"
        );
    }

    /// A dialog's picture, read on a worker without the places, finds
    /// its folder's place as it is drawn, with the window's.
    #[test]
    fn a_dialogs_folder_finds_its_place_as_it_is_drawn() {
        let home = std::env::temp_dir().join("skwir-places home");
        let places = PlaceIcons::of(&places_at(&home));
        let downloads = home.join("Downloads");
        let read = Pictured::of(&folder_at(&downloads, 2), &downloads);
        let (own, leads_to) = read.folder.clone().unwrap();
        assert_eq!(
            places.of_paths(Some(&own), leads_to.as_deref()),
            Some(Arc::from("folder-download"))
        );
        let elsewhere = home.join("To downloads");
        let link = Pictured::of(&link_at(&elsewhere, &downloads), &elsewhere);
        let (own, leads_to) = link.folder.clone().unwrap();
        assert_eq!(
            places.of_paths(Some(&own), leads_to.as_deref()),
            Some(Arc::from("folder-download"))
        );
        assert_eq!(link.link, super::Link::of(&link_at(&elsewhere, &downloads)));
    }

    /// The places are read again when they change, and only then.
    #[test]
    fn the_icons_follow_the_places() {
        let home = std::env::temp_dir().join("skwir-places home");
        let registry: skwir_core::registry::Contributions<skwir_core::registry::Place> =
            skwir_core::registry::Contributions::default();
        let mut icons = IconCache::default();
        icons.follow_places(&registry);
        assert_eq!(icons.places, PlaceIcons::default());
        for place in places_at(&home) {
            registry.add("places", place);
        }
        icons.follow_places(&registry);
        assert_eq!(icons.places, PlaceIcons::of(&places_at(&home)));
        let read = Arc::clone(&icons.places.0);
        icons.follow_places(&registry);
        assert!(Arc::ptr_eq(&read, &icons.places.0), "not read again");
    }

    /// A place the theme, or the system, has no icon for is drawn as a
    /// folder.
    #[test]
    fn a_place_with_no_icon_of_its_own_is_drawn_as_a_folder() {
        assert_eq!(
            super::resolve(&Want::Place(Arc::from("skwir-test-no-such-place")), 48),
            super::resolve(&Want::Folder, 48)
        );
    }

    /// A place listing what a search lists: folders of one name in many
    /// folders, each with the icon its entry is given (`None`: none).
    struct Hits(Vec<(std::path::PathBuf, Option<&'static str>)>);

    struct OpenHits {
        location: skwir_core::location::Location,
        rx: crossbeam_channel::Receiver<skwir_core::location::ListingEvent>,
        paths: std::collections::HashMap<skwir_core::EntryId, std::path::PathBuf>,
    }

    /// The entry of the `n`th hit at `path`: a folder, its own file.
    fn hit(n: u64, path: &Path) -> skwir_core::Entry {
        folder_at(path, 1000 + n)
    }

    impl skwir_core::location::LocationProvider for Hits {
        fn scheme(&self) -> &'static str {
            "hits"
        }

        fn open(
            &self,
            location: &skwir_core::location::Location,
            ctx: skwir_core::location::OpenContext,
        ) -> anyhow::Result<Arc<dyn skwir_core::location::OpenLocation>> {
            use skwir_core::location::ListingEvent;
            let (sink, rx) = ctx.channel();
            let mut paths = std::collections::HashMap::new();
            let mut entries = Vec::new();
            for (n, (path, icon)) in (0..).zip(&self.0) {
                let mut entry = hit(n, path);
                if let Some(icon) = icon {
                    entry.metadata.set(
                        skwir_core::entry::keys::ICON,
                        skwir_core::Value::Text(Arc::from(*icon)),
                        skwir_core::Provenance::User,
                    );
                }
                paths.insert(entry.id, path.clone());
                entries.push(entry);
            }
            sink.send(ListingEvent::Added(entries));
            sink.send(ListingEvent::Complete);
            Ok(Arc::new(OpenHits {
                location: location.clone(),
                rx,
                paths,
            }))
        }
    }

    impl skwir_core::location::OpenLocation for OpenHits {
        fn location(&self) -> &skwir_core::location::Location {
            &self.location
        }
        fn events(&self) -> &crossbeam_channel::Receiver<skwir_core::location::ListingEvent> {
            &self.rx
        }
        fn hydrate(&self, _: &[skwir_core::EntryId], _: skwir_core::scheduler::Priority) {}
        fn path_of(&self, id: skwir_core::EntryId) -> Option<std::path::PathBuf> {
            self.paths.get(&id).cloned()
        }
        fn refresh(&self) {}
        fn close(&self) {}
    }

    /// A dialog pictures a folder as the views draw it: with the icon its
    /// user gave it, as the pane listing it has it, which a stat alone does
    /// not say; one listed without one, or that no pane lists, from its
    /// stat. Found by its file among thousands of one name, as a search
    /// lists them (`Pane::entry_at`), each lookup its own.
    #[test]
    fn a_dialogs_folder_is_drawn_with_the_icon_it_was_given() {
        use skwir_core::location::Location;
        let tmp = tempfile::tempdir().unwrap();
        let app = Arc::new(
            skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(
                tmp.path().join("state"),
            ))
            .unwrap(),
        );
        let home = std::env::temp_dir().join("skwir-dialog home");
        let hits: Vec<(std::path::PathBuf, Option<&'static str>)> = (0..2000)
            .map(|n| {
                let path = home.join(format!("l'été {n}")).join("node_modules");
                (path, (n % 2 == 0).then_some("folder-music"))
            })
            .collect();
        app.register_provider("hits", Arc::new(Hits(hits.clone())));
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::new("hits", "")).unwrap();
        assert!(app.pump_until_complete(pane, std::time::Duration::from_secs(10)));
        for (n, (path, icon)) in (0..).zip(&hits) {
            let stat = hit(n, path);
            let pictured = Pictured::listed(&app, &stat, path);
            match icon {
                Some(icon) => {
                    assert_eq!(pictured.want, Want::Place(Arc::from(*icon)), "{n}");
                    assert!(pictured.folder.is_some(), "its place looked up as drawn");
                }
                None => assert_eq!(pictured, Pictured::of(&stat, path), "{n}"),
            }
        }
        // Not listed: the same name and file elsewhere, another file there.
        let elsewhere = home.join("elsewhere").join("node_modules");
        let stat = hit(0, &elsewhere);
        assert_eq!(
            Pictured::listed(&app, &stat, &elsewhere),
            Pictured::of(&stat, &elsewhere)
        );
        let other = folder_at(&hits[0].0, 7);
        assert_eq!(
            Pictured::listed(&app, &other, &hits[0].0),
            Pictured::of(&other, &hits[0].0)
        );
    }

    /// A picture an icon names by its path is the file at that path,
    /// whatever its name says it is (a JPEG Dolphin was given, a name in
    /// capitals), read once and held drawn within the largest side: drawn
    /// from memory at each side, the file gone since. What is no picture,
    /// no file, or nothing at all is not, and a place's is then a folder.
    #[test]
    fn a_picture_named_by_its_path_is_read_once_and_drawn_from_memory() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(
            tmp.path().join("state"),
        ))
        .unwrap();
        let photo = tmp.path().join("Cat Photo.JPG");
        image::RgbImage::from_pixel(600, 300, image::Rgb([200, 30, 30]))
            .save_with_format(&photo, image::ImageFormat::Jpeg)
            .unwrap();
        // A PNG of that stem beside it is not what is drawn.
        image::RgbaImage::from_pixel(8, 8, image::Rgba([0, 0, 0, 255]))
            .save(tmp.path().join("Cat Photo.png"))
            .unwrap();
        let named = photo.to_str().unwrap();
        let held = super::read_picture(&app, &photo).unwrap();
        assert_eq!(&*held.path, photo.as_path());
        assert_eq!((held.width, held.height), (256, 128), "held within 256");
        std::fs::remove_file(&photo).unwrap();
        let place = Want::Place(Arc::from(named));
        assert_eq!(
            super::resolve(&place, 48),
            Some(Pic::Picture(Arc::clone(&held))),
            "drawn as it was read"
        );
        let small = super::held_within(&held, 32).unwrap();
        assert_eq!((small.width, small.height), (32, 16), "shrunk to its side");
        let large = super::held_within(&held, 512).unwrap();
        assert_eq!((large.width, large.height), (256, 128), "never enlarged");

        let text = tmp.path().join("not a picture.png");
        std::fs::write(&text, "hello").unwrap();
        let gone = tmp.path().join("gone.svg");
        // A folder named as a picture: no regular file (as a pipe or a
        // device is not, which core's `read_regular` refuses unopened).
        let folder = tmp.path().join("folder.png");
        std::fs::create_dir(&folder).unwrap();
        // What is there and cannot be read now is asked again later; no
        // file, until let go of.
        let missed = [
            (text, super::Missed::Unread),
            (gone, super::Missed::NoFile),
            (folder, super::Missed::NoFile),
        ];
        for (path, missed) in missed {
            assert_eq!(
                super::read_picture(&app, &path).err(),
                Some(missed),
                "{}",
                path.display()
            );
            let name = path.to_str().unwrap();
            assert_eq!(
                super::resolve(&Want::Place(Arc::from(name)), 48),
                super::resolve(&Want::Folder, 48),
                "a place's is a folder"
            );
            assert!(!matches!(
                super::resolve(&Want::Named(name.to_owned()), 48),
                Some(Pic::Picture(_))
            ));
        }
    }

    /// A name without an extension (a desktop entry's `Icon=/opt/app/x`)
    /// is the picture of that name beside it, read as every picture is;
    /// a picture replaced since is another: read again, drawn anew.
    #[test]
    fn a_picture_is_the_file_as_it_was_read() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(
            tmp.path().join("state"),
        ))
        .unwrap();
        let cover = tmp.path().join("cover.png");
        image::RgbaImage::from_pixel(40, 40, image::Rgba([0, 90, 200, 255]))
            .save(&cover)
            .unwrap();
        // Found by the icon theme's lookup, which Linux's desktops have.
        if cfg!(target_os = "linux") {
            let read = super::read_picture(&app, &tmp.path().join("cover")).unwrap();
            assert_eq!(&*read.path, cover.as_path(), "beside the name");
            assert_eq!((read.width, read.height), (40, 40));
        }

        let first = super::read_picture(&app, &cover).unwrap();
        image::RgbaImage::from_pixel(80, 60, image::Rgba([0, 200, 90, 255]))
            .save(&cover)
            .unwrap();
        let again = super::read_picture(&app, &cover).unwrap();
        assert_ne!(first, again, "replaced: another picture");
        assert_eq!((again.width, again.height), (80, 60));
    }

    /// A synthetic picture held, of `bytes` pixels' bytes.
    fn picture(name: &str, bytes: usize) -> Arc<super::Picture> {
        Arc::new(super::Picture {
            path: Path::new(name).into(),
            stamp: super::Stamp {
                file: None,
                len: bytes as u64,
                modified: None,
            },
            width: 1,
            height: 1,
            rgba: vec![0; bytes].into(),
        })
    }

    /// A window keeps the pictures it drew lately within its budget: what
    /// this frame and the one before drew stays, over the budget too, and
    /// what is let go of is given back as a frame begins (`let_go`).
    #[test]
    fn a_window_lets_go_of_the_pictures_it_no_longer_draws() {
        let mut pictures = super::Pictures::within(1000);
        let (a, b, c) = (picture("/a", 600), picture("/b", 600), picture("/c", 600));
        pictures.begin_frame();
        pictures.read("/a".into(), Ok(Arc::clone(&a)));
        pictures.read("/b".into(), Ok(Arc::clone(&b)));
        assert!(pictures.begin_frame().is_empty(), "both drawn: both kept");
        assert!(pictures.drawn(Path::new("/b")).is_some());
        pictures.begin_frame();
        // `/a` drawn no more: let go once room is wanted.
        assert!(pictures.drawn(Path::new("/b")).is_some());
        pictures.read("/c".into(), Ok(Arc::clone(&c)));
        assert_eq!(pictures.begin_frame(), vec![a]);
        assert!(
            pictures.drawn(Path::new("/a")).is_none(),
            "read again if drawn"
        );
    }

    /// A picture that could not be read is drawn without for a while,
    /// then asked again as it is drawn: never kept as none for good, nor
    /// asked at every frame. One with no file there is looked for again
    /// once let go of.
    #[test]
    fn a_picture_not_read_is_asked_again_after_a_while() {
        use super::{Missed, PICTURE_RETRY, Seen};
        let mut cache = IconCache::default();
        // Absolute on every system (`/pictures` names none on Windows).
        let folder = std::env::temp_dir().join("pictures");
        let (unread, none) = (folder.join("unread.png"), folder.join("none.png"));
        let (unread, none) = (unread.as_path(), none.as_path());
        let place = |path: &Path| Want::Place(Arc::from(path.to_str().unwrap()));
        cache.pictures.read(unread.into(), Err(Missed::Unread));
        cache.pictures.read(none.into(), Err(Missed::NoFile));
        cache.lookup(place(unread), 48);
        cache.lookup(place(none), 48);
        assert!(cache.pictures_wanted.is_empty(), "not asked at every frame");
        let long_ago = std::time::Instant::now()
            .checked_sub(PICTURE_RETRY + std::time::Duration::from_secs(1))
            .unwrap();
        cache
            .pictures
            .lru
            .insert(unread.into(), Seen::Unread(long_ago), 1);
        cache.lookup(place(unread), 48);
        cache.lookup(place(none), 48);
        assert_eq!(
            cache.pictures_wanted,
            [unread.to_path_buf()].into(),
            "asked again after a while; no file, not"
        );
    }

    /// A picture missed is asked of a worker apart from the theme's icons,
    /// once whatever its sizes, a place's drawn as a folder meanwhile; one
    /// no frame draws any more is not read, its answer left out.
    #[test]
    fn a_picture_missed_is_read_apart_and_dropped_once_not_drawn() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(
            tmp.path().join("state"),
        ))
        .unwrap();
        let cover = tmp.path().join("cover.png");
        image::RgbaImage::from_pixel(20, 20, image::Rgba([200, 0, 0, 255]))
            .save(&cover)
            .unwrap();
        let name = cover.to_str().unwrap();
        let place = Want::Place(Arc::from(name));
        let mut cache = IconCache::default();
        // The theme's folder, known: what a place's picture is meanwhile.
        let folder = Pic::Theme(Path::new("/icons/folder.svg").into());
        for size in [16, 48] {
            cache
                .known
                .entry(size)
                .or_default()
                .insert(Want::Folder, Some(folder.clone()));
        }
        assert_eq!(
            cache.lookup(place.clone(), 48),
            Some(folder.clone()),
            "a folder meanwhile"
        );
        assert_eq!(cache.lookup(place.clone(), 16), Some(folder.clone()));
        // A header's, which keeps it (`follow_entry_icon`).
        let mut entry = skwir_core::Entry::new(
            skwir_core::EntryId::at_path(skwir_core::FileId::new(1, 7), &cover),
            "Garden",
            skwir_core::EntryKind::File,
        );
        entry.metadata.set(
            skwir_core::entry::keys::ICON,
            skwir_core::Value::Text(name.into()),
            skwir_core::Provenance::User,
        );
        let mut header = cache.entry_icon(&entry, || None, 48);
        assert_eq!(header, super::Found::Pic(folder));
        assert!(
            cache.wanted.iter().all(|(want, _)| *want != place),
            "never with the theme's icons"
        );
        assert_eq!(cache.pictures_wanted.len(), 1, "once, whatever its sizes");
        cache.request(&app);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let read = loop {
            cache.absorb();
            if let Some(Pic::Picture(read)) = cache.lookup(place.clone(), 48) {
                break read;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the picture was not read"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert_eq!(&*read.path, cover.as_path());
        cache.follow_entry_icon(&mut header, &entry, || None, 48);
        assert_eq!(header, super::Found::Pic(Pic::Picture(Arc::clone(&read))));
        assert_eq!(
            cache.lookup(place, 16),
            Some(Pic::Picture(read)),
            "every size, from what was read"
        );

        // Asked, then no frame draws it: dropped, its answer left out.
        let other = tmp.path().join("other.png");
        std::fs::copy(&cover, &other).unwrap();
        let other_place = Want::Place(Arc::from(other.to_str().unwrap()));
        cache.lookup(other_place, 48);
        cache.request(&app);
        assert!(cache.reading.contains_key(&other));
        for _ in 0..3 {
            cache.begin_frame();
        }
        assert!(cache.reading.is_empty(), "dropped");
        cache.absorb();
        assert!(cache.pictures.drawn(&other).is_none(), "left out");
    }
}
