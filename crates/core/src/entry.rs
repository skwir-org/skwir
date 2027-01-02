//! Entries: stable identity plus a metadata bag where every field records
//! where it came from.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use std::sync::Arc;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

/// A file: the device and the inode a stat reports on Unix, the volume and
/// the file index on Windows. The same under every name the file has (hard
/// links) and through every link to it; it survives renames and moves
/// within a device. What belongs to the file is kept by it: its bytes,
/// thumbnails, fields, the notes in its attributes (ADR-049).
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    schemars::JsonSchema,
)]
pub struct FileId {
    /// Device (or volume) number.
    pub dev: u64,
    /// Inode (or file index) on that device. On a mount whose program
    /// makes inode numbers up for as long as it is mounted (FUSE: sshfs,
    /// GVfs, rclone), that number told apart by the mount's own
    /// (`fs::stat::file`): sshfs numbers files again from the start once
    /// mounted again, often on the device number the last mount had, so a
    /// number alone is another file's after a remount.
    pub ino: u64,
}

impl FileId {
    /// The file `ino` of the device `dev`, as given: a stat names a file
    /// through `fs::stat::file`, which tells a made-up number by its
    /// mount.
    pub const fn new(dev: u64, ino: u64) -> FileId {
        FileId { dev, ino }
    }

    /// Whether the identity holds beyond the mount it was read on: not on
    /// a device whose numbers a mount's program makes up
    /// (`fs::reach::mount_of`, asked of the mount table in memory). What
    /// is kept beyond it (in the cache, for a later start) knows such a
    /// file by its path, as thumbnails are known, never by this.
    pub fn lasts(self) -> bool {
        crate::fs::reach::mount_of(self.dev) == 0
    }

    /// What a cache kept beyond the mount knows the file at `path` by:
    /// its device and inode (`dev:ino`), or where they do not last
    /// ([`FileId::lasts`]) its path, as thumbnails know a file.
    pub fn kept_as(self, path: &Path) -> Vec<u8> {
        if self.lasts() {
            format!("{}:{}", self.dev, self.ino).into_bytes()
        } else {
            [b"path:", path.as_os_str().as_encoded_bytes()].concat()
        }
    }
}

/// An entry: a file under one of its names, where a location lists it.
/// Two names of one file (hard links) are two entries; one name is one
/// entry, however its folder is reached. What belongs to the name is kept
/// by the entry: its row, the selection, the cut, its sidecars (ADR-049).
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    schemars::JsonSchema,
)]
pub struct EntryId {
    /// The file named.
    #[serde(flatten)]
    pub file: FileId,
    /// Which of its names: a hash of the folder holding the name (that
    /// folder's own file) and the name, so it stays while a folder above
    /// is renamed. A place's is 0.
    #[serde(default)]
    pub at: u64,
}

impl EntryId {
    /// The device number no filesystem gives: a place's (ADR-032).
    pub const PLACE_DEV: u64 = u64::MAX;

    /// An entry not stat-ed yet, whose stat says what it is
    /// (`fs::stat::stat_entry`).
    pub const UNKNOWN: EntryId = EntryId {
        file: FileId::new(0, 0),
        at: 0,
    };

    /// The entry `name` in the folder `folder` is, of the file `file`.
    pub fn in_folder(file: FileId, folder: FileId, name: &OsStr) -> EntryId {
        EntryId {
            file,
            at: fnv(&[
                &folder.dev.to_le_bytes(),
                &folder.ino.to_le_bytes(),
                name.as_encoded_bytes(),
            ]),
        }
    }

    /// The entry the name at `path` is, of the file `file`, for a location
    /// that knows its entries by their paths and may not read their
    /// folders to name them (what was dropped on the shelf).
    pub fn at_path(file: FileId, path: &Path) -> EntryId {
        EntryId {
            file,
            at: fnv(&[path.as_os_str().as_encoded_bytes()]),
        }
    }

    /// A place's identity, from what makes it the place it is (a tag's
    /// name, hashed by its provider): the same each time it is listed.
    pub const fn place(key: u64) -> EntryId {
        EntryId {
            file: FileId::new(Self::PLACE_DEV, key),
            at: 0,
        }
    }

    /// Whether this is a place's: an entry that is no file but a location
    /// of its own, shown as a folder (a tag's in a tag location), which
    /// opens where `OpenLocation::location_of` says and has no path.
    pub const fn is_place(self) -> bool {
        self.file.dev == Self::PLACE_DEV
    }
}

/// What `entries` weigh together, each file once (ADR-049): the sizes of
/// those that are no folder (`Entry::weighed`), where two names of one
/// file (hard links), or a file and a link to it, are one file.
pub fn weight<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> u64 {
    let mut seen = std::collections::HashSet::new();
    entries
        .into_iter()
        .filter_map(Entry::weighed)
        .filter(|(file, _)| seen.insert(*file))
        .fold(0, |sum, (_, size)| sum.saturating_add(size))
}

/// What deleting some entries leaves on the disk (`kept_by_other_names`):
/// their files with names among them not all their names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub files: usize,
    pub bytes: u64,
}

impl Kept {
    /// What a deletion's question says of it: "2 files have names
    /// elsewhere: the disk keeps their 1.2 GB". `None` when nothing stays.
    pub fn words(&self) -> Option<crate::words::Words> {
        (self.files > 0).then(|| {
            crate::words!(
                entry_kept_elsewhere = "{ $count ->
                    [one] { $count } file has names elsewhere: the disk keeps its { $size }
                   *[other] { $count } files have names elsewhere: the disk keeps their { $size }
                }",
                count = self.files,
                size = crate::words::Size(self.bytes),
                note = "A note of a deletion's review: files deleted here have other names (hard links) elsewhere, so what they hold stays on the disk."
            )
        })
    }
}

/// What deleting `entries` leaves on the disk because their files have
/// names besides those among them (ADR-049): each file once, its link
/// count saying how many names it has. A link deletes itself, not what it
/// leads to; a folder's files are not counted (what it holds is not
/// listed here). `None` while a file's count is not known (not stat-ed
/// yet): nothing is said rather than guessed.
pub fn kept_by_other_names<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> Option<Kept> {
    let mut files: std::collections::HashMap<FileId, (u64, u64, u64)> =
        std::collections::HashMap::new();
    for e in entries {
        if e.is_folder_on_disk() || e.is_link() || e.kind.is_special() {
            continue;
        }
        let (links, size) = (
            e.links()?,
            e.metadata.value(keys::SIZE).and_then(Value::as_u64)?,
        );
        files.entry(e.file()).or_insert((links, size, 0)).2 += 1;
    }
    let mut kept = Kept::default();
    for (links, size, here) in files.into_values() {
        if here < links {
            kept.files += 1;
            kept.bytes = kept.bytes.saturating_add(size);
        }
    }
    Some(kept)
}

