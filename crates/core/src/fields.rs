//! Fields filled on demand (ADR-023): what a file says that is too costly
//! to read for every listing, read only when something asks. A picture's
//! position is the first: reading EXIF during hydration would slow every
//! folder for users who never search by place (ADR-020), but a search
//! with `near:` and Properties want it.
//!
//! A plugin registers a [`FieldProvider`] for the keys it answers; a
//! caller on a worker asks [`Fields::get`] for a key of a file, or
//! [`Fields::get_all`] for several, which a provider answers from one read
//! of the file. The answer, a value or nothing, is kept by the file's
//! identity (device, inode, size, modification time to the nanosecond) in
//! memory and in the deletable cache, bounded (`KEPT_BYTES`), so a file is
//! read once until it changes; one whose identity the caller knows (a
//! listing's) is not stat-ed. Nothing here runs on the UI thread or per
//! frame.
//!
//! A key may have several providers, each for the files it takes
//! ([`FieldProvider::accepts`]): a document's text (`keys::TEXT`) is
//! answered by the plugin that previews that kind of document, and a
//! fallback ([`FieldProvider::fallback`]) answers where none takes the
//! file. What was read of a file once (`preview::Held`) may be handed to
//! every provider asked of it ([`Fields::get_all_held`]), and an answer
//! learned elsewhere kept as if read ([`Fields::teach`]). A key with a
//! room of its own ([`Fields::set_room`]) is kept apart from the others,
//! so a document's text never pushes a picture's position out.
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::{Mutex, RwLock};

use crate::cache::CacheSlot;
use crate::cancel::CancelToken;
use crate::entry::Value;
use crate::preview::Held;
use crate::words::Words;

/// The most of a file's text kept as `keys::TEXT` (ADR-091): what a
/// preview reads of a document is bounded alike.
pub const TEXT_MAX: usize = 2 << 20;
/// The room a document's text takes on disk until the owner of the
/// harvest sets it ([`Fields::set_room`]).
const TEXT_ROOM: u64 = 128 << 20;
/// The room the tags of archives' pages take on disk (`keys::PART_TAGS`):
/// several thousand archives whose every page is tagged.
const PART_TAGS_ROOM: u64 = 32 << 20;
/// The parts of a document's text (pages, chapters, sheets) are parted by
/// it, and by nothing else: `text_of` leaves none within a part. In a text
/// file's own text ([`own_text`]) it is the file's.
pub const PART: char = '\u{c}';

/// A file's text as `keys::TEXT` holds it: `parts` joined by a form feed,
/// bounded at [`TEXT_MAX`] (cut at a character's boundary). A form feed
/// of a part's own is a space, or each part after it would be counted one
/// further (ADR-178): `PDFium` gives one for each "fi" of a font of TeX's
/// that says no Unicode. `None` when the parts hold no text at all: the
/// file says nothing.
pub fn text_of<S: AsRef<str>>(parts: impl IntoIterator<Item = S>) -> Option<Value> {
    let mut text = String::new();
    for (i, part) in parts.into_iter().enumerate() {
        if i > 0 {
            text.push(PART);
        }
        let part = part.as_ref();
        if part.contains(PART) {
            text.push_str(&part.replace(PART, " "));
        } else {
            text.push_str(part);
        }
        if text.len() >= TEXT_MAX {
            break;
        }
    }
    own_text(&text)
}

/// The text of a text file as `keys::TEXT` holds it: as it is written, its
/// own form feeds too, bounded and `None` as [`text_of`] says. It has no
/// parts.
pub fn own_text(text: &str) -> Option<Value> {
    let text = &text[..text.floor_char_boundary(TEXT_MAX)];
    (!text
        .trim_matches(|c: char| c == PART || c.is_whitespace())
        .is_empty())
    .then(|| Value::Text(text.into()))
}

/// What a reader answers, as its error, for a file it read and found not
/// of its kind (a `.pdb` that is a protein's structure, not a Palm book):
/// the key's fallback provider answers instead ([`FieldProvider::fallback`],
/// a text file's bytes), as if the reader had not taken the file. Never
/// kept as the reader's answer.
#[derive(Debug)]
pub struct NotMine;

impl std::fmt::Display for NotMine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not a file of this reader's kind")
    }
}

impl std::error::Error for NotMine {}

/// What [`Fields::get_read`] found of a file.
#[derive(Clone, Debug, PartialEq)]
pub enum Read {
    /// What its provider says of it, `None` for nothing.
    Answered(Option<Value>),
    /// The reader of its name read it and found it not of its kind.
    Declined,
    /// No answer: the file could not be read (a read that failed, one
    /// that could not be opened, a cancel), or nothing answers the key.
    /// Never "it says nothing": a search by content says it did not read
    /// it (R3I-1).
    Unanswered,
}

/// Answers remembered in memory; beyond, the cache on disk answers.
const REMEMBERED: usize = 100_000;
/// What the answers kept on disk may take.
const KEPT_BYTES: u64 = 16 << 20;
/// Earlier entries could encode failed reads as null. A new format key
/// prevents those legacy failures from remaining permanent negative answers.
const CACHE_FORMAT: u8 = 2;

/// What a part of a file is: of a document's text (`keys::TEXT`, parted
/// by a form feed), what its reader counts; of an archive, a page or a file
/// in it (`keys::PART_TAGS`). So what a search says of where it matched
/// (ADR-178, ADR-186, `keys::MATCHED`). Kept as its id ([`Part::id`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// A page of a document laid out in pages (a PDF's).
    Page,
    /// A slide of a presentation.
    Slide,
    /// A section of a document the reading mode shows in parts.
    Section,
    /// A chapter of a book.
    Chapter,
    /// A sheet of a workbook.
    Sheet,
    /// A file inside an archive: said by its name ([`Matched::name`]).
    File,
}

impl Part {
    /// What it is kept as.
    pub fn id(self) -> &'static str {
        match self {
            Part::Page => "page",
            Part::Slide => "slide",
            Part::Section => "section",
            Part::Chapter => "chapter",
            Part::Sheet => "sheet",
            Part::File => "file",
        }
    }

    /// The part kept as `id`.
    pub fn of_id(id: &str) -> Option<Self> {
        Some(match id {
            "page" => Part::Page,
            "slide" => Part::Slide,
            "section" => Part::Section,
            "chapter" => Part::Chapter,
            "sheet" => Part::Sheet,
            "file" => Part::File,
            _ => return None,
        })
    }

    /// Whether it is shown as a page, where a preview can open (a page, a
    /// slide).
    pub fn is_page(self) -> bool {
        matches!(self, Part::Page | Part::Slide)
    }
}

/// A page of an archive, or a file in it, that has tags (`keys::PART_TAGS`,
/// ADR-186).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaggedPart {
    /// Which it is of the archive's, from one, in reading order.
    pub part: u32,
    /// Its path in the archive.
    pub name: Arc<str>,
    pub tags: Vec<Arc<str>>,
}

impl TaggedPart {
    /// `parts` as `keys::PART_TAGS` holds them: every tag met written once,
    /// then each part by the numbers of its own, since an archive's pages
    /// mostly share their tags. `None` where no part has one: the file says
    /// nothing. A part named only where `named`: a comic's pages are
    /// counted, and their names would be most of what is kept.
    pub fn value(parts: &[TaggedPart], named: bool) -> Option<Value> {
        let mut numbers: HashMap<&str, u64> = HashMap::new();
        let mut tags: Vec<Value> = Vec::new();
        let mut kept: Vec<Value> = Vec::new();
        for part in parts.iter().filter(|part| !part.tags.is_empty()) {
            let name = if named { &*part.name } else { "" };
            let mut one = vec![
                Value::UInt(u64::from(part.part)),
                Value::Text(Arc::from(name)),
            ];
            for tag in &part.tags {
                let next = numbers.len() as u64;
                let number = *numbers.entry(tag).or_insert_with(|| {
                    tags.push(Value::Text(Arc::clone(tag)));
                    next
                });
                one.push(Value::UInt(number));
            }
            kept.push(Value::List(one));
        }
        (!kept.is_empty()).then(|| Value::List(vec![Value::List(tags), Value::List(kept)]))
    }

    /// The parts `value` (of `keys::PART_TAGS`) holds, in their order; none
    /// for a value of another shape.
    pub fn of(value: &Value) -> Vec<TaggedPart> {
        let Value::List(both) = value else {
            return Vec::new();
        };
        let [Value::List(tags), Value::List(parts)] = both.as_slice() else {
            return Vec::new();
        };
        let tag = |number: &Value| match tags.get(usize::try_from(number.as_u64()?).ok()?)? {
            Value::Text(tag) => Some(Arc::clone(tag)),
            _ => None,
        };
        parts
            .iter()
            .filter_map(|part| {
                let Value::List(part) = part else {
                    return None;
                };
                let [number, Value::Text(name), tags @ ..] = part.as_slice() else {
                    return None;
                };
                Some(TaggedPart {
                    part: u32::try_from(number.as_u64()?).ok()?,
                    name: Arc::clone(name),
                    tags: tags.iter().filter_map(tag).collect(),
                })
            })
            .collect()
    }
}

/// Where a search matched in a file (`keys::MATCHED`, ADR-178): the first
/// of its parts that holds a match (a `content:` term's in a document's
/// text, a tag's among the pages of an archive), counted from one, how many
/// parts hold one, and what a part is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matched {
    pub part: u32,
    pub parts: u32,
    pub kind: Part,
    /// The part's path in its archive, where it is a file in one
    /// ([`Part::File`]).
    pub name: Option<Arc<str>>,
}

impl Matched {
    /// Where `matches` (whether a part matches) first holds among the
    /// parts of `text`, parted by a form feed, and in how many: `None`
    /// for a text of one part, or where no part holds a match alone (one
    /// across two parts).
    pub fn in_text(text: &str, kind: Part, matches: impl Fn(&str) -> bool) -> Option<Self> {
        if !text.contains(PART) {
            return None;
        }
        let (mut first, mut parts) = (None, 0u32);
        for (at, part) in (1u32..).zip(text.split(PART)) {
            if matches(part) {
                first.get_or_insert(at);
                parts += 1;
            }
        }
        Some(Matched {
            part: first?,
            parts,
            kind,
            name: None,
        })
    }

    /// Where `holds` (whether a part with these tags is one looked for)
    /// first holds among the tagged parts `value` (of `keys::PART_TAGS`)
    /// has, each a `kind`, and in how many: `None` where none does.
    pub fn in_tagged(
        value: &Value,
        kind: Part,
        holds: impl Fn(&[Arc<str>]) -> bool,
    ) -> Option<Self> {
        let mut found: Option<Matched> = None;
        for one in TaggedPart::of(value) {
            if !holds(&one.tags) {
                continue;
            }
            match &mut found {
                Some(found) => found.parts += 1,
                None => {
                    found = Some(Matched {
                        part: one.part,
                        parts: 1,
                        kind,
                        name: Some(one.name).filter(|name| !name.is_empty()),
                    });
                }
            }
        }
        found
    }

    /// As an entry keeps it.
    pub fn value(&self) -> Value {
        let mut kept = vec![
            Value::UInt(u64::from(self.part)),
            Value::UInt(u64::from(self.parts)),
            Value::Text(self.kind.id().into()),
        ];
        kept.extend(self.name.clone().map(Value::Text));
        Value::List(kept)
    }

