//! skwir plugin: XMP (ISO 16684-1), the one standard for a file's metadata
//! beside it or inside it (ADR-027). A sidecar is a notes store: read with
//! the others, updated where it is, created only when the user asks
//! (Tags and notes page); it is a companion of its file (ADR-028), which it follows.
//! XMP inside a file (a picture's, a PDF's) is read on demand for Properties,
//! never written: that would change the file's content.
//!
//! Sidecars are named two ways: darktable, digiKam and others add `.xmp`
//! to the file's name (`x.jpg.xmp`); Adobe's replace the extension
//! (`x.xmp`), which a camera's pair (`x.CR3` and `x.JPG`) both claim, so
//! that one follows its file only while no other file shares its stem, and
//! is read for a file only when it does not say it is another's
//! (`photoshop:SidecarForExtension`).

#[cfg(test)]
mod any_input;
pub mod packet;

use std::ffi::{OsStr, OsString};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::companions::Companion;
use skwir_core::entry::Value;
use skwir_core::fields::FieldProvider;
use skwir_core::metadata::Listed;
use skwir_core::notes::raw::{self, RawKey};
use skwir_core::notes::{Holds, Kept, Notes, NotesStore, Probe, Tag, Write, Wrote};
use skwir_core::plugin::Plugin;

pub(crate) const ID: &str = "xmp";

fn with_suffix(name: &OsStr, suffix: &str) -> OsString {
    let mut out = name.to_os_string();
    out.push(suffix);
    out
}

/// A sidecar's text: a regular file of a sidecar's size at most, so a pipe
/// or a giant named `x.xmp` holds nothing up.
fn read(path: &Path) -> std::io::Result<String> {
    skwir_platform::file::read_regular_text(path, skwir_platform::file::SIDE_FILE_LIMIT)
}

/// `x.jpg.xmp`, the name everyone but Adobe gives a sidecar.
fn appended(name: &OsStr) -> OsString {
    with_suffix(name, ".xmp")
}

/// `x.xmp`, Adobe's, for a name with an extension.
fn replaced(name: &OsStr) -> Option<OsString> {
    let path = Path::new(name);
    path.extension()?;
    let stem = path.file_stem()?;
    Some(with_suffix(stem, ".xmp"))
}

/// Whether `name` ends in `.xmp` (any case). Compared as bytes: four
/// bytes from the end of a name may fall inside a character (`crème`).
fn is_sidecar(name: &OsStr) -> bool {
    let bytes = name.as_encoded_bytes();
    bytes.len() > 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".xmp")
}

/// The stems of a few folders' names, sidecars left out, with how many
/// names have each: read once while a folder is unchanged, so whether
/// Adobe's `x.xmp` is one file's (`Stems::shared`) does not read the folder
/// again for each of its files, which made a folder of photos and their
/// sidecars cost its size squared to copy or to read. Trusted a moment
/// while the folder's time says it did not change, as `FolderNames` is.
#[derive(Default)]
struct Stems {
    folders: std::sync::Mutex<Vec<StemsSeen>>,
}

struct StemsSeen {
    dir: PathBuf,
    modified: Option<std::time::SystemTime>,
    at: std::time::Instant,
    stems: Arc<std::collections::HashMap<OsString, usize>>,
}

impl Stems {
    /// Folders remembered at once.
    const FOLDERS: usize = 8;
    /// How long a folder's stems are trusted while its time is unchanged.
    const FRESH: std::time::Duration = std::time::Duration::from_secs(5);

    /// `dir`'s stems. Reads the folder where it changed: on a worker.
    fn of(&self, dir: &Path) -> Arc<std::collections::HashMap<OsString, usize>> {
        let modified = std::fs::metadata(dir).ok().and_then(|m| m.modified().ok());
        let mut folders = self
            .folders
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(seen) = folders
            .iter()
            .find(|s| s.dir == dir && s.modified == modified && s.at.elapsed() < Self::FRESH)
        {
            return Arc::clone(&seen.stems);
        }
        drop(folders);
        let mut stems = std::collections::HashMap::new();
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name();
            if is_sidecar(&name) {
                continue;
            }
            if let Some(stem) = Path::new(&name).file_stem() {
                *stems.entry(stem.to_owned()).or_insert(0) += 1;
            }
        }
        let stems = Arc::new(stems);
        folders = self
            .folders
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        folders.retain(|s| s.dir != dir);
        if folders.len() >= Self::FOLDERS {
            folders.remove(0);
        }
        folders.push(StemsSeen {
            dir: dir.to_path_buf(),
            modified,
            at: std::time::Instant::now(),
            stems: Arc::clone(&stems),
        });
        stems
    }

    /// Whether another name of its folder than the file at `path` has its
    /// stem, a sidecar's aside: then Adobe's `x.xmp` is not its alone.
    fn shared(&self, path: &Path) -> bool {
        let (Some(dir), Some(stem), Some(name)) =
            (path.parent(), path.file_stem(), path.file_name())
        else {
            return true;
        };
        let count = self.of(dir).get(stem).copied().unwrap_or(0);
        // The file itself counts among them where it is there.
        let own = !is_sidecar(name) && std::fs::symlink_metadata(path).is_ok();
        count > usize::from(own)
    }
}