/// FNV-1a of `parts`: a name's hash, the same in every process.
fn fnv(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in parts.iter().flat_map(|p| p.iter()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Kind as reported by the directory listing (`d_type`), before any stat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
    /// A named pipe: opening it to read waits for a writer.
    Fifo,
    Socket,
    CharDevice,
    BlockDevice,
    /// The filesystem did not report a type; a stat will resolve it.
    Unknown,
}

impl From<std::fs::FileType> for EntryKind {
    /// What a listing or a stat through `std::fs` says an entry is: pipes,
    /// sockets and devices on Unix, where there are some.
    fn from(t: std::fs::FileType) -> Self {
        if t.is_dir() {
            return EntryKind::Directory;
        }
        if t.is_file() {
            return EntryKind::File;
        }
        if t.is_symlink() {
            return EntryKind::Symlink;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileTypeExt;
            if t.is_fifo() {
                return EntryKind::Fifo;
            }
            if t.is_socket() {
                return EntryKind::Socket;
            }
            if t.is_char_device() {
                return EntryKind::CharDevice;
            }
            if t.is_block_device() {
                return EntryKind::BlockDevice;
            }
        }
        EntryKind::Unknown
    }
}

impl EntryKind {
    /// A pipe, a socket or a device: listed and acted on like any entry,
    /// never read (a pipe waits for a writer, a device may act when
    /// opened), so never previewed, thumbnailed or typed by its name.
    pub fn is_special(self) -> bool {
        matches!(
            self,
            EntryKind::Fifo | EntryKind::Socket | EntryKind::CharDevice | EntryKind::BlockDevice
        )
    }

    /// The MIME type of what is of this kind whatever its name, as the
    /// desktop's database names it; `None` for a file, typed by its name,
    /// and for a link.
    pub fn inode_type(self) -> Option<&'static str> {
        match self {
            EntryKind::Directory => Some("inode/directory"),
            EntryKind::Fifo => Some("inode/fifo"),
            EntryKind::Socket => Some("inode/socket"),
            EntryKind::CharDevice => Some("inode/chardevice"),
            EntryKind::BlockDevice => Some("inode/blockdevice"),
            EntryKind::File | EntryKind::Symlink | EntryKind::Unknown => None,
        }
    }
}

/// How an entry is typed (ADR-158): what it is whatever its name, a
/// package by the name that types it, or a file by that name. The
/// platform types it (`mime::of_typed`); what types an entry after a
/// lock is let go (a selection, a column, a drop) carries this, never the
/// entry's name and inode type apart, which take a package for a file.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Typed {
    /// What it is whatever its name (`inode/directory`, `inode/fifo`, a
    /// link that leads nowhere's `inode/symlink`).
    Inode(&'static str),
    /// A file, or a link to one, by its type name (`Entry::type_name`).
    Name(OsString),
    /// A package (ADR-158), or a link to one, by its type name: typed as
    /// the system declares its extension among packages, never as a
    /// file of that name.
    Package(OsString),
}

impl Typed {
    /// How what opens as `kind` (a link's target's kind; `Symlink` for a
    /// link that leads nowhere) under the type name `name` is typed: what
    /// a walk knows of what it found, without an entry.
    pub fn of(kind: EntryKind, name: &OsStr) -> Typed {
        match kind {
            EntryKind::Symlink => Typed::Inode("inode/symlink"),
            EntryKind::Directory if crate::package::named(name) => Typed::Package(name.to_owned()),
            kind => match kind.inode_type() {
                Some(inode) => Typed::Inode(inode),
                None => Typed::Name(name.to_owned()),
            },
        }
    }

    /// The name it is typed by: `None` for what it is whatever its name.
    pub fn name(&self) -> Option<&OsStr> {
        match self {
            Typed::Inode(_) => None,
            Typed::Name(name) | Typed::Package(name) => Some(name),
        }
    }

    /// The name of a file it is typed by: `None` for what no reader takes
    /// (a folder, a pipe, a device, a package), whatever its name says.
    pub fn file(&self) -> Option<&OsStr> {
        match self {
            Typed::Name(name) => Some(name),
            Typed::Inode(_) | Typed::Package(_) => None,
        }
    }

    /// Whether it is a folder as shown (`inode/directory`): never a
    /// package.
    pub fn is_folder(&self) -> bool {
        *self == Typed::Inode("inode/directory")
    }
}

/// Where a metadata value came from. Nothing AI-derived is authoritative on its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", tag = "source")]
pub enum Provenance {
    /// Read from the filesystem (stat, xattr, etc.).
    Filesystem,
    /// Set or confirmed by the user.
    User,
    /// Computed by a plugin deterministically.
    Plugin { name: Arc<str> },
    /// Suggested by a model; a suggestion until the user confirms it.
    Model { name: Arc<str>, confidence: f32 },
}

/// A typed metadata value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    Text(Arc<str>),
    Time(SystemTime),
    List(Vec<Value>),
}

impl Value {
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Value::UInt(v) => Some(*v),
            Value::Int(v) => u64::try_from(*v).ok(),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Text(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_time(&self) -> Option<SystemTime> {
        match self {
            Value::Time(t) => Some(*t),
            _ => None,
        }
    }
}

/// A value plus its provenance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Field {
    pub value: Value,
    pub provenance: Provenance,
}