    /// What a row says of it: `Page 87`, `Slide 3 · 2 more`, or a file in
    /// an archive by its name, `sunset.jpg · 2 more`: one way for every
    /// owner that shows it (a column, a caption, a tooltip).
    pub fn words(&self) -> Words {
        use crate::words;
        let more = self.parts.saturating_sub(1);
        if let Some(name) = &self.name {
            // Written by whoever made the archive: said as a path is, its
            // bidirectional controls shown, never obeyed.
            let name = std::path::Path::new(name.rsplit('/').next().unwrap_or(name));
            return if more == 0 {
                words!(
                    fields_matched_in = "{ $name }",
                    name = name,
                    note = "Where a search for tags found them in an archive, beside the archive found: the one file in it that has them, by its name."
                )
            } else {
                words!(
                    fields_matched_in_more = "{ $name } · { $more } more",
                    name = name,
                    more = more,
                    note = "Where a search for tags found them in an archive, beside the archive found: the first file in it that has them, by its name, and how many other files in it have them too."
                )
            };
        }
        if more == 0 {
            words!(
                fields_matched_at = "{ $kind ->
                    [page] Page { $part }
                    [slide] Slide { $part }
                    [section] Section { $part }
                    [chapter] Chapter { $part }
                    [sheet] Sheet { $part }
                   *[other] Part { $part }
                }",
                kind = self.kind.id(),
                part = self.part,
                note = "Where a search for words found them in a document, beside the file found: its page (or slide, section, chapter, sheet, part)."
            )
        } else {
            words!(
                fields_matched_at_more = "{ $kind ->
                    [page] Page { $part } · { $more } more
                    [slide] Slide { $part } · { $more } more
                    [section] Section { $part } · { $more } more
                    [chapter] Chapter { $part } · { $more } more
                    [sheet] Sheet { $part } · { $more } more
                   *[other] Part { $part } · { $more } more
                }",
                kind = self.kind.id(),
                part = self.part,
                more = more,
                note = "Where a search for words found them in a document, beside the file found: the first page (or slide, section, chapter, sheet, part) where they are, and in how many others they are too."
            )
        }
    }

    /// What `metadata` keeps of it, if anything.
    pub fn of(metadata: &crate::entry::Metadata) -> Option<Self> {
        let Value::List(values) = metadata.value(crate::entry::keys::MATCHED)? else {
            return None;
        };
        let [part, parts, kind, name @ ..] = values.as_slice() else {
            return None;
        };
        Some(Matched {
            part: u32::try_from(part.as_u64()?).ok()?,
            parts: u32::try_from(parts.as_u64()?).ok()?,
            kind: Part::of_id(kind.as_str()?)?,
            name: match name {
                [Value::Text(name)] => Some(Arc::clone(name)),
                _ => None,
            },
        })
    }
}

/// Reads one or more fields of files, when asked.
pub trait FieldProvider: Send + Sync {
    fn id(&self) -> &'static str;
    /// Advanced when what it answers changes: answers kept from another
    /// version are read again.
    fn version(&self) -> u32 {
        1
    }
    /// The keys it answers: core keys (`entry::keys::POSITION`) or its
    /// own, namespaced (`geo.place`).
    fn keys(&self) -> &'static [&'static str];
    /// The words Properties labels `key` with, said where it shows them;
    /// `None` keeps it out of Properties (a position, which the picture's
    /// own facts show).
    fn label(&self, _key: &str) -> Option<Words> {
        None
    }
    /// What Properties shows of `value`, an answer for `key`: words made of
    /// the data the answer keeps (a place near a town, a packet's notes),
    /// said where they are shown, never kept said; `None` shows a text
    /// value as it is written.
    fn said(&self, _key: &str, _value: &Value) -> Option<Words> {
        None
    }
    /// Whom Properties credits for `key`'s answers, when their data asks
    /// for it (a licence's attribution). Asked on a worker.
    fn credit(&self, _key: &str) -> Option<String> {
        None
    }
    /// Cheap, from the name alone: whether a file of this name may have
    /// `key`. Asked before anything is read. A provider takes files by
    /// type (the name typed through the platform's type database), never
    /// by a list of extensions.
    fn accepts(&self, key: &str, name: &OsStr) -> bool;
    /// Whether it answers `key` only where no other provider takes the
    /// file: a text file's bytes, behind the readers of documents. Of the
    /// providers of a key that accept a name, one that is no fallback
    /// answers, whatever order they came in.
    fn fallback(&self, _key: &str) -> bool {
        false
    }
    /// What the parts of the text it reads for a file named `name` are
    /// (`keys::TEXT`, parted by a form feed), or the parts whose tags it
    /// reads (`keys::PART_TAGS`): what a search says of where it matched
    /// (ADR-178). `None` where they are no place a reader of the file
    /// counts (a message's head and its body): nothing is said.
    /// Cheap, from the name alone, read nowhere.
    fn parts(&self, _name: &OsStr) -> Option<Part> {
        None
    }
    /// Whether its answers of `key` are kept once read (in memory, and in
    /// the cache on disk): an answer read again as cheaply as from the
    /// cache (a text file's text, its own bytes) is not, so it never takes
    /// the room of one that is costly to read (a document's text).
    fn keeps(&self, _key: &str) -> bool {
        true
    }
    /// What the file at `path` says of `key`, read now, on a worker.
    /// `Ok(None)` when it says nothing. An error is retryable, never kept
    /// as evidence that the file has no value (a disabled helper may fail).
    fn read(&self, key: &str, path: &Path, cancel: &CancelToken) -> anyhow::Result<Option<Value>>;
    /// What the file says of each of `keys`, in their order: a provider
    /// whose keys come from one read of the file (a picture's position and
    /// its clock) reads it once. Each key apart, by default.
    fn read_keys(
        &self,
        keys: &[&str],
        path: &Path,
        cancel: &CancelToken,
    ) -> Vec<anyhow::Result<Option<Value>>> {
        keys.iter()
            .map(|key| self.read(key, path, cancel))
            .collect()
    }
    /// What the file says of each of `keys`, read from what was read of it
    /// once (`preview::Held`, ADR-101), so every provider asked of a file
    /// reads the same bytes: the harvest's one read (ADR-091). A provider
    /// whose reader takes a `FileSource` reads `held`; by default the file
    /// is read where it is now (renamed since it was held, ADR-162).
    fn read_held(
        &self,
        keys: &[&str],
        held: &Arc<Held>,
        cancel: &CancelToken,
    ) -> Vec<anyhow::Result<Option<Value>>> {
        self.read_keys(keys, &held.whereabouts().now(), cancel)
    }
    /// [`FieldProvider::read_held`], the text of `key` (one of `keys`)
    /// handed to `text` piece by piece as it is read, never held whole, the
    /// other keys answered from the same read: a text file's bytes, which
    /// the harvest reads to their end whatever their length (up to its
    /// largest file), where the text field keeps [`TEXT_MAX`] of them.
    /// Each piece holds whole characters. `key`'s answer then says only
    /// whether the file had any text: `Some` (what, the caller makes
    /// nothing of), every piece handed; `None`, it says nothing, and what
    /// was handed of it (blank) is let go of by the caller. `None` (the
    /// default) where it does not read `key` so for this file: then
    /// [`FieldProvider::read_held`] answers.
    fn stream_held(
        &self,
        _keys: &[&str],
        _key: &str,
        _held: &Arc<Held>,
        _text: &mut dyn FnMut(&str),
        _cancel: &CancelToken,
    ) -> Option<Vec<anyhow::Result<Option<Value>>>> {
        None
    }
}

/// A key whose text a caller takes piece by piece as it is read
/// ([`Fields::answer_all_streamed`]).
struct Stream<'a> {
    key: &'a str,
    text: &'a mut dyn FnMut(&str),
    /// Whether its provider handed it so.
    streamed: bool,
}

