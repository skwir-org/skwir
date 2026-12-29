//! Thumbnail providers for `skwir_core::thumbs`: the freedesktop cache
//! (read, and write-back of what later providers make), an in-process image
//! decoder, the desktop's installed `*.thumbnailer` programs, and fallbacks
//! for what the desktop has no thumbnailer for: PDF first pages, Office
//! documents the preview has converted, and audio covers.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use image::DynamicImage;
use skwir_core::cache::{CacheSlot, Kept};
use skwir_core::cancel::CancelToken;
use skwir_core::thumbs::{Image, Stage, ThumbRequest, ThumbnailProvider};

use crate::thumbnails::{ThumbCache, ThumbSize, sealed};

/// MIME of a request: the caller's, else guessed from the file name.
fn mime_of(req: &ThumbRequest) -> Option<Arc<str>> {
    if let Some(m) = &req.mime {
        return Some(Arc::clone(m));
    }
    crate::mime::by_name(req.entry.path.file_name()?).map(|m| m.0.into())
}

/// What a picture another program drew may weigh.
const DRAWN_BYTES: u64 = 64 << 20;

/// Refuse what is not a file, following links: a FIFO named `x.pdf` would
/// hold a renderer until its timeout.
pub fn ensure_file(p: &Path) -> anyhow::Result<()> {
    anyhow::ensure!(
        std::fs::metadata(p)?.is_file(),
        "{} is not a regular file",
        p.display()
    );
    Ok(())
}

/// The picture another program drew into `output`, at most `pixels` on
/// its longer side: its size checked before it is decoded. Read as a file
/// and no more than a picture holds: what an untrusted program leaves
/// there may be a pipe, which would hold the worker, or a link to an
/// endless device.
pub(crate) fn drawn(output: &Path, pixels: u32) -> anyhow::Result<Image> {
    crate::picture::formats();
    let bytes = crate::file::read_regular(output, DRAWN_BYTES)?;
    let open = || -> anyhow::Result<_> {
        Ok(image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format()?)
    };
    let (w, h) = open()?.into_dimensions()?;
    anyhow::ensure!(
        u64::from(w) * u64::from(h) <= MAX_PIXELS,
        "what it drew is too large"
    );
    Ok(fit(open()?.decode()?, pixels))
}

/// Downscale so the longest side is at most `px`, then RGBA8.
pub(crate) fn fit(img: DynamicImage, px: u32) -> Image {
    let rgba = crate::picture::shrink(img, px).into_rgba8();
    Image {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw().into(),
    }
}

// ------------------------------------------------------------- freedesktop cache

/// What the thumbnails Skwir keeps in its own cache may take
/// ([`FreedesktopCache::own`]), the failures it remembers among them:
/// some ten thousand large ones.
pub const OWN_BUDGET: u64 = 512 << 20;

/// The folder of a slot of Skwir's cache its thumbnails are kept in.
const OWN: &str = "pictures";

/// The folder of a slot of Skwir's cache the thumbnails of confidential
/// volumes' files are kept in.
const SEALED: &str = "sealed";

/// Skwir's own cache of thumbnails, trimmed as it is written: the
/// pictures (`normal`, `large`… below its folder) and the failures it
/// remembers (`fail/skwir`, the specification's, a level deeper, which a
/// trim of the pictures never reaches), each within its share of
/// `budget`.
#[derive(Debug, Clone)]
struct Own {
    pictures: CacheSlot,
    failures: CacheSlot,
    budget: u64,
}

impl Own {
    fn in_slot(slot: &CacheSlot, budget: u64) -> Self {
        let pictures = slot.within(OWN);
        Self {
            failures: pictures.within("fail"),
            pictures,
            budget,
        }
    }

    /// The failures' share: a sixteenth, some eight thousand of them (a
    /// block each); one let go is tried again at the next look.
    fn failures_budget(&self) -> u64 {
        self.budget / 16
    }

    fn pictures_budget(&self) -> u64 {
        self.budget - self.failures_budget()
    }
}

/// The freedesktop thumbnail cache. Its stage puts it first: it answers
/// instantly for anything the desktop has already thumbnailed and stores what
/// the other providers produce so every other application benefits too.
/// Where no desktop shares one (a Mac, Windows), the same cache in
/// Skwir's own, for Skwir alone ([`FreedesktopCache::own`]).
#[derive(Debug, Clone)]
pub struct FreedesktopCache {
    /// `None` when there is no cache directory at all.
    cache: Option<ThumbCache>,
    write_back: bool,
    /// Where the cache is Skwir's own: its slots, trimmed to
    /// [`OWN_BUDGET`] as it is written.
    own: Option<Own>,
    /// Where what is of a confidential volume's file is kept instead
    /// (`thumbnails::sealed`), within [`OWN_BUDGET`] of its own.
    sealed: Option<CacheSlot>,
}

impl FreedesktopCache {
    /// The desktop's cache (`$XDG_CACHE_HOME/thumbnails`), which other
    /// applications share: Linux's alone. On a Mac and Windows every
    /// thumbnail shown is kept in Skwir's own ([`Self::own`]), the
    /// system's (Quick Look's, the shell's) as well as what Skwir draws:
    /// read again sooner than asked again, within its budget. `write_back`
    /// stores what later providers make.
    #[cfg(target_os = "linux")]
    pub fn desktop(write_back: bool) -> Self {
        Self {
            cache: ThumbCache::desktop(),
            write_back,
            own: None,
            sealed: None,
        }
    }

    /// The cache in `slot` of Skwir's own cache, where no desktop shares
    /// one ([`Self::desktop`]): always written, as nothing else would
    /// read it to share, kept within [`OWN_BUDGET`] (its oldest
    /// thumbnails let go first, the failures it remembers too), and
    /// cleared with Skwir's cache.
    pub fn own(slot: &CacheSlot) -> Self {
        Self::own_within(slot, OWN_BUDGET)
    }

    /// [`Self::own`], within `budget`.
    fn own_within(slot: &CacheSlot, budget: u64) -> Self {
        Self {
            cache: Some(ThumbCache::at(slot.folder(OWN))),
            write_back: true,
            own: Some(Own::in_slot(slot, budget)),
            sealed: None,
        }
    }

    /// A cache at an explicit root, for tests and the bench.
    pub fn at(cache: ThumbCache, write_back: bool) -> Self {
        Self {
            cache: Some(cache),
            write_back,
            own: None,
            sealed: None,
        }
    }

