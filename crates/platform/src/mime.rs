//! MIME types: the system's own registry first, and the desktop's
//! database, shared-mime-info, for what it does not answer (ADR-037). On
//! Linux and the BSDs the database is the system's registry; on macOS the
//! system's is Uniform Type Identifiers (`uttype`), on Windows the
//! registry's classes (`registry`). The system names a file by its
//! extension and says what people call its type; the database says it
//! more precisely where it can (`refine`), reads the bytes, and holds the
//! hierarchy and the aliases, whose names are the ones skwir speaks.

use skwir_core::Typed;
use skwir_core::locale::Ranker;
use skwir_core::preview::FileSource;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fmt;
use std::path::Path;
use std::sync::{OnceLock, RwLock};

/// A MIME type such as `image/png`, or a type the system declares without
/// a MIME name, by its identifier after [`UTI`].
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Mime(pub String);

/// What names a type the system declares without a MIME name, before its
/// identifier (ADR-158): `x-uti/com.apple.application-bundle`, a Mac's
/// application. A form no MIME type takes, of no kind's top level
/// (`image`, `text`); never said to people, who are told the system's
/// words for it ([`Mime::description`]).
pub const UTI: &str = "x-uti/";

impl Mime {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// `image` for `image/png`.
    pub fn top_level(&self) -> &str {
        self.0.split('/').next().unwrap_or(&self.0)
    }

    /// The icon name derived from the type: `image-png`.
    pub fn icon_name(&self) -> String {
        self.0.replace('/', "-")
    }

    /// Generic fallback icon: `image-x-generic`.
    pub fn generic_icon_name(&self) -> String {
        database::generic_icon_name(self)
    }

    /// What people call files of this type: the system's own words where
    /// it has a registry beside the database (macOS's, Windows', in the
    /// user's language), else the database's comment, if available. Reads
    /// files: call from a worker and cache the answer.
    pub fn description(&self) -> Option<String> {
        system::description(self)
            .or_else(|| database::description(self))
            .or_else(|| own::description(self))
    }
}

/// What a file named `name` is called while its type's name is not known
/// (the database names it not, or not yet: [`Mime::description`]): by
/// its extension, `CSV file` for `budget.csv`; `File` without one. Said
/// so wherever a type is named, its column and its group alike, never by
/// the type's id.
pub fn unnamed(name: &str) -> skwir_core::words::Words {
    unnamed_by(unnamed_extension(name).as_deref())
}

/// The extension [`unnamed`] names a file by, as it writes it (`CSV`):
/// none for a name with none it names a file by (`Makefile`, `.hidden`,
/// `notes.backup-of-march`).
pub fn unnamed_extension(name: &str) -> Option<String> {
    match name.rsplit_once('.') {
        Some((stem, extension))
            if !stem.is_empty()
                && !extension.is_empty()
                && extension.len() <= 5
                && extension.chars().all(char::is_alphanumeric) =>
        {
            Some(extension.to_uppercase())
        }
        _ => None,
    }
}

/// What [`unnamed`] says of a file with `extension` ([`unnamed_extension`]).
pub fn unnamed_by(extension: Option<&str>) -> skwir_core::words::Words {
    use skwir_core::words;
    match extension {
        Some(extension) => words!(
            mime_unnamed_extension = "{ $extension } file",
            extension = extension,
            note = "The type of a file whose type the type database names not (or not yet), by its extension, written in capitals: CSV file. In the Type column and a heading of files grouped by type."
        ),
        None => words!(
            mime_unnamed = "File",
            note = "The type of a file with no extension whose type the type database names not (or not yet). In the Type column and a heading of files grouped by type."
        ),
    }
}

impl fmt::Display for Mime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Guess from the file name only. No I/O; cheap enough for every row
/// (the system's registry, where it is asked, once per extension).
///
/// `None` means the name says nothing (`settings.cfg`, `README`, `.env`):
/// not that the file is binary. Only `by_content` can say that.
///
/// Several types can claim a name equally (`*.ogg`: Ogg audio, Vorbis,
/// FLAC, Speex, Ogg video, Theora). The answer is then the most general of
/// them, the one the others descend from, the same in every process: the
/// database hands the ties back in no particular order. What such a file
/// really holds is for [`identify`] to say, where the bytes can be read.
pub fn by_name(name: &OsStr) -> Option<Mime> {
    // The names the window's thread typed lately: the rows a frame draws
    // (their icons, the Type column, the thumbnails asked) are typed again
    // at every frame, and a name several types claim (`.ogg`, `.ts`) costs
    // the database a comparison of each with each. The database does not
    // change while skwir runs. Forgotten whole when full. Kept on the
    // window's thread alone: a worker types each file once (a search's
    // walk, the harvest's run), and what it kept would stay for its life,
    // up to KEPT names, and hold the pages it was made among.
    const KEPT: usize = 4096;
    thread_local! {
        static TYPED: std::cell::RefCell<std::collections::HashMap<std::ffi::OsString, Option<Mime>>> =
            std::cell::RefCell::default();
    }
    let typed = |name: &OsStr| database::representative(candidates(name));
    if !skwir_core::scheduler::on_window_thread() {
        return typed(name);
    }
    TYPED
        .try_with(|kept| {
            if let Some(found) = kept.borrow().get(name) {
                return found.clone();
            }
            let found = typed(name);
            let mut kept = kept.borrow_mut();
            if kept.len() >= KEPT {
                kept.clear();
            }
            kept.insert(name.to_owned(), found.clone());
            found
        })
        .unwrap_or_else(|_| typed(name))
}

/// The type an entry of a listing is shown as. No I/O. What it is whatever
/// its name comes first (`Entry::inode_type`: a folder, a pipe, a device,
/// a link that leads nowhere); a package as the system types it
/// ([`package_type`]); a file, or a link to one, by the name that says
/// its type (`Entry::type_name`). Type an entry through this, or what it
/// carries past a lock through [`of_typed`], never by `by_name` of a name
/// of your choosing.
pub fn of_entry(entry: &skwir_core::Entry) -> Option<Mime> {
    if entry.is_package() {
        return package_type(entry.type_name());
    }
    match entry.inode_type() {
        Some(mime) => Some(Mime(mime.to_owned())),
        None => by_name(entry.type_name()),
    }
}

/// [`of_entry`] of what was read of an entry under a lock
/// (`Entry::typed`), typed once it is let go.
pub fn of_typed(typed: &Typed) -> Option<Mime> {
    match typed {
        Typed::Inode(mime) => Some(Mime((*mime).to_owned())),
        Typed::Package(name) => package_type(name),
        Typed::Name(name) => by_name(name),
    }
}

/// [`of_typed`] for many at once (a selection), in their order: the
/// files' names asked as [`by_names`] asks them, so a hundred thousand
/// cost a few hundred questions.
pub fn of_all<'a>(typed: impl IntoIterator<Item = &'a Typed>) -> Vec<Option<Mime>> {
    let typed: Vec<&Typed> = typed.into_iter().collect();
    let files: Vec<&OsStr> = typed.iter().filter_map(|t| t.file()).collect();
    let mut of_files = by_names(files.iter().copied()).into_iter();
    typed
        .into_iter()
        .map(|t| match t {
            Typed::Name(_) => of_files.next().flatten(),
            other => of_typed(other),
        })
        .collect()
}

/// Whether a package named `name` is an application (ADR-158): its type is
/// a program, which opens what is dropped on it (`open::open_with_package`).
/// Never where the system has no packages.
pub fn is_application(name: &OsStr) -> bool {
    package_type(name).is_some_and(|m| is_kind(&m, Kind::Program))
}

/// The type of a package named `name` (ADR-158): what the system declares
/// for its extension among packages (on macOS an application's is
/// `x-uti/com.apple.application-bundle`, it has no MIME name), never the
/// database's, whose globs name files (`*.pages`, the zip a Pages document
/// is as one file). `None` where the system has no packages. Asked once an
/// extension.
pub fn package_type(name: &OsStr) -> Option<Mime> {
    static PACKAGES: Memo = OnceLock::new();
    let extension = Path::new(name).extension()?.to_str()?.to_lowercase();
    if extension.is_empty() {
        return None;
    }
    remembered(&PACKAGES, &extension, || system::package_type(&extension))
}

/// Whether the name leaves the type to the bytes: several types claim it
/// equally ([`by_name`]), or the system's registry and the database
/// contradict each other about it ([`identify`]). No I/O.
pub fn ambiguous(name: &OsStr) -> bool {
    let claims = claims(name);
    claims.types.len() > 1 || !claims.overruled.is_empty()
}

/// Selections no larger than this have each name asked as it is.
const EXACT: usize = 64;
/// Distinct questions one [`by_names`] asks at most.
const ASKED: usize = 256;

/// [`by_name`] for many names at once (a selection), in their order.
///
/// The database takes about 1.2 µs a name since its globs are indexed (a
/// release build, 2026-10-09; 13 µs before), so a selection of a hundred
/// thousand names still cannot be asked name by name on the UI thread.
/// Up to `EXACT` names are each asked as they are; beyond, a name is asked
/// once per suffix from its first dot (`.jpg`, `.tar.gz`), as any file with
/// that suffix would be, so a name only a whole-name pattern knows
/// (`CMakeLists.txt`) takes its suffix's type there. A name without a
/// suffix is asked as it is. At most `ASKED` distinct questions: the names
/// past them are unknown (`None`), which bounds the call whatever the
/// selection. No I/O once the database is loaded.
pub fn by_names<'a, I>(names: I) -> Vec<Option<Mime>>
where
    I: IntoIterator<Item = &'a OsStr>,
    I::IntoIter: ExactSizeIterator,
{
    let names = names.into_iter();
    let exact = names.len() <= EXACT;
    let mut asked: std::collections::HashMap<String, Option<Mime>> =
        std::collections::HashMap::new();
    names
        .map(|name| {
            let name = name.to_string_lossy();
            let question = match suffix(&name) {
                Some(suffix) if !exact => format!("file{suffix}"),
                _ => name.into_owned(),
            };
            if let Some(answer) = asked.get(&question) {
                return answer.clone();
            }
            if asked.len() >= ASKED {
                return None;
            }
            let answer = by_name(OsStr::new(&question));
            asked.insert(question, answer.clone());
            answer
        })
        .collect()
}