/// What [`Fields::answer`] does with the keys whose reader declined the
/// file ([`NotMine`]), each said by its place in the keys asked.
enum Declined<'a> {
    /// Asked of their fallback, as where no reader takes the file.
    Fallback,
    /// Asked of their fallback, and said in it: what the harvest reads
    /// again once that fallback answers otherwise.
    FallbackSaid(&'a mut Vec<usize>),
    /// Said in it, no fallback asked: the caller reads the file itself.
    Caller(&'a mut Vec<usize>),
}

/// How [`Fields::answer`] reads a file, and whether its answers are
/// remembered in memory beside the disk.
enum Reading<'a, 's> {
    /// By its path, as the window asks: remembered.
    Asked,
    /// By its path, once for every file below a root (a cleaner's,
    /// [`Fields::answer_all_in_bulk`]): kept on disk alone.
    InBulk,
    /// Not at all: what is remembered or kept, alone ([`Fields::kept`]).
    Kept,
    /// From what was read of it once (the harvest's), the text of a key
    /// handed piece by piece where a stream is given: kept on disk alone.
    Held(&'a Arc<Held>, Option<&'a mut Stream<'s>>),
}

/// What `provider` says of `read` (keys it answers, in order): from `held`
/// where the file was held, `stream`'s key handed piece by piece where the
/// provider reads it so ([`FieldProvider::stream_held`]); else from `path`.
fn read_by(
    provider: &dyn FieldProvider,
    read: &[&str],
    path: &Path,
    held: Option<&Arc<Held>>,
    stream: Option<&mut Stream<'_>>,
    cancel: &CancelToken,
) -> Vec<anyhow::Result<Option<Value>>> {
    let Some(held) = held else {
        return provider.read_keys(read, path, cancel);
    };
    if let Some(stream) = stream
        && read.contains(&stream.key)
        && let Some(values) = provider.stream_held(read, stream.key, held, stream.text, cancel)
    {
        stream.streamed = true;
        return values;
    }
    provider.read_held(read, held, cancel)
}

/// A file's identity: its answers hold while it is the same. Its file, its
/// size, and when it was modified, in nanoseconds since 1970. Kept on disk
/// by what its file is kept as (`FileId::kept_as`): a file whose number a
/// mount made up, by its path.
pub type Identity = (crate::entry::FileId, u64, u64);

/// The identity of a listing's entry, as `Fields::get_all` takes it (its
/// file stat-ed already, no link): a file with its size and modification
/// time known. None for anything else, which is stat-ed when read.
pub fn identity_of_entry(e: &crate::entry::Entry) -> Option<Identity> {
    use crate::entry::{EntryKind, keys};
    if e.kind != EntryKind::File {
        return None;
    }
    let size = e.metadata.value(keys::SIZE).and_then(Value::as_u64)?;
    let modified = e.metadata.value(keys::MODIFIED).and_then(Value::as_time)?;
    let nanos = modified
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
    Some((e.file(), size, nanos))
}

/// Registry generation, provider id and cache version, captured before a read.
type ProviderStamp = (u64, &'static str, u32);
type MemoryKey = (ProviderStamp, Arc<str>, Identity);

#[derive(Default)]
pub struct Fields {
    providers: RwLock<Vec<(Arc<str>, Arc<dyn FieldProvider>)>>,
    /// `None` keeps answers in memory only (tests, tools).
    cache: Option<CacheSlot>,
    /// The registry generation belongs to the answer too. An old read
    /// must never fill the cache of a replacement provider for this key.
    remembered: Mutex<HashMap<MemoryKey, Option<Value>>>,
    revision: AtomicU64,
    /// Told when the providers of a key come or go ([`Fields::follow`]).
    followers: RwLock<Vec<Follower>>,
    /// The keys kept apart, each with the room it may take on disk
    /// ([`Fields::set_room`]).
    rooms: RwLock<HashMap<Arc<str>, u64>>,
}

/// What follows the providers of one key ([`Fields::follow`]).
struct Follower {
    owner: Arc<str>,
    key: Arc<str>,
    told: Arc<dyn Fn() + Send + Sync>,
}

impl Fields {
    pub fn new(cache: CacheSlot) -> Self {
        let fields = Fields {
            cache: Some(cache),
            ..Fields::default()
        };
        fields.set_room(crate::entry::keys::TEXT, TEXT_ROOM);
        fields.set_room(crate::entry::keys::PART_TAGS, PART_TAGS_ROOM);
        fields
    }

    /// Keep the answers of `key` apart from the others on disk, in at
    /// most `bytes`: a document's text, which the owner of the harvest
    /// bounds by its setting. What was kept beyond is let go of, oldest
    /// first, the next time an eighth of it was written.
    pub fn set_room(&self, key: &str, bytes: u64) {
        self.rooms.write().insert(key.into(), bytes);
    }

    /// Where the answers of `key` are kept on disk, and the room they may
    /// take there.
    fn slot(&self, key: &str) -> Option<(CacheSlot, u64)> {
        let cache = self.cache.as_ref()?;
        Some(match self.rooms.read().get(key) {
            Some(&room) => (cache.within(&format!("room-{key}")), room),
            None => (cache.clone(), KEPT_BYTES),
        })
    }

    pub fn register(&self, owner: &str, provider: Arc<dyn FieldProvider>) {
        let keys = provider.keys();
        {
            let mut providers = self.providers.write();
            providers.push((owner.into(), provider));
            self.changed();
        }
        self.tell(keys);
    }

    pub fn unregister_owner(&self, owner: &str) {
        self.followers.write().retain(|f| &*f.owner != owner);
        let gone: Vec<&'static str> = {
            let mut providers = self.providers.write();
            let gone: Vec<&'static str> = providers
                .iter()
                .filter(|(o, _)| &**o == owner)
                .flat_map(|(_, p)| p.keys().iter().copied())
                .collect();
            let before = providers.len();
            providers.retain(|(o, _)| &**o != owner);
            if providers.len() != before {
                self.changed();
            }
            gone
        };
        self.tell(&gone);
    }

    /// Call `told` whenever a provider of `key` comes or goes (a plugin
    /// turned on or off): what asked for `key` may be answered otherwise
    /// now, as what a place shows of a folder that the folder-icons plugin
    /// answered. Not for another key's: plugins register providers of
    /// their own keys as the program starts, which tell nothing of `key`.
    /// Called on the thread that turned the plugin, no lock of these held:
    /// start work there, never wait for it. Withdrawn with its owner.
    pub fn follow(&self, owner: &str, key: &str, told: impl Fn() + Send + Sync + 'static) {
        self.followers.write().push(Follower {
            owner: owner.into(),
            key: key.into(),
            told: Arc::new(told),
        });
    }

    /// Tell those following any of `keys`, whose providers came or went.
    fn tell(&self, keys: &[&str]) {
        if keys.is_empty() {
            return;
        }
        let keys: std::collections::HashSet<&str> = keys.iter().copied().collect();
        let followers: Vec<_> = self
            .followers
            .read()
            .iter()
            .filter(|f| keys.contains(&*f.key))
            .map(|f| Arc::clone(&f.told))
            .collect();
        for told in followers {
            told();
        }
    }

    /// Advanced when providers come or go: what was asked may be answered
    /// otherwise now.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    fn changed(&self) {
        // The caller holds providers for writing. Keep the memory lock
        // through the revision change, paired with remember's check.
        let mut remembered = self.remembered.lock();
        self.revision.fetch_add(1, Ordering::AcqRel);
        remembered.clear();
    }

    /// The ids of the providers, for a plugin's toggle to be checked.
    pub fn ids(&self) -> Vec<&'static str> {
        self.providers.read().iter().map(|(_, p)| p.id()).collect()
    }

    /// The ids and versions of the providers that answer any of `keys`:
    /// what a harvest's record, and its scope, say it read its files with.
    pub fn versions_of(&self, keys: &[&str]) -> Vec<(&'static str, u32)> {
        self.providers
            .read()
            .iter()
            .filter(|(_, p)| p.keys().iter().any(|key| keys.contains(key)))
            .map(|(_, p)| (p.id(), p.version()))
            .collect()
    }

    /// Whether some provider answers `key`.
    pub fn knows(&self, key: &str) -> bool {
        self.providers
            .read()
            .iter()
            .any(|(_, p)| p.keys().contains(&key))
    }

    /// The keys shown in Properties for a file named `name`, with their
    /// labels, in the order they were registered.
    pub fn shown_for(&self, name: &OsStr) -> Vec<(&'static str, Words)> {
        let mut shown: Vec<(&'static str, Words)> = Vec::new();
        for (_, provider) in self.providers.read().iter() {
            for key in provider.keys() {
                if !shown.iter().any(|(k, _)| k == key)
                    && provider.accepts(key, name)
                    && let Some(label) = provider.label(key)
                {
                    shown.push((*key, label));
                }
            }
        }
        shown
    }

    /// What Properties shows of `value`, the answer for `key` of a file
    /// named `name`: said by its provider ([`FieldProvider::said`]), else
    /// a text as written; `None` for a value it does not show.
    pub fn said(&self, key: &str, name: &OsStr, value: &Value) -> Option<Words> {
        let said = self
            .provider(key, name)
            .and_then(|(_, provider)| provider.said(key, value));
        said.or_else(|| {
            value
                .as_str()
                .map(|text| Words::as_written(text.to_owned()))
        })
    }

    /// Whom Properties credits for `key`, for a file named `name`. On a worker.
    pub fn credit(&self, key: &str, name: &OsStr) -> Option<String> {
        self.provider(key, name)?.1.credit(key)
    }

    /// The keys some provider may answer for a file named `name`, in the
    /// order they were registered.
    pub fn keys_for(&self, name: &OsStr) -> Vec<&'static str> {
        let mut keys = Vec::new();
        for (_, provider) in self.providers.read().iter() {
            for key in provider.keys() {
                if !keys.contains(key) && provider.accepts(key, name) {
                    keys.push(*key);
                }
            }
        }
        keys
    }

    fn provider(&self, key: &str, name: &OsStr) -> Option<(u64, Arc<dyn FieldProvider>)> {
        // Snapshot the provider and its generation under the same lock.
        let providers = self.providers.read();
        let mut fallback = None;
        for (_, p) in providers.iter() {
            if p.keys().contains(&key) && p.accepts(key, name) {
                if !p.fallback(key) {
                    return Some((self.revision(), Arc::clone(p)));
                }
                fallback.get_or_insert_with(|| Arc::clone(p));
            }
        }
        fallback.map(|p| (self.revision(), p))
    }

    /// Whether a provider that is no fallback answers `key` for a file
    /// named `name`: a document whose text its reader gives, where a scan
    /// would otherwise read its bytes.
    pub fn read_by_reader(&self, key: &str, name: &OsStr) -> bool {
        self.provider(key, name)
            .is_some_and(|(_, provider)| !provider.fallback(key))
    }

    /// What the parts of `key`'s text are for a file named `name`, as the
    /// provider that would read it says ([`FieldProvider::parts`]).
    pub fn parts(&self, key: &str, name: &OsStr) -> Option<Part> {
        self.provider(key, name)
            .and_then(|(_, provider)| provider.parts(name))
    }

    /// The provider that answers `key` for a file named `name`, as a read
    /// would choose it: what the harvest asks of a file read by a provider
    /// whose version moved since.
    pub(crate) fn answerer(&self, key: &str, name: &OsStr) -> Option<Arc<dyn FieldProvider>> {
        self.provider(key, name).map(|(_, provider)| provider)
    }

    /// The fallback that answers `key` for a file named `name` whose reader
    /// declined it ([`NotMine`]), as a read would choose it: what the
    /// harvest asks of a file a fallback answered so.
    pub(crate) fn fallback_answerer(
        &self,
        key: &str,
        name: &OsStr,
    ) -> Option<Arc<dyn FieldProvider>> {
        self.fallback_for(key, name).map(|(_, provider)| provider)
    }

    /// [`Fields::fallback_answerer`], with the registry's generation
    /// snapshot under the same lock.
    fn fallback_for(&self, key: &str, name: &OsStr) -> Option<(u64, Arc<dyn FieldProvider>)> {
        let providers = self.providers.read();
        providers
            .iter()
            .find(|(_, p)| p.keys().contains(&key) && p.fallback(key) && p.accepts(key, name))
            .map(|(_, p)| (self.revision(), Arc::clone(p)))
    }

    /// The value of `key` for the file at `path`: remembered, kept in the
    /// cache, or read now. On a worker, in `path`'s lane
    /// (`fs::reach::Reads`, ADR-077): it may stat and read the file, which
    /// waits for good on a server that stopped answering.
    /// `None` when no provider answers it, the file says nothing, or it
    /// cannot be read.
    pub fn get(&self, key: &str, path: &Path, cancel: &CancelToken) -> Option<Value> {
        self.get_all(&[key], path, None, cancel).pop().flatten()
    }

    /// The answer of `key` for the file at `path` where it is had without
    /// reading the file ([`Fields::answer_all`]'s: remembered, kept, or
    /// known to be none); `None` where the file is to be read. On a worker,
    /// in `path`'s lane: it stats the file.
    pub fn kept(&self, key: &str, path: &Path, cancel: &CancelToken) -> Option<Option<Value>> {
        self.answer(
            &[key],
            path,
            None,
            Reading::Kept,
            Declined::Fallback,
            cancel,
        )
        .pop()
        .flatten()
    }

    /// [`Fields::get`] for a caller that reads the file itself where the
    /// reader of its name declines it ([`NotMine`]): [`Read::Declined`]
    /// then, never the fallback's answer, so a search greps a protein's
    /// `.pdb` as it greps any file whatever plugins are on, and as far.
    pub fn get_read(&self, key: &str, path: &Path, cancel: &CancelToken) -> Read {
        let mut declined = Vec::new();
        let answer = self
            .answer(
                &[key],
                path,
                None,
                Reading::Asked,
                Declined::Caller(&mut declined),
                cancel,
            )
            .pop()
            .flatten();
        if !declined.is_empty() {
            return Read::Declined;
        }
        match answer {
            Some(value) => Read::Answered(value),
            None => Read::Unanswered,
        }
    }

    /// The values of `keys` for the file at `path`, in their order, as
    /// [`Fields::get`] says each, on a worker in `path`'s lane: those one
    /// provider answers are read together ([`FieldProvider::read_keys`]),
    /// on the caller's thread. With `known`, the caller
    /// says the file's identity, and that `path` is a file and no link (a
    /// listing's entry, stat-ed already): the file is not stat-ed again.
    pub fn get_all(
        &self,
        keys: &[&str],
        path: &Path,
        known: Option<Identity>,
        cancel: &CancelToken,
    ) -> Vec<Option<Value>> {
        self.answer_all(keys, path, known, cancel)
            .into_iter()
            .map(Option::flatten)
            .collect()
    }

    /// [`Fields::get_all`], telling an answer from none: `Some` where it
    /// was answered, with what the file says (`None` where it says
    /// nothing, as of a file no provider of the key takes, or one that is
    /// not read, a pipe or a link that leads nowhere); `None` where no
    /// answer was given: no provider answers the key at all, the file
    /// could not be stat-ed or read, or the read was cancelled. What keeps
    /// answers (a listing, ADR-131) keeps the first, and asks again for
    /// the second once the providers change.
    pub fn answer_all(
        &self,
        keys: &[&str],
        path: &Path,
        known: Option<Identity>,
        cancel: &CancelToken,
    ) -> Vec<Option<Option<Value>>> {
        self.answer(
            keys,
            path,
            known,
            Reading::Asked,
            Declined::Fallback,
            cancel,
        )
    }

    /// [`Fields::answer_all`] for a read in bulk, of every file below a
    /// root once (a cleaner's hashes, a picture's looks): what it answers
    /// is kept on disk, never remembered in memory, as what a harvest
    /// reads ([`Fields::answer_all_held`]), where it would stay after the
    /// sweep and push out what the window asks again (up to `REMEMBERED`
    /// answers, then all cleared). An answer remembered already is given
    /// as it is; the window asking a file later reads its answer from the
    /// disk and remembers it then. Where nothing is kept on disk (tests,
    /// tools), memory is all.
    pub fn answer_all_in_bulk(
        &self,
        keys: &[&str],
        path: &Path,
        known: Option<Identity>,
        cancel: &CancelToken,
    ) -> Vec<Option<Option<Value>>> {
        self.answer(
            keys,
            path,
            known,
            Reading::InBulk,
            Declined::Fallback,
            cancel,
        )
    }

    /// [`Fields::get_all`] for a file read once into `held`, whose
    /// identity the caller knows (`identity`, a listing's or a stat's of
    /// the same file): every provider that must read reads `held`
    /// ([`FieldProvider::read_held`]), so the file is read once for all
    /// the keys asked (the harvest, ADR-091).
    pub fn get_all_held(
        &self,
        keys: &[&str],
        held: &Arc<Held>,
        identity: Identity,
        cancel: &CancelToken,
    ) -> Vec<Option<Value>> {
        self.answer_all_held(keys, held, identity, cancel)
            .into_iter()
            .map(Option::flatten)
            .collect()
    }

    /// [`Fields::get_all_held`], telling an answer from none as
    /// [`Fields::answer_all`] does: the harvest counts a file whose read
    /// failed as unread, to be read again, never as one with no text.
    pub fn answer_all_held(
        &self,
        keys: &[&str],
        held: &Arc<Held>,
        identity: Identity,
        cancel: &CancelToken,
    ) -> Vec<Option<Option<Value>>> {
        self.answer(
            keys,
            &held.whereabouts().now(),
            Some(identity),
            Reading::Held(held, None),
            Declined::Fallback,
            cancel,
        )
    }

    /// [`Fields::answer_all_held`], the text of `key` (one of `keys`)
    /// handed to `text` piece by piece where its provider reads it so
    /// ([`FieldProvider::stream_held`]: a text file's bytes, to their end),
    /// never held whole: then `true` beside the answers, and `key`'s answer
    /// says only whether the file had any text (`Some(Some(_))`, every piece
    /// handed; `Some(None)`, none, what was handed let go of), never kept.
    /// `false` where it was answered whole, as by
    /// [`Fields::answer_all_held`]: nothing handed to `text`.
    // An answer told from none, as `answer_all` says them.
    #[allow(clippy::option_option)]
    pub fn answer_all_streamed(
        &self,
        keys: &[&str],
        held: &Arc<Held>,
        identity: Identity,
        key: &str,
        text: &mut dyn FnMut(&str),
        cancel: &CancelToken,
    ) -> (Vec<Option<Option<Value>>>, bool) {
        let mut stream = Stream {
            key,
            text,
            streamed: false,
        };
        let answers = self.answer(
            keys,
            &held.whereabouts().now(),
            Some(identity),
            Reading::Held(held, Some(&mut stream)),
            Declined::Fallback,
            cancel,
        );
        (answers, stream.streamed)
    }

    /// The harvest's read of a file held: [`Fields::answer_all_held`], or
    /// [`Fields::answer_all_streamed`] where `stream` names the key whose
    /// text is handed piece by piece, saying in `fell_back` the keys (their
    /// places in `keys`) whose reader declined the file, answered by their
    /// fallback (or by none): what its record reads again once that
    /// fallback answers otherwise ([`Fields::fallback_answerer`]).
    #[allow(clippy::option_option)]
    pub(crate) fn answer_held_noting_fallbacks(
        &self,
        keys: &[&str],
        held: &Arc<Held>,
        identity: Identity,
        stream: Option<(&str, &mut dyn FnMut(&str))>,
        fell_back: &mut Vec<usize>,
        cancel: &CancelToken,
    ) -> (Vec<Option<Option<Value>>>, bool) {
        let mut stream = stream.map(|(key, text)| Stream {
            key,
            text,
            streamed: false,
        });
        let answers = self.answer(
            keys,
            &held.whereabouts().now(),
            Some(identity),
            Reading::Held(held, stream.as_mut()),
            Declined::FallbackSaid(fell_back),
            cancel,
        );
        (answers, stream.is_some_and(|s| s.streamed))
    }

    /// Keep `value` as the answer for `key` of the file at `path` (what is
    /// read: a link's target), whose identity is `identity`: learned
    /// elsewhere (a preview's text, a checksum Properties computed), kept
    /// as the answer of the provider that answers `key` for that name, at
    /// its version, as if it had read it. Nothing is kept where no
    /// provider answers `key` for it. On a worker.
    pub fn teach(&self, key: &str, path: &Path, identity: Identity, value: Option<Value>) {
        let Some(name) = path.file_name() else {
            return;
        };
        let Some((generation, provider)) = self.provider(key, name) else {
            return;
        };
        let stamp = (generation, provider.id(), provider.version());
        self.keep(stamp, key, identity, path, value, true);
    }

    /// Keep an answer read or taught on disk, and in memory where it
    /// `remembers` (not what a harvest read), unless its provider was
    /// replaced meanwhile.
    fn keep(
        &self,
        stamp: ProviderStamp,
        key: &str,
        identity: Identity,
        content: &Path,
        value: Option<Value>,
        remembers: bool,
    ) {
        // Read again as cheaply as kept: nothing kept.
        if !self.keeps(stamp.1, key) {
            return;
        }
        // A removed provider's completion is only for its original
        // caller. Never start persisting it after its withdrawal.
        if stamp.0 == self.revision()
            && let Some((slot, room)) = self.slot(key)
            && let Ok(bytes) = serde_json::to_vec(&value)
        {
            match slot.of(content).put(
                &disk_key(key, (stamp.1, stamp.2), identity, content),
                &bytes,
            ) {
                Ok(()) => slot.trim_soon(bytes.len() as u64, room),
                Err(error) => tracing::debug!(%error, "field not kept"),
            }
        }
        if remembers {
            self.remember((stamp, key.into(), identity), value);
        }
    }

    // An answer told from none, as `answer_all` says them (public, where
    // the lint keeps to what would break callers).
    #[allow(clippy::option_option)]
    // `declining`: what is done with the keys whose reader declined the
    // file ([`Declined`]).
    // `reading`: by its path, as asked or in bulk, or what was read of the
    // file, with the key whose text the caller takes piece by piece
    // (`answer_all_streamed`).
    fn answer(
        &self,
        keys: &[&str],
        path: &Path,
        known: Option<Identity>,
        reading: Reading<'_, '_>,
        declining: Declined<'_>,
        cancel: &CancelToken,
    ) -> Vec<Option<Option<Value>>> {
        let kept_alone = matches!(reading, Reading::Kept);
        let (held, mut stream, bulk) = match reading {
            Reading::Asked | Reading::Kept => (None, None, false),
            Reading::InBulk => (None, None, true),
            Reading::Held(held, stream) => (Some(held), stream, true),
        };
        // A file read in bulk (for an index, the harvest's held reads; for
        // a cleaner) is read for every file below a root, once: what it
        // answers is kept on disk, never remembered in memory, where it
        // would stay after the run (some 450 bytes a file, up to
        // `REMEMBERED` answers) and push out what the window asks again.
        // Where nothing is kept on disk (tests, tools), memory is all.
        let remembers = !bulk || self.cache.is_none();
        let mut answers = vec![None; keys.len()];
        // A link is asked as what it leads to, which is what is read.
        let (content, identity) = if let Some(identity) = known {
            (std::borrow::Cow::Borrowed(path), identity)
        } else {
            let Some(content) = crate::fs::content_path(path) else {
                // Nothing to read there: it says nothing.
                return vec![Some(None); keys.len()];
            };
            let Some(identity) = identity_of(path) else {
                return answers;
            };
            (content, identity)
        };
        let Some(name) = content.file_name() else {
            return vec![Some(None); keys.len()];
        };
        // Each key remembered, kept, or to read, with the others its
        // provider answers.
        let mut asked: Vec<(ProviderStamp, Arc<dyn FieldProvider>, Vec<usize>)> = Vec::new();
        for (i, key) in keys.iter().enumerate() {
            let Some((generation, provider)) = self.provider(key, name) else {
                // A provider of the key takes no file of that name: it
                // has none. No provider of it at all: no answer.
                if self.knows(key) {
                    answers[i] = Some(None);
                }
                continue;
            };
            let stamp = (generation, provider.id(), provider.version());
            let memory_key = (stamp, (*key).into(), identity);
            if let Some(value) = self.remembered.lock().get(&memory_key) {
                answers[i] = Some(value.clone());
                continue;
            }
            let kept = self
                .slot(key)
                .and_then(|(slot, _)| {
                    slot.of(&content)
                        .get(&disk_key(key, (stamp.1, stamp.2), identity, &content))
                })
                .and_then(|bytes| serde_json::from_slice::<Option<Value>>(&bytes).ok());
            if let Some(value) = kept {
                if remembers {
                    self.remember(memory_key, value.clone());
                }
                answers[i] = Some(value);
                continue;
            }
            match asked
                .iter_mut()
                .find(|(g, p, _)| *g == stamp && Arc::ptr_eq(p, &provider))
            {
                Some((_, _, at)) => at.push(i),
                None => asked.push((stamp, provider, vec![i])),
            }
        }
        if kept_alone {
            return answers;
        }
        // Keys whose reader found the file not of its kind (`NotMine`).
        let mut declined = Vec::new();
        for (stamp, provider, at) in asked {
            let read: Vec<&str> = at.iter().map(|&i| keys[i]).collect();
            let values = read_by(&*provider, &read, path, held, stream.as_deref_mut(), cancel);
            // A read cut short by a cancel says nothing of the file.
            if cancel.is_cancelled() {
                return answers;
            }
            for (&i, value) in at.iter().zip(values) {
                let key = keys[i];
                let value = match value {
                    Ok(value) => value,
                    Err(error) if error.is::<NotMine>() => {
                        declined.push(i);
                        continue;
                    }
                    Err(error) => {
                        tracing::debug!(%error, key, "field not read");
                        continue;
                    }
                };
                // A text handed piece by piece: its answer is no text.
                if !stream.as_ref().is_some_and(|s| s.streamed && s.key == key) {
                    self.keep(stamp, key, identity, &content, value.clone(), remembers);
                }
                answers[i] = Some(value);
            }
        }
        match declining {
            Declined::Caller(said) => {
                said.extend(declined);
                return answers;
            }
            Declined::FallbackSaid(said) => said.extend(declined.iter().copied()),
            Declined::Fallback => {}
        }
        // Each answered by its fallback, as where no reader takes the file;
        // where there is none, the file says nothing of it.
        for i in declined {
            let key = keys[i];
            let fallback = self.fallback_for(key, name);
            let Some((generation, provider)) = fallback else {
                answers[i] = Some(None);
                continue;
            };
            let stamp = (generation, provider.id(), provider.version());
            let value = read_by(
                &*provider,
                &[key],
                path,
                held,
                stream.as_deref_mut(),
                cancel,
            )
            .pop()
            .unwrap_or(Ok(None));
            if cancel.is_cancelled() {
                return answers;
            }
            match value {
                Ok(value) => {
                    if !stream.as_ref().is_some_and(|s| s.streamed && s.key == key) {
                        self.keep(stamp, key, identity, &content, value.clone(), remembers);
                    }
                    answers[i] = Some(value);
                }
                Err(error) => tracing::debug!(%error, key, "field not read"),
            }
        }
        answers
    }

    /// Whether the provider `id` keeps its answers of `key`
    /// ([`FieldProvider::keeps`]).
    fn keeps(&self, id: &str, key: &str) -> bool {
        self.providers
            .read()
            .iter()
            .find(|(_, p)| p.id() == id)
            .is_none_or(|(_, p)| p.keeps(key))
    }

    /// Remember an answer in memory, where the disk does not keep it apart:
    /// a key with a room of its own (a document's text, up to
    /// [`TEXT_MAX`] each) is answered from the cache on disk alone, so what
    /// a harvest or a search read never stays in the program's memory.
    fn remember(&self, key: MemoryKey, value: Option<Value>) {
        if self.cache.is_some() && self.rooms.read().contains_key(&key.1) {
            return;
        }
        let mut remembered = self.remembered.lock();
        if key.0.0 != self.revision() {
            return;
        }
        if remembered.len() >= REMEMBERED {
            remembered.clear();
        }
        remembered.insert(key, value);
    }
}