/// XMP sidecars as a notes store.
pub struct XmpStore {
    /// The `.xmp` files of a folder.
    names: skwir_core::companions::FolderNames,
}

impl Default for XmpStore {
    fn default() -> Self {
        XmpStore {
            names: skwir_core::companions::FolderNames::new(|name| {
                is_sidecar(name).then(|| name.to_owned())
            }),
        }
    }
}

impl XmpStore {
    /// The sidecar of the file named `name` in `dir`, if it has one:
    /// `x.jpg.xmp`, else Adobe's `x.xmp` unless it says it is another's.
    fn sidecar(dir: &Path, name: &OsStr, has: &dyn Fn(&OsStr) -> bool) -> Option<PathBuf> {
        let appended = appended(name);
        if has(&appended) {
            return Some(dir.join(appended));
        }
        let replaced = replaced(name).filter(|r| has(r))?;
        let path = dir.join(&replaced);
        let text = read(&path).ok()?;
        let ext = Path::new(name).extension()?.to_string_lossy().into_owned();
        packet::sidecar_for(&text)
            .is_none_or(|theirs| theirs.eq_ignore_ascii_case(&ext))
            .then_some(path)
    }

    fn existing(dir: &Path, name: &OsStr) -> Option<PathBuf> {
        Self::sidecar(dir, name, &|n: &OsStr| dir.join(n).exists())
    }
}

impl NotesStore for XmpStore {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(xmp_store_title = "XMP sidecars (darktable, digiKam, Lightroom)")
    }
    fn kept(&self) -> Kept {
        Kept::Beside
    }
    fn holds(&self) -> Holds {
        Holds {
            tags: true,
            tag_colors: false,
            rating: true,
            comment: true,
            origin: false,
            limits: Some(skwir_core::words!(
                xmp_limits = "half stars, or a tag's color other than as a color label",
                note = "What XMP sidecars cannot hold that other places notes are kept can, placed after \"What it cannot hold:\" in its settings: a rating in half stars, a tag's color unless it is one of XMP's color labels."
            )),
        }
    }
    fn default_write(&self) -> Write {
        Write::Update
    }
    fn fit(&self, notes: &Notes) -> Notes {
        Notes {
            tags: notes
                .tags
                .iter()
                .map(|t| Tag::named(t.name.clone()))
                .collect(),
            rating: notes.rating.map(|r| packet::stars(r) * 2),
            comment: notes.comment.clone(),
            origin: None,
            referrer: None,
        }
    }
    fn in_use(&self, dir: &Path) -> bool {
        !self.names.of(dir).is_empty()
    }
    fn read(
        &self,
        dir: &Path,
        files: &[Probe<'_>],
        listed: Option<&Listed<'_>>,
    ) -> Vec<Option<Notes>> {
        let scanned = if listed.is_none() {
            self.names.of(dir)
        } else {
            Arc::default()
        };
        if listed.is_none() && scanned.is_empty() {
            return files.iter().map(|_| None).collect();
        }
        let has = |n: &OsStr| match listed {
            Some(listed) => listed(n),
            None => scanned.contains(n),
        };
        files
            .iter()
            .map(|f| {
                if is_sidecar(f.name) {
                    return None;
                }
                let path = Self::sidecar(dir, f.name, &has)?;
                packet::notes_of(&read(&path).ok()?).filter(|n| !n.is_empty())
            })
            .collect()
    }
    fn keys(&self, file: &Probe<'_>, create: bool) -> Vec<RawKey> {
        let Some(dir) = file.path.parent() else {
            return Vec::new();
        };
        match Self::existing(dir, file.name) {
            // One it cannot read is left alone (`write`): nothing of it is
            // kept for an undo, which could not read it either.
            Some(path) if read(&path).is_err() => Vec::new(),
            Some(path) => vec![RawKey::Beside {
                path: path.file_name().map(PathBuf::from).unwrap_or_default(),
            }],
            None if create => vec![RawKey::Beside {
                path: appended(file.name).into(),
            }],
            None => Vec::new(),
        }
    }
    fn reads_whole(&self, file: &Probe<'_>) -> bool {
        let Some(dir) = file.path.parent() else {
            return true;
        };
        // Adobe's is one of this file only once read ([`Self::sidecar`]):
        // unreadable, it may be.
        let unread = |path: &Path| match read(path) {
            Ok(text) => !packet::is_whole(&text),
            Err(error) => error.kind() != std::io::ErrorKind::NotFound,
        };
        match Self::existing(dir, file.name) {
            Some(path) => !unread(&path),
            None => replaced(file.name).is_none_or(|name| {
                let path = dir.join(name);
                read(&path).is_ok() || !unread(&path)
            }),
        }
    }
    fn write(&self, file: &Probe<'_>, notes: &Notes, create: bool) -> std::io::Result<Wrote> {
        let Some(dir) = file.path.parent() else {
            return Ok(Wrote::NotHere);
        };
        let has_notes = notes.has_user_notes();
        let (path, text) = match Self::existing(dir, file.name) {
            Some(path) => {
                // Not text it reads (UTF-16, which XMP allows), larger than
                // a sidecar, or not XMP skwir can edit: left alone, the
                // others kept.
                let Some((text, edited)) = read(&path).ok().and_then(|text| {
                    let edited = packet::edit(&text, notes)?;
                    Some((text, edited))
                }) else {
                    tracing::debug!(path = %path.display(), "xmp: a sidecar left as it is");
                    return Ok(Wrote::NotHere);
                };
                if edited == text {
                    return Ok(Wrote::Unchanged);
                }
                (path, edited)
            }
            None if create && has_notes => {
                (dir.join(appended(file.name)), packet::new_document(notes))
            }
            None => return Ok(Wrote::NotHere),
        };
        raw::replace(&path, text.as_bytes())?;
        if let Some(name) = path.file_name() {
            self.names.wrote(dir, name);
        }
        Ok(Wrote::Written)
    }
}