/// Well-known field keys. Plugins add their own, namespaced `plugin.key`.
pub mod keys {
    pub const SIZE: &str = "size";
    pub const MODIFIED: &str = "modified";
    pub const CREATED: &str = "created";
    pub const ACCESSED: &str = "accessed";
    /// When anything about the file last changed, its bytes or what is
    /// said of it (its names, mode, owner, attributes), `Value::Time`: its
    /// inode's change time on Unix, which no program sets back, its
    /// `ChangeTime` on Windows.
    pub const CHANGED: &str = "changed";
    pub const MODE: &str = "mode";
    pub const NLINK: &str = "nlink";
    pub const UID: &str = "uid";
    pub const GID: &str = "gid";
    /// Symlink target, present for symlinks after stat.
    pub const LINK_TARGET: &str = "link_target";
    /// The user's tags, a `Value::List` of `Value::Text`, stored on disk in
    /// [`crate::metadata::TAGS_XATTR`] (and in a Mac's Finder attribute
    /// when the file has one). Written by the tags plugin, read by
    /// search and the views.
    pub const TAGS: &str = "tags";
    /// The colors the file itself gives some of its tags (a Mac's Finder
    /// tags carry one), a `Value::List` of `[tag, color]` pairs of
    /// `Value::Text`, the color one of [`crate::metadata::TAG_COLORS`].
    /// A color the user chose for the tag (`tags.colors`) wins over it.
    pub const TAG_COLORS: &str = "tag_colors";
    /// The user's rating, a `Value::UInt` from 1 to 10 (half stars: 10 is
    /// five stars), stored in `user.baloo.rating` as KDE does; absent when
    /// unrated. Written by the tags plugin, read by search, sort and views.
    pub const RATING: &str = "rating";
    /// The user's comment on a file, `Value::Text`, from `user.xdg.comment`.
    pub const COMMENT: &str = "comment";
    /// Being written by a program as it was last read, `Value::Bool(true)`,
    /// set only then: written to and not closed since (Linux), or written
    /// in the last two seconds where no close is told (ADR-135). What a
    /// download or a copy another program makes shows as it comes.
    pub const WRITING: &str = "writing";
    /// Where a downloaded file came from, `Value::Text` (a URL), from
    /// `user.xdg.origin.url` as browsers, wget and curl record it.
    pub const ORIGIN: &str = "origin";
    /// The page that led to the download, `Value::Text` (a URL), from
    /// `user.xdg.referrer.url`.
    pub const REFERRER: &str = "referrer";
    /// Where a file's notes are kept: the ids of the stores holding them
    /// (ADR-027), a list of text, their titles said where they are shown
    /// (`NoteStores::titles`).
    pub const NOTES_KEPT: &str = "notes_kept";
    /// The stores whose notes differ from the rest, by id, a list of text:
    /// they can be made to agree.
    pub const NOTES_DIFFER: &str = "notes_differ";
    /// The companions beside a file (ADR-028), by their paths from its
    /// folder (`._x`, `x.jpg.xmp`, `.ts/x.jpg`), a list of text: read with
    /// its metadata (`companions::BesideProvider`), so what is beside it is
    /// known with the rest, wherever it is shown.
    pub const COMPANIONS: &str = "companions";
    /// For a companion, the name of the file it belongs to, text.
    pub const COMPANION_OF: &str = "companion_of";
    /// That file is not there: `Value::Bool(true)`, set only then.
    pub const COMPANION_OF_GONE: &str = "companion_of_gone";
    /// Where the file says it was made: a picture's or a video's position,
    /// `Value::List` of two `Value::Float` (latitude, longitude, degrees).
    /// Read on demand (`crate::fields`), never at hydration (ADR-020).
    pub const POSITION: &str = "position";
    /// What a file reads as text (ADR-091): a text file's bytes as
    /// `content:` reads them, a document's text as its preview reads it.
    /// `Value::Text`, its parts (pages, chapters, sheets, a message's
    /// parts) parted by a form feed (U+000C), at most
    /// [`crate::fields::TEXT_MAX`] bytes ([`crate::fields::text_of`]).
    /// Answered by the plugin that previews each kind of document, for its
    /// own types, and by a fallback for any other text file
    /// (`FieldProvider::fallback`); read on demand or by the harvest, never
    /// at hydration.
    pub const TEXT: &str = "text";
    /// The tags of the pages of a comic, or of the files in another
    /// archive, kept in the archive beside them as a store of notes keeps a
    /// file's beside it (ADR-186): read through `fields::TaggedPart`, a part
    /// being what `FieldProvider::parts` says. Read on demand
    /// (`crate::fields`), by a search alone.
    pub const PART_TAGS: &str = "part_tags";
    /// Where a search matched in the file (ADR-178), a `content:` term in
    /// its text or a tag among its pages: `Value::List` of its first part
    /// that holds a match (`Value::UInt`, from one), how many parts hold one
    /// (`Value::UInt`), what a part is (`Value::Text`, `fields::Part::id`),
    /// and its name where it is a file in an archive (`Value::Text`). Set on
    /// a hit by the search, read through `fields::Matched`.
    pub const MATCHED: &str = "matched";
    /// BLAKE3 of the file's bytes, lowercase hex (`Value::Text`): read with
    /// the file's text where it was held whole, taught by the checksums
    /// plugin where Properties computed one (ADR-091), so a file is never
    /// read twice for it. Duplicates are found by it.
    pub const HASH: &str = "hash";
    /// When a picture or a video was taken, as its camera's clock said:
    /// the civil date and time as digits (`20260701083000`), `Value::UInt`,
    /// in no zone, since a picture rarely says its own. Read on demand
    /// (`crate::fields`), never at hydration (ADR-020).
    pub const TAKEN: &str = "taken";
    /// A picture's size in pixels, `Value::List` of its width and height
    /// (`Value::UInt`), read from its header on demand (ADR-131), never at
    /// hydration.
    pub const DIMENSIONS: &str = "dimensions";
    /// How long a sound or a film lasts, in milliseconds (`Value::UInt`),
    /// read on demand (ADR-131), never at hydration.
    pub const DURATION: &str = "duration";
    /// A picture's looks (ADR-091): a 64-bit perceptual hash of its
    /// thumbnail (`Value::UInt`), alike for a copy resized, re-encoded or
    /// lightly edited, unlike for another picture; none for a picture of
    /// one color. Read on demand by the index plugin, never at hydration.
    /// Similar pictures are found by it (ADR-095, 7).
    pub const PHASH: &str = "index.phash";
    /// How near a search by meaning ranked the file (ADR-094, 5:
    /// `hints::HintProvider::scored`), `Value::Float`, higher nearer and
    /// compared only with the others of that search. Set by the search on
    /// every entry it sends (`SortKey::Score` orders by it), never read
    /// from the file nor written to a store: it says nothing of the file
    /// outside that search.
    pub const SCORE: &str = "score";
    /// What the entry is to its repository (ADR-134: `vcs::State::word`),
    /// `Value::Text`, or `Value::Bool(false)` where a whole answer says it
    /// is as the last commit has it; a folder's, the strongest below it.
    /// None where nothing was said (not asked yet, not reached, in no
    /// repository), and `vcs::UNKNOWN` once what was said went: read it
    /// through `vcs::State::known`, which tells these apart. Set by the
    /// pane from a `vcs::StatesProvider`'s answer (`take_vcs`), never at
    /// hydration, and kept across the file's updates until said again.
    pub const VCS: &str = "vcs";
    /// The fields an order reads on demand (ADR-131: `SortKey::field`),
    /// which a listing keeps of an entry while its file stays the same: as
    /// the file says it, or `Value::Bool(false)` where it says nothing.
    pub const READ_ON_DEMAND: [&str; 3] = [TAKEN, DIMENSIONS, DURATION];
    /// The theme icon a place's row is drawn with (`EntryId::is_place`),
    /// `Value::Text`: a root of the Folders pane, its place's (Home's, a
    /// drive's, a server's; ADR-154). A folder's own icon too, the one its
    /// user gave it, read from its `.directory` as Dolphin writes it
    /// ([`crate::folder_icon`], ADR-156): a theme's name or a picture's
    /// absolute path, drawn where the folder is no place (a place's own
    /// icon comes first, as the sidebar draws it).
    pub const ICON: &str = "icon";
    /// How many files a place holds (`EntryId::is_place`), `Value::UInt`:
    /// what its row says where a folder's size would be, and what sorting
    /// by size orders places by. A place's is known when it is listed.
    pub const FILES: &str = "files";
    /// The tag a place of a tag location stands for, `Value::Text`, its
    /// full name (`Places/France`): what its color and its menu are of.
    pub const PLACE_TAG: &str = "place_tag";
    /// What a tag's place is drawn as where it is not by its own name
    /// (`tag_labels`, ADR-175), `Value::Text`: said as it is listed, for
    /// the window ([`super::Entry::drawn_name`]). Its name stays the tag's.
    pub const PLACE_LABEL: &str = "place_label";
    /// What a place is, in its provider's words, `Value::Text`: the Type
    /// column's ("Tag", "Field" for a category holding one tag at a time).
    /// A place without one is a "Place".
    pub const PLACE_KIND: &str = "place_kind";
    /// A few of the pictures a place holds, what the grid draws on its
    /// tile: a `Value::List` of one `Value::List` each, its path
    /// (`Value::Text`), device and inode (`Value::UInt`) and modification
    /// time (`Value::Time`), what a thumbnail is asked with.
    pub const PLACE_PICTURES: &str = "place_pictures";
    /// When a file of the trash was put there, `Value::Time`, as its
    /// `.trashinfo` says.
    pub const TRASHED: &str = "trashed";
    /// The folder a file of the trash was put there from, where restoring
    /// it puts it back: `Value::Text`, its path, for showing.
    pub const TRASHED_FROM: &str = "trashed_from";
    /// Asked for and not read (`ListingEvent::Unreadable`: a folder that
    /// cannot be opened, a stat refused), `Value::Bool(true)`: the entry
    /// is answered, so nothing waits for it, and nothing is known of it.
    /// A stat that succeeds later replaces it with what it read.
    pub const UNREAD: &str = "unread";
}