    /// No cache: nothing found, nothing kept (a test's).
    pub fn none() -> Self {
        Self {
            cache: None,
            write_back: false,
            own: None,
            sealed: None,
        }
    }
}

/// Whether `req` asks for a folder's cover (ADR-177): never kept here. The
/// desktop's cache keeps a file's picture by its URI, for every program
/// that reads it; a folder's is Skwir's, made again from its pictures'
/// thumbnails, which are kept.
fn folder(req: &ThumbRequest) -> bool {
    skwir_core::thumbs::is_folder(req)
}

impl ThumbnailProvider for FreedesktopCache {
    fn id(&self) -> &'static str {
        "freedesktop-cache"
    }

    fn stage(&self) -> Stage {
        Stage::Cache
    }

    /// Asked on the window's thread for every picture drawn: nothing is
    /// read here, the file is looked at on the worker that asks the cache.
    fn accepts(&self, req: &ThumbRequest) -> bool {
        self.cache.is_some() && req.entry.path.is_absolute() && !folder(req)
    }

    fn failed_before(&self, req: &ThumbRequest) -> bool {
        if folder(req) {
            return false;
        }
        if let Some(kept) = self.sealed(&req.entry.path) {
            return sealed::failed(&kept, &req.entry.path, &failure_stamp(req));
        }
        self.cache
            .as_ref()
            .is_some_and(|cache| cache.failed(&req.entry.path, &failure_stamp(req)))
    }

    fn store_failure(&self, req: &ThumbRequest) {
        if folder(req) {
            return;
        }
        let mtime = req.mtime.or_else(|| {
            std::fs::symlink_metadata(&req.entry.path)
                .ok()?
                .modified()
                .ok()
        });
        let Some(mtime) = mtime else { return };
        let path = &req.entry.path;
        if let Some(kept) = self.sealed(path) {
            let stored = sealed::store_failed(&kept, path, mtime, &failure_stamp(req));
            Self::kept_sealed(&kept, stored);
            return;
        }
        let Some(cache) = self.cache.as_ref().filter(|_| self.write_back) else {
            return;
        };
        match cache.store_failed(&req.entry.path, mtime, &failure_stamp(req)) {
            // A pixel and its stamp: a block.
            Ok(()) => {
                if let Some(own) = &self.own {
                    own.failures.trim_soon(1, own.failures_budget());
                }
            }
            Err(e) => {
                tracing::debug!(path = %req.entry.path.display(), "thumbnail failure not kept: {e:#}");
            }
        }
    }

    fn thumbnail(
        &self,
        req: &ThumbRequest,
        _cancel: &CancelToken,
    ) -> anyhow::Result<Option<Image>> {
        if folder(req) {
            return Ok(None);
        }
        Ok(self.load(&req.entry.path, ThumbSize::from_core(req.size)))
    }

    fn store(&self, req: &ThumbRequest, image: &Image) {
        if folder(req) {
            return;
        }
        let mtime = req.mtime.or_else(|| {
            std::fs::symlink_metadata(&req.entry.path)
                .ok()?
                .modified()
                .ok()
        });
        let Some(mtime) = mtime else { return };
        self.keep(
            &req.entry.path,
            ThumbSize::from_core(req.size),
            image,
            mtime,
        );
    }
}

impl FreedesktopCache {
    /// Keep what is of confidential volumes' files in `slot` of Skwir's
    /// cache, never in the desktop's.
    #[must_use]
    pub fn sealing_in(mut self, slot: &CacheSlot) -> Self {
        self.sealed = Some(slot.within(SEALED));
        self
    }

    /// Where what is of the file at `path` is kept, its volume being
    /// confidential; `None` for any other file's.
    fn sealed(&self, path: &Path) -> Option<Kept> {
        let kept = self.sealed.as_ref()?.of(path);
        kept.is_confidential().then_some(kept)
    }

    /// Say why what is of a file was not kept, else count what was.
    fn kept_sealed(kept: &Kept, done: anyhow::Result<u64>) {
        match done {
            Ok(bytes) => kept.trim_soon(bytes, OWN_BUDGET),
            Err(error) => tracing::debug!("a sealed thumbnail was not kept: {error:#}"),
        }
    }

    /// The picture kept of `path` at `size`, if one is and is current. One
    /// another program left in the desktop's cache of a confidential
    /// volume's file serves too.
    pub fn load(&self, path: &Path, size: ThumbSize) -> Option<Image> {
        self.sealed(path)
            .and_then(|kept| sealed::load(&kept, path, size))
            .or_else(|| self.cache.as_ref()?.load(path, size))
    }

    /// Keep `image` of `path` as it was at `mtime`, at `size`, where this
    /// cache is written: Skwir's own within [`OWN_BUDGET`].
    pub fn keep(&self, path: &Path, size: ThumbSize, image: &Image, mtime: std::time::SystemTime) {
        if let Some(kept) = self.sealed(path) {
            Self::kept_sealed(&kept, sealed::store(&kept, path, size, image, mtime));
            return;
        }
        let Some(cache) = self.cache.as_ref().filter(|_| self.write_back) else {
            return;
        };
        match cache.store(path, size, image, mtime) {
            Ok(written) => {
                if let Some(own) = &self.own {
                    let bytes = std::fs::metadata(written).map_or(0, |meta| meta.len());
                    own.pictures.trim_soon(bytes, own.pictures_budget());
                }
            }
            Err(e) => {
                tracing::debug!(path = %path.display(), "thumbnail cache write failed: {e:#}");
            }
        }
    }
}

/// What could draw thumbnails here, stamped: skwir's version, the
/// desktop's thumbnailers (each by its name and when it was changed), and
/// the programs skwir asks itself. A failure remembered with another
/// stamp is tried again: a tool installed since may draw the file. Read
/// once a process.
pub fn tools_stamp() -> &'static str {
    static STAMP: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    STAMP.get_or_init(|| {
        let mut parts = vec![env!("CARGO_PKG_VERSION").to_owned()];
        #[cfg(target_os = "linux")]
        for dir in crate::xdg::data_search() {
            let Ok(read) = std::fs::read_dir(dir.join("thumbnailers")) else {
                continue;
            };
            for entry in read.flatten() {
                let changed = entry
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                parts.push(format!("{}:{changed}", entry.file_name().to_string_lossy()));
            }
        }
        for program in [
            "magick",
            "convert",
            "ffmpeg",
            "ffmpegthumbnailer",
            "pdftoppm",
            "soffice",
            "libreoffice",
        ] {
            if skwir_core::os_path::find_program(program).is_some() {
                parts.push(program.to_owned());
            }
        }
        parts.sort();
        format!("{:x}", md5::compute(parts.join("\n")))
    })
}