/// A sidecar as its file's companion: it goes where the file goes.
#[derive(Default)]
pub struct XmpCompanion {
    stems: Stems,
}

impl Companion for XmpCompanion {
    fn id(&self) -> &'static str {
        ID
    }
    fn of(&self, name: &OsStr) -> Vec<PathBuf> {
        let mut out = vec![PathBuf::from(appended(name))];
        if let Some(replaced) = replaced(name) {
            out.push(replaced.into());
        }
        out
    }
    fn owner(&self, name: &OsStr) -> Option<OsString> {
        // Only `x.jpg.xmp` names its file; Adobe's `x.xmp` does not say
        // which of its stem's files it is, and stays in view.
        let s = name.to_str()?;
        if !is_sidecar(name) {
            return None;
        }
        // The last four bytes are `.xmp`: cutting them is cutting a name.
        let file = &s[..s.len() - 4];
        Path::new(file).extension()?;
        (!file.starts_with('.')).then(|| file.into())
    }
    fn follows(&self, path: &Path, index: usize) -> bool {
        index == 0 || !self.stems.shared(path)
    }
    fn claims(&self, name: &OsStr) -> bool {
        // Both its forms: `x.jpg.xmp`, and Adobe's `x.xmp`, which does not
        // say its file.
        is_sidecar(name)
    }
}

/// XMP inside a file, read for Properties: what it says of its keywords,
/// rating and description.
pub struct Embedded;

/// Extensions of the formats that carry an XMP packet.
const EMBEDDING: [&str; 16] = [
    "jpg", "jpeg", "png", "tif", "tiff", "webp", "heic", "heif", "avif", "dng", "psd", "pdf",
    "mp4", "mov", "svg", "ai",
];

/// How far into a file its packet is looked for.
const SCANNED: u64 = 16 << 20;