/// `key` as one shared `Arc`: the same few keys are set on every entry
/// hydrated, and allocating each anew cost a few hundred bytes an entry.
/// Each thread keeps those it asked for (a few dozen at most): a search's
/// walkers set them on every match at once, and the one lock they all read
/// was a cache line handed between them for each key of each entry.
fn interned(key: &str) -> Arc<str> {
    thread_local! {
        static SEEN: std::cell::RefCell<crate::hashing::Set<Arc<str>>> =
            std::cell::RefCell::default();
    }
    if let Some(known) = SEEN.with_borrow(|seen| seen.get(key).cloned()) {
        return known;
    }
    let known = interned_by_all(key);
    SEEN.with_borrow_mut(|seen| seen.insert(Arc::clone(&known)));
    known
}

/// `key` as the one `Arc` every thread shares: read-locked once a key was
/// seen.
fn interned_by_all(key: &str) -> Arc<str> {
    static KEYS: std::sync::LazyLock<parking_lot::RwLock<crate::hashing::Set<Arc<str>>>> =
        std::sync::LazyLock::new(Default::default);
    if let Some(known) = KEYS.read().get(key) {
        return Arc::clone(known);
    }
    let mut keys = KEYS.write();
    if let Some(known) = keys.get(key) {
        return Arc::clone(known);
    }
    let key: Arc<str> = Arc::from(key);
    keys.insert(Arc::clone(&key));
    key
}

/// The keys a metadata bag holds, sorted: one for every bag holding the
/// same keys, never freed. A folder's entries hold the same few keys, and a
/// map of its own for each (its keys beside its fields, a node with room
/// for eleven) was most of what an entry weighed (ADR-166, Built): each
/// keeps its values alone, in the order of its shape's keys. The shapes
/// are as few as the sets of keys entries hold together, kept for good as
/// the keys are (`interned`).
#[derive(PartialEq, Eq, Hash)]
struct Shape {
    keys: &'static [Arc<str>],
}

static NO_KEYS: Shape = Shape { keys: &[] };

impl Shape {
    /// Where `key` is, or would be.
    fn find(&self, key: &str) -> Result<usize, usize> {
        self.keys.binary_search_by(|k| k.as_ref().cmp(key))
    }

    /// This shape with `key` (interned) at `at`, which `find` gave.
    fn with(&'static self, at: usize, key: &Arc<str>) -> &'static Shape {
        thread_local! {
            // Each thread's steps from a shape by a key: hydrating an
            // entry takes the same steps as the one before it.
            static STEPS: std::cell::RefCell<crate::hashing::Map<(usize, usize), &'static Shape>> =
                std::cell::RefCell::default();
        }
        let step = (
            std::ptr::from_ref(self) as usize,
            Arc::as_ptr(key).cast::<u8>() as usize,
        );
        if let Some(known) = STEPS.with_borrow(|steps| steps.get(&step).copied()) {
            return known;
        }
        let mut keys = Vec::with_capacity(self.keys.len() + 1);
        keys.extend_from_slice(&self.keys[..at]);
        keys.push(Arc::clone(key));
        keys.extend_from_slice(&self.keys[at..]);
        let shape = Shape::of(keys);
        STEPS.with_borrow_mut(|steps| steps.insert(step, shape));
        shape
    }

    /// This shape without its key at `at`.
    fn without(&'static self, at: usize) -> &'static Shape {
        let mut keys = self.keys.to_vec();
        keys.remove(at);
        Shape::of(keys)
    }

    /// The one shape of these keys, sorted and interned: made the first
    /// time they are asked for.
    fn of(keys: Vec<Arc<str>>) -> &'static Shape {
        static SHAPES: std::sync::LazyLock<
            parking_lot::RwLock<crate::hashing::Map<&'static [Arc<str>], &'static Shape>>,
        > = std::sync::LazyLock::new(Default::default);
        if keys.is_empty() {
            return &NO_KEYS;
        }
        if let Some(known) = SHAPES.read().get(keys.as_slice()) {
            return known;
        }
        let mut shapes = SHAPES.write();
        if let Some(known) = shapes.get(keys.as_slice()) {
            return known;
        }
        let keys: &'static [Arc<str>] = Box::leak(keys.into_boxed_slice());
        let shape: &'static Shape = Box::leak(Box::new(Shape { keys }));
        shapes.insert(keys, shape);
        shape
    }
}

/// The metadata bag. Keys are sorted for deterministic serialization.
#[derive(Clone)]
pub struct Metadata {
    /// Its keys, shared with every bag holding the same.
    shape: &'static Shape,
    /// Its fields, one for each of its shape's keys, in their order.
    values: Box<[Field]>,
    /// The metadata providers ran over it (`MetadataProviders::fill`): what
    /// its row needs beyond a stat is known (its tags, its rating, what is
    /// beside it). A stat alone, as a search's walk makes, leaves it unset
    /// (`is_filled`). This process's reading of it: never said.
    filled: bool,
}

impl Default for Metadata {
    fn default() -> Self {
        Metadata {
            shape: &NO_KEYS,
            values: Box::default(),
            filled: false,
        }
    }
}

impl PartialEq for Metadata {
    fn eq(&self, other: &Self) -> bool {
        // A shape is the one of its keys: the same keys, the same shape.
        std::ptr::eq(self.shape, other.shape)
            && self.values == other.values
            && self.filled == other.filled
    }
}

impl std::fmt::Debug for Metadata {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        struct Fields<'a>(&'a Metadata);
        impl std::fmt::Debug for Fields<'_> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_map().entries(self.0.iter()).finish()
            }
        }
        f.debug_struct("Metadata")
            .field("fields", &Fields(self))
            .field("filled", &self.filled)
            .finish_non_exhaustive()
    }
}