/// `.tar.gz` for `photos.tar.gz`: from the first dot that does not start
/// the name (a hidden file's own dot is not a suffix).
fn suffix(name: &str) -> Option<&str> {
    let start = name.len() - name.trim_start_matches('.').len();
    name[start..].find('.').map(|at| &name[start + at..])
}

/// What the file `name` at `path` is, from its name and, only where the
/// name is not enough, its bytes: the shared-mime-info order. A name one
/// type claims is that type. A name several claim is settled by the magic
/// among them (a Vorbis `.ogg` is Vorbis, a Theora one a film), and stays
/// the name's answer when the bytes do not choose. A name no type claims is
/// [`by_content`]'s. A name the system's registry and the database
/// contradict each other about is [`settle`]d by the bytes. Reads the head
/// of the file: call from a worker.
pub fn identify<S: FileSource + ?Sized>(name: &OsStr, file: &S) -> Option<Mime> {
    let Claims {
        types: mut candidates,
        overruled,
    } = claims(name);
    if !overruled.is_empty() {
        let said = candidates.pop()?;
        return Some(match head(file) {
            Some(head) => settle(said, &overruled, &head),
            None => said,
        });
    }
    if candidates.len() < 2 {
        return match candidates.into_iter().next() {
            Some(only) => Some(only),
            None => by_content(file),
        };
    }
    // The bytes choose only among what the name allows, or something
    // more precise than one of those: magic that names another kind of
    // file altogether does not outvote an extension several types share.
    let sniffed = head(file)
        .and_then(|head| magic(&head))
        .filter(|m| candidates.iter().any(|c| database::is_a(m, c)));
    sniffed.or_else(|| database::representative(candidates))
}

/// What the bytes say, for a file whose name says nothing. Reads the head
/// of the file: call from a worker. The database's magic first (a PNG named
/// `picture.cfg` is a PNG); without a match, `text/plain` when the head is
/// text (`inspection::is_text`: UTF-8 without NUL, or UTF-16 or a legacy
/// code page without control characters), else `application/octet-stream`,
/// which from here, and
/// only from here, means the bytes were looked at and are binary. `None`
/// when the file cannot be read or is not a regular file (a FIFO would
/// otherwise block until something writes to it).
pub fn by_content<S: FileSource + ?Sized>(file: &S) -> Option<Mime> {
    let head = head(file)?;
    // There is no magic for text/plain: what it does not know is text or
    // binary by the bytes.
    Some(magic(&head).unwrap_or_else(|| text_or_binary(&head)))
}

/// What the database's magic says of a file's first bytes, a text's read
/// in its own encoding. Its rules for text (`<?xml`, `#!`) are written for
/// files that start with those characters, which a byte order mark or
/// UTF-16 hides; `file` decodes before its text rules too. Only what is
/// text is decoded, and a text that says nothing keeps the bytes' answer.
fn magic(head: &[u8]) -> Option<Mime> {
    if encoding_rs::Encoding::for_bom(head).is_some() && crate::inspection::is_text(head) {
        let (text, _) = crate::inspection::decode(head);
        // Nothing past the mark is no empty file (`application/x-zerosize`).
        if !text.is_empty()
            && let Some(found) = database::magic(text.as_bytes())
        {
            return Some(found);
        }
    }
    database::magic(head)
}

/// Bytes read to decide what a file without a known name holds. The
/// database's deepest magic rules look further, but at that distance the
/// name usually says it first; the text rule is git's (a NUL in the first
/// 8000 bytes).
const SNIFF: usize = 8 * 1024;

/// `text/plain` or `application/octet-stream` from a file's head: the one
/// text-or-binary rule, the same one the preview applies to a declared type
/// (`crate::inspection::is_text`).
fn text_or_binary(head: &[u8]) -> Mime {
    Mime(
        if crate::inspection::is_text(head) {
            "text/plain"
        } else {
            "application/octet-stream"
        }
        .to_owned(),
    )
}

/// The `<comment>` of a shared-mime-info type file in the first of the
/// user's languages (`locale::preferred`) that the file has, whatever
/// Skwir's own words are said in (ADR-139, F: the database's own
/// translations, reviewed by its project), else its untranslated one;
/// capitalized. The languages are ranked once while they stay as they are
/// (`locale::revision`): each type's file names the same few dozen.
fn comment_of(xml: &str) -> Option<String> {
    use std::sync::{Arc, PoisonError};
    static RANKED: RwLock<Option<(u64, Arc<Ranker>)>> = RwLock::new(None);
    let now = skwir_core::locale::revision();
    let kept = RANKED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .filter(|(at, _)| *at == now)
        .map(|(_, ranker)| Arc::clone(ranker));
    let ranker = kept.unwrap_or_else(|| {
        let ranker = Arc::new(Ranker::new(&skwir_core::locale::preferred()));
        *RANKED.write().unwrap_or_else(PoisonError::into_inner) = Some((now, Arc::clone(&ranker)));
        ranker
    });
    comment_in(xml, &ranker)
}

/// `xml`'s comment in the first of `ranker`'s languages it has, found by
/// script and region (`locale::matching`: `fr-FR` finding `fr`, `pt-BR`
/// `pt_BR`, `zh-HK` `zh-Hant-TW`, `sr-Latn` never `sr`), English its
/// untranslated one.
fn comment_in(xml: &str, ranker: &Ranker) -> Option<String> {
    // Each comment: its language (none for the untranslated) and its text.
    let mut comments: Vec<(Option<&str>, &str)> = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find("<comment") {
        rest = &rest[at + "<comment".len()..];
        let close = rest.find('>')?;
        let attributes = &rest[..close];
        let body = &rest[close + 1..];
        let end = body.find("</comment>")?;
        let lang = attributes
            .split_once("xml:lang=\"")
            .and_then(|(_, after)| after.split_once('"'))
            .map(|(lang, _)| lang);
        comments.push((lang, &body[..end]));
        rest = &body[end..];
    }
    let untranslated = comments
        .iter()
        .find(|(lang, _)| lang.is_none())
        .map(|(_, text)| *text);
    let translated = ranker.closest(
        comments
            .iter()
            .filter_map(|(lang, text)| Some((*text, crate::apps::language_tag(lang.as_ref()?)?))),
    );
    let raw = translated.or(untranslated)?;
    let text = raw
        .trim()
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&apos;", "'")
        .replace("&quot;", "\"");
    let mut chars = text.chars();
    let first = chars.next()?;
    Some(first.to_uppercase().chain(chars).collect())
}

/// What sort of file a type is, as the desktop groups them for people:
/// read from the database, not from a list of our own. A type's generic
/// icon says it (`x-office-document` for PDF, EPUB, Markdown and word
/// processor files; `package-x-generic` for archives), else its top-level
/// type; text is any type that descends from `text/plain`, code included.
/// A type can be of several kinds (Markdown is a document and text).
/// Where the system groups types itself, its groups count too
/// (`system::kinds`, ADR-037): macOS's conformance adds to the
/// database's; Windows' `PerceivedType`, coarser, groups only what the
/// database gives no kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Folder,
    Image,
    Video,
    Audio,
    Document,
    Spreadsheet,
    Presentation,
    Text,
    Archive,
    Font,
    Program,
}

impl Kind {
    pub const ALL: [Kind; 11] = [
        Kind::Folder,
        Kind::Image,
        Kind::Video,
        Kind::Audio,
        Kind::Document,
        Kind::Spreadsheet,
        Kind::Presentation,
        Kind::Text,
        Kind::Archive,
        Kind::Font,
        Kind::Program,
    ];

    /// The word a query uses: `image`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Folder => "folder",
            Kind::Image => "image",
            Kind::Video => "video",
            Kind::Audio => "audio",
            Kind::Document => "document",
            Kind::Spreadsheet => "spreadsheet",
            Kind::Presentation => "presentation",
            Kind::Text => "text",
            Kind::Archive => "archive",
            Kind::Font => "font",
            Kind::Program => "program",
        }
    }

    /// What people call a group of them, as a message: `Images`.
    pub fn words(self) -> skwir_core::words::Words {
        use skwir_core::words;
        match self {
            Kind::Folder => words!(
                mime_kind_folders = "Folders",
                note = "A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters."
            ),
            Kind::Image => words!(
                mime_kind_images = "Images",
                note = "A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters."
            ),
            Kind::Video => words!(
                mime_kind_videos = "Videos",
                note = "A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters."
            ),
            Kind::Audio => words!(
                mime_kind_audio = "Music and audio",
                note = "A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters."
            ),
            Kind::Document => words!(
                mime_kind_documents = "Documents",
                note = "A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters."
            ),
            Kind::Spreadsheet => words!(
                mime_kind_spreadsheets = "Spreadsheets",
                note = "A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters."
            ),
            Kind::Presentation => words!(
                mime_kind_presentations = "Presentations",
                note = "A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters."
            ),
            Kind::Text => words!(
                mime_kind_text = "Text and code",
                note = "A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters."
            ),
            Kind::Archive => words!(
                mime_kind_archives = "Archives",
                note = "A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters."
            ),
            Kind::Font => words!(
                mime_kind_fonts = "Fonts",
                note = "A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters."
            ),
            Kind::Program => words!(
                mime_kind_programs = "Programs",
                note = "A kind of files, as their group is named: in a search grouped by kind, Usage, the Quick filters."
            ),
        }
    }

    /// A kind by its word, its plural or a common synonym (`music`,
    /// `photos`), in any case.
    pub fn from_name(word: &str) -> Option<Kind> {
        Some(match word.to_ascii_lowercase().as_str() {
            "folder" | "folders" | "dir" | "dirs" | "directory" | "directories" => Kind::Folder,
            "image" | "images" | "picture" | "pictures" | "photo" | "photos" => Kind::Image,
            "video" | "videos" | "movie" | "movies" | "film" | "films" => Kind::Video,
            "audio" | "music" | "sound" | "sounds" | "song" | "songs" => Kind::Audio,
            "document" | "documents" | "doc" | "docs" => Kind::Document,
            "spreadsheet" | "spreadsheets" => Kind::Spreadsheet,
            "presentation" | "presentations" | "slides" => Kind::Presentation,
            "text" | "code" => Kind::Text,
            "archive" | "archives" => Kind::Archive,
            "font" | "fonts" => Kind::Font,
            "program" | "programs" | "executable" | "executables" | "app" | "apps" => Kind::Program,
            _ => return None,
        })
    }

    fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// The kinds of `mime`. Cached per type: a walk asks for every file.