/// What a failure to draw `req`'s thumbnail is kept with: the tools that
/// could draw it (`tools_stamp`), and, for a HEIC or an AVIF, what Skwir's
/// HEIF helper's probe answered of its family, or that it had not yet
/// (`heif::probed_for`): one failed before it answered, while its types
/// were the fallbacks', or while it said no of its family, is tried again
/// once it says yes (a Windows given the HEVC extension, AV1's there
/// already), rather than kept failed until the file or the tools change.
fn failure_stamp(req: &ThumbRequest) -> std::borrow::Cow<'static, str> {
    let stamp = tools_stamp();
    let Some(mime) = mime_of(req).filter(|mime| crate::heif::is_type(mime)) else {
        return stamp.into();
    };
    let probed = match crate::heif::probed_for(&mime) {
        Some(true) => "works",
        Some(false) => "fails",
        None => "unasked",
    };
    format!("{stamp}-heif-{probed}").into()
}

// ------------------------------------------------------------- image decoder

/// Decodes in-process what `decodes` lists: rasters with the `image`
/// crate, drawings with resvg.
#[derive(Debug, Clone, Default)]
pub struct ImageDecoder;

/// The types the crate can decode with our feature set, each by one of
/// its names (`mime::Types` knows the others).
static RASTERS: crate::mime::Types = crate::mime::Types::new(&[
    "image/png",
    "image/jpeg",
    // Through jxl-oxide (`picture::formats`, ADR-148).
    "image/jxl",
    "image/gif",
    "image/webp",
    "image/bmp",
    "image/tiff",
    "image/vnd.microsoft.icon",
    "image/qoi",
    "image/x-tga",
    "image/x-portable-pixmap",
    "image/x-portable-graymap",
    "image/x-portable-bitmap",
    "image/x-portable-anymap",
    "image/x-exr",
    "image/x-dds",
]);

/// The drawings resvg draws: SVG, plain or compressed.
static DRAWINGS: crate::mime::Types =
    crate::mime::Types::new(&["image/svg+xml", "image/svg+xml-compressed"]);

/// Whether skwir decodes every picture of type `mime` itself: a raster
/// the `image` crate reads (JPEG XL taught to it), a drawing
/// (`is_drawing`), a HEIC or an AVIF where the libheif helper is
/// installed (`heif::reads`, ADR-148). What it lists, `ImageDecoder`
/// thumbnails and the fallbacks leave alone. A camera's raw file is not
/// listed: whether it is decoded here is told file by file
/// (`decodes_file`), and one without a JPEG goes to the fallbacks.
pub fn decodes(mime: &str) -> bool {
    raster(mime) || is_drawing(mime) || crate::heif::reads(mime)
}

/// As `decodes`, asked on a worker, where waiting is allowed: for a HEIC
/// or an AVIF, the HEIF helper's probe answered first (`heif::probe`),
/// so a type it reads is not left out for being asked before it answered
/// (a comic's pages listed just after the program started).
pub fn decodes_on_worker(mime: &str) -> bool {
    if crate::heif::is_type(mime) {
        crate::heif::probe();
    }
    decodes(mime)
}

/// Whether skwir decodes the picture of type `mime` whose first bytes are
/// `head` itself: every one of a type it lists (`decodes`), and a
/// camera's raw file of the types `raw::is_raw` lists that may carry a
/// JPEG (`raw::may_carry_jpeg`, ADR-148 amended). A raw file that carries
/// none is drawn by the fallbacks, as before Skwir read raw files. Where
/// only a path is known (a thumbnail, asked on the window's thread), the
/// file is tried (`ImageDecoder` takes every raw type), and the next
/// provider asked where it has none.
pub fn decodes_file(mime: &str, head: &[u8]) -> bool {
    decodes(mime) || (crate::raw::is_raw(mime) && crate::raw::may_carry_jpeg(head))
}

/// Whether a file of type `mime` is a drawing, read by
/// `inspection::read_drawing` and drawn by `inspection::drawing`.
pub fn is_drawing(mime: &str) -> bool {
    DRAWINGS.contains(mime)
}

fn raster(mime: &str) -> bool {
    mime.starts_with("image/") && RASTERS.contains(mime)
}

/// Refuse to decode anything larger than this many pixels.
const MAX_PIXELS: u64 = 64 * 1024 * 1024;

impl ThumbnailProvider for ImageDecoder {
    fn id(&self) -> &'static str {
        "image-decoder"
    }

    /// Every type skwir decodes, and every raw file's: one without a JPEG
    /// fails here, and the thumbnailers and `ImageMagick` are asked next.
    fn accepts(&self, req: &ThumbRequest) -> bool {
        mime_of(req).is_some_and(|m| decodes(&m) || crate::raw::is_raw(&m))
    }

    fn thumbnail(&self, req: &ThumbRequest, cancel: &CancelToken) -> anyhow::Result<Option<Image>> {
        let path = &req.entry.path;
        if mime_of(req).is_some_and(|m| is_drawing(&m)) {
            return drawn_to(path, req.size.pixels(), cancel);
        }
        // A HEIF's runs cancelled with the request, and never waited for:
        // with no turn free, the thumbnails ask again once one is, this
        // worker going on with other files meanwhile (ADR-148 amended).
        let asking = crate::heif::asking(cancel, crate::heif::Asker::Thumbnail);
        let busy = || anyhow::Error::from(skwir_core::thumbs::Busy::new(crate::heif::when_free));
        // A raw file as the JPEG it carries (ADR-148), found and read once
        // for the three readers below.
        let mime = mime_of(req);
        let typed = crate::picture::Typed::new(path.as_path(), mime.as_deref())
            .with_context(|| format!("open {}", path.display()))?;
        let open = || {
            typed
                .reader()
                .with_context(|| format!("open {}", path.display()))
        };
        // Its size first, from its header (a HEIF's said by the helper,
        // once for the three readers): one too large is refused before
        // anything of it is decoded, what it carries included.
        let own = open()?.into_dimensions();
        if asking.busy() {
            return Err(busy());
        }
        let (w, h) = own?;
        anyhow::ensure!(
            u64::from(w) * u64::from(h) <= MAX_PIXELS,
            "{w}x{h} is too large to thumbnail"
        );
        // What it carries as large as asked (ADR-148 amended): a JPEG XL's
        // eighth, a HEIF's or an AVIF's own thumbnail; its whole is never
        // decoded then. One that fails to decode leaves it to the whole.
        let side = req.size.pixels();
        let carried = crate::picture::carried(
            open()?,
            |longer| longer >= side,
            crate::picture::Threads::Caller,
        );
        if asking.busy() {
            return Err(busy());
        }
        if let Ok(Some(carried)) = carried {
            if cancel.is_cancelled() {
                return Ok(None);
            }
            return Ok(Some(fit(carried, req.size.pixels())));
        }
        let img = crate::picture::decode_fitted(
            open()?,
            req.size.pixels(),
            crate::picture::Threads::Caller,
        );
        if asking.busy() {
            return Err(busy());
        }
        let img = img?;
        if cancel.is_cancelled() {
            return Ok(None);
        }
        Ok(Some(fit(img, req.size.pixels())))
    }
}