/// How a metadata bag is said: its fields by key, as a map of them said it
/// before bags shared their keys.
#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename = "Metadata")]
#[schemars(rename = "Metadata")]
struct MetadataSaid {
    fields: BTreeMap<Arc<str>, Field>,
}

impl Serialize for Metadata {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        struct Fields<'a>(&'a Metadata);
        impl Serialize for Fields<'_> {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_map(self.0.iter())
            }
        }
        let mut said = serializer.serialize_struct("Metadata", 1)?;
        said.serialize_field("fields", &Fields(self))?;
        said.end()
    }
}

impl<'de> Deserialize<'de> for Metadata {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let said = MetadataSaid::deserialize(deserializer)?;
        let mut metadata = Metadata::default();
        for (key, field) in said.fields {
            metadata.put(&interned(&key), field);
        }
        Ok(metadata)
    }
}

impl schemars::JsonSchema for Metadata {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        MetadataSaid::schema_name()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        MetadataSaid::json_schema(generator)
    }
}

impl Metadata {
    pub fn get(&self, key: &str) -> Option<&Field> {
        let at = self.shape.find(key).ok()?;
        Some(&self.values[at])
    }

    pub fn value(&self, key: &str) -> Option<&Value> {
        self.get(key).map(|f| &f.value)
    }

    fn contains_key(&self, key: &str) -> bool {
        self.shape.find(key).is_ok()
    }

    /// Set `key`'s field. The key is interned (`interned`): every entry of
    /// a folder of 100 000 holds its keys without a copy of each name, in
    /// the shape it shares with the others.
    pub fn set(&mut self, key: impl AsRef<str>, value: Value, provenance: Provenance) {
        let key = key.as_ref();
        match self.shape.find(key) {
            Ok(at) => self.values[at] = Field { value, provenance },
            Err(at) => self.insert(at, &interned(key), Field { value, provenance }),
        }
    }

    /// Set the field of `key`, interned.
    fn put(&mut self, key: &Arc<str>, field: Field) {
        match self.shape.find(key) {
            Ok(at) => self.values[at] = field,
            Err(at) => self.insert(at, key, field),
        }
    }

    /// Add `key`, interned, at `at` (where `find` would put it): its values
    /// grow by one, exactly, as an entry hydrated is never given more.
    fn insert(&mut self, at: usize, key: &Arc<str>, field: Field) {
        self.shape = self.shape.with(at, key);
        let mut values = std::mem::take(&mut self.values).into_vec();
        values.reserve_exact(1);
        values.insert(at, field);
        self.values = values.into_boxed_slice();
    }

    pub fn remove(&mut self, key: &str) -> Option<Field> {
        let at = self.shape.find(key).ok()?;
        self.shape = self.shape.without(at);
        let mut values = std::mem::take(&mut self.values).into_vec();
        let field = values.remove(at);
        self.values = values.into_boxed_slice();
        Some(field)
    }

    /// Merge `other` into `self`, overwriting fields present in both.
    pub fn merge(&mut self, other: Metadata) {
        if self.values.is_empty() {
            self.shape = other.shape;
            self.values = other.values;
        } else {
            for (key, field) in other.shape.keys.iter().zip(other.values) {
                self.put(key, field);
            }
        }
        self.filled |= other.filled;
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Field)> {
        self.shape
            .keys
            .iter()
            .map(AsRef::as_ref)
            .zip(self.values.iter())
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Whether its size and dates are known: a stat populated it (size is
    /// always set by stat), or, for a place, its provider (which counts
    /// its files), or it could not be read (`is_unread`). What weighs or
    /// dates a file asks this; what needs its tags, its rating or what is
    /// beside it asks `is_filled`, which a stat alone does not make.
    pub fn is_hydrated(&self) -> bool {
        self.contains_key(keys::SIZE) || self.contains_key(keys::FILES) || self.is_unread()
    }

    /// Whether everything its row says is known: the metadata providers
    /// ran over it (`MetadataProviders::fill`, after the stat), or for a
    /// place its provider counted it, or it could not be read. What asks
    /// for an entry to be read (a view for its rows, Properties, a lens, a
    /// test of its tags) asks this: a search's hit, stat-ed by its walk,
    /// is hydrated and not yet filled, and is asked for like any other.
    pub fn is_filled(&self) -> bool {
        self.filled || self.contains_key(keys::FILES) || self.is_unread()
    }

    /// The metadata providers ran over it.
    pub fn mark_filled(&mut self) {
        self.filled = true;
    }

    /// Whether it was asked for and could not be read (`keys::UNREAD`):
    /// hydrated, yet nothing is known of the file: what a test of its
    /// size, dates or tags asks stays unknown.
    pub fn is_unread(&self) -> bool {
        self.contains_key(keys::UNREAD)
    }
}

/// Where a link leads, followed to the end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkTarget {
    /// What is there.
    pub kind: EntryKind,
    /// The file there.
    pub id: FileId,
    /// Where it is, absolute and through every link of a chain: what is
    /// read to show the link (`Entry::content`), and whose name says its
    /// type (`Entry::type_name`). `None` in the rare case the path could
    /// not be resolved though what is there could be reached.
    pub path: Option<PathBuf>,
}

/// One entry of a listing.
///
/// An entry keeps what its source read: its name, its kind, where a link
/// leads, its hidden marks, its metadata. What follows from those is a
/// method (`is_dir`, `opens`, `type_name`, `content`, `is_package`), never
/// a field: about twenty places make entries, in several crates, and a
/// field worked out from the others would have to be set right by each
/// of them, and again at each rename. The one exception is core's own
/// `NameKey`, private, which the listing works out again when it is
/// missing.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: EntryId,
    pub name: OsString,
    /// What the entry is itself: a link is `Symlink`, whatever it leads to.
    pub kind: EntryKind,
    /// What a link leads to, followed to the end: `None` for a link that
    /// leads nowhere (its target missing, a loop, a folder we may not
    /// enter) and for anything that is not a link. Read when the entry is
    /// listed or stat-ed, so a link to a folder sorts, shows and opens as
    /// one from its first row.
    pub target: Option<LinkTarget>,
    pub metadata: Metadata,
    /// Hidden by the system's own mark: Windows' hidden attribute, a
    /// Mac's `UF_HIDDEN` flag. Read where the listing or a stat says it;
    /// a name starting with a dot hides too ([`Entry::is_hidden`]).
    pub hidden: bool,
    /// Inside a hidden folder below the place listing it: set by a
    /// location that lists files of many folders (a tag's place), never by
    /// a stat, which keeps it. Hidden as the folder is
    /// ([`Entry::is_hidden`]), so the place shows with hidden files off
    /// what a search without `hidden:true` would find (ADR-125).
    pub in_hidden_folder: bool,
    /// Its name's order key, worked out as its provider sends it.
    pub(crate) name_key: NameKey,
}