impl FieldProvider for Embedded {
    fn id(&self) -> &'static str {
        "xmp.embedded"
    }
    fn keys(&self) -> &'static [&'static str] {
        &["xmp.embedded"]
    }
    /// 2: the notes kept as data (`Shown`), said where they are shown.
    fn version(&self) -> u32 {
        2
    }
    fn label(&self, _key: &str) -> Option<skwir_core::words::Words> {
        Some(skwir_core::words!(
            xmp_embedded_label = "XMP in the file",
            note = "A row's label in Properties: the keywords, rating and description written inside a picture (its XMP)."
        ))
    }
    fn said(&self, _key: &str, value: &Value) -> Option<skwir_core::words::Words> {
        summary(&Shown::of(value)?)
    }
    fn accepts(&self, _key: &str, name: &OsStr) -> bool {
        Path::new(name)
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|e| EMBEDDING.iter().any(|x| x.eq_ignore_ascii_case(e)))
    }
    fn read(&self, _key: &str, path: &Path, cancel: &CancelToken) -> anyhow::Result<Option<Value>> {
        let file = skwir_platform::file::open_regular(path)?;
        let mut bytes = Vec::new();
        file.take(SCANNED).read_to_end(&mut bytes)?;
        if cancel.is_cancelled() {
            return Ok(None);
        }
        let Some(notes) = packet::packet_in(&bytes).and_then(packet::notes_of) else {
            return Ok(None);
        };
        // Kept as data, by the file's identity: said where it is shown.
        let shown = Shown {
            keywords: notes.tag_names(),
            rating: notes.rating,
            comment: notes.comment,
        };
        let says_nothing =
            shown.keywords.is_empty() && shown.rating.is_none() && shown.comment.is_none();
        Ok((!says_nothing).then(|| shown.to_value()))
    }
}

/// What Properties shows of the XMP inside a file: its keywords, its rating
/// and its description, kept as the field's value (`to_value`) and
/// said where they are shown (`summary`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub keywords: Vec<String>,
    pub rating: Option<u64>,
    pub comment: Option<String>,
}

impl Shown {
    /// As a field's value: three lists, the keywords, the rating (none or
    /// one) and the description (none or one).
    fn to_value(&self) -> Value {
        Value::List(vec![
            Value::List(
                self.keywords
                    .iter()
                    .map(|keyword| Value::Text(keyword.as_str().into()))
                    .collect(),
            ),
            Value::List(self.rating.map(Value::UInt).into_iter().collect()),
            Value::List(
                self.comment
                    .iter()
                    .map(|comment| Value::Text(comment.as_str().into()))
                    .collect(),
            ),
        ])
    }

    /// What `to_value` made; `None` for anything else.
    fn of(value: &Value) -> Option<Self> {
        let Value::List(parts) = value else {
            return None;
        };
        let [
            Value::List(keywords),
            Value::List(rating),
            Value::List(comment),
        ] = parts.as_slice()
        else {
            return None;
        };
        Some(Shown {
            keywords: keywords
                .iter()
                .filter_map(|keyword| keyword.as_str().map(str::to_owned))
                .collect(),
            rating: rating.first().and_then(Value::as_u64),
            comment: comment.first().and_then(Value::as_str).map(str::to_owned),
        })
    }
}

/// XMP's notes in words: "Keywords a and b · 4 stars · “the description”",
/// each part a whole message, joined as the reader's language joins them.
pub fn summary(shown: &Shown) -> Option<skwir_core::words::Words> {
    use skwir_core::words;
    let mut parts = Vec::new();
    if !shown.keywords.is_empty() {
        parts.push(words!(
            xmp_summary_keywords = "Keywords { $keywords }",
            keywords = words::List::and(shown.keywords.iter().map(String::as_str)),
            note = "Part of what Properties says of the XMP inside a picture: its keywords, as written in it."
        ));
    }
    if let Some(r) = shown.rating {
        parts.push(skwir_core::notes::stars(r));
    }
    if let Some(c) = &shown.comment {
        parts.push(words!(
            xmp_summary_comment = "{ $comment }",
            comment = skwir_core::words::Name(c.clone()),
            note = "Part of what Properties says of the XMP inside a picture: its description, as written in it, quoted."
        ));
    }
    parts.into_iter().rev().reduce(|after, before| {
        words!(
            xmp_summary_parts = "{ $before } · { $after }",
            before = before,
            after = after,
            note = "Two parts of what Properties says of the XMP inside a picture (its keywords, its rating, its description), on one line."
        )
    })
}

/// The XMP plugin.
#[derive(Debug, Default)]
pub struct XmpPlugin;

impl Plugin for XmpPlugin {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(xmp_plugin_title = "XMP")
    }
    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            xmp_plugin_description = "Tags, ratings and descriptions in XMP sidecars, as photo applications keep them; XMP inside pictures and PDFs shown in Properties"
        )
    }
    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::TagsNotes)
    }
    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Read, Capability::Write])
    }
    fn register(&self, app: &App) {
        app.register_notes_store(ID, Arc::new(XmpStore::default()));
        app.companions
            .register(ID, Arc::new(XmpCompanion::default()));
        app.fields.register(ID, Arc::new(Embedded));
    }
}

#[cfg(test)]
mod tests;