/// A drawing at `pixels` on its longer side, enlarged too, as a drawing
/// has as many pixels as it is asked for: as inert as the preview's,
/// nothing outside it read.
fn drawn_to(path: &Path, pixels: u32, cancel: &CancelToken) -> anyhow::Result<Option<Image>> {
    let bytes =
        crate::inspection::read_drawing(path, crate::inspection::limits::Bounds::QUICK, cancel)?;
    let drawn = crate::inspection::drawing_within(&bytes, pixels)?;
    if cancel.is_cancelled() {
        return Ok(None);
    }
    Ok(Some(Image {
        width: drawn.width,
        height: drawn.height,
        rgba: drawn.rgba.into(),
    }))
}

// ------------------------------------------------------------- thumbnailers

/// One parsed `*.thumbnailer` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbnailerEntry {
    pub name: String,
    pub try_exec: Option<String>,
    pub exec: String,
    pub mime_types: Vec<String>,
}

/// Parse the `[Thumbnailer Entry]` group of a `.thumbnailer` file.
pub fn parse_thumbnailer(name: &str, text: &str) -> Option<ThumbnailerEntry> {
    let mut exec = None;
    let mut try_exec = None;
    let mut mime_types = Vec::new();
    for (group, key, value) in crate::keyfile::entries(text) {
        if group != "Thumbnailer Entry" {
            continue;
        }
        match key {
            "Exec" => exec = Some(crate::keyfile::unescape(value.trim_end())),
            "TryExec" => try_exec = Some(crate::keyfile::unescape(value.trim_end())),
            "MimeType" => mime_types = crate::keyfile::list(value),
            _ => {}
        }
    }
    Some(ThumbnailerEntry {
        name: name.to_owned(),
        try_exec,
        exec: exec?,
        mime_types,
    })
}

/// The directories the desktop keeps thumbnailers in, most specific first:
/// where `XDG_DATA_DIRS` says the system's data is, as for every other
/// file the desktop shares (a distribution that keeps them elsewhere, as
/// NixOS does, names its folders there).
#[cfg(target_os = "linux")]
pub fn default_thumbnailer_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<_> = crate::xdg::data_search()
        .into_iter()
        .map(|d| d.join("thumbnailers"))
        .collect();
    dirs.dedup();
    dirs
}

/// Read every `*.thumbnailer` in `dirs`, keeping the first definition of a
/// name and dropping those whose `TryExec` is not installed.
pub fn discover(dirs: &[PathBuf]) -> Vec<ThumbnailerEntry> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "thumbnailer"))
            .collect();
        files.sort();
        for f in files {
            let name = f
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !seen.insert(name.clone()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&f) else {
                continue;
            };
            let Some(entry) = parse_thumbnailer(&name, &text) else {
                continue;
            };
            if entry
                .try_exec
                .as_deref()
                .is_some_and(|t| skwir_core::os_path::find_program(t).is_none())
            {
                continue;
            }
            out.push(entry);
        }
    }
    out
}

/// Substitute `%i`, `%o`, `%s`, `%u`, `%%` in an `Exec` line, per word.
/// Paths go in as they are, bytes and all: a name that is not UTF-8 must
/// reach the thumbnailer as the file that exists.
pub fn substitute_exec(exec: &str, input: &Path, output: &Path, size: u32) -> Vec<OsString> {
    let uri = crate::uri::file_uri(input);
    // Every word is expanded, quoted or not: GNOME's thumbnailers expand
    // codes wherever they are, and a thumbnailer is written for them.
    crate::keyfile::exec_words(exec)
        .into_iter()
        .map(|(w, _)| {
            let mut out = OsString::with_capacity(w.len());
            let mut literal = String::new();
            let mut it = w.chars();
            while let Some(c) = it.next() {
                if c != '%' {
                    literal.push(c);
                    continue;
                }
                match it.next() {
                    Some('i') => {
                        out.push(std::mem::take(&mut literal));
                        out.push(input);
                    }
                    Some('o') => {
                        out.push(std::mem::take(&mut literal));
                        out.push(output);
                    }
                    Some('s') => literal.push_str(&size.to_string()),
                    Some('u') => literal.push_str(&uri),
                    Some('%') | None => literal.push('%'),
                    Some(other) => {
                        literal.push('%');
                        literal.push(other);
                    }
                }
            }
            out.push(literal);
            out
        })
        .collect()
}

/// What a thumbnailer writes, in its private folder.
const THUMBNAIL: &str = "thumbnail.png";

/// `entry`'s command for `path`, isolated where bubblewrap can (ADR-031):
/// the file read at its name inside the sandbox (`%i`, and `%u` as its
/// URI), the picture written in `work` (`%o`), the program found as the
/// desktop would find it and run from where it really is. Where nothing
/// isolates, it runs as the desktop would run it.
fn thumbnailer(
    entry: &ThumbnailerEntry,
    path: &Path,
    work: &Path,
    pixels: u32,
) -> anyhow::Result<std::process::Command> {
    let words = substitute_exec(&entry.exec, path, &work.join(THUMBNAIL), pixels);
    let Some(exe) = words.first() else {
        anyhow::bail!("empty Exec in {}", entry.name)
    };
    let program = crate::process::required(&exe.to_string_lossy())?;
    let mut run = crate::sandbox::untrusted(&program, path, work, crate::sandbox::Otherwise::Run)?;
    let argv = substitute_exec(&entry.exec, &run.input, &run.work.join(THUMBNAIL), pixels);
    run.command.args(&argv[1..]);
    Ok(run.command)
}