/// The identity of the file at `path`, through a link: `None` for what is
/// no file, or cannot be stat-ed. A stat, on a worker: what teaches an
/// answer it read ([`Fields::teach`]) asks it of the file it read.
pub fn identity_of(path: &Path) -> Option<Identity> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
    let id = crate::fs::stat::identity(path, &meta)?;
    Some((id, meta.len(), modified))
}

/// Where the answer of `provider` for `key` of the file at `path` is kept
/// on disk.
fn disk_key(key: &str, provider: (&str, u32), identity: Identity, path: &Path) -> Vec<u8> {
    let (file, len, modified) = identity;
    [
        format!("{CACHE_FORMAT}:{key}:{}:{}:", provider.0, provider.1).as_bytes(),
        &file.kept_as(path),
        format!(":{len}:{modified}").as_bytes(),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct Answer {
        id: &'static str,
        version: u32,
        value: u64,
        reads: Arc<AtomicUsize>,
        name: Option<&'static str>,
        fail: bool,
        wait: Option<(
            crossbeam_channel::Sender<()>,
            crossbeam_channel::Receiver<()>,
        )>,
    }

    impl FieldProvider for Answer {
        fn id(&self) -> &'static str {
            self.id
        }
        fn version(&self) -> u32 {
            self.version
        }
        fn keys(&self) -> &'static [&'static str] {
            &["test.answer"]
        }
        fn accepts(&self, _: &str, name: &OsStr) -> bool {
            self.name.is_none_or(|accepted| name == accepted)
        }
        fn read(&self, _: &str, _: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            if let Some((started, resume)) = &self.wait {
                started.send(()).unwrap();
                let _ = resume.recv_timeout(std::time::Duration::from_secs(10));
            }
            anyhow::ensure!(!self.fail, "the provider stopped");
            Ok(Some(Value::UInt(self.value)))
        }
    }

    #[test]
    fn a_replaced_providers_late_read_cannot_fill_the_current_memory_cache() {
        for (id, version, disk) in [
            ("replacement", 1, true),
            ("original", 2, true),
            ("original", 1, false),
        ] {
            for warm in [false, true] {
                let tmp = tempfile::tempdir().unwrap();
                let note = tmp.path().join("it's an answer.txt");
                std::fs::write(&note, "fixture").unwrap();
                let fields = if disk {
                    Fields::new(
                        crate::cache::Cache::new(tmp.path().join("cache")).namespace("fields"),
                    )
                } else {
                    Fields::default()
                };
                let (started, entered) = crossbeam_channel::bounded(1);
                let (resume, waiting) = crossbeam_channel::bounded(0);
                fields.register(
                    "old",
                    Arc::new(Answer {
                        id: "original",
                        version: 1,
                        value: 1,
                        reads: Arc::default(),
                        name: None,
                        fail: false,
                        wait: Some((started, waiting)),
                    }),
                );
                std::thread::scope(|scope| {
                    let reading =
                        scope.spawn(|| fields.get("test.answer", &note, &CancelToken::new()));
                    // Drop resume on any assertion failure, so the old reader
                    // cannot keep the scoped thread waiting indefinitely.
                    let release = resume;
                    entered
                        .recv_timeout(std::time::Duration::from_secs(10))
                        .unwrap();
                    fields.unregister_owner("old");
                    let reads = Arc::new(AtomicUsize::new(0));
                    fields.register(
                        "new",
                        Arc::new(Answer {
                            id,
                            version,
                            value: 2,
                            reads: reads.clone(),
                            name: None,
                            fail: false,
                            wait: None,
                        }),
                    );
                    if warm {
                        assert_eq!(
                            fields.get("test.answer", &note, &CancelToken::new()),
                            Some(Value::UInt(2))
                        );
                    }
                    release.send(()).unwrap();
                    assert_eq!(reading.join().unwrap(), Some(Value::UInt(1)));
                    for _ in 0..2 {
                        assert_eq!(
                            fields.get("test.answer", &note, &CancelToken::new()),
                            Some(Value::UInt(2))
                        );
                    }
                    assert_eq!(
                        reads.load(Ordering::SeqCst),
                        1,
                        "only the replacement's answer is remembered"
                    );
                });
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn memory_is_scoped_to_the_provider_selected_for_each_name() {
        let tmp = tempfile::tempdir().unwrap();
        let first = tmp.path().join("first.txt");
        let second = tmp.path().join("second.txt");
        std::fs::write(&first, "fixture").unwrap();
        std::fs::hard_link(&first, &second).unwrap();
        let fields = Fields::default();
        for (id, name, value) in [("first", "first.txt", 1), ("second", "second.txt", 2)] {
            fields.register(
                "test",
                Arc::new(Answer {
                    id,
                    version: 1,
                    value,
                    reads: Arc::default(),
                    name: Some(name),
                    fail: false,
                    wait: None,
                }),
            );
        }
        let cancel = CancelToken::new();
        // The file identity and field are the same, but a different
        // provider accepts each name. Their answers cannot share memory.
        assert_eq!(
            fields.get("test.answer", &first, &cancel),
            Some(Value::UInt(1))
        );
        assert_eq!(
            fields.get("test.answer", &second, &cancel),
            Some(Value::UInt(2))
        );
        assert_eq!(
            fields.get("test.answer", &first, &cancel),
            Some(Value::UInt(1))
        );
    }

    #[test]
    fn a_failed_read_never_becomes_persistent_absence_even_after_disable() {
        for withdrawn in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let cache = crate::cache::Cache::new(tmp.path().join("cache"));
            let fields = Fields::new(cache.namespace("fields"));
            let note = tmp.path().join("note.txt");
            std::fs::write(&note, "fixture").unwrap();
            let reads = Arc::new(AtomicUsize::new(0));
            let (started, entered) = crossbeam_channel::bounded(1);
            let (resume, waiting) = crossbeam_channel::bounded(0);
            fields.register(
                "test",
                Arc::new(Answer {
                    id: "same",
                    version: 1,
                    value: 1,
                    reads: reads.clone(),
                    name: None,
                    fail: true,
                    wait: Some((started, waiting)),
                }),
            );
            std::thread::scope(|scope| {
                let reading = scope.spawn(|| fields.get("test.answer", &note, &CancelToken::new()));
                let release = resume;
                entered
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .unwrap();
                if withdrawn {
                    fields.unregister_owner("test");
                }
                release.send(()).unwrap();
                assert_eq!(reading.join().unwrap(), None);
            });
            // Reopening the same cache is stronger than a warm memory hit:
            // a stopped helper has not said anything about the file's value.
            let again = Fields::new(cache.namespace("fields"));
            again.register(
                "test",
                Arc::new(Answer {
                    id: "same",
                    version: 1,
                    value: 2,
                    reads: reads.clone(),
                    name: None,
                    fail: false,
                    wait: None,
                }),
            );
            assert_eq!(
                again.get("test.answer", &note, &CancelToken::new()),
                Some(Value::UInt(2))
            );
            assert_eq!(reads.load(Ordering::SeqCst), 2);
        }
    }

    /// An answer is told from none: what the file says, a value or
    /// nothing, of a file a provider takes; nothing of a file no provider
    /// of the key takes; no answer where no provider answers the key, or
    /// the read failed.
    #[test]
    fn an_answer_is_told_from_none_given() {
        let tmp = tempfile::tempdir().unwrap();
        let note = tmp.path().join("note.txt");
        std::fs::write(&note, "fixture").unwrap();
        let fields = Fields::default();
        let cancel = CancelToken::new();
        assert_eq!(
            fields.answer_all(&["test.answer"], &note, None, &cancel),
            [None],
            "no provider: no answer"
        );
        let provider = |name, fail| {
            Arc::new(Answer {
                id: "test",
                version: 1,
                value: 7,
                reads: Arc::default(),
                name,
                fail,
                wait: None,
            })
        };
        fields.register("test", provider(Some("other.txt"), false));
        assert_eq!(
            fields.answer_all(&["test.answer"], &note, None, &cancel),
            [Some(None)],
            "a file it does not take has none"
        );
        fields.unregister_owner("test");
        fields.register("test", provider(None, true));
        assert_eq!(
            fields.answer_all(&["test.answer"], &note, None, &cancel),
            [None],
            "a read that failed: no answer"
        );
        fields.unregister_owner("test");
        fields.register("test", provider(None, false));
        assert_eq!(
            fields.answer_all(&["test.answer"], &note, None, &cancel),
            [Some(Some(Value::UInt(7)))]
        );
        assert_eq!(
            fields.get_all(&["test.answer"], &note, None, &cancel),
            [Some(Value::UInt(7))]
        );
    }

    #[test]
    fn an_error_cached_by_the_old_format_is_read_again() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = crate::cache::Cache::new(tmp.path().join("cache"));
        let slot = cache.namespace("fields");
        let note = tmp.path().join("note.txt");
        std::fs::write(&note, "fixture").unwrap();
        let (file, len, modified) = identity_of(&note).unwrap();
        // The original on-disk key, before failed reads became retryable.
        let old_key = [
            b"test.answer:same:1:".as_slice(),
            &file.kept_as(&note),
            format!(":{len}:{modified}").as_bytes(),
        ]
        .concat();
        slot.ours().put(&old_key, b"null").unwrap();
        let fields = Fields::new(slot);
        let reads = Arc::new(AtomicUsize::new(0));
        fields.register(
            "test",
            Arc::new(Answer {
                id: "same",
                version: 1,
                value: 2,
                reads: reads.clone(),
                name: None,
                fail: false,
                wait: None,
            }),
        );
        assert_eq!(
            fields.get("test.answer", &note, &CancelToken::new()),
            Some(Value::UInt(2))
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1);
    }

    /// Answers `size.words` with the file's text split in words, counting
    /// its reads.
    struct Words(Arc<AtomicUsize>);
    impl FieldProvider for Words {
        fn id(&self) -> &'static str {
            "words"
        }
        fn keys(&self) -> &'static [&'static str] {
            &["test.words"]
        }
        fn accepts(&self, _: &str, name: &OsStr) -> bool {
            name.to_string_lossy().ends_with(".txt")
        }
        fn read(&self, _: &str, path: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            let text = std::fs::read_to_string(path)?;
            let words = text.split_whitespace().count();
            Ok((words > 0).then_some(Value::UInt(words as u64)))
        }
    }

    #[test]
    fn a_field_is_read_once_until_its_file_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let fields =
            Fields::new(crate::cache::Cache::new(tmp.path().join("cache")).namespace("fields"));
        let reads = Arc::new(AtomicUsize::new(0));
        fields.register("test", Arc::new(Words(Arc::clone(&reads))));
        let note = tmp.path().join("note one.txt");
        std::fs::write(&note, "two words").unwrap();
        let cancel = CancelToken::new();
        assert_eq!(
            fields.get("test.words", &note, &cancel),
            Some(Value::UInt(2))
        );
        assert_eq!(
            fields.get("test.words", &note, &cancel),
            Some(Value::UInt(2))
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        // Another size: another identity, read again.
        std::fs::write(&note, "now three words").unwrap();
        assert_eq!(
            fields.get("test.words", &note, &cancel),
            Some(Value::UInt(3))
        );
        assert_eq!(reads.load(Ordering::SeqCst), 2);
        // Nothing is an answer too, and kept.
        let empty = tmp.path().join("empty.txt");
        std::fs::write(&empty, "").unwrap();
        assert_eq!(fields.get("test.words", &empty, &cancel), None);
        assert_eq!(fields.get("test.words", &empty, &cancel), None);
        assert_eq!(reads.load(Ordering::SeqCst), 3);
        // Kept on disk: another registry over the same cache reads nothing.
        let again =
            Fields::new(crate::cache::Cache::new(tmp.path().join("cache")).namespace("fields"));
        again.register("test", Arc::new(Words(Arc::clone(&reads))));
        assert_eq!(
            again.get("test.words", &note, &cancel),
            Some(Value::UInt(3))
        );
        assert_eq!(reads.load(Ordering::SeqCst), 3);
    }

    /// Answers `test.first` and `test.last`, the file's first and last
    /// word, from one read, counting its reads.
    struct Ends(Arc<AtomicUsize>);
    impl FieldProvider for Ends {
        fn id(&self) -> &'static str {
            "ends"
        }
        fn keys(&self) -> &'static [&'static str] {
            &["test.first", "test.last"]
        }
        fn accepts(&self, _: &str, name: &OsStr) -> bool {
            name.to_string_lossy().ends_with(".txt")
        }
        fn read(
            &self,
            key: &str,
            path: &Path,
            cancel: &CancelToken,
        ) -> anyhow::Result<Option<Value>> {
            self.read_keys(&[key], path, cancel).pop().unwrap()
        }
        fn read_keys(
            &self,
            keys: &[&str],
            path: &Path,
            _: &CancelToken,
        ) -> Vec<anyhow::Result<Option<Value>>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            let text = std::fs::read_to_string(path).unwrap_or_default();
            let words: Vec<&str> = text.split_whitespace().collect();
            keys.iter()
                .map(|key| {
                    let word = if *key == "test.first" {
                        words.first()
                    } else {
                        words.last()
                    };
                    Ok(word.map(|w| Value::Text((*w).into())))
                })
                .collect()
        }
    }

    #[test]
    fn keys_of_one_provider_are_read_together_and_a_known_file_is_not_stat_ed() {
        let tmp = tempfile::tempdir().unwrap();
        let fields =
            Fields::new(crate::cache::Cache::new(tmp.path().join("cache")).namespace("fields"));
        let reads = Arc::new(AtomicUsize::new(0));
        fields.register("test", Arc::new(Ends(Arc::clone(&reads))));
        let note = tmp.path().join("it's a note.txt");
        std::fs::write(&note, "first then last").unwrap();
        let cancel = CancelToken::new();
        let text = |w: &str| Some(Value::Text(w.into()));
        let both = ["test.first", "test.last", "test.unknown"];
        assert_eq!(
            fields.get_all(&both, &note, None, &cancel),
            [text("first"), text("last"), None]
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1, "one read for both");
        // Its identity said, the file is neither stat-ed nor read again:
        // gone from where it was, it is still answered.
        let meta = std::fs::metadata(&note).unwrap();
        let id = crate::fs::stat::identity(&note, &meta).unwrap();
        let modified = meta
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let known = (id, meta.len(), u64::try_from(modified).unwrap());
        let moved = tmp.path().join("moved.txt");
        std::fs::rename(&note, &moved).unwrap();
        assert_eq!(
            fields.get_all(&["test.last"], &note, Some(known), &cancel),
            [text("last")]
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        assert_eq!(
            fields.get("test.first", &note, &cancel),
            None,
            "stat-ed: gone"
        );
    }

    #[test]
    fn a_file_whose_number_a_mount_made_up_is_kept_on_disk_by_its_path() {
        let words = Words(Arc::new(AtomicUsize::new(0)));
        let path = Path::new("/srv/it's here.txt");
        let lasting = crate::entry::FileId::new(5, 7);
        assert_eq!(
            disk_key(
                "test.words",
                (words.id(), words.version()),
                (lasting, 3, 9),
                path
            ),
            format!("2:test.words:words:{}:5:7:3:9", words.version()).into_bytes(),
            "cache format and provider version precede the stable file identity"
        );
        crate::fs::reach::pretend_made_up(6, 1 << 40);
        let made_up = crate::entry::FileId::new(6, 7);
        // The same file mounted again, numbered anew.
        let other = crate::entry::FileId::new(6, 99);
        assert_eq!(
            disk_key(
                "test.words",
                (words.id(), words.version()),
                (made_up, 3, 9),
                path
            ),
            disk_key(
                "test.words",
                (words.id(), words.version()),
                (other, 3, 9),
                path
            ),
            "a mount's number is no longer known once it is let go of"
        );
        assert_ne!(
            disk_key(
                "test.words",
                (words.id(), words.version()),
                (made_up, 3, 9),
                path
            ),
            disk_key(
                "test.words",
                (words.id(), words.version()),
                (made_up, 3, 9),
                Path::new("/srv/other")
            ),
        );
    }

    #[test]
    fn only_files_a_provider_accepts_are_asked_and_its_owner_takes_it_away() {
        let tmp = tempfile::tempdir().unwrap();
        let fields = Fields::new(crate::cache::Cache::new(tmp.path()).namespace("fields"));
        let reads = Arc::new(AtomicUsize::new(0));
        fields.register("test", Arc::new(Words(Arc::clone(&reads))));
        let picture = tmp.path().join("picture.jpg");
        std::fs::write(&picture, "not words").unwrap();
        let cancel = CancelToken::new();
        assert_eq!(fields.get("test.words", &picture, &cancel), None);
        assert_eq!(reads.load(Ordering::SeqCst), 0);
        assert_eq!(fields.keys_for(OsStr::new("a.txt")), ["test.words"]);
        assert!(fields.keys_for(OsStr::new("a.jpg")).is_empty());
        assert!(fields.knows("test.words"));
        let revision = fields.revision();
        fields.unregister_owner("test");
        assert!(!fields.knows("test.words"));
        assert!(fields.revision() > revision);
    }

    /// What follows the providers of a key is told as one comes and as one
    /// goes, of that key alone, and goes with its owner (`Fields::follow`).
    #[test]
    fn followers_are_told_as_providers_come_and_go() {
        let tmp = tempfile::tempdir().unwrap();
        let fields = Fields::new(crate::cache::Cache::new(tmp.path()).namespace("fields"));
        let told = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&told);
        fields.follow("places", "test.words", move || {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        fields.register("other", Arc::new(Ends(Arc::new(AtomicUsize::new(0)))));
        assert_eq!(told.load(Ordering::SeqCst), 0, "another key's came");
        fields.register("test", Arc::new(Words(Arc::new(AtomicUsize::new(0)))));
        assert_eq!(told.load(Ordering::SeqCst), 1, "one came");
        fields.unregister_owner("other");
        assert_eq!(told.load(Ordering::SeqCst), 1, "another key's went");
        fields.unregister_owner("test");
        assert_eq!(told.load(Ordering::SeqCst), 2, "it went");
        fields.unregister_owner("nobody");
        assert_eq!(told.load(Ordering::SeqCst), 2, "nothing went");
        fields.unregister_owner("places");
        fields.register("test", Arc::new(Words(Arc::new(AtomicUsize::new(0)))));
        assert_eq!(told.load(Ordering::SeqCst), 2, "gone with its owner");
    }

    // Pipes are made with mknodat, Linux's alone here (ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_link_is_asked_as_what_it_leads_to() {
        let tmp = tempfile::tempdir().unwrap();
        let fields = Fields::new(crate::cache::Cache::new(tmp.path()).namespace("fields"));
        let reads = Arc::new(AtomicUsize::new(0));
        fields.register("test", Arc::new(Words(Arc::clone(&reads))));
        std::fs::write(tmp.path().join("it's a note.txt"), "three short words").unwrap();
        // Neither link's name says text: what they lead to does.
        let link = tmp.path().join("a link");
        std::os::unix::fs::symlink("it's a note.txt", &link).unwrap();
        let chain = tmp.path().join("a link to a link");
        std::os::unix::fs::symlink("a link", &chain).unwrap();
        let cancel = CancelToken::new();
        assert_eq!(
            fields.get("test.words", &link, &cancel),
            Some(Value::UInt(3))
        );
        assert_eq!(
            fields.get("test.words", &chain, &cancel),
            Some(Value::UInt(3))
        );
        // One file behind both links: read once.
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        // A link that leads nowhere has nothing to read.
        let broken = tmp.path().join("broken.txt");
        std::os::unix::fs::symlink("nowhere", &broken).unwrap();
        assert_eq!(crate::fs::content_path(&broken), None);
        assert_eq!(fields.get("test.words", &broken, &cancel), None);
        // Nor does a pipe, whatever its name: it is never opened.
        let pipe = tmp.path().join("a pipe.txt");
        rustix::fs::mknodat(
            rustix::fs::CWD,
            &pipe,
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::from_raw_mode(0o600),
            0,
        )
        .unwrap();
        assert_eq!(crate::fs::content_path(&pipe), None);
        assert_eq!(fields.get("test.words", &pipe, &cancel), None);
        assert_eq!(reads.load(Ordering::SeqCst), 1);
    }

    /// Answers `keys::TEXT` for the names it takes, from what it reads,
    /// counting what it read from its path and from what was held.
    struct Text {
        id: &'static str,
        takes: &'static str,
        fallback: bool,
        keeps: bool,
        from_path: Arc<AtomicUsize>,
        from_held: Arc<AtomicUsize>,
    }

    impl FieldProvider for Text {
        fn id(&self) -> &'static str {
            self.id
        }
        fn keys(&self) -> &'static [&'static str] {
            &[crate::entry::keys::TEXT]
        }
        fn accepts(&self, _: &str, name: &OsStr) -> bool {
            name.to_string_lossy().ends_with(self.takes)
        }
        fn fallback(&self, _: &str) -> bool {
            self.fallback
        }
        fn keeps(&self, _: &str) -> bool {
            self.keeps
        }
        fn read(&self, _: &str, path: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            self.from_path.fetch_add(1, Ordering::SeqCst);
            let bytes = std::fs::read(path)?;
            Ok(text_of([format!(
                "{}: {}",
                self.id,
                String::from_utf8_lossy(&bytes)
            )]))
        }
        fn read_held(
            &self,
            keys: &[&str],
            held: &Arc<Held>,
            cancel: &CancelToken,
        ) -> Vec<anyhow::Result<Option<Value>>> {
            self.from_held.fetch_add(1, Ordering::SeqCst);
            let whole = held.whole(1 << 20, cancel);
            keys.iter()
                .map(|_| match &whole {
                    Ok(Some(bytes)) => Ok(text_of([format!(
                        "{}: {}",
                        self.id,
                        String::from_utf8_lossy(bytes)
                    )])),
                    Ok(None) => Ok(None),
                    Err(error) => Err(anyhow::anyhow!("{error}")),
                })
                .collect()
        }
    }

    type Counted = (Arc<Text>, Arc<AtomicUsize>, Arc<AtomicUsize>);

    fn text(id: &'static str, takes: &'static str, fallback: bool) -> Counted {
        let from_path = Arc::new(AtomicUsize::new(0));
        let from_held = Arc::new(AtomicUsize::new(0));
        let provider = Arc::new(Text {
            id,
            takes,
            fallback,
            keeps: true,
            from_path: Arc::clone(&from_path),
            from_held: Arc::clone(&from_held),
        });
        (provider, from_path, from_held)
    }

    #[test]
    fn a_reader_answers_before_a_fallback_whatever_order_they_came_in() {
        use crate::entry::keys::TEXT;
        let tmp = tempfile::tempdir().unwrap();
        let doc = tmp.path().join("l'été, notes.doc");
        std::fs::write(&doc, "bytes").unwrap();
        let plain = tmp.path().join("plain.txt");
        std::fs::write(&plain, "words").unwrap();
        let fields = Fields::default();
        let cancel = CancelToken::new();
        // The fallback first: it takes every name.
        let (fallback, _, _) = text("bytes", "", true);
        let (reader, _, _) = text("reader", ".doc", false);
        fields.register("index", fallback);
        fields.register("documents", reader);
        assert_eq!(
            fields.get(TEXT, &doc, &cancel),
            Some(Value::Text("reader: bytes".into()))
        );
        assert!(fields.read_by_reader(TEXT, doc.file_name().unwrap()));
        assert_eq!(
            fields.get(TEXT, &plain, &cancel),
            Some(Value::Text("bytes: words".into()))
        );
        assert!(!fields.read_by_reader(TEXT, plain.file_name().unwrap()));
        // The reader gone, the fallback answers what it took.
        fields.unregister_owner("documents");
        assert_eq!(
            fields.get(TEXT, &doc, &cancel),
            Some(Value::Text("bytes: bytes".into()))
        );
        assert!(!fields.read_by_reader(TEXT, doc.file_name().unwrap()));
    }

    /// A reader of `.pdb` names that reads only what starts `PALM`, and
    /// declines anything else (`NotMine`).
    struct Palm;

    impl FieldProvider for Palm {
        fn id(&self) -> &'static str {
            "palm"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[crate::entry::keys::TEXT]
        }
        fn accepts(&self, _: &str, name: &OsStr) -> bool {
            name.to_string_lossy().ends_with(".pdb")
        }
        fn read(&self, _: &str, path: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            let bytes = std::fs::read(path)?;
            anyhow::ensure!(bytes.starts_with(b"PALM"), NotMine);
            Ok(text_of(["a Palm book"]))
        }
    }

    /// A reader that finds a file is not of its kind leaves it to the
    /// fallback, read from the path or from what was held: a protein's
    /// `.pdb` is still its bytes' text beside a Palm book's.
    #[test]
    fn a_file_a_reader_declines_is_the_fallback_s() {
        use crate::entry::keys::TEXT;
        let tmp = tempfile::tempdir().unwrap();
        let protein = tmp.path().join("l'été protein.pdb");
        std::fs::write(&protein, "HEADER    SYNTHETIC PROTEIN").unwrap();
        let book = tmp.path().join("book.pdb");
        std::fs::write(&book, "PALM book").unwrap();
        let fields = Fields::default();
        let cancel = CancelToken::new();
        let (fallback, _, from_held) = text("bytes", "", true);
        fields.register("index", fallback);
        fields.register("books", Arc::new(Palm));
        assert_eq!(
            fields.get(TEXT, &book, &cancel),
            Some(Value::Text("a Palm book".into()))
        );
        assert_eq!(
            fields.get(TEXT, &protein, &cancel),
            Some(Value::Text("bytes: HEADER    SYNTHETIC PROTEIN".into()))
        );
        let held = Arc::new(Held::open(&protein, crate::preview::WHOLE).unwrap());
        let identity = identity_of(&protein).unwrap();
        assert_eq!(
            fields.answer_all_held(&[TEXT], &held, identity, &cancel),
            [Some(Some(Value::Text(
                "bytes: HEADER    SYNTHETIC PROTEIN".into()
            )))]
        );
        assert!(from_held.load(Ordering::SeqCst) <= 1);
        // No fallback: the file declined says nothing.
        fields.unregister_owner("index");
        assert_eq!(
            fields.answer_all(&[TEXT], &protein, None, &cancel),
            [Some(None)]
        );
        // Asked by one that reads it itself where declined: declined.
        assert_eq!(fields.get_read(TEXT, &protein, &cancel), Read::Declined);
        assert_eq!(
            fields.get_read(TEXT, &book, &cancel),
            Read::Answered(Some(Value::Text("a Palm book".into())))
        );
        // Its reader cannot read it (no one may open it): no answer, never
        // "nothing" (R3I-1).
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let locked = tmp.path().join("locked.pdb");
            std::fs::write(&locked, "PALM locked").unwrap();
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
            assert_eq!(fields.get_read(TEXT, &locked, &cancel), Read::Unanswered);
        }
    }

    #[test]
    fn what_was_held_is_read_once_for_every_key_and_kept_as_read() {
        use crate::entry::keys::TEXT;
        let tmp = tempfile::tempdir().unwrap();
        // Windows refuses `"` in a name: there typographic quotes.
        let doc = tmp.path().join(if cfg!(windows) {
            "a “quoted” name.doc"
        } else {
            "a \"quoted\" name.doc"
        });
        std::fs::write(&doc, "held").unwrap();
        let cache = crate::cache::Cache::new(tmp.path().join("cache"));
        let fields = Fields::new(cache.namespace("fields"));
        let (reader, from_path, from_held) = text("reader", ".doc", false);
        fields.register("documents", reader);
        let cancel = CancelToken::new();
        let identity = identity_of(&doc).unwrap();
        let held = Arc::new(Held::open(&doc, 1 << 20).unwrap());
        assert_eq!(
            fields.get_all_held(&[TEXT], &held, identity, &cancel),
            vec![Some(Value::Text("reader: held".into()))]
        );
        assert_eq!(from_held.load(Ordering::SeqCst), 1);
        assert_eq!(from_path.load(Ordering::SeqCst), 0);
        // A text is kept on disk alone, never in memory.
        assert!(fields.remembered.lock().is_empty());
        // Asked again by path, it is the answer kept: nothing is read.
        assert_eq!(
            fields.get(TEXT, &doc, &cancel),
            Some(Value::Text("reader: held".into()))
        );
        // Kept apart from the small answers, on disk too.
        let again = Fields::new(cache.namespace("fields"));
        let (reader, from_path, _) = text("reader", ".doc", false);
        again.register("documents", reader);
        // What is kept is told without reading; what is not, neither.
        let other = tmp.path().join("other.doc");
        std::fs::write(&other, "unread").unwrap();
        assert_eq!(again.kept(TEXT, &other, &cancel), None);
        assert_eq!(
            again.kept(TEXT, &doc, &cancel),
            Some(Some(Value::Text("reader: held".into())))
        );
        assert_eq!(
            again.get(TEXT, &doc, &cancel),
            Some(Value::Text("reader: held".into()))
        );
        assert_eq!(from_path.load(Ordering::SeqCst), 0);
        assert!(cache.namespace("fields").folder("room-text").is_dir());
    }

    /// Answers of a file read once for an index (the harvest's held
    /// reads) are kept on disk, never remembered in memory: a run over
    /// every file of a root leaves nothing behind it in the program, and
    /// pushes out nothing the window asked. Asked again by path, the
    /// answer kept is read from the disk, then remembered.
    #[test]
    fn what_a_harvest_reads_is_kept_on_disk_never_in_memory() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("l'été “notes”.bin");
        std::fs::write(&file, "bytes").unwrap();
        let cache = crate::cache::Cache::new(tmp.path().join("cache"));
        let fields = Fields::new(cache.namespace("fields"));
        let reads = Arc::new(AtomicUsize::new(0));
        fields.register(
            "index",
            Arc::new(Measured {
                reads: Arc::clone(&reads),
            }),
        );
        let cancel = CancelToken::new();
        let identity = identity_of(&file).unwrap();
        let held = Arc::new(Held::open(&file, 1 << 20).unwrap());
        assert_eq!(
            fields.get_all_held(&["size-read"], &held, identity, &cancel),
            vec![Some(Value::UInt(5))]
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        assert!(fields.remembered.lock().is_empty(), "nothing in memory");
        // Asked again for an index: from the disk, still not remembered.
        assert_eq!(
            fields.get_all_held(&["size-read"], &held, identity, &cancel),
            vec![Some(Value::UInt(5))]
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1, "kept on disk");
        assert!(fields.remembered.lock().is_empty());
        // Asked by the window: the answer kept, remembered from then on.
        assert_eq!(
            fields.get("size-read", &file, &cancel),
            Some(Value::UInt(5))
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        assert_eq!(fields.remembered.lock().len(), 1);
    }

    /// Answers of files read in bulk (a cleaner's hashes, every file below
    /// a root once) are kept on disk, never remembered in memory, as a
    /// harvest's: asked in bulk again, from the disk; an answer the window
    /// remembered already is given as it is; asked by the window, the
    /// answer kept is read from the disk, then remembered.
    #[test]
    fn what_is_read_in_bulk_is_kept_on_disk_never_in_memory() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("l'été “copies”.bin");
        let other = tmp.path().join("it's ü.bin");
        std::fs::write(&file, "bytes").unwrap();
        std::fs::write(&other, "more bytes").unwrap();
        let cache = crate::cache::Cache::new(tmp.path().join("cache"));
        let fields = Fields::new(cache.namespace("fields"));
        let reads = Arc::new(AtomicUsize::new(0));
        fields.register(
            "cleaner",
            Arc::new(Measured {
                reads: Arc::clone(&reads),
            }),
        );
        let cancel = CancelToken::new();
        let identity = identity_of(&file).unwrap();
        let in_bulk = |path: &Path, known| {
            fields
                .answer_all_in_bulk(&["size-read"], path, known, &cancel)
                .pop()
                .flatten()
                .flatten()
        };
        assert_eq!(in_bulk(&file, Some(identity)), Some(Value::UInt(5)));
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        assert!(fields.remembered.lock().is_empty(), "nothing in memory");
        assert_eq!(in_bulk(&file, None), Some(Value::UInt(5)));
        assert_eq!(reads.load(Ordering::SeqCst), 1, "kept on disk");
        assert!(fields.remembered.lock().is_empty());
        // Asked by the window: the answer kept, remembered from then on.
        assert_eq!(
            fields.get("size-read", &file, &cancel),
            Some(Value::UInt(5))
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        assert_eq!(fields.remembered.lock().len(), 1);
        // What the window remembered is given as it is; another file read
        // in bulk is not remembered beside it.
        assert_eq!(in_bulk(&file, Some(identity)), Some(Value::UInt(5)));
        assert_eq!(in_bulk(&other, None), Some(Value::UInt(10)));
        assert_eq!(reads.load(Ordering::SeqCst), 2);
        assert_eq!(fields.remembered.lock().len(), 1);

        // Where nothing is kept on disk, memory is all.
        let memory = Fields::default();
        memory.register(
            "cleaner",
            Arc::new(Measured {
                reads: Arc::clone(&reads),
            }),
        );
        assert_eq!(
            memory
                .answer_all_in_bulk(&["size-read"], &file, None, &cancel)
                .pop()
                .flatten()
                .flatten(),
            Some(Value::UInt(5))
        );
        assert_eq!(memory.remembered.lock().len(), 1);
    }

    /// Answers a file's size as read from what is held, counting reads.
    struct Measured {
        reads: Arc<AtomicUsize>,
    }

    impl FieldProvider for Measured {
        fn id(&self) -> &'static str {
            "sized"
        }
        fn keys(&self) -> &'static [&'static str] {
            &["size-read"]
        }
        fn accepts(&self, _: &str, _: &OsStr) -> bool {
            true
        }
        fn read(&self, _: &str, path: &Path, _: &CancelToken) -> anyhow::Result<Option<Value>> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            Ok(Some(Value::UInt(std::fs::metadata(path)?.len())))
        }
        fn read_held(
            &self,
            keys: &[&str],
            held: &Arc<Held>,
            cancel: &CancelToken,
        ) -> Vec<anyhow::Result<Option<Value>>> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            let whole = held.whole(1 << 20, cancel);
            keys.iter()
                .map(|_| match &whole {
                    Ok(Some(bytes)) => Ok(Some(Value::UInt(bytes.len() as u64))),
                    Ok(None) => Ok(None),
                    Err(error) => Err(anyhow::anyhow!("{error}")),
                })
                .collect()
        }
    }

    #[test]
    fn an_answer_read_as_cheaply_as_kept_is_never_kept() {
        use crate::entry::keys::TEXT;
        let tmp = tempfile::tempdir().unwrap();
        let plain = tmp.path().join("l'été, notes.txt");
        std::fs::write(&plain, "words").unwrap();
        let cache = crate::cache::Cache::new(tmp.path().join("cache"));
        let fields = Fields::new(cache.namespace("fields"));
        let from_path = Arc::new(AtomicUsize::new(0));
        fields.register(
            "index",
            Arc::new(Text {
                id: "bytes",
                takes: "",
                fallback: true,
                keeps: false,
                from_path: Arc::clone(&from_path),
                from_held: Arc::default(),
            }),
        );
        let cancel = CancelToken::new();
        for _ in 0..2 {
            assert_eq!(
                fields.get(TEXT, &plain, &cancel),
                Some(Value::Text("bytes: words".into()))
            );
        }
        // Read each time, kept neither in memory nor on disk.
        assert_eq!(from_path.load(Ordering::SeqCst), 2);
        assert!(fields.remembered.lock().is_empty());
        let room = cache.namespace("fields").folder("room-text");
        assert!(std::fs::read_dir(&room).map_or(true, |mut d| d.next().is_none()));
    }

    #[test]
    fn an_answer_taught_is_kept_as_its_providers_and_only_where_one_takes_the_file() {
        use crate::entry::keys::TEXT;
        let tmp = tempfile::tempdir().unwrap();
        let doc = tmp.path().join("taught.doc");
        std::fs::write(&doc, "on disk").unwrap();
        let other = tmp.path().join("taught.odt");
        std::fs::write(&other, "on disk").unwrap();
        let fields = Fields::default();
        let (reader, from_path, _) = text("reader", ".doc", false);
        fields.register("documents", reader);
        let cancel = CancelToken::new();
        let identity = identity_of(&doc).unwrap();
        fields.teach(TEXT, &doc, identity, text_of(["seen in the preview"]));
        assert_eq!(
            fields.get(TEXT, &doc, &cancel),
            Some(Value::Text("seen in the preview".into()))
        );
        assert_eq!(from_path.load(Ordering::SeqCst), 0);
        // No provider takes the other: nothing kept, nothing answered.
        fields.teach(
            TEXT,
            &other,
            identity_of(&other).unwrap(),
            text_of(["nothing"]),
        );
        assert_eq!(fields.get(TEXT, &other, &cancel), None);
        // The file changed: what was taught no longer answers.
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&doc, "changed on disk").unwrap();
        assert_eq!(
            fields.get(TEXT, &doc, &cancel),
            Some(Value::Text("reader: changed on disk".into()))
        );
    }

    #[test]
    fn a_text_is_bounded_at_a_characters_boundary_and_says_nothing_when_empty() {
        let long = "é".repeat(TEXT_MAX);
        let Some(Value::Text(text)) = text_of([long.as_str(), "next part"]) else {
            panic!("a text");
        };
        assert!(text.len() <= TEXT_MAX);
        assert!(text.chars().all(|c| c == 'é'));
        assert_eq!(
            text_of(["page one", "page two"]),
            Some(Value::Text("page one\u{c}page two".into()))
        );
        assert_eq!(text_of(["", " \n", ""]), None);
        assert_eq!(text_of(Vec::<&str>::new()), None);
    }

    #[test]
    fn where_a_text_matched_is_its_first_part_that_holds_it_and_how_many_do() {
        let Some(Value::Text(text)) = text_of(["a field", "", "gravel road", "x", "the gravel"])
        else {
            panic!("a text");
        };
        let found = Matched::in_text(&text, Part::Page, |part| part.contains("gravel"));
        assert_eq!(
            found,
            Some(Matched {
                part: 3,
                parts: 2,
                kind: Part::Page,
                name: None,
            })
        );
        // Kept and read back as an entry keeps it.
        let mut metadata = crate::entry::Metadata::default();
        metadata.set(
            crate::entry::keys::MATCHED,
            found.as_ref().unwrap().value(),
            crate::entry::Provenance::Filesystem,
        );
        assert_eq!(Matched::of(&metadata), found);
        assert_eq!(found.unwrap().words().say(), "Page 3 · 1 more");
        // A text of one part, or a match across two parts, notes nothing.
        assert_eq!(Matched::in_text("gravel road", Part::Page, |_| true), None);
        assert_eq!(
            Matched::in_text("gravel\u{c}road", Part::Slide, |part| part
                .contains("gravel\u{c}road")),
            None
        );
        let one = Matched {
            part: 12,
            parts: 1,
            kind: Part::Chapter,
            name: None,
        };
        assert_eq!(one.words().say(), "Chapter 12");
        assert_eq!(Part::of_id("leaf"), None);
        // A form feed of a page's own parts nothing.
        let Some(Value::Text(text)) = text_of(["the \u{c}rst \u{c}eld", "gravel"]) else {
            panic!("a text");
        };
        assert_eq!(&*text, "the  rst  eld\u{c}gravel");
        assert_eq!(
            Matched::in_text(&text, Part::Page, |part| part.contains("gravel"))
                .map(|found| found.part),
            Some(2)
        );
    }

    #[test]
    fn where_a_tag_is_among_an_archive_s_parts_is_its_first_part_that_has_it() {
        let part = |part, name: &str, tags: &[&str]| TaggedPart {
            part,
            name: name.into(),
            tags: tags.iter().map(|tag| Arc::from(*tag)).collect(),
        };
        let parts = [
            part(2, "a/page2.jpg", &["beach", "draft"]),
            part(5, "a/page5.jpg", &[]),
            part(7, "a/page7.jpg", &["sunset", "beach"]),
        ];
        let beach = |tags: &[Arc<str>]| tags.iter().any(|tag| &**tag == "beach");
        let sunset = |tags: &[Arc<str>]| tags.iter().any(|tag| &**tag == "sunset");

        // A file in an archive is named; a part with no tag is not kept.
        let value = TaggedPart::value(&parts, true).unwrap();
        assert_eq!(TaggedPart::of(&value), [parts[0].clone(), parts[2].clone()]);
        let found = Matched::in_tagged(&value, Part::File, beach).unwrap();
        assert_eq!((found.part, found.parts), (2, 2));
        assert_eq!(found.words().english(), "page2.jpg · 1 more");
        let mut metadata = crate::entry::Metadata::default();
        metadata.set(
            crate::entry::keys::MATCHED,
            found.value(),
            crate::entry::Provenance::Filesystem,
        );
        assert_eq!(Matched::of(&metadata), Some(found));
        let one = Matched::in_tagged(&value, Part::File, sunset).unwrap();
        assert_eq!(one.words().english(), "page7.jpg");

        // A comic's page is counted, its name not kept.
        let value = TaggedPart::value(&parts, false).unwrap();
        let found = Matched::in_tagged(&value, Part::Page, |tags| beach(tags) && sunset(tags));
        assert_eq!(found.unwrap().words().say(), "Page 7");
        assert_eq!(Matched::in_tagged(&value, Part::Page, |_| false), None);

        // No part with a tag says nothing; another shape holds none.
        assert_eq!(TaggedPart::value(&parts[1..2], true), None);
        assert_eq!(TaggedPart::of(&Value::UInt(3)), []);
    }
}