pub fn kinds(mime: &Mime) -> Vec<Kind> {
    let bits = kind_bits(mime);
    Kind::ALL
        .into_iter()
        .filter(|k| bits & k.bit() != 0)
        .collect()
}

/// Every type the desktop's database knows, by its name, sorted: what a
/// field taking types offers as it is typed. Reads the database's files
/// once: call from a worker the first time.
pub fn known() -> Vec<Mime> {
    let mut known: Vec<Mime> = database::named().values().cloned().map(Mime).collect();
    known.sort_by(|a, b| a.0.cmp(&b.0));
    known
}

/// Whether `mime` is of `kind`. Cached per type: no I/O once the database
/// is loaded.
pub fn is_kind(mime: &Mime, kind: Kind) -> bool {
    kind_bits(mime) & kind.bit() != 0
}

fn kind_bits(mime: &Mime) -> u16 {
    static CACHE: OnceLock<RwLock<HashMap<String, u16>>> = OnceLock::new();
    let cache = CACHE.get_or_init(RwLock::default);
    if let Some(bits) = cache
        .read()
        .ok()
        .and_then(|c| c.get(mime.as_str()).copied())
    {
        return bits;
    }
    let bits = classify(mime);
    if let Ok(mut c) = cache.write() {
        c.insert(mime.as_str().to_owned(), bits);
    }
    bits
}

fn classify(mime: &Mime) -> u16 {
    if is_directory(mime) {
        return Kind::Folder.bit();
    }
    let mime = unalias(mime);
    let by_icon = match mime.generic_icon_name().as_str() {
        "image-x-generic" => Some(Kind::Image),
        "video-x-generic" => Some(Kind::Video),
        "audio-x-generic" => Some(Kind::Audio),
        "x-office-document" => Some(Kind::Document),
        "x-office-spreadsheet" => Some(Kind::Spreadsheet),
        "x-office-presentation" => Some(Kind::Presentation),
        "package-x-generic" => Some(Kind::Archive),
        "font-x-generic" => Some(Kind::Font),
        "application-x-executable" => Some(Kind::Program),
        _ => None,
    };
    let text = lineage(&mime).iter().any(|m| m.as_str() == "text/plain");
    let database = by_icon.map_or(0, Kind::bit) | if text { Kind::Text.bit() } else { 0 };
    system::kinds(&mime, database)
}

pub fn is_directory(mime: &Mime) -> bool {
    mime.0 == "inode/directory"
}

/// Whether the database has `mime` read as XML: `application/xml`, a name
/// of it, or a dialect descending from it. No I/O once it is loaded.
pub fn is_xml(mime: &Mime) -> bool {
    database::is_a(&unalias(mime), &Mime("application/xml".to_owned()))
}

/// The type `mime` is another name for (`model/x.stl-binary` is
/// `model/stl`), or `mime` itself. No I/O once the database is loaded.
///
/// The database's names first, whatever the system: they are the words
/// the providers and queries speak (`Types`). A type it does not know is
/// named as the system's registry names it, where it has one beside the
/// database.
pub fn unalias(mime: &Mime) -> Mime {
    static CANONICAL: Memo = OnceLock::new();
    if !system::ASKED || database::knows(mime) {
        return database::unalias(mime);
    }
    remembered(&CANONICAL, mime.as_str(), || {
        system::canonical(mime).map(|c| database::unalias(&c))
    })
    .unwrap_or_else(|| mime.clone())
}

/// Types named by hand (what a decoder reads), matched as the database
/// knows them: a type is one of them when it or the type it is another
/// name for is, or is what one of them is another name for. One name per
/// type is enough, whichever a database's version calls canonical: list
/// the older one (`audio/x-matroska`), which a newer database aliases.
pub struct Types {
    names: &'static [&'static str],
    canonical: std::sync::OnceLock<std::collections::HashSet<String>>,
}

impl Types {
    pub const fn new(names: &'static [&'static str]) -> Self {
        Self {
            names,
            canonical: std::sync::OnceLock::new(),
        }
    }

    /// Compared without case, as types are (the database's
    /// `…macroEnabled.12` is read back as `…macroenabled.12`). No I/O
    /// once the database is loaded.
    pub fn contains(&self, mime: &str) -> bool {
        let both = |name: &str| {
            let name = name.to_ascii_lowercase();
            let canonical = unalias(&Mime(name.clone())).0.to_ascii_lowercase();
            [name, canonical]
        };
        let known = self
            .canonical
            .get_or_init(|| self.names.iter().flat_map(|&name| both(name)).collect());
        both(mime).iter().any(|name| known.contains(name))
    }

    /// The names it was given, one a type.
    pub fn names(&self) -> &'static [&'static str] {
        self.names
    }

    /// Whether a file asked about is of one of these types (`of_request`).
    pub fn holds(&self, path: &Path, mime: Option<&str>) -> bool {
        of_request(path, mime).is_some_and(|mime| self.contains(mime.as_str()))
    }
}

/// Types asked by name once per suffix (`.jpg`, `.tar.gz`), as
/// [`by_names`] asks a large selection: what tests every name of a
/// listing (a filter at each key, Quick filters' count) would ask a
/// hundred thousand names one by one. A name is typed by the longest
/// compound suffix the database knows that it ends with
/// ([`compound_suffixes`]), else by its last extension: keyed by all
/// after its first dot, every name of a camera's dated pictures
/// (`2024.05.01 12.30.jpg`) was a suffix of its own, asked and kept. A
/// name with no suffix is asked as it is; one only a whole-name pattern
/// knows (`CMakeLists.txt`) takes its suffix's type. Kept by its asker
/// (one filter, one count), let go of with it.
#[derive(Default)]
pub struct BySuffix(parking_lot::Mutex<Suffixes>);

#[derive(Default)]
struct Suffixes {
    /// By suffix: a last extension as written (a few globs heed case:
    /// `*.C`), or a compound suffix, lowercase.
    types: HashMap<String, Option<Mime>>,
    /// The compound suffixes ending in each last extension, lowercase.
    compounds: HashMap<String, std::sync::Arc<[String]>>,
}

impl BySuffix {
    /// The type `name` says, its suffix's.
    pub fn of(&self, name: &OsStr) -> Option<Mime> {
        let text = name.to_string_lossy();
        let start = text.len() - text.trim_start_matches('.').len();
        let Some((_, last)) = text[start..].rsplit_once('.') else {
            return by_name(name);
        };
        let suffix = self.suffix(&text, last);
        if let Some(known) = self.0.lock().types.get(suffix.as_ref()) {
            return known.clone();
        }
        let found = by_name(OsStr::new(&format!("file.{suffix}")));
        self.0
            .lock()
            .types
            .insert(suffix.into_owned(), found.clone());
        found
    }

    /// What `name`, whose last extension is `last`, is typed by: the
    /// longest compound suffix it ends with, else `last`.
    fn suffix<'a>(&self, name: &str, last: &'a str) -> std::borrow::Cow<'a, str> {
        use std::borrow::Cow;
        let lower = if last
            .bytes()
            .any(|b| !b.is_ascii_lowercase() && !b.is_ascii_digit())
        {
            Cow::Owned(last.to_lowercase())
        } else {
            Cow::Borrowed(last)
        };
        let known = self.0.lock().compounds.get(lower.as_ref()).cloned();
        let compounds = known.unwrap_or_else(|| {
            let found: std::sync::Arc<[String]> = compound_suffixes(&lower).into();
            self.0
                .lock()
                .compounds
                .insert(lower.into_owned(), std::sync::Arc::clone(&found));
            found
        });
        let name = name.as_bytes();
        compounds
            .iter()
            .filter(|c| {
                let c = c.as_bytes();
                name.len() > c.len()
                    && name[name.len() - c.len() - 1] == b'.'
                    && name[name.len() - c.len()..].eq_ignore_ascii_case(c)
            })
            .max_by_key(|c| c.len())
            .map_or(Cow::Borrowed(last), |c| Cow::Owned(c.clone()))
    }
}

/// The type of a file asked about (a preview's or a thumbnail's request):
/// the one it was asked with, read from its bytes where its name is
/// ambiguous (an `.otf` font or formula template), else its name's.
pub fn of_request(path: &Path, mime: Option<&str>) -> Option<Mime> {
    match mime {
        Some(mime) => Some(Mime(mime.to_owned())),
        None => by_name(path.file_name()?),
    }
}

/// The extensions files of type `mime` are named by, lowercase: the
/// system registry's first, where it has one beside the database, then
/// the database's plain `*.ext` globs in its order (heaviest first, the
/// most specific folder first). Aliases are resolved. No I/O once the
/// database is loaded; the system's registry is asked.
pub fn extensions(mime: &Mime) -> Vec<String> {
    let mime = unalias(mime);
    let mut all = system::extensions(&mime);
    for extension in database::extensions(&mime) {
        if !all.contains(&extension) {
            all.push(extension);
        }
    }
    all
}

/// The extension a `globs2` pattern names, if it is a plain `*.ext`.
fn plain_extension(glob: &str) -> Option<String> {
    let extension = glob.strip_prefix("*.")?;
    (!extension.is_empty() && !extension.contains(['*', '?', '[', '.']))
        .then(|| extension.to_lowercase())
}

/// The suffix a `globs2` pattern names, lowercase, if it is a literal
/// `*.a.b` (`tar.gz`): two parts or more, none empty, no wildcard.
fn compound_suffix(glob: &str) -> Option<String> {
    let suffix = glob.strip_prefix("*.")?;
    (suffix.contains('.')
        && !suffix.contains(['*', '?', '['])
        && suffix.split('.').all(|part| !part.is_empty()))
    .then(|| suffix.to_lowercase())
}