/// Runs the desktop's `*.thumbnailer` programs for the MIME types they claim.
#[derive(Debug)]
pub struct Thumbnailers {
    entries: Vec<ThumbnailerEntry>,
    by_mime: HashMap<String, usize>,
    timeout: Duration,
}

impl Thumbnailers {
    /// Discover from the desktop's standard directories.
    #[cfg(target_os = "linux")]
    pub fn from_system() -> Self {
        Self::new(discover(&default_thumbnailer_dirs()))
    }

    pub fn new(entries: Vec<ThumbnailerEntry>) -> Self {
        let mut by_mime = HashMap::new();
        for (i, e) in entries.iter().enumerate() {
            for m in &e.mime_types {
                by_mime.entry(m.clone()).or_insert(i);
                // A file's type is the database's own name for it: a
                // thumbnailer that claims an alias claims that type too.
                let canonical = crate::mime::unalias(&crate::mime::Mime(m.clone())).0;
                by_mime.entry(canonical).or_insert(i);
            }
        }
        Thumbnailers {
            entries,
            by_mime,
            timeout: Duration::from_secs(10),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[ThumbnailerEntry] {
        &self.entries
    }

    /// Whether a thumbnailer claims files of type `mime`.
    pub fn claims(&self, mime: &str) -> bool {
        self.by_mime.contains_key(mime)
    }

    /// The file at `path`, of type `mime`, drawn by the thumbnailer that
    /// claims it, at most `pixels` on its longer side: a thumbnail, or, for
    /// a picture skwir does not decode, its preview. `None` when none
    /// claims it or the request was cancelled.
    pub fn draw(
        &self,
        path: &Path,
        mime: &str,
        pixels: u32,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Image>> {
        match self.by_mime.get(mime) {
            Some(&i) => self.run(&self.entries[i], path, pixels, cancel),
            None => Ok(None),
        }
    }

    fn run(
        &self,
        entry: &ThumbnailerEntry,
        path: &Path,
        pixels: u32,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Image>> {
        // A FIFO named `x.mp4` would hold the thumbnailer until its timeout.
        ensure_file(path)?;
        let scratch = crate::file::memory_dir("skwir-work-")?;
        let mut command = thumbnailer(entry, path, scratch.path(), pixels)?;
        let result = crate::process::run(&mut command, cancel, self.timeout);
        if cancel.is_cancelled() {
            return Ok(None);
        }
        result?;
        drawn(&scratch.path().join(THUMBNAIL), pixels)
            .map(Some)
            .with_context(|| format!("{}: read what it drew", entry.name))
    }
}

impl ThumbnailProvider for Thumbnailers {
    fn id(&self) -> &'static str {
        "thumbnailers"
    }

    fn accepts(&self, req: &ThumbRequest) -> bool {
        !self.entries.is_empty() && mime_of(req).is_some_and(|m| self.by_mime.contains_key(&*m))
    }

    fn thumbnail(&self, req: &ThumbRequest, cancel: &CancelToken) -> anyhow::Result<Option<Image>> {
        let Some(m) = mime_of(req) else {
            return Ok(None);
        };
        self.draw(&req.entry.path, &m, req.size.pixels(), cancel)
    }
}

// ------------------------------------------------------------- PDF pages

/// A PDF's first page, drawn as the reader draws it (`document::first_page`:
/// `PDFium`, which skwir's packages carry, then Poppler), else by Poppler's
/// `pdftoppm`. A fallback: a thumbnailer the desktop installed for PDFs
/// runs first, so skwir draws what other applications draw, and the cache
/// stores what this makes for them.
#[derive(Debug, Clone, Default)]
pub struct PdfPages {
    /// `PDFium`'s library as the settings name it.
    pub pdfium: crate::document::PdfiumChoice,
}

/// The first page of the PDF at `pdf`, at most `side` pixels: by a reader
/// engine, else by `pdftoppm`, else none.
fn first_pdf_page(
    pdf: &Path,
    side: u32,
    pdfium: &crate::document::PdfiumChoice,
    scratch: &Path,
    cancel: &CancelToken,
) -> anyhow::Result<Option<Image>> {
    let library = pdfium.read().clone();
    if let Some(page) = crate::document::first_page(
        pdf,
        side,
        &crate::document::AUTO,
        library.as_deref(),
        cancel,
    )? {
        return Ok(Some(page));
    }
    let Ok(renderer) = crate::process::required("pdftoppm") else {
        return Ok(None);
    };
    crate::preview::render_pdf_page(&renderer, pdf, 1, side, scratch, cancel).map(Some)
}

impl ThumbnailProvider for PdfPages {
    fn id(&self) -> &'static str {
        "pdf-pages"
    }

    fn stage(&self) -> Stage {
        Stage::Fallback
    }

    fn accepts(&self, req: &ThumbRequest) -> bool {
        mime_of(req).is_some_and(|m| &*m == "application/pdf")
    }

    fn thumbnail(&self, req: &ThumbRequest, cancel: &CancelToken) -> anyhow::Result<Option<Image>> {
        ensure_file(&req.entry.path)?;
        let scratch = crate::file::memory_dir("skwir-work-")?;
        let page = first_pdf_page(
            &req.entry.path,
            req.size.pixels(),
            &self.pdfium,
            scratch.path(),
            cancel,
        );
        if cancel.is_cancelled() {
            return Ok(None);
        }
        let Some(page) = page? else {
            return Ok(None);
        };
        anyhow::ensure!(
            page.width.max(page.height) <= req.size.pixels(),
            "a page larger than asked"
        );
        Ok(Some(page))
    }
}

// ------------------------------------------------------------- Office pages

/// An Office document's first page, from the PDF the document preview
/// converted it to (`preview::converted_pdf`), rendered like a PDF's. It
/// never converts: `LibreOffice` takes seconds and hundreds of megabytes per
/// document, too much for each tile in view, so a document has a thumbnail
/// once it has been previewed (`DocumentPreviews::on_converted` asks again).
#[derive(Debug, Clone)]
pub struct OfficePages {
    /// The document preview's cache, where its conversions are.
    cache: skwir_core::cache::CacheSlot,
    /// `PDFium`'s library as the settings name it.
    pdfium: crate::document::PdfiumChoice,
}

impl OfficePages {
    pub fn new(cache: skwir_core::cache::CacheSlot, pdfium: crate::document::PdfiumChoice) -> Self {
        Self { cache, pdfium }
    }
}

impl ThumbnailProvider for OfficePages {
    fn id(&self) -> &'static str {
        "office-pages"
    }

    fn stage(&self) -> Stage {
        Stage::Fallback
    }

    fn accepts(&self, req: &ThumbRequest) -> bool {
        crate::preview::is_office(&req.entry.path, req.mime.as_deref())
    }

    fn thumbnail(&self, req: &ThumbRequest, cancel: &CancelToken) -> anyhow::Result<Option<Image>> {
        let source = req.entry.resolve()?;
        let scratch = crate::file::memory_dir("skwir-work-")?;
        let Some(pdf) =
            crate::preview::converted_pdf(&self.cache, req.entry.id, &source, scratch.path())?
        else {
            return Ok(None);
        };
        let page = first_pdf_page(
            &pdf,
            req.size.pixels(),
            &self.pdfium,
            scratch.path(),
            cancel,
        );
        if cancel.is_cancelled() {
            return Ok(None);
        }
        page
    }
}

// ------------------------------------------------------------- audio covers

/// Audio containers that carry a cover picture.
static COVERED_AUDIO: crate::mime::Types = crate::mime::Types::new(&[
    "audio/mpeg",
    "audio/x-flac",
    "audio/mp4",
    "audio/aac",
    "audio/ogg",
    "audio/x-vorbis+ogg",
    "audio/x-opus+ogg",
    "audio/opus",
    "audio/x-ms-wma",
    "audio/x-ape",
    "audio/x-wavpack",
    "audio/x-aiff",
    "audio/x-matroska",
    "audio/webm",
]);

/// A recording's cover, as `ffmpeg` reads it for the audio preview. A
/// fallback: the desktop's audio thumbnailer, when installed, comes first.
/// Only containers that carry covers: never a playlist, whose type is
/// `audio/` too.
#[derive(Debug, Clone, Default)]
pub struct AudioCovers;

impl ThumbnailProvider for AudioCovers {
    fn id(&self) -> &'static str {
        "audio-covers"
    }