/// The order key of an entry's name (`collate::sort_key`, by the region's
/// collation), worked out as the provider sends it (`EventSink::send`): a
/// few names on the sender's thread, a batch of 64 or more on a
/// scheduler's worker while the provider reads on, its place in the stream
/// kept; never on the window's thread as the listing takes it. About 0.36
/// µs a name in English, 36 ms a hundred thousand. A cache of the name,
/// never part of what an entry is: equal whatever it holds, and taken by
/// the listing.
#[derive(Clone, Default)]
pub(crate) struct NameKey(pub(crate) Option<Box<[u8]>>);

impl PartialEq for NameKey {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for NameKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NameKey")
    }
}

impl Entry {
    pub fn new(id: EntryId, name: impl Into<OsString>, kind: EntryKind) -> Self {
        Entry {
            id,
            name: name.into(),
            kind,
            target: None,
            metadata: Metadata::default(),
            hidden: false,
            in_hidden_folder: false,
            name_key: NameKey::default(),
        }
    }

    /// The file this entry names (`EntryId::file`).
    pub fn file(&self) -> FileId {
        self.id.file
    }

    /// The name it is shown and ordered by: what the system shows the
    /// folder as, where it names it (`Desktop` shown "Bureau", ADR-139, 16:
    /// [`crate::folder_names`]), else its name. A path, an edit, a copy, a
    /// rename and Properties take [`Entry::name`].
    pub fn shown_name(&self) -> &OsStr {
        match crate::folder_names::of(self.file()) {
            Some(shown) => OsStr::new(shown),
            None => &self.name,
        }
    }

    /// The name it is drawn and found by as it is typed: a tag's place by
    /// the label the user's dictionaries give it (ADR-175), any other as
    /// [`Entry::shown_name`]. It is ordered by the latter: a label may
    /// change while it is listed.
    pub fn drawn_name(&self) -> &OsStr {
        let label = self
            .is_place()
            .then(|| self.metadata.value(keys::PLACE_LABEL)?.as_str())
            .flatten();
        label.map_or_else(|| self.shown_name(), OsStr::new)
    }

    /// The file this entry's size is of, and that size (`keys::SIZE`): a
    /// link's target's, as a listing sizes it. `None` for a folder, a
    /// package included, whose own size says nothing of what it holds,
    /// and before a stat.
    pub fn weighed(&self) -> Option<(FileId, u64)> {
        if self.is_folder_on_disk() {
            return None;
        }
        let size = self.metadata.value(keys::SIZE).and_then(Value::as_u64)?;
        Some((self.target.as_ref().map_or(self.file(), |t| t.id), size))
    }

    /// Whether the entry is left out while hidden files are: its name
    /// starts with a dot, the system marks it hidden, or the place listing
    /// it found it inside a hidden folder.
    pub fn is_hidden(&self) -> bool {
        self.hidden || self.in_hidden_folder || self.name.as_encoded_bytes().starts_with(b".")
    }

    /// Whether it is hidden though its name does not say so: by the
    /// system's mark or a hidden folder it is in, its name not starting
    /// with a dot. What a view marks it for (`icons::Marks`), and a screen
    /// reader hears: a dot at its name's start says it already.
    pub fn hidden_unsaid(&self) -> bool {
        (self.hidden || self.in_hidden_folder) && !self.name.as_encoded_bytes().starts_with(b".")
    }