/// The compound suffixes files are named by whose last part is `ext`
/// (`tar.gz`, `svg.gz` for `gz`), lowercase, without their leading dot:
/// the type database's literal `*.a.b` globs, in its order (heaviest
/// first, the most important folder first), each once. `ext` is taken
/// without its case and with or without its dot. The systems' own
/// registries (macOS's, Windows') name a file by its last extension
/// alone: there, the database found beside skwir answers, and nothing
/// where none is found (`found_database`). No I/O once the database's
/// globs are read.
pub fn compound_suffixes(ext: &str) -> Vec<String> {
    let ext = ext.strip_prefix('.').unwrap_or(ext).to_lowercase();
    if ext.is_empty() {
        return Vec::new();
    }
    database::compound_suffixes(&ext)
}

/// `mime` and the types it descends from, nearest first, each once: its
/// declared parents and theirs, then the ones every type implies, as the
/// desktop reads them to find an application: `text/plain` under any
/// `text/*`, `application/octet-stream` under any file (not a folder).
/// Aliases are resolved first. No I/O once the database is loaded.
pub fn lineage(mime: &Mime) -> Vec<Mime> {
    let mut out = vec![unalias(mime)];
    let mut next = 0;
    while next < out.len() {
        for parent in database::parents(&out[next]) {
            if !out.contains(&parent) {
                out.push(parent);
            }
        }
        next += 1;
    }
    let implied = [
        (mime.top_level() == "text").then_some("text/plain"),
        (mime.top_level() != "inode").then_some("application/octet-stream"),
    ];
    for m in implied.into_iter().flatten() {
        let m = Mime(m.to_owned());
        if !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

/// Whether a file of `mime`, as its name types it (no bytes read: a menu
/// opens from memory), may be a program, which Run starts (ADR-159): its
/// type descends from `application/x-executable` (a program, a script
/// in any language the database knows, an `AppImage`), or its name says
/// nothing of what it is (no type, `application/octet-stream`), as a
/// program's seldom does (`backup`, `setup.bin`). A library (`.so`), a
/// document, a picture are no programs, whatever their mode says: on a
/// drive made for Windows every file may be run. The run bit is asked
/// apart (`Entry::may_run`).
pub fn may_be_a_program(mime: Option<&Mime>) -> bool {
    mime.is_none_or(|mime| lineage_of_a_program(&lineage(mime)))
}

/// [`may_be_a_program`] of an entry by every name it goes by: `typed`'s
/// (`Entry::typed`, a link's target's name) and, for a link, its own
/// `link_name`, the name the user sees (ADR-159, amended 2026-12-04): a
/// link `invoice.pdf` to a program is a document, whatever its target is
/// named. What Run, its menu and a double-click ask alike.
pub fn named_as_a_program(typed: &Typed, link_name: Option<&OsStr>) -> bool {
    may_be_a_program(of_typed(typed).as_ref())
        && link_name.is_none_or(|name| may_be_a_program(by_name(name).as_ref()))
}

/// [`may_be_a_program`] of a type by its lineage (`lineage`, nearest
/// first).
fn lineage_of_a_program(lineage: &[Mime]) -> bool {
    lineage
        .first()
        .is_none_or(|own| own.as_str() == "application/octet-stream")
        || lineage
            .iter()
            .any(|m| m.as_str() == "application/x-executable")
}

/// Off Linux, the data folder whose `mime` holds the type database
/// (ADR-037), the first of: beside skwir (`database_beside` the
/// program's folder, its links followed: what a package ships), where a
/// package manager installed it (Homebrew on a Mac), `$XDG_DATA_DIRS`.
/// Reads the disk once.
#[cfg(not(target_os = "linux"))]
fn found_database() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let managed: &[&str] = if cfg!(target_os = "macos") {
                &["/opt/homebrew/share", "/usr/local/share"]
            } else {
                &[]
            };
            skwir_core::folders::program()
                .and_then(database_beside)
                .or_else(|| {
                    managed
                        .iter()
                        .map(PathBuf::from)
                        .chain(crate::xdg::type_database_dirs())
                        .find(|dir| holds_database(dir))
                })
        })
        .clone()
}

/// The data folder a package carries the type database in beside the
/// program in `bin` (`carried::shares`: `share` next to it or above it, a
/// `.app`'s `Resources/share`), where it has one.
#[cfg(any(not(target_os = "linux"), test))]
pub(crate) fn database_beside(bin: &Path) -> Option<std::path::PathBuf> {
    crate::carried::shares(bin)
        .into_iter()
        .find(|dir| holds_database(dir))
}

/// Whether `dir`, a data folder, holds a type database in its `mime`.
#[cfg(any(not(target_os = "linux"), test))]
fn holds_database(dir: &Path) -> bool {
    dir.join("mime").join("globs2").is_file()
}

/// The desktop's type database, shared-mime-info (ADR-037): Linux's own
/// registry, read where the desktop installed it; elsewhere the fallback
/// of the system's, read from the one found (`found_database`), which a
/// package carries beside skwir. Where there is none it knows nothing.
mod database {
    use std::collections::HashMap;
    use std::ffi::OsStr;
    use std::path::PathBuf;
    use std::str::FromStr;
    use std::sync::OnceLock;

    use super::Mime;

    fn db() -> Option<&'static xdg_mime::SharedMimeInfo> {
        static DB: OnceLock<Option<xdg_mime::SharedMimeInfo>> = OnceLock::new();
        DB.get_or_init(|| {
            // From the directories every other reading of the database
            // uses (`xdg::data_search`), each once.
            #[cfg(target_os = "linux")]
            let found = Some(xdg_mime::SharedMimeInfo::new_for_directories(data_dirs()));
            #[cfg(not(target_os = "linux"))]
            let found = super::found_database().map(xdg_mime::SharedMimeInfo::new_for_directory);
            // Behind what any database says: Skwir's own types.
            found.map(|mut db| {
                db.add_definitions(super::own::GLOBS2, &super::own::magic(), "", "");
                db
            })
        })
        .as_ref()
    }

    fn to_mime(m: &mime::Mime) -> Mime {
        Mime(m.essence_str().to_owned())
    }

    fn parse(m: &Mime) -> Option<mime::Mime> {
        mime::Mime::from_str(&m.0).ok()
    }

    /// The types the name's best globs give, all of equal weight. The
    /// database answers application/octet-stream for a name that matches
    /// no glob: its "no idea", never a type the name said.
    /// A name that is not UTF-8 is matched as text with its odd bytes
    /// replaced: the patterns that type it (`*.jpg`) are ASCII.
    pub fn candidates(name: &OsStr) -> Vec<Mime> {
        let Some(db) = db() else {
            return Vec::new();
        };
        db.get_mime_types_from_file_name(&name.to_string_lossy())
            .iter()
            .filter(|m| **m != mime::APPLICATION_OCTET_STREAM)
            .map(to_mime)
            .collect()
    }

    /// Whether `m` is `base` or descends from it, by any of their names.
    pub fn is_a(m: &Mime, base: &Mime) -> bool {
        if m == base {
            return true;
        }
        let (Some(db), Some(m), Some(base)) = (db(), parse(m), parse(base)) else {
            return false;
        };
        db.mime_type_subclass(&m, &base)
    }

    /// The most general of equally likely types: the one most of the others
    /// descend from (`audio/ogg` over Vorbis, FLAC and Speex), the name as
    /// the last word, so the choice never depends on the order they came in.
    pub fn representative(mut candidates: Vec<Mime>) -> Option<Mime> {
        if candidates.len() < 2 {
            return candidates.pop();
        }
        let descendants = |base: &Mime| {
            candidates
                .iter()
                .filter(|m| *m != base && is_a(m, base))
                .count()
        };
        candidates
            .iter()
            .max_by(|a, b| {
                descendants(a)
                    .cmp(&descendants(b))
                    .then_with(|| b.as_str().cmp(a.as_str()))
            })
            .cloned()
    }

    /// What the database's magic says of a file's first bytes, if it
    /// knows them (it also names an empty file, application/x-zerosize).
    pub fn magic(head: &[u8]) -> Option<Mime> {
        db()?.get_mime_type_for_data(head).map(|(m, _)| to_mime(&m))
    }

    pub fn unalias(m: &Mime) -> Mime {
        db().zip(parse(m))
            .and_then(|(db, p)| db.unalias_mime_type(&p))
            .map_or_else(|| m.clone(), |p| to_mime(&p))
    }

    /// Whether the database knows the type `m` by this name: one its
    /// files name (a glob, a parent, an alias, an icon), without case.
    /// Read once.
    pub fn knows(m: &Mime) -> bool {
        named().contains_key(&m.as_str().to_ascii_lowercase())
    }

    /// Every type the database's files name (a glob, a parent, an alias,
    /// an icon), by its name in lower case, spelled as the files first
    /// spell it (`application/vnd.ms-excel.sheet.macroEnabled.12`). Read
    /// once.
    pub fn named() -> &'static HashMap<String, String> {
        static NAMED: OnceLock<HashMap<String, String>> = OnceLock::new();
        NAMED.get_or_init(|| {
            let mut named: HashMap<String, String> = HashMap::new();
            for dir in data_dirs() {
                for (file, separator) in [
                    ("globs2", ':'),
                    ("subclasses", ' '),
                    ("aliases", ' '),
                    ("generic-icons", ':'),
                ] {
                    let Ok(text) = std::fs::read_to_string(dir.join("mime").join(file)) else {
                        continue;
                    };
                    for line in text.lines().filter(|l| !l.starts_with('#')) {
                        let mut fields = line.split(separator);
                        // globs2 is `weight:type:glob`; an alias line
                        // names two types; the others start with one.
                        let types: Vec<&str> = match file {
                            "globs2" => fields.nth(1).into_iter().collect(),
                            "aliases" => fields.collect(),
                            _ => fields.next().into_iter().collect(),
                        };
                        for name in types.into_iter().filter(|name| !name.is_empty()) {
                            named
                                .entry(name.to_ascii_lowercase())
                                .or_insert_with(|| name.to_owned());
                        }
                    }
                }
            }
            named
        })
    }

    /// The declared parents of `m`, not `m` itself. xdg-mime 0.4 keeps its
    /// subclass table private and its `get_parents` answers only for
    /// aliases, so the database's `subclasses` files are read here, once.
    pub fn parents(m: &Mime) -> Vec<Mime> {
        static PARENTS: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();
        PARENTS
            .get_or_init(|| {
                let mut map = HashMap::<String, Vec<String>>::new();
                // Most specific directory first: its lines come first.
                for dir in data_dirs() {
                    let Ok(text) = std::fs::read_to_string(dir.join("mime/subclasses")) else {
                        continue;
                    };
                    for (child, parent) in text.lines().filter_map(|l| l.split_once(' ')) {
                        let parents = map.entry(child.to_owned()).or_default();
                        if !parents.iter().any(|p| p == parent) {
                            parents.push(parent.to_owned());
                        }
                    }
                }
                map
            })
            .get(m.as_str())
            .map(|all| all.iter().map(|p| Mime(p.clone())).collect())
            .unwrap_or_default()
    }

    /// Every folder's `globs2` (lines of `weight:type:glob[:flags]`), the
    /// most important folder first, each line's type and glob: read once.
    fn globs() -> &'static [(String, String)] {
        static GLOBS: OnceLock<Vec<(String, String)>> = OnceLock::new();
        GLOBS.get_or_init(|| {
            let mut globs = Vec::new();
            for dir in data_dirs() {
                let Ok(text) = std::fs::read_to_string(dir.join("mime/globs2")) else {
                    continue;
                };
                for line in text.lines().filter(|l| !l.starts_with('#')) {
                    let mut fields = line.split(':');
                    if let (Some(_weight), Some(mime), Some(glob)) =
                        (fields.next(), fields.next(), fields.next())
                    {
                        globs.push((mime.to_owned(), glob.to_owned()));
                    }
                }
            }
            globs
        })
    }

    /// The extensions of the type `m` in the database, from its plain
    /// `*.ext` globs ([`globs`]).
    pub fn extensions(m: &Mime) -> Vec<String> {
        static EXTENSIONS: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();
        EXTENSIONS
            .get_or_init(|| {
                let mut map = HashMap::<String, Vec<String>>::new();
                for (mime, glob) in globs() {
                    let Some(extension) = super::plain_extension(glob) else {
                        continue;
                    };
                    let known = map.entry(mime.clone()).or_default();
                    if !known.contains(&extension) {
                        known.push(extension);
                    }
                }
                map
            })
            .get(m.as_str())
            .cloned()
            .unwrap_or_default()
    }

    /// The compound suffixes of the database's literal `*.a.b` globs
    /// ([`globs`]) whose last part is `last` (lowercase), in its order.
    pub fn compound_suffixes(last: &str) -> Vec<String> {
        static COMPOUND: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();
        COMPOUND
            .get_or_init(|| {
                let mut map = HashMap::<String, Vec<String>>::new();
                for (_, glob) in globs() {
                    let Some(suffix) = super::compound_suffix(glob) else {
                        continue;
                    };
                    let Some((_, last)) = suffix.rsplit_once('.') else {
                        continue;
                    };
                    let known = map.entry(last.to_owned()).or_default();
                    if !known.contains(&suffix) {
                        known.push(suffix);
                    }
                }
                map
            })
            .get(last)
            .cloned()
            .unwrap_or_default()
    }

    /// Where the database lives: on Linux `$XDG_DATA_HOME`, then
    /// `$XDG_DATA_DIRS`; elsewhere the one found (`super::found_database`).
    /// The directories the database is read from, the most important
    /// first, each once by where it leads: a NixOS session names the same
    /// profile through several links.
    fn data_dirs() -> Vec<PathBuf> {
        #[cfg(target_os = "linux")]
        {
            let mut seen = std::collections::HashSet::new();
            crate::xdg::data_search()
                .into_iter()
                .filter(|dir| {
                    seen.insert(std::fs::canonicalize(dir).unwrap_or_else(|_| dir.clone()))
                })
                .collect()
        }
        #[cfg(not(target_os = "linux"))]
        {
            super::found_database().into_iter().collect()
        }
    }

    pub fn generic_icon_name(m: &Mime) -> String {
        db().zip(parse(m))
            .and_then(|(db, p)| db.lookup_generic_icon_name(&p))
            .unwrap_or_else(|| format!("{}-x-generic", m.top_level()))
    }

    /// xdg-mime 0.4 does not expose the `<comment>` element, so read it from
    /// the per-type XML the database installs (a package leaves it out:
    /// the system names its types). Reads a file: call from a worker and
    /// cache the answer.
    pub fn description(m: &Mime) -> Option<String> {
        data_dirs().into_iter().find_map(|dir| {
            let xml =
                std::fs::read_to_string(dir.join("mime").join(format!("{}.xml", m.0))).ok()?;
            super::comment_of(&xml)
        })
    }
}