    fn stage(&self) -> Stage {
        Stage::Fallback
    }

    fn accepts(&self, req: &ThumbRequest) -> bool {
        mime_of(req).is_some_and(|m| COVERED_AUDIO.contains(&m))
    }

    fn thumbnail(&self, req: &ThumbRequest, cancel: &CancelToken) -> anyhow::Result<Option<Image>> {
        let Ok(ffmpeg) = crate::process::required("ffmpeg") else {
            return Ok(None);
        };
        ensure_file(&req.entry.path)?;
        let scratch = crate::file::memory_dir("skwir-work-")?;
        let side = req.size.pixels();
        let png = crate::preview::ffmpeg_picture(
            &ffmpeg,
            &req.entry.path,
            None,
            side,
            scratch.path(),
            cancel,
        );
        if cancel.is_cancelled() {
            return Ok(None);
        }
        Ok(Some(crate::preview::decode_preview(&png?, side)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::op::EntryRef;
    use skwir_core::thumbs::ThumbSize as CoreSize;

    const SAMPLE: &str = "[Thumbnailer Entry]\nTryExec=totem-video-thumbnailer\nExec=totem-video-thumbnailer -s %s %u %o\nMimeType=video/mp4;video/x-matroska;\n";

    // The freedesktop thumbnailers and cache (step G, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_thumbnailer_that_claims_an_alias_claims_the_type() {
        let t = Thumbnailers::new(vec![ThumbnailerEntry {
            name: "models".into(),
            try_exec: None,
            exec: "draw %i %o".into(),
            mime_types: vec!["model/x.stl-binary".into()],
        }]);
        assert!(t.claims("model/x.stl-binary"));
        assert!(t.claims("model/stl"), "the database's name for it");
        assert!(!t.claims("model/obj"));
    }

    #[test]
    fn parses_a_thumbnailer_file() {
        let e = parse_thumbnailer("totem", SAMPLE).unwrap();
        assert_eq!(e.try_exec.as_deref(), Some("totem-video-thumbnailer"));
        assert_eq!(e.mime_types, ["video/mp4", "video/x-matroska"]);
        assert!(
            parse_thumbnailer("x", "[Other]\nExec=foo\n").is_none(),
            "Exec outside the group is ignored"
        );
    }

    // The freedesktop thumbnailers and cache (step G, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn substitutes_exec_placeholders_per_word() {
        let argv = substitute_exec(
            "tool -s %s \"%i\" %o 'a b' %% %u",
            Path::new("/p/a b.mp4"),
            Path::new("/t/out.png"),
            128,
        );
        assert_eq!(
            argv,
            [
                "tool",
                "-s",
                "128",
                "/p/a b.mp4",
                "/t/out.png",
                "a b",
                "%",
                "file:///p/a%20b.mp4"
            ]
            .map(OsString::from)
        );
    }

    #[cfg(unix)]
    #[test]
    fn paths_that_are_not_utf8_reach_the_thumbnailer_unchanged() {
        use std::os::unix::ffi::OsStrExt;
        let input = Path::new(std::ffi::OsStr::from_bytes(b"/p/caf\xe9.mp4"));
        let argv = substitute_exec("tool --in=%i %o", input, Path::new("/t/o.png"), 128);
        assert_eq!(argv[1].as_bytes(), b"--in=/p/caf\xe9.mp4");
        assert_eq!(argv[2], "/t/o.png");
    }

    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn image_decoder_accepts_by_mime_or_extension_what_skwir_decodes() {
        let r = |p: &str, mime: Option<&str>| ThumbRequest {
            entry: EntryRef::new(skwir_core::FileId::new(0, 0), p),
            mime: mime.map(Into::into),
            mtime: None,
            size: CoreSize::Normal,
        };
        assert!(ImageDecoder.accepts(&r("/x/a.png", None)));
        assert!(ImageDecoder.accepts(&r("/x/a.bin", Some("image/jpeg"))));
        assert!(ImageDecoder.accepts(&r("/x/a.svg", None)), "a drawing");
        assert!(ImageDecoder.accepts(&r("/x/a.svgz", None)), "compressed");
        assert!(!ImageDecoder.accepts(&r("/x/a.txt", None)));
        assert!(
            !ImageDecoder.accepts(&r("/x/a.heic", None)),
            "left to the thumbnailers"
        );
        // A raw file is tried, and its type not counted as decoded: one
        // without a JPEG is the fallbacks' (ADR-148 amended).
        assert!(ImageDecoder.accepts(&r("/x/a.nef", Some("image/x-nikon-nef"))));
        assert!(!decodes("image/x-nikon-nef"));
        assert!(decodes_file("image/png", b""));
        assert!(!decodes_file(
            "image/x-nikon-nef",
            b"II*\0\x08\0\0\0\0\0\0\0\0\0\0\0"
        ));
    }

    /// A HEIC's failure is kept with what the HEIF helper's probe said:
    /// one kept before it answered is not one after; any other type's is
    /// kept with the tools alone.
    #[test]
    fn a_heif_failure_is_kept_with_what_its_probe_said() {
        let r = |p: &str, mime: &str| ThumbRequest {
            entry: EntryRef::new(skwir_core::FileId::new(0, 0), p),
            mime: Some(mime.into()),
            mtime: None,
            size: CoreSize::Normal,
        };
        let (heic, png) = (r("/x/a.heic", "image/heic"), r("/x/a.png", "image/png"));
        assert_eq!(failure_stamp(&png), tools_stamp());
        let unasked = failure_stamp(&heic).into_owned();
        assert_ne!(unasked, tools_stamp());
        crate::heif::probe();
        assert_ne!(failure_stamp(&heic), unasked, "asked again once it answers");
        assert_eq!(failure_stamp(&png), tools_stamp());
    }

    #[test]
    fn image_decoder_draws_a_drawing_to_the_thumbnail_side() {
        use std::io::Write;
        let tmp = tempfile::tempdir().unwrap();
        // Small, and wider than tall: a drawing is enlarged to the side.
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="8">
            <rect width="16" height="8" fill="#ff0000"/></svg>"##;
        let plain = tmp.path().join("l'été en vrac.svg");
        std::fs::write(&plain, svg).unwrap();
        let compressed = tmp.path().join("l'été en vrac.svgz");
        let mut gzip = flate2::write::GzEncoder::new(
            std::fs::File::create(&compressed).unwrap(),
            flate2::Compression::default(),
        );
        gzip.write_all(svg).unwrap();
        gzip.finish().unwrap();
        for (path, mime, size, side) in [
            (&plain, "image/svg+xml", CoreSize::Normal, 128),
            (&plain, "image/svg+xml", CoreSize::Large, 256),
            (
                &compressed,
                "image/svg+xml-compressed",
                CoreSize::Normal,
                128,
            ),
        ] {
            let req = ThumbRequest {
                entry: EntryRef::from_path(path).unwrap(),
                mime: Some(mime.into()),
                mtime: None,
                size,
            };
            assert!(ImageDecoder.accepts(&req));
            let img = ImageDecoder
                .thumbnail(&req, &CancelToken::new())
                .unwrap()
                .unwrap();
            assert_eq!((img.width, img.height), (side, side / 2), "{path:?}");
            assert!(img.is_whole());
            assert_eq!(&img.rgba[..4], &[255, 0, 0, 255]);
        }
    }

    // The freedesktop thumbnailers and cache (step G, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_fake_thumbnailer_script_produces_a_thumbnail() {
        // A script that "renders" a 4x4 red picture, with nothing but the
        // shell: isolated, it sees only the system and its own folder.
        let tmp = tempfile::tempdir().unwrap();
        let script = tmp.path().join("fake-thumb.sh");
        let red = "255 0 0 ".repeat(16);
        // Where it can be isolated, a file beside it is out of its sight.
        let secret = tmp.path().join("secret");
        std::fs::write(&secret, "").unwrap();
        let unseen = if crate::sandbox::available() {
            format!("[ -e '{}' ] && exit 4\n", secret.display())
        } else {
            String::new()
        };
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\n[ \"$1\" = 128 ] || exit 3\n{unseen}printf 'P3 4 4 255 {red}' > \"$3\"\n"
            ),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let dir = tmp.path().join("thumbnailers");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("fake.thumbnailer"), format!("[Thumbnailer Entry]\nTryExec={s}\nExec={s} %s %i %o\nMimeType=application/x-fake;\n", s = script.display())).unwrap();
        std::fs::write(dir.join("missing.thumbnailer"), "[Thumbnailer Entry]\nTryExec=/nonexistent/bin\nExec=/nonexistent/bin %i %o\nMimeType=application/x-missing;\n").unwrap();
        let found = discover(&[dir]);
        assert_eq!(
            found.len(),
            1,
            "the thumbnailer whose TryExec is missing is dropped"
        );
        let t = Thumbnailers::new(found);
        let input = tmp.path().join("doc.fake");
        std::fs::write(&input, b"").unwrap();
        let req = ThumbRequest {
            entry: EntryRef::from_path(&input).unwrap(),
            mime: Some("application/x-fake".into()),
            mtime: None,
            size: CoreSize::Normal,
        };
        assert!(t.accepts(&req));
        let img = t
            .thumbnail(&req, &CancelToken::new())
            .unwrap()
            .expect("thumbnail");
        assert_eq!((img.width, img.height), (4, 4));
        assert_eq!(&img.rgba[..4], &[255, 0, 0, 255]);
        let other = ThumbRequest {
            mime: Some("video/mp4".into()),
            ..req
        };
        assert!(!t.accepts(&other));
    }

    #[test]
    fn image_decoder_thumbnails_and_downscales() {
        let tmp = tempfile::tempdir().unwrap();
        let big = tmp.path().join("big.png");
        image::RgbaImage::from_fn(300, 150, |x, _| image::Rgba([(x % 256) as u8, 0, 0, 255]))
            .save(&big)
            .unwrap();
        let req = ThumbRequest {
            entry: EntryRef::from_path(&big).unwrap(),
            mime: None,
            mtime: None,
            size: CoreSize::Normal,
        };
        let img = ImageDecoder
            .thumbnail(&req, &CancelToken::new())
            .unwrap()
            .unwrap();
        assert_eq!(
            (img.width, img.height),
            (128, 64),
            "aspect kept, longest side 128"
        );
        assert_eq!(img.rgba.len(), 128 * 64 * 4);
    }

    /// Where no desktop shares a cache, what Skwir draws is kept in its
    /// own (a slot of its cache), written whatever sharing would say, and
    /// answered from there the next time.
    #[test]
    fn a_cache_of_skwirs_own_keeps_what_it_draws() {
        let tmp = tempfile::tempdir().unwrap();
        let picture = tmp.path().join("picture.png");
        image::RgbaImage::from_pixel(20, 10, image::Rgba([0, 0, 255, 255]))
            .save(&picture)
            .unwrap();
        let slot = skwir_core::cache::Cache::new(tmp.path().join("cache")).namespace("thumbnails");
        let own = FreedesktopCache::own(&slot);
        let req = ThumbRequest {
            entry: EntryRef::from_path(&picture).unwrap(),
            mime: None,
            mtime: None,
            size: CoreSize::Normal,
        };
        assert!(own.thumbnail(&req, &CancelToken::new()).unwrap().is_none());
        let drawn = ImageDecoder
            .thumbnail(&req, &CancelToken::new())
            .unwrap()
            .unwrap();
        own.store(&req, &drawn);
        let kept = own
            .thumbnail(&req, &CancelToken::new())
            .unwrap()
            .expect("kept");
        assert_eq!((kept.width, kept.height), (20, 10));
        assert!(
            slot.folder(OWN).join("normal").read_dir().unwrap().count() == 1,
            "in the slot of Skwir's cache"
        );
    }

    /// The failures Skwir's own cache remembers are kept within their
    /// share of its budget, as its pictures are: a folder of files
    /// nothing draws leaves no marker for each. The share is sized from
    /// what a marker takes on the volume the test writes to (a block on
    /// most, less on one that counts no block before it syncs), on a real
    /// one (`~/.cache/skwir-tests`).
    #[test]
    fn a_cache_of_skwirs_own_keeps_its_failures_within_its_budget() {
        let base = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("own-failures-")
            .tempdir_in(base)
            .unwrap();
        let cache = skwir_core::cache::Cache::new(tmp.path().join("cache"));
        let failure = |n: u64| {
            let file = tmp.path().join(format!("file {n}"));
            std::fs::write(&file, "nothing draws it").unwrap();
            ThumbRequest {
                entry: EntryRef::new(skwir_core::entry::FileId::new(1, n), file),
                mime: None,
                mtime: Some(std::time::SystemTime::now()),
                size: CoreSize::Normal,
            }
        };
        // How many markers a slot remembers, and what they take.
        let remembered = |slot: &CacheSlot| {
            let markers: Vec<_> = slot
                .folder(OWN)
                .join("fail/skwir")
                .read_dir()
                .unwrap()
                .map(|marker| marker.unwrap().metadata().unwrap())
                .collect();
            let taken = markers
                .iter()
                .map(skwir_core::fs::stat::allocated)
                .sum::<u64>();
            (markers.len(), taken)
        };
        let measured = cache.namespace("measured");
        FreedesktopCache::own(&measured).store_failure(&failure(0));
        let (_, one) = remembered(&measured);
        // Two markers' worth for the failures, a sixteenth of the budget.
        let share = 2 * one;
        let slot = cache.namespace("thumbnails");
        let own = FreedesktopCache::own_within(&slot, 16 * share);
        for n in 1..=20 {
            own.store_failure(&failure(n));
        }
        let (markers, taken) = remembered(&slot);
        assert!(
            markers >= 1 && taken <= share,
            "{markers} remembered, taking {taken} bytes of {share}"
        );
    }

    /// Every file below `root`: its path's text, then its bytes.
    fn all_below(root: &Path) -> Vec<u8> {
        let mut all = Vec::new();
        let mut folders = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                if entry.path().is_dir() {
                    folders.push(entry.path());
                } else {
                    all.extend(entry.path().as_os_str().as_encoded_bytes());
                    all.extend(std::fs::read(entry.path()).unwrap());
                }
            }
        }
        all
    }

    /// ADR-172: a locked drive's thumbnails, and the names of its files,
    /// are read by nobody; opened again, they are there and none is made.
    #[test]
    fn a_locked_drive_leaves_no_thumbnail_to_read() {
        fn drive(path: &Path) -> Option<skwir_core::fs::confidential::Volume> {
            let point = path.ancestors().find(|a| a.ends_with("drive"))?;
            point
                .is_dir()
                .then(|| skwir_core::fs::confidential::Volume {
                    points: vec![point.to_path_buf()],
                    device: 0,
                    id: "a-drive".into(),
                })
        }
        let tmp = tempfile::tempdir().unwrap();
        let (desktop, own) = (tmp.path().join("desktop"), tmp.path().join("own"));
        let photo = tmp.path().join("drive/Holiday.jpg");
        let blank = tmp.path().join("drive/Blank.dat");
        std::fs::create_dir_all(photo.parent().unwrap()).unwrap();
        std::fs::write(&photo, b"a photo").unwrap();
        std::fs::write(&blank, b"nothing draws it").unwrap();
        let request = |path: &Path| ThumbRequest {
            entry: EntryRef::from_path(path).unwrap(),
            mime: None,
            mtime: None,
            size: CoreSize::Normal,
        };
        let opened = || {
            let cache = skwir_core::cache::Cache::new(&own);
            cache.keeper().stand_in(drive);
            let thumbnails = FreedesktopCache::at(ThumbCache::at(&desktop), true)
                .sealing_in(&cache.namespace("thumbnails"));
            (cache, thumbnails)
        };
        let image = Image {
            width: 2,
            height: 1,
            rgba: vec![9, 8, 7, 255, 1, 2, 3, 255].into(),
        };
        let mtime = std::fs::metadata(&photo).unwrap().modified().unwrap();
        let (cache, thumbnails) = opened();
        thumbnails.keep(&photo, ThumbSize::Large, &image, mtime);
        thumbnails.store_failure(&request(&blank));
        assert!(thumbnails.load(&photo, ThumbSize::Normal).is_some());
        assert!(thumbnails.failed_before(&request(&blank)));
        assert!(!desktop.exists(), "nothing in the cache others read");
        let kept = all_below(&own);
        assert!(!kept.is_empty());
        for told in [&b"Holiday"[..], b"Blank", b"PNG", b"IHDR"] {
            assert!(
                !kept.windows(told.len()).any(|w| w == told),
                "{} is told",
                String::from_utf8_lossy(told)
            );
        }
        // Locked, then opened again by another run.
        let away = tmp.path().join("away");
        std::fs::rename(tmp.path().join("drive"), &away).unwrap();
        cache.keeper().mounts_changed();
        assert!(thumbnails.load(&photo, ThumbSize::Normal).is_none());
        std::fs::rename(&away, tmp.path().join("drive")).unwrap();
        let (_cache, thumbnails) = opened();
        let again = thumbnails.load(&photo, ThumbSize::Large).expect("kept");
        assert_eq!(again.rgba, image.rgba);
        assert!(thumbnails.failed_before(&request(&blank)));
    }
}