    pub fn name_str(&self) -> std::borrow::Cow<'_, str> {
        self.name.to_string_lossy()
    }

    /// Whether the entry is a place, no file: see `EntryId::is_place`.
    pub fn is_place(&self) -> bool {
        self.id.is_place()
    }

    /// Whether the entry is shown and opens as a folder: a directory, or a
    /// link that leads to one, unless it is a package (`is_package`).
    /// Everything shown and navigated asks this; what the entry is on disk
    /// (what an operation acts on) is `kind`, and whether it holds
    /// entries, a package's included, `is_folder_on_disk`.
    pub fn is_dir(&self) -> bool {
        self.is_folder_on_disk() && !self.names_a_package()
    }

    /// Whether the entry is a package (ADR-158, `crate::package`): a
    /// folder, or a link to one, that the system shows and opens as one
    /// file (a Mac's application, an `.rtfd`), known by its name. It is
    /// shown as a file, typed as the system's package (`typed`), opened by
    /// the system's opener, and has nothing read to show it (`content`);
    /// its size is a folder's, counted when asked.
    pub fn is_package(&self) -> bool {
        self.is_folder_on_disk() && self.names_a_package()
    }

    /// Whether the entry holds entries on disk: a directory, or a link
    /// that leads to one, a package included. What sizes, counts and
    /// walks ask; what is shown and opened asks `is_dir`.
    pub fn is_folder_on_disk(&self) -> bool {
        self.opens() == EntryKind::Directory
    }

    /// Whether the name that types the entry names a package. A place (a
    /// tag's, a server's) is named by people, never a package.
    fn names_a_package(&self) -> bool {
        !self.is_place() && crate::package::named(self.type_name())
    }

    /// Whether the user Skwir runs as may run it (ADR-159): a file, or a
    /// link to one, whose mode, owner and group, as it was stat-ed (a
    /// link's are its target's), give them its run bit. False for a
    /// folder, a package, a special file, an entry not stat-ed yet, and
    /// where users are not numbers (Windows, where a program is what Open
    /// runs). Whether it is a program its type says, apart.
    pub fn may_run(&self) -> bool {
        if self.opens() != EntryKind::File || self.is_package() {
            return false;
        }
        let number = |key| {
            let n = self.metadata.value(key).and_then(Value::as_u64)?;
            u32::try_from(n).ok()
        };
        let (Some(mode), Some(uid), Some(gid)) =
            (number(keys::MODE), number(keys::UID), number(keys::GID))
        else {
            return false;
        };
        crate::op::me().is_some_and(|me| me.may_run(mode, uid, gid))
    }

    /// What the entry opens as: a link's target's kind (`Symlink` for a
    /// link that leads nowhere), the entry's own otherwise.
    pub fn opens(&self) -> EntryKind {
        self.target.as_ref().map_or(self.kind, |target| target.kind)
    }

    /// How the entry is typed (`Typed`): what it is whatever its name, a
    /// package by its name, or a file by its name. What types an entry
    /// asks this, or carries it past a lock, never `inode_type` and
    /// `type_name` apart, which take a package for a file.
    pub fn typed(&self) -> Typed {
        if self.is_package() {
            return Typed::Package(self.type_name().to_owned());
        }
        match self.inode_type() {
            Some(inode) => Typed::Inode(inode),
            None => Typed::Name(self.type_name().to_owned()),
        }
    }

    /// The MIME type the entry has whatever its name: a folder, a pipe,
    /// a device (or a link to one), a link that leads nowhere
    /// (`inode/symlink`). `None` for a file or a package, whose name says
    /// its type (`type_name`); [`typed`](Self::typed) tells them apart.
    pub fn inode_type(&self) -> Option<&'static str> {
        match self.opens() {
            EntryKind::Symlink => Some("inode/symlink"),
            EntryKind::Directory if self.names_a_package() => None,
            kind => kind.inode_type(),
        }
    }

    /// The name that says what type of file this is: a link's target's,
    /// since a link opens what it leads to; the entry's own otherwise.
    /// Never type an entry by `name`.
    pub fn type_name(&self) -> &OsStr {
        self.target
            .as_ref()
            .and_then(|target| target.path.as_deref()?.file_name())
            .unwrap_or(&self.name)
    }

    /// What is read to show this entry, which is at `own`: what a link
    /// leads to, with its own identity (a reference resolves only to the
    /// file it names), the entry itself otherwise. A preview or a
    /// thumbnail is asked of it; an operation acts on the entry at `own`,
    /// the link. `None` when there is nothing to read: a link that leads
    /// nowhere, a pipe, a socket or a device (`EntryKind::is_special`), a
    /// package (shown as one file, read as none).
    pub fn content(&self, own: &Path) -> Option<crate::op::EntryRef> {
        let opens = self.opens();
        if opens == EntryKind::Symlink || opens.is_special() || self.is_package() {
            return None;
        }
        Some(match &self.target {
            // A link's link count is its target's, as stat-ed.
            Some(LinkTarget {
                id,
                kind,
                path: Some(path),
            }) => crate::op::EntryRef::new(*id, path.clone())
                .with_only_name(*kind == EntryKind::Directory || self.links() == Some(1)),
            _ => crate::op::EntryRef::new(self.file(), own).with_only_name(self.is_only_name()),
        })
    }

    /// The identity of what is read to show this entry, its path aside
    /// ([`Entry::content`]'s): a link's target's, the entry's own
    /// otherwise; `None` where nothing is read, a link not followed yet
    /// among them. What tells the lane of work reading it from memory
    /// (`fs::reach::Reads::File`, `Scheduler::split_reading`), never a
    /// link's own identity: a link is on its folder's volume, whatever it
    /// leads to.
    pub fn content_file(&self) -> Option<FileId> {
        let opens = self.opens();
        if opens == EntryKind::Symlink || opens.is_special() || self.is_package() {
            return None;
        }
        Some(match &self.target {
            Some(LinkTarget {
                id, path: Some(_), ..
            }) => *id,
            _ => self.file(),
        })
    }

    /// Whether this entry is its file's one name, as far as is known: a
    /// folder always is (no folder has two), a file once stat-ed when its
    /// link count is one. A link's own count is not known (what is read
    /// is its target's), nor one not stat-ed yet: no.
    pub fn is_only_name(&self) -> bool {
        match self.kind {
            EntryKind::Directory => true,
            EntryKind::Symlink | EntryKind::Unknown => false,
            _ => self.links() == Some(1),
        }
    }

    /// The link count a stat read (of a link, its target's).
    fn links(&self) -> Option<u64> {
        match self.metadata.value(keys::NLINK) {
            Some(Value::UInt(n)) => Some(*n),
            _ => None,
        }
    }

    /// Whether the entry is a link, resolved or not.
    pub fn is_link(&self) -> bool {
        self.kind == EntryKind::Symlink
    }

    /// A link whose target is missing (or cannot be reached).
    pub fn is_broken_link(&self) -> bool {
        self.is_link() && self.target.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_whose_mount_made_its_number_up_is_kept_by_its_path() {
        let lasting = FileId::new(5, 7);
        assert_eq!(
            serde_json::to_value(lasting).unwrap(),
            serde_json::json!({ "dev": 5, "ino": 7 })
        );
        let made_up = FileId::new(6, 7);
        crate::fs::reach::pretend_made_up(6, 1 << 40);
        assert!(lasting.lasts() && !made_up.lasts());
        let path = Path::new("/srv/it's here.txt");
        assert_eq!(lasting.kept_as(path), b"5:7");
        assert_eq!(made_up.kept_as(path), b"path:/srv/it's here.txt");
    }

    /// A name starting with a dot says it is hidden; only what is hidden
    /// otherwise (the system's mark, a hidden folder it is in) is not said.
    #[test]
    fn what_hides_an_entry_besides_its_name_is_unsaid() {
        let named = |name: &str| {
            Entry::new(
                EntryId {
                    file: FileId::new(1, 1),
                    at: 0,
                },
                name,
                EntryKind::File,
            )
        };
        let dot = named(".bashrc");
        assert!(dot.is_hidden() && !dot.hidden_unsaid());
        let mut marked = named("desktop.ini");
        marked.hidden = true;
        assert!(marked.is_hidden() && marked.hidden_unsaid());
        let mut below = named("settings.json");
        below.in_hidden_folder = true;
        assert!(below.is_hidden() && below.hidden_unsaid());
        let mut both = named(".DS_Store");
        both.hidden = true;
        assert!(both.is_hidden() && !both.hidden_unsaid(), "its dot says it");
        assert!(!named("notes.txt").is_hidden() && !named("notes.txt").hidden_unsaid());
    }

    /// The user may run a file by the run bit of their own class, as
    /// stat-ed (ADR-159): the owner's for theirs, the group's for a group
    /// of theirs, the others' else; never a folder, nor what was not
    /// stat-ed. Root runs what has any run bit.
    #[cfg(unix)]
    #[test]
    fn the_user_may_run_a_file_by_their_classs_run_bit() {
        let me = crate::op::me().unwrap();
        let mine = me.groups[0];
        // A group they are not in, a user they are not.
        let strangers = (1..u32::MAX).find(|g| !me.groups.contains(g)).unwrap();
        let someone = if me.uid == 4242 { 4243 } else { 4242 };
        let file = |mode: u32, uid: u32, gid: u32, kind: EntryKind| {
            let mut e = Entry::new(
                EntryId {
                    file: FileId::new(1, 1),
                    at: 0,
                },
                "run me",
                kind,
            );
            let p = Provenance::Filesystem;
            e.metadata
                .set(keys::MODE, Value::UInt(u64::from(mode)), p.clone());
            e.metadata
                .set(keys::UID, Value::UInt(u64::from(uid)), p.clone());
            e.metadata.set(keys::GID, Value::UInt(u64::from(gid)), p);
            e
        };
        let regular = 0o100_000;
        assert!(file(regular | 0o755, me.uid, mine, EntryKind::File).may_run());
        assert!(file(regular | 0o750, someone, mine, EntryKind::File).may_run());
        assert!(file(regular | 0o701, someone, strangers, EntryKind::File).may_run());
        assert!(!file(0o40_755, me.uid, mine, EntryKind::Directory).may_run());
        let unread = Entry::new(
            EntryId {
                file: FileId::new(1, 2),
                at: 0,
            },
            "unread",
            EntryKind::File,
        );
        assert!(!unread.may_run(), "nothing known of its mode");
        if !me.root {
            assert!(!file(regular | 0o644, me.uid, mine, EntryKind::File).may_run());
            // The owner's bit alone counts for the owner.
            assert!(!file(regular | 0o611, me.uid, mine, EntryKind::File).may_run());
            assert!(!file(regular | 0o770, someone, strangers, EntryKind::File).may_run());
        }
    }

    fn sized(file: u64, at: u64, size: u64, kind: EntryKind) -> Entry {
        let mut e = Entry::new(
            EntryId {
                file: FileId::new(1, file),
                at,
            },
            format!("{file}-{at}"),
            kind,
        );
        e.metadata
            .set(keys::SIZE, Value::UInt(size), Provenance::Filesystem);
        e
    }

    /// Two names of one file, and a link to it, weigh the file once; a
    /// folder's own size is no weight (ADR-049).
    #[test]
    fn what_entries_weigh_counts_each_file_once() {
        let a = sized(1, 1, 100, EntryKind::File);
        let b = sized(1, 2, 100, EntryKind::File);
        let other = sized(2, 1, 50, EntryKind::File);
        let folder = sized(3, 1, 4096, EntryKind::Directory);
        let mut link = sized(4, 1, 100, EntryKind::Symlink);
        link.target = Some(LinkTarget {
            kind: EntryKind::File,
            id: a.file(),
            path: None,
        });
        assert_eq!(weight([&a, &b, &other, &folder, &link]), 150);
        assert_eq!(weight([&other]), 50);
    }

    /// Deleting a name of a file frees nothing while another name of it
    /// is kept: told from the link counts the listing has (ADR-049).
    #[test]
    fn what_a_deletion_keeps_is_told_by_link_counts() {
        let linked = |at: u64| {
            let mut e = sized(1, at, 100, EntryKind::File);
            e.metadata
                .set(keys::NLINK, Value::UInt(2), Provenance::Filesystem);
            e
        };
        let (a, b) = (linked(1), linked(2));
        let mut alone = sized(2, 1, 50, EntryKind::File);
        alone
            .metadata
            .set(keys::NLINK, Value::UInt(1), Provenance::Filesystem);
        let kept = kept_by_other_names([&a, &alone]).unwrap();
        assert_eq!(
            kept,
            Kept {
                files: 1,
                bytes: 100
            }
        );
        assert_eq!(
            kept.words().map(|words| words.english()).as_deref(),
            Some("1 file has names elsewhere: the disk keeps its 100\u{a0}B")
        );
        assert_eq!(
            kept_by_other_names([&a, &b, &alone]).unwrap().words(),
            None,
            "every name goes"
        );
        let unknown = sized(3, 1, 10, EntryKind::File);
        assert_eq!(
            kept_by_other_names([&a, &unknown]),
            None,
            "a count not known"
        );
    }

    /// A package is a folder on disk shown and opened as a file, typed by
    /// its name, with nothing read to show it and no weight of its own; a
    /// link to one is one too, by its target's name (ADR-158).
    #[test]
    fn a_package_is_a_folder_shown_as_a_file() {
        crate::package::stand_in();
        let app = sized(1, 1, 4096, EntryKind::Directory);
        let app = Entry {
            name: "Ünïcode Mail.app".into(),
            ..app
        };
        assert!(app.is_package() && !app.is_dir() && app.is_folder_on_disk());
        assert_eq!(app.inode_type(), None, "typed by its name");
        assert_eq!(
            app.content(Path::new("/Applications/Ünïcode Mail.app")),
            None
        );
        assert_eq!(weight([&app]), 0, "a folder's own size is no weight");
        assert_eq!(kept_by_other_names([&app]).unwrap().files, 0);
        assert!(
            !crate::location::SortKey::Size.applies_to(&app),
            "sized as a folder is"
        );
        assert!(
            crate::location::SortKey::Extension.applies_to(&app),
            "its extension a type"
        );

        let mut link = sized(2, 1, 4096, EntryKind::Symlink);
        link.name = "mail".into();
        link.target = Some(LinkTarget {
            kind: EntryKind::Directory,
            id: app.file(),
            path: Some("/Applications/Ünïcode Mail.app".into()),
        });
        assert!(link.is_package() && !link.is_dir());
        let mut named_like_one = link.clone();
        named_like_one.name = "Mail.app".into();
        named_like_one.target.as_mut().unwrap().path = Some("/srv/mail".into());
        assert!(
            named_like_one.is_dir(),
            "typed by its target's name, not its own"
        );

        let file = Entry {
            kind: EntryKind::File,
            ..app.clone()
        };
        assert!(
            !file.is_package() && !file.is_folder_on_disk(),
            "a file named so"
        );
        let folder = Entry {
            name: "Mail".into(),
            ..app.clone()
        };
        assert!(folder.is_dir() && !folder.is_package());
        assert_eq!(folder.inode_type(), Some("inode/directory"));
        let place = Entry {
            id: EntryId::place(7),
            ..app.clone()
        };
        assert!(place.is_dir() && !place.is_package(), "a tag named so");

        // Typed as a package, never as a file of its name; a walk without
        // an entry types what it found alike.
        let name = OsStr::new("Ünïcode Mail.app");
        assert_eq!(app.typed(), Typed::Package(name.into()));
        assert_eq!(link.typed(), Typed::Package(name.into()));
        assert_eq!(file.typed(), Typed::Name(name.into()));
        assert!(folder.typed().is_folder() && !app.typed().is_folder());
        assert_eq!(place.typed(), Typed::Inode("inode/directory"));
        assert_eq!(Typed::of(EntryKind::Directory, name), app.typed());
        assert_eq!(Typed::of(EntryKind::File, name), file.typed());
        assert_eq!(
            Typed::of(EntryKind::Symlink, name),
            Typed::Inode("inode/symlink")
        );
        assert_eq!(app.typed().name(), Some(name));
        assert_eq!(folder.typed().name(), None);
    }
}