mod own;
pub use own::{AGE, CRYPTOMATOR, GOCRYPTFS, VERACRYPT};
mod selection;
pub use selection::{SelectionTypes, names_types};

/// The system's test of which folders are packages (ADR-158), for the
/// binary to give core at start (`skwir_core::package::set_test`):
/// macOS's, by the type it declares for a folder's extension; `None`
/// where folders are only folders.
#[cfg(target_os = "macos")]
pub fn package_test() -> Option<skwir_core::package::Test> {
    Some(uttype::is_package_extension)
}

/// Folders are only folders here: see the macOS one.
#[cfg(not(target_os = "macos"))]
pub fn package_test() -> Option<skwir_core::package::Test> {
    None
}

// The system's own registry, asked before the database (ADR-037).
#[cfg(target_os = "macos")]
pub(crate) mod uttype;
#[cfg(target_os = "macos")]
use uttype as system;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
use registry as system;

/// On Linux and the BSDs the desktop's database is the system's own
/// registry: nothing is asked beside it.
#[cfg(not(any(target_os = "macos", windows)))]
mod system {
    use super::Mime;

    pub const ASKED: bool = false;

    pub fn by_extension(_extension: &str) -> Option<Mime> {
        None
    }
    pub fn package_type(_extension: &str) -> Option<Mime> {
        None
    }
    pub fn description(_m: &Mime) -> Option<String> {
        None
    }
    pub fn kinds(_m: &Mime, database: u16) -> u16 {
        database
    }
    pub fn extensions(_m: &Mime) -> Vec<String> {
        Vec::new()
    }
    pub fn canonical(_m: &Mime) -> Option<Mime> {
        None
    }
}

/// Answers of the system's registry by question: it is asked once per
/// extension or type, not once per row. Forgotten all at once past `MEMO`
/// questions, which bounds it whatever names a folder holds.
type Memo = OnceLock<RwLock<HashMap<String, Option<Mime>>>>;
const MEMO: usize = 4096;

fn remembered(
    memo: &'static Memo,
    question: &str,
    ask: impl FnOnce() -> Option<Mime>,
) -> Option<Mime> {
    let memo = memo.get_or_init(RwLock::default);
    if let Some(answer) = memo.read().ok().and_then(|m| m.get(question).cloned()) {
        return answer;
    }
    let answer = ask();
    if let Ok(mut m) = memo.write() {
        if m.len() >= MEMO {
            m.clear();
        }
        m.insert(question.to_owned(), answer.clone());
    }
    answer
}

/// What the system's registry calls files named `name`, by their
/// extension, in the database's words where it knows the type by another
/// name (Windows' `application/x-zip-compressed` is `application/zip`).
fn system_type(name: &OsStr) -> Option<Mime> {
    static SAID: Memo = OnceLock::new();
    if !system::ASKED {
        return None;
    }
    let extension = Path::new(name).extension()?.to_str()?.to_lowercase();
    if extension.is_empty() {
        return None;
    }
    remembered(&SAID, &extension, || {
        system::by_extension(&extension).map(|m| database::unalias(&m))
    })
}

/// What a name says of a file's type.
#[derive(Debug)]
struct Claims {
    /// The types it makes equally likely: the system's answer, or what the
    /// database's own answers make of it more precisely.
    types: Vec<Mime>,
    /// What the database says of the name where the system's answer, then
    /// alone in `types`, contradicts it: empty where they agree or only
    /// one of them knows the name.
    overruled: Vec<Mime>,
}

/// What the system's registry and the database say of `name`.
fn claims(name: &OsStr) -> Claims {
    refine(system_type(name), database::candidates(name))
}

/// The types a name makes equally likely (`Claims::types`).
fn candidates(name: &OsStr) -> Vec<Mime> {
    claims(name).types
}

/// The system's answer `said` and the database's `known` for one name.
/// The system says what the file is; the database may only say it more
/// precisely: its types that descend from the system's (a `.tar.gz` the
/// system calls gzip is a compressed tar; a `.js` an editor registered as
/// plain text is JavaScript). Where none does, the system's answer
/// stands alone, and the database's are kept for the bytes to weigh
/// against it ([`settle`]); where the system says nothing, the database's.
fn refine(said: Option<Mime>, known: Vec<Mime>) -> Claims {
    let Some(said) = said else {
        return Claims {
            types: known,
            overruled: Vec::new(),
        };
    };
    let (types, overruled): (Vec<Mime>, Vec<Mime>) =
        known.into_iter().partition(|m| database::is_a(m, &said));
    if types.is_empty() {
        Claims {
            types: vec![said],
            overruled,
        }
    } else {
        Claims {
            types,
            overruled: Vec::new(),
        }
    }
}

/// The type of a file whose name the system's answer `said` and the
/// database's `known` contradict each other about, by its first bytes.
/// The registry holds what the application that took an extension wrote
/// there, which may be its own format and not the file's: Excel names a
/// `.csv` `application/vnd.ms-excel`, its binary workbooks' type. The bytes
/// are asked as [`by_content`] asks them, their magic and then whether
/// they are text, and each answer tried in turn: `said` stands if it agrees
/// (a workbook renamed `.csv` is an OLE file), else the `known` that does
/// (text is `text/csv`), else `said`, as it does by name alone.
fn settle(said: Mime, known: &[Mime], head: &[u8]) -> Mime {
    for found in [magic(head), Some(text_or_binary(head))].iter().flatten() {
        let agrees = |m: &Mime| database::is_a(m, found) || database::is_a(found, m);
        if agrees(&said) {
            return said;
        }
        let fitting: Vec<Mime> = known.iter().filter(|m| agrees(m)).cloned().collect();
        if let Some(fits) = database::representative(fitting) {
            return fits;
        }
    }
    said
}

/// The first bytes of a regular file, as much as sniffing reads.
/// A file's first `SNIFF` bytes: what a preview holds of it, or read from
/// its path.
fn head<S: FileSource + ?Sized>(file: &S) -> Option<std::borrow::Cow<'_, [u8]>> {
    file.read_range(0, SNIFF, &skwir_core::CancelToken::new())
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// age's files are typed though no database knows age: by their name,
    /// and by their bytes where the name says nothing (a renamed one, the
    /// armored form), as IANA registered them.
    #[test]
    fn an_age_file_is_typed_by_skwir_s_own_definitions() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            by_name(OsStr::new("l'été.txt.age")).map(|m| m.0).as_deref(),
            Some(AGE)
        );
        let binary = dir.path().join("renamed");
        std::fs::write(
            &binary,
            b"age-encryption.org/v1\n-> X25519 abc\n--- def\n\0\x01",
        )
        .unwrap();
        assert_eq!(by_content(&binary).map(|m| m.0).as_deref(), Some(AGE));
        let armored = dir.path().join("armored.txt");
        std::fs::write(&armored, "-----BEGIN AGE ENCRYPTED FILE-----\nYWdl\n").unwrap();
        assert_eq!(
            identify(OsStr::new("armored"), &armored)
                .map(|m| m.0)
                .as_deref(),
            Some(AGE)
        );
        assert!(
            Mime(AGE.into())
                .description()
                .is_some_and(|d| d.contains("age"))
        );
        // A vault's file by its whole name, in any folder.
        for (name, vault) in [
            ("gocryptfs.conf", GOCRYPTFS),
            ("vault.cryptomator", CRYPTOMATOR),
        ] {
            assert_eq!(
                by_name(OsStr::new(name)).map(|m| m.0).as_deref(),
                Some(vault),
                "{name}"
            );
        }
    }

    /// A link is a program by its own name too (ADR-159, amended
    /// 2026-12-04): one named as a document is none, whatever its target
    /// is named.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_link_is_named_as_a_program_by_its_own_name_too() {
        let named = |name: &str| Typed::Name(name.into());
        assert!(named_as_a_program(&named("invoice"), None));
        assert!(named_as_a_program(
            &named("tool.sh"),
            Some(OsStr::new("run me"))
        ));
        assert!(!named_as_a_program(
            &named("invoice"),
            Some(OsStr::new("invoice.pdf"))
        ));
        assert!(!named_as_a_program(&named("photo.jpg"), None));
        assert!(!named_as_a_program(
            &named("photo.jpg"),
            Some(OsStr::new("tool"))
        ));
    }

    /// A name is typed by its last extension, or by the longest compound
    /// suffix the database knows that it ends with: a camera's dated names
    /// are one suffix, and a compressed tar is not a gzip.
    #[test]
    fn types_are_kept_by_last_extension_and_compound_suffix() {
        let types = BySuffix::default();
        let jpeg = by_name(OsStr::new("x.jpg"));
        for i in 0..100_000 {
            let name = format!("IMG.{i}.2024.jpg");
            assert_eq!(types.of(OsStr::new(&name)), jpeg, "{name}");
        }
        assert!(
            types.0.lock().types.len() <= 2,
            "one suffix, not a name each"
        );
        // The free desktops' database names the compressed tar.
        #[cfg(target_os = "linux")]
        assert_eq!(
            types.of(OsStr::new("a.TAR.GZ")).as_ref().map(Mime::as_str),
            Some("application/x-compressed-tar")
        );
        for name in [
            "a.TAR.GZ",
            "it's b.tar.gz",
            "c.gz",
            "v1.2.tar.xz",
            "notes.txt",
            "x.C",
            "y.c",
            "Makefile",
            ".bashrc",
        ] {
            assert_eq!(
                types.of(OsStr::new(name)),
                by_name(OsStr::new(name)),
                "{name}"
            );
        }
    }

    /// A literal `*.a.b` glob is a compound suffix; a plain extension, a
    /// wildcard or an empty part is not.
    #[test]
    fn a_compound_suffix_is_a_literal_glob_of_two_parts_or_more() {
        assert_eq!(compound_suffix("*.tar.gz").as_deref(), Some("tar.gz"));
        assert_eq!(compound_suffix("*.Tar.GZ").as_deref(), Some("tar.gz"));
        assert_eq!(
            compound_suffix("*.gnucash.tar.gz").as_deref(),
            Some("gnucash.tar.gz")
        );
        for glob in [
            "*.gz",
            "*.[0-9].gz",
            "*.x*.gz",
            "*..gz",
            "*.gz.",
            "README.tar",
        ] {
            assert_eq!(compound_suffix(glob), None, "{glob}");
        }
    }

    /// The database names `.tar.gz` among the suffixes under `gz`,
    /// whatever case or dot `gz` is asked with; an extension of no
    /// compound glob has none.
    #[test]
    #[cfg(target_os = "linux")]
    fn the_compound_suffixes_of_an_extension_are_the_database_s() {
        let gz = compound_suffixes("gz");
        assert!(gz.contains(&"tar.gz".to_owned()), "{gz:?}");
        assert!(
            gz.iter()
                .all(|s| s.rsplit_once('.').is_some_and(|(_, last)| last == "gz")
                    && *s == s.to_lowercase())
        );
        assert_eq!(compound_suffixes(".GZ"), gz);
        assert!(compound_suffixes("png").is_empty());
        assert!(compound_suffixes("").is_empty());
    }

    #[test]
    fn a_suffix_starts_at_the_first_dot_after_a_hidden_files_own() {
        assert_eq!(suffix("a.tar.gz"), Some(".tar.gz"));
        assert_eq!(suffix("photo.JPG"), Some(".JPG"));
        assert_eq!(suffix("Makefile"), None);
        assert_eq!(suffix(".bashrc"), None);
        assert_eq!(suffix(".config.toml"), Some(".toml"));
        assert_eq!(suffix(""), None);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn many_names_are_typed_by_their_suffix_and_a_few_as_they_are() {
        let names = ["a.png", "archive.tar.gz", "Makefile", "notes.md"];
        let one_by_one: Vec<Option<Mime>> = names.iter().map(|n| by_name(OsStr::new(n))).collect();
        let few = by_names(names.iter().map(OsStr::new));
        assert_eq!(few, one_by_one);
        // Past `EXACT`, the same answers, asked once per suffix.
        let many: Vec<String> = (0..EXACT * 2)
            .map(|i| format!("{i}-{}", names[i % names.len()]))
            .collect();
        let typed = by_names(many.iter().map(OsStr::new));
        for (i, answer) in typed.iter().enumerate() {
            let expected = if names[i % names.len()] == "Makefile" {
                // A whole-name pattern: `0-Makefile` is its own question.
                by_name(OsStr::new(&many[i]))
            } else {
                one_by_one[i % names.len()].clone()
            };
            assert_eq!(*answer, expected, "{}", many[i]);
        }
        assert_eq!(typed[0].as_ref().map(Mime::as_str), Some("image/png"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn names_past_the_questions_asked_are_unknown() {
        let many: Vec<String> = (0..ASKED + 10).map(|i| format!("f.x{i}q")).collect();
        let mut names: Vec<&OsStr> = many.iter().map(OsStr::new).collect();
        names.push(OsStr::new("late.png"));
        let typed = by_names(names);
        assert_eq!(typed.last(), Some(&None), "asked too many questions");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn lineage_goes_from_the_type_to_what_every_type_implies() {
        let svg = lineage(&Mime("image/svg+xml".into()));
        let at = |m: &str| svg.iter().position(|x| x.as_str() == m);
        assert_eq!(at("image/svg+xml"), Some(0));
        let xml = at("application/xml").expect("svg is xml");
        let text = at("text/plain").expect("xml is text");
        assert!(xml < text);
        assert_eq!(svg.last().unwrap().as_str(), "application/octet-stream");
        assert_eq!(
            lineage(&Mime("inode/directory".into())),
            [Mime("inode/directory".into())]
        );
        let c = lineage(&Mime("text/x-csrc".into()));
        assert!(c.contains(&Mime("text/plain".into())));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn png_by_name() {
        let m = by_name(OsStr::new("foo.png")).expect("shared-mime-info present");
        assert_eq!(m.as_str(), "image/png");
        assert_eq!(m.top_level(), "image");
        assert_eq!(m.icon_name(), "image-png");
        assert_eq!(m.generic_icon_name(), "image-x-generic");
    }

    /// An Ogg page whose first packet starts with `codec`, as far as the
    /// database's magic looks.
    #[cfg(target_os = "linux")]
    fn ogg(codec: &[u8]) -> Vec<u8> {
        let mut bytes = b"OggS".to_vec();
        bytes.resize(28, 0);
        bytes.extend_from_slice(codec);
        bytes.resize(256, 0);
        bytes
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_name_several_types_claim_has_one_answer_until_the_bytes_speak() {
        let name = OsStr::new("a tone.ogg");
        assert!(ambiguous(name));
        assert!(!ambiguous(OsStr::new("a.png")));
        assert_eq!(by_name(name).map(|m| m.0), Some("audio/ogg".into()));
        // The database hands the ties back in no particular order: every
        // order gives the same answer.
        let ties: Vec<Mime> = [
            "video/x-theora+ogg",
            "audio/x-flac+ogg",
            "audio/ogg",
            "video/ogg",
            "audio/x-vorbis+ogg",
            "audio/x-speex+ogg",
        ]
        .iter()
        .map(|m| Mime((*m).to_owned()))
        .collect();
        for rotation in 0..ties.len() {
            let mut order = ties.clone();
            order.rotate_left(rotation);
            let reversed: Vec<_> = order.iter().rev().cloned().collect();
            for order in [order, reversed] {
                assert_eq!(
                    database::representative(order).map(|m| m.0),
                    Some("audio/ogg".into())
                );
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let file = |bytes: &[u8]| {
            let path = dir.path().join("a tone.ogg");
            std::fs::write(&path, bytes).unwrap();
            identify(name, &path).map(|m| m.0)
        };
        assert_eq!(file(&ogg(b"\x01vorbis")), Some("audio/x-vorbis+ogg".into()));
        assert_eq!(file(&ogg(b"\x80theora")), Some("video/x-theora+ogg".into()));
        // Bytes that do not choose among them, or name another kind of
        // file, leave the name's answer.
        assert_eq!(file(&ogg(b"\x00nothing")), Some("audio/ogg".into()));
        assert_eq!(
            file(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"),
            Some("audio/ogg".into())
        );
        // A name one type claims is that type without a read; a name none
        // claims is the bytes'.
        let png = dir.path().join("p.png");
        assert_eq!(
            identify(OsStr::new("p.png"), &png).map(|m| m.0),
            Some("image/png".into())
        );
        let cfg = dir.path().join("s.cfg");
        std::fs::write(&cfg, "key = value\n").unwrap();
        assert_eq!(
            identify(OsStr::new("s.cfg"), &cfg).map(|m| m.0),
            Some("text/plain".into())
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_name_the_database_does_not_know_says_nothing() {
        for name in ["settings.cfg", "app.ini", "README", ".env", "Cargo.lock"] {
            assert_eq!(by_name(OsStr::new(name)), None, "{name}");
        }
        assert_eq!(
            by_name(OsStr::new("notes.txt")).map(|m| m.0),
            Some("text/plain".into())
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn the_bytes_decide_for_a_name_that_says_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            by_content(&path).map(|m| m.0)
        };
        assert_eq!(
            file("settings.cfg", "[section]\nkey = valeur é\n".as_bytes()),
            Some("text/plain".into())
        );
        assert_eq!(
            file("blob.cfg", b"\x00\x01\x02text after a NUL"),
            Some("application/octet-stream".into())
        );
        assert_eq!(
            file("picture.cfg", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"),
            Some("image/png".into())
        );
        // A shell script, by the name the installed database gives it:
        // `application/x-shellscript` until shared-mime-info renamed it
        // `text/x-shellscript` (2.5.1 has the new name, the old one an alias).
        assert_eq!(
            file("script.cfg", b"#!/bin/sh\necho hi\n"),
            Some(unalias(&Mime("application/x-shellscript".into())).0)
        );
        assert_eq!(
            file("empty.cfg", b""),
            Some("application/x-zerosize".into())
        );
        assert_eq!(by_content(&dir.path().join("missing.cfg")), None);
        assert_eq!(by_content(dir.path()), None, "a directory has no content");
        let fifo = dir.path().join("pipe");
        rustix::fs::mknodat(
            rustix::fs::CWD,
            &fifo,
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::from_raw_mode(0o600),
            0,
        )
        .unwrap();
        assert_eq!(by_content(&fifo), None, "a FIFO is refused, not waited on");
    }

    /// What a text declares is read past its mark and in its encoding.
    #[test]
    fn a_text_s_magic_is_read_in_its_own_encoding() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            by_content(&path).map(|m| m.0)
        };
        let marked = |mark: &[u8], text: &[u8]| [mark, text].concat();
        let xml = "<?xml version=\"1.0\"?>\n<a>été</a>\n";
        let wide = |to_bytes: fn(u16) -> [u8; 2]| {
            xml.encode_utf16().flat_map(to_bytes).collect::<Vec<u8>>()
        };
        let is_xml = Some("application/xml".to_owned());
        assert_eq!(
            file("a.cfg", &marked(b"\xEF\xBB\xBF", xml.as_bytes())),
            is_xml
        );
        assert_eq!(
            file("b.cfg", &marked(b"\xFF\xFE", &wide(u16::to_le_bytes))),
            is_xml
        );
        assert_eq!(
            file("c.cfg", &marked(b"\xFE\xFF", &wide(u16::to_be_bytes))),
            is_xml
        );
        assert_eq!(
            file("d.cfg", &marked(b"\xEF\xBB\xBF", b"#!/bin/sh\necho hi\n")),
            Some(unalias(&Mime("application/x-shellscript".into())).0),
            "not only XML"
        );
        // A text that says nothing is text, a mark alone no empty file.
        assert_eq!(
            file("e.cfg", &marked(b"\xEF\xBB\xBF", b"a = 1\n")),
            Some("text/plain".to_owned())
        );
        assert_eq!(
            file("f.cfg", b"\xEF\xBB\xBF"),
            Some("text/plain".to_owned())
        );
        // Bytes that only begin like a mark are not read as a text.
        assert_eq!(
            file("g.cfg", b"\xFF\xFE\x00\x00\x01\x02"),
            Some("application/octet-stream".to_owned())
        );
    }

    #[test]
    fn a_head_cut_through_a_character_is_still_text() {
        let text = "caf\u{e9}".repeat(3);
        let cut = &text.as_bytes()[..text.len() - 1];
        assert_eq!(text_or_binary(cut).0, "text/plain");
        assert_eq!(
            text_or_binary(&[0xff, 0xfe, 0x00, 0x00]).0,
            "application/octet-stream"
        );
    }

    #[test]
    fn a_type_is_named_in_the_reader_s_language_where_the_database_has_it() {
        let xml = r#"<mime-type type="image/png"><comment>PNG image</comment>
            <comment xml:lang="fr">image PNG</comment><comment xml:lang="pt_BR">imagem PNG</comment>
            <comment xml:lang="zh_TW">PNG 影像</comment><comment xml:lang="zh-Hans-CN">PNG 图像</comment>
            <comment xml:lang="sr">ПНГ слика</comment><comment xml:lang="sr@latin">PNG slika</comment>
            <comment xml:lang="ar">صورة PNG</comment><comment xml:lang="en-GB">PNG image (GB)</comment>
            </mime-type>"#;
        let said = |l: &[&str]| {
            let languages = l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
            comment_in(xml, &Ranker::new(&languages))
        };
        assert_eq!(said(&["fr-FR", "en"]).as_deref(), Some("Image PNG"));
        assert_eq!(said(&["pt-BR", "en"]).as_deref(), Some("Imagem PNG"));
        assert_eq!(said(&["pt-PT", "en"]).as_deref(), Some("Imagem PNG"));
        assert_eq!(said(&["de", "en"]).as_deref(), Some("PNG image"));
        assert_eq!(said(&["en", "fr"]).as_deref(), Some("PNG image"));
        assert_eq!(said(&["en-GB", "fr"]).as_deref(), Some("PNG image (GB)"));
        assert_eq!(said(&["fr-Latn-FR", "en"]).as_deref(), Some("Image PNG"));
        // By script and region: Hong Kong reads Taiwan's, Singapore
        // China's, Latin Serbian never Cyrillic.
        assert_eq!(said(&["zh-HK", "en"]).as_deref(), Some("PNG 影像"));
        assert_eq!(said(&["zh-SG", "en"]).as_deref(), Some("PNG 图像"));
        assert_eq!(said(&["sr-Latn-RS", "en"]).as_deref(), Some("PNG slika"));
        assert_eq!(said(&["sr-RS", "en"]).as_deref(), Some("ПНГ слика"));
        // A pseudo-language is English: no Arabic.
        assert_eq!(said(&["ar-XB", "en"]).as_deref(), Some("PNG image"));
        assert_eq!(said(&["ar-XB"]).as_deref(), Some("PNG image"));
    }

    #[test]
    fn the_untranslated_comment_is_the_description() {
        let xml = r#"<mime-type type="text/x-sample"><comment>plain &amp; simple document</comment>
            <comment xml:lang="fr">document</comment></mime-type>"#;
        assert_eq!(comment_of(xml).as_deref(), Some("Plain & simple document"));
        assert_eq!(comment_of("<mime-type/>"), None);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn types_named_by_hand_match_through_aliases() {
        let types = super::Types::new(&["image/x-icon", "audio/mp4"]);
        // What a listed alias stands for, and another alias of it.
        assert!(types.contains("image/vnd.microsoft.icon"));
        assert!(types.contains("image/x-ico"));
        // Another name of a listed type.
        assert!(types.contains("audio/x-m4a"));
        assert!(!types.contains("audio/mpeg"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn kinds_come_from_the_database() {
        use super::{Kind, kinds};
        let of = |name: &str| {
            by_name(OsStr::new(name))
                .map(|m| kinds(&m))
                .unwrap_or_default()
        };
        assert_eq!(of("a.png"), [Kind::Image]);
        assert_eq!(of("a.mp4"), [Kind::Video]);
        assert_eq!(of("a.flac"), [Kind::Audio]);
        assert_eq!(of("a.pdf"), [Kind::Document]);
        assert_eq!(of("a.epub"), [Kind::Document]);
        assert_eq!(of("a.odt"), [Kind::Document]);
        assert_eq!(of("a.ods"), [Kind::Spreadsheet]);
        assert_eq!(of("a.odp"), [Kind::Presentation]);
        assert_eq!(of("a.zip"), [Kind::Archive]);
        assert_eq!(of("a.tar.gz"), [Kind::Archive]);
        assert_eq!(of("a.ttf"), [Kind::Font]);
        assert_eq!(of("a.rs"), [Kind::Text], "code is text");
        assert_eq!(of("a.txt"), [Kind::Text]);
        assert_eq!(
            of("a.md"),
            [Kind::Document, Kind::Text],
            "one type, two kinds"
        );
        assert_eq!(kinds(&Mime("inode/directory".into())), [Kind::Folder]);
        assert!(of("a.unknown-extension").is_empty());
        for kind in Kind::ALL {
            assert_eq!(Kind::from_name(kind.name()), Some(kind));
        }
        assert_eq!(Kind::from_name("Photos"), Some(Kind::Image));
        assert_eq!(Kind::from_name("music"), Some(Kind::Audio));
        assert_eq!(Kind::from_name("pdf"), None);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn the_system_names_a_file_and_the_database_only_says_it_more_precisely() {
        let m = |name: &str| Mime(name.to_owned());
        let known = |name: &str| database::candidates(OsStr::new(name));
        // A compressed tar the system calls gzip; JavaScript an editor
        // registered as plain text.
        assert_eq!(
            refine(Some(m("application/gzip")), known("a.tar.gz")).types,
            [m("application/x-compressed-tar")]
        );
        assert_eq!(
            refine(Some(m("text/plain")), known("a.js")).types,
            known("a.js")
        );
        assert!(!known("a.js").contains(&m("text/plain")));
        // The database's answer says something else: the system's stands,
        // the database's kept for the bytes to weigh.
        let contradicted = refine(Some(m("image/png")), known("a.txt"));
        assert_eq!(contradicted.types, [m("image/png")]);
        assert_eq!(contradicted.overruled, [m("text/plain")]);
        // The database's several answers within the system's stay, for the
        // bytes to choose among; those outside it go.
        let ogg = refine(Some(m("audio/ogg")), known("a.ogg"));
        assert!(ogg.types.contains(&m("audio/x-vorbis+ogg")), "{ogg:?}");
        assert!(!ogg.types.contains(&m("video/x-theora+ogg")), "{ogg:?}");
        assert!(ogg.overruled.is_empty(), "no contradiction: {ogg:?}");
        // One silent: the other's, and nothing to weigh.
        let silent = refine(None, known("a.png"));
        assert_eq!(silent.types, [m("image/png")]);
        assert!(silent.overruled.is_empty());
        let unknown = refine(Some(m("application/x-skwir-test")), Vec::new());
        assert_eq!(unknown.types, [m("application/x-skwir-test")]);
        assert!(unknown.overruled.is_empty());
        assert!(database::knows(&m("image/png")));
        let known = super::known();
        assert!(
            known.iter().any(|t| t.as_str() == "image/png"),
            "every type known is listed"
        );
        assert!(
            known.windows(2).all(|w| w[0].0 < w[1].0),
            "sorted, each once"
        );
        let spelled = m("application/vnd.ms-excel.sheet.macroEnabled.12");
        if database::knows(&spelled) {
            assert!(known.contains(&spelled), "as the database spells it");
        }
        assert!(
            database::knows(&m("application/x-zip-compressed")),
            "an alias"
        );
        assert!(!database::knows(&m("application/x-skwir-test")));
    }

    /// What the registry says and what the database says of a name, each
    /// sure of it, are weighed by the bytes: the type an application wrote
    /// for a format it only opens gives way to the file's own, and a file
    /// of that application's stands, under any name.
    #[test]
    #[cfg(target_os = "linux")]
    fn the_bytes_settle_what_the_system_and_the_database_contradict() {
        const OLE: &[u8] = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1\0\0\0\0";
        let m = |name: &str| Mime(name.to_owned());
        let excel = || m("application/vnd.ms-excel");
        let csv = [m("text/csv")];
        // Excel's name for a `.csv`, on what a `.csv` holds, in the
        // encodings a spreadsheet writes.
        for text in [
            &b"name;price\ncafe;3,50\n"[..],
            &b"name;price\ncaf\xe9;3,50\n"[..],
            &[0xFF, 0xFE, b'a', 0, b';', 0, b'b', 0, b'\n', 0][..],
        ] {
            assert_eq!(settle(excel(), &csv, text), m("text/csv"), "{text:?}");
        }
        // Text whose start looks like another format's is still text.
        assert_eq!(
            settle(excel(), &csv, b"From date;To date\n1;2\n"),
            m("text/csv")
        );
        // A workbook of the application's, renamed.
        assert_eq!(settle(excel(), &csv, OLE), excel());
        // Bytes the database's answer does not fit either: as by name.
        assert_eq!(settle(excel(), &csv, b"\x7fELF\0\0\0\0"), excel());
        // Between two binary formats, the magic says which.
        assert_eq!(
            settle(
                m("application/x-skwir-test"),
                &[m("image/png")],
                b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"
            ),
            m("image/png")
        );
    }

    /// The database read on Windows, where `just test-windows` puts one
    /// beside the tests, as a package does; a machine without one says it
    /// skips.
    #[test]
    #[cfg(windows)]
    fn on_windows_the_database_answers_what_the_registry_does_not() {
        if found_database().is_none() {
            assert!(
                std::env::var_os("SKWIR_TEST_UNDER_WINE").is_none(),
                "test-windows.sh puts the dev shell's database beside the tests"
            );
            eprintln!("skipped: no type database beside the tests");
            return;
        }
        let name = |n: &str| by_name(OsStr::new(n)).map(|m| m.0);
        assert_eq!(name("a.png").as_deref(), Some("image/png"));
        assert_eq!(
            name("archive.tar.gz").as_deref(),
            Some("application/x-compressed-tar")
        );
        assert_eq!(name("a tone.ogg").as_deref(), Some("audio/ogg"));
        let svg = lineage(&Mime("image/svg+xml".into()));
        assert!(svg.iter().any(|m| m.as_str() == "text/plain"), "{svg:?}");
        assert_eq!(
            kinds(&Mime("text/markdown".into())),
            [Kind::Document, Kind::Text]
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("picture.cfg");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").unwrap();
        assert_eq!(by_content(&path).map(|m| m.0).as_deref(), Some("image/png"));
    }

    /// Writes the registry: in Wine's scratch prefix alone
    /// (`just test-windows`), never a user's.
    #[test]
    #[cfg(windows)]
    fn on_windows_the_registry_names_a_type_first() {
        use crate::windows::classes;
        /// Takes the test's classes out, whatever the test did.
        struct Classes;
        impl Drop for Classes {
            fn drop(&mut self) {
                classes::remove(".skwirqz");
                classes::remove("skwir.test.qz");
                classes::remove(r"MIME\Database\Content Type\application/x-skwir-qz");
            }
        }
        if std::env::var_os("SKWIR_TEST_UNDER_WINE").is_none() {
            eprintln!("skipped: writes the registry; only in Wine's scratch prefix");
            return;
        }
        let _classes = Classes;
        classes::set(".skwirqz", "Content Type", "Application/X-Skwir-QZ");
        classes::set(".skwirqz", "PerceivedType", "image");
        classes::set(".skwirqz", "", "skwir.test.qz");
        classes::set("skwir.test.qz", "", "Skwir test picture");
        classes::set(
            r"MIME\Database\Content Type\application/x-skwir-qz",
            "Extension",
            ".skwirqz",
        );
        let qz = by_name(OsStr::new("Some Picture.SKWIRQZ")).expect("the registry's type");
        assert_eq!(qz.as_str(), "application/x-skwir-qz", "lowercase");
        assert!(!ambiguous(OsStr::new("a.skwirqz")));
        assert_eq!(kinds(&qz), [Kind::Image], "as the registry perceives it");
        assert_eq!(extensions(&qz), ["skwirqz"]);
        assert_eq!(unalias(&qz), qz);
        assert_eq!(by_name(OsStr::new("a.skwir-nothing")), None);
        // What Explorer calls them: the name of the class they open as.
        assert_eq!(qz.description().as_deref(), Some("Skwir test picture"));
    }

    /// Writes the registry, as Excel does for a format it only opens: in
    /// Wine's scratch prefix alone (`just test-windows`), and under a
    /// name no other test types, for they run at once.
    #[test]
    #[cfg(windows)]
    fn on_windows_the_bytes_settle_a_type_the_registry_contradicts() {
        use crate::windows::classes;
        struct Classes;
        impl Drop for Classes {
            fn drop(&mut self) {
                classes::remove(".csvs");
            }
        }
        if std::env::var_os("SKWIR_TEST_UNDER_WINE").is_none() {
            eprintln!("skipped: writes the registry; only in Wine's scratch prefix");
            return;
        }
        assert!(found_database().is_some(), "test-windows.sh puts one there");
        let _classes = Classes;
        classes::set(".csvs", "Content Type", "application/vnd.ms-excel");
        let name = OsStr::new("l'été.csvs");
        let excel = Some("application/vnd.ms-excel");
        // By name, as Explorer says; left to the bytes where they are read.
        assert_eq!(by_name(name).as_ref().map(Mime::as_str), excel);
        assert!(ambiguous(name));
        let dir = tempfile::tempdir().unwrap();
        let typed = |bytes: &[u8]| {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            identify(name, path.as_path()).map(|m| m.0)
        };
        assert_eq!(
            typed(b"name;price\ncafe;3,50\n").as_deref(),
            Some("text/csv-schema")
        );
        assert_eq!(
            typed(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1\0\0\0\0").as_deref(),
            excel
        );
    }

    #[test]
    fn directory_check() {
        assert!(is_directory(&Mime("inode/directory".into())));
        assert!(!is_directory(&Mime("text/plain".into())));
    }

    #[test]
    fn a_type_is_named_by_its_plain_globs() {
        assert_eq!(plain_extension("*.CR2").as_deref(), Some("cr2"));
        assert_eq!(plain_extension("*.tar.gz"), None, "not one extension");
        assert_eq!(plain_extension("*.[ch]"), None);
        assert_eq!(plain_extension("README"), None);
        #[cfg(target_os = "linux")]
        {
            let heif = extensions(&Mime("image/heif".into()));
            assert!(heif.iter().any(|e| e == "heic"), "{heif:?}");
            assert!(extensions(&Mime("image/x-unknown-to-anyone".into())).is_empty());
        }
    }

    /// Entries past a few are typed by their suffix, once each; a folder
    /// whatever its name, a package as the system types it (no type but
    /// on a Mac): what Play and a pin's queue ask of a whole folder, and a
    /// menu of a selection.
    #[test]
    fn many_entries_are_typed_as_one_selection() {
        let mut typed: Vec<Typed> = (0..200)
            .map(|n| Typed::Name(format!("song {n}.flac").into()))
            .collect();
        typed.push(Typed::Inode("inode/directory"));
        typed.push(Typed::Package("Mail.app".into()));
        let found = of_all(&typed);
        assert_eq!(found.len(), 202);
        let flac = by_name(OsStr::new("song.flac"));
        assert!(flac.is_some() || !cfg!(target_os = "linux"));
        assert!(found[..200].iter().all(|mime| *mime == flac));
        assert_eq!(
            found[200].as_ref().map(Mime::as_str),
            Some("inode/directory")
        );
        assert_eq!(
            found[201].is_some(),
            cfg!(target_os = "macos"),
            "a package's type is the system's"
        );
    }

    /// An application takes what is dropped on it; a document package or
    /// a file does not (ADR-158). Only a Mac has either.
    #[test]
    fn only_an_application_opens_what_is_dropped_on_it() {
        assert_eq!(
            is_application(OsStr::new("Text Edit ü.app")),
            cfg!(target_os = "macos")
        );
        assert!(!is_application(OsStr::new("Notes.rtfd")));
        assert!(!is_application(OsStr::new("notes.txt")));
    }
}
