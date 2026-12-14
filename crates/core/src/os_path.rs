//! Paths and file names that cross the command surface without loss.
//!
//! JSON strings are Unicode, file names are bytes. A path that is valid
//! UTF-8 serializes as a plain string, which is what every caller writes by
//! hand; any other path serializes as `{"bytes": [..]}` so it round-trips
//! exactly instead of turning into U+FFFD or failing `serde_json::to_value`
//! (which `json!` unwraps). Both forms deserialize.
//!
//! Use [`PathArg`] as a command argument type, or `#[serde(with =
//! "skwir_core::os_path")]` on a `PathBuf` field, and never pass
//! `to_string_lossy()` where a path is expected.
//!
//! [`find_program`] is the one `PATH` lookup: plugins, platform adapters and
//! requirement probes all use it, so "installed" means the same everywhere.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Repr<'a> {
    Text(Cow<'a, str>),
    Bytes { bytes: Cow<'a, [u8]> },
}

fn to_repr(s: &OsStr) -> Repr<'_> {
    match s.to_str() {
        Some(text) => Repr::Text(Cow::Borrowed(text)),
        None => Repr::Bytes {
            bytes: Cow::Borrowed(os_bytes(s)),
        },
    }
}

#[cfg(unix)]
fn os_bytes(s: &OsStr) -> &[u8] {
    use std::os::unix::ffi::OsStrExt;
    s.as_bytes()
}

#[cfg(not(unix))]
fn os_bytes(s: &OsStr) -> &[u8] {
    s.as_encoded_bytes()
}

#[cfg(unix)]
// Infallible here; the non-Unix twin can fail and callers see one signature.
#[allow(clippy::unnecessary_wraps)]
fn decode_bytes(bytes: Vec<u8>) -> Result<OsString, String> {
    use std::os::unix::ffi::OsStringExt;
    Ok(OsString::from_vec(bytes))
}

#[cfg(not(unix))]
fn decode_bytes(bytes: Vec<u8>) -> Result<OsString, String> {
    #[cfg(windows)]
    if let Some(units) = wtf8_units(&bytes) {
        return Ok(std::os::windows::ffi::OsStringExt::from_wide(&units));
    }
    String::from_utf8(bytes)
        .map(OsString::from)
        .map_err(|e| e.to_string())
}

/// A name or a path from bytes: those `OsStr::as_encoded_bytes` gave, or
/// those another program wrote (a `.trashinfo`, mountinfo, an index).
/// Exact on Unix, where a name is bytes, and on Windows, where it is
/// WTF-8 (UTF-8 that may hold the lone surrogates a Windows name can);
/// what is neither is read with what is not UTF-8 replaced.
pub fn from_bytes(bytes: Vec<u8>) -> OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        OsString::from_vec(bytes)
    }
    #[cfg(not(unix))]
    {
        #[cfg(windows)]
        if let Some(units) = wtf8_units(&bytes) {
            return std::os::windows::ffi::OsStringExt::from_wide(&units);
        }
        match String::from_utf8(bytes) {
            Ok(text) => OsString::from(text),
            Err(e) => OsString::from(String::from_utf8_lossy(e.as_bytes()).into_owned()),
        }
    }
}

/// [`from_bytes`] without a copy where it can: borrowed on Unix, and
/// elsewhere when the bytes are UTF-8.
pub fn from_bytes_ref(bytes: &[u8]) -> Cow<'_, OsStr> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Cow::Borrowed(OsStr::from_bytes(bytes))
    }
    #[cfg(not(unix))]
    match std::str::from_utf8(bytes) {
        Ok(text) => Cow::Borrowed(OsStr::new(text)),
        Err(_) => Cow::Owned(from_bytes(bytes.to_vec())),
    }
}

/// The UTF-16 units WTF-8 `bytes` stand for: UTF-8 in which a lone
/// surrogate (`U+D800` to `U+DFFF`, unpaired) may stand too, as Windows
/// names hold them. `None` for bytes that are not WTF-8: not UTF-8 so
/// extended, overlong, or a pair of surrogates written apart. Tested
/// everywhere.
#[cfg(any(windows, test))]
fn wtf8_units(bytes: &[u8]) -> Option<Vec<u16>> {
    let continued = |b: Option<&u8>| {
        b.filter(|b| (0x80..0xC0).contains(*b))
            .map(|b| u32::from(b & 0x3F))
    };
    let mut units: Vec<u16> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&lead) = bytes.get(i) {
        let (point, len) = match lead {
            0x00..0x80 => (u32::from(lead), 1),
            0xC2..0xE0 => (
                (u32::from(lead & 0x1F) << 6) | continued(bytes.get(i + 1))?,
                2,
            ),
            0xE0..0xF0 => {
                let point = (u32::from(lead & 0x0F) << 12)
                    | (continued(bytes.get(i + 1))? << 6)
                    | continued(bytes.get(i + 2))?;
                (point >= 0x800).then_some((point, 3))?
            }
            0xF0..0xF5 => {
                let point = (u32::from(lead & 0x07) << 18)
                    | (continued(bytes.get(i + 1))? << 12)
                    | (continued(bytes.get(i + 2))? << 6)
                    | continued(bytes.get(i + 3))?;
                ((0x1_0000..0x11_0000).contains(&point)).then_some((point, 4))?
            }
            _ => return None,
        };
        // A high surrogate then a low one is a character, written in four
        // bytes: written apart, they are not WTF-8. (A high surrogate last
        // came alone: a character's pair ends with its low one.)
        if (0xDC00..0xE000).contains(&point)
            && units.last().is_some_and(|u| (0xD800..0xDC00).contains(u))
        {
            return None;
        }
        if let Ok(unit) = u16::try_from(point) {
            units.push(unit);
        } else {
            let point = point - 0x1_0000;
            units.push(0xD800 | u16::try_from(point >> 10).ok()?);
            units.push(0xDC00 | u16::try_from(point & 0x3FF).ok()?);
        }
        i += len;
    }
    Some(units)
}

/// Serialize any `AsRef<OsStr>` (a `Path`, `PathBuf`, `OsString`) losslessly.
pub fn serialize<P: AsRef<OsStr>, S: Serializer>(path: &P, s: S) -> Result<S::Ok, S::Error> {
    to_repr(path.as_ref()).serialize(s)
}

/// Deserialize either a string or `{"bytes": [..]}` into a `PathBuf` or `OsString`.
pub fn deserialize<'de, P: From<OsString>, D: Deserializer<'de>>(d: D) -> Result<P, D::Error> {
    let os = match Repr::deserialize(d)? {
        Repr::Text(text) => OsString::from(text.into_owned()),
        Repr::Bytes { bytes } => decode_bytes(bytes.into_owned()).map_err(D::Error::custom)?,
    };
    Ok(P::from(os))
}

/// [`serialize`] and [`deserialize`] for an `Option` of a path or a name.
pub mod opt {
    use super::{Deserialize, Deserializer, OsStr, OsString, Serializer};

    /// # Errors
    /// The serializer's.
    #[allow(clippy::ref_option)]
    pub fn serialize<P: AsRef<OsStr>, S: Serializer>(
        path: &Option<P>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        match path {
            Some(path) => super::serialize(path, s),
            None => s.serialize_none(),
        }
    }

    /// # Errors
    /// The deserializer's.
    pub fn deserialize<'de, P: From<OsString>, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<P>, D::Error> {
        #[derive(Deserialize)]
        struct Wrapped(#[serde(deserialize_with = "super::deserialize")] OsString);
        Ok(Option::<Wrapped>::deserialize(d)?.map(|Wrapped(os)| P::from(os)))
    }
}

/// `#[serde(with = "crate::os_path::bytes")]` on a `Vec<u8>` that is
/// mostly text (what a trash says of an item): a string when it is UTF-8,
/// `{"bytes": [..]}` otherwise, as a path is written.
pub mod bytes {
    use super::{Cow, Deserialize, Deserializer, Repr, Serialize, Serializer};

    /// # Errors
    /// The serializer's.
    #[allow(clippy::ptr_arg)]
    pub fn serialize<S: Serializer>(bytes: &Vec<u8>, s: S) -> Result<S::Ok, S::Error> {
        match std::str::from_utf8(bytes) {
            Ok(text) => Repr::Text(Cow::Borrowed(text)),
            Err(_) => Repr::Bytes {
                bytes: Cow::Borrowed(bytes),
            },
        }
        .serialize(s)
    }

    /// # Errors
    /// The deserializer's.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        Ok(match Repr::deserialize(d)? {
            Repr::Text(text) => text.into_owned().into_bytes(),
            Repr::Bytes { bytes } => bytes.into_owned(),
        })
    }
}

/// [`bytes`] for an `Option<Vec<u8>>`.
pub mod bytes_opt {
    use super::{Deserialize, Deserializer, Serializer};

    /// # Errors
    /// The serializer's.
    #[allow(clippy::ref_option)]
    pub fn serialize<S: Serializer>(bytes: &Option<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
        match bytes {
            Some(bytes) => super::bytes::serialize(bytes, s),
            None => s.serialize_none(),
        }
    }

    /// # Errors
    /// The deserializer's.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<u8>>, D::Error> {
        #[derive(Deserialize)]
        struct Wrapped(#[serde(with = "super::bytes")] Vec<u8>);
        Ok(Option::<Wrapped>::deserialize(d)?.map(|Wrapped(bytes)| bytes))
    }
}

/// A path as a command argument or result: lossless in JSON, see the module docs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PathArg(pub PathBuf);

impl PathArg {
    pub fn into_inner(self) -> PathBuf {
        self.0
    }
}

impl std::ops::Deref for PathArg {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for PathArg {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl From<PathBuf> for PathArg {
    fn from(p: PathBuf) -> Self {
        Self(p)
    }
}

impl From<&Path> for PathArg {
    fn from(p: &Path) -> Self {
        Self(p.to_path_buf())
    }
}

impl From<&str> for PathArg {
    fn from(p: &str) -> Self {
        Self(PathBuf::from(p))
    }
}

impl From<PathArg> for PathBuf {
    fn from(p: PathArg) -> Self {
        p.0
    }
}

impl Serialize for PathArg {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        serialize(&self.0, s)
    }
}

impl<'de> Deserialize<'de> for PathArg {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        deserialize::<PathBuf, D>(d).map(Self)
    }
}

impl schemars::JsonSchema for PathArg {
    fn schema_name() -> Cow<'static, str> {
        "Path".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "A filesystem path. A path that is not valid UTF-8 is written as {\"bytes\": [..]}.",
            "anyOf": [
                { "type": "string" },
                {
                    "type": "object",
                    "properties": { "bytes": { "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 255 } } },
                    "required": ["bytes"]
                }
            ]
        })
    }
}

/// `path`, refused unless absolute: a path a command is given may come
/// from another process (`skwir cmd`, an agent, ADR-043), whose working
/// folder is not the window's.
///
/// # Errors
/// When `path` is relative.
pub fn absolute(path: &Path) -> anyhow::Result<&Path> {
    anyhow::ensure!(
        path.is_absolute(),
        crate::words!(
            os_path_not_absolute = "{ $path } is not an absolute path",
            path = path.display().to_string(),
            note = "Said to an agent or a script that gave a path relative to its own folder: the path as given."
        )
    );
    Ok(path)
}

/// The user's home folder: `$HOME`, else the system's account record.
/// The one reading of it, for `~`, Home in the sidebar and the trail, the
/// search's root, the terminal's start.
pub fn home() -> Option<PathBuf> {
    dirs::home_dir()
}

/// `path` as a person reads it: from `~` where it lies under the home
/// folder (`~/.config/x`; `~\AppData\x` on Windows, the system's
/// separator between every name), the home folder itself `~`, as shells
/// say it; else whole. The one way a path is said so, whoever draws it
/// (a row's detail, a tooltip, a heading, a printed column): never one
/// written by hand. `from_home_in` for a text that names paths. It is a
/// [`SaidPath`], which goes only where its controls are shown, never
/// obeyed.
pub fn from_home(path: &Path) -> SaidPath {
    from_home_given(path, home().as_deref())
}

/// [`from_home`] from `home`, the home folder read once by a caller saying
/// many paths (a listing's rows), or none.
pub fn from_home_given(path: &Path, home: Option<&Path>) -> SaidPath {
    SaidPath(match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => path.display().to_string(),
    })
}

/// A path said for a person ([`from_home`]), or an address a person reads
/// as one ([`SaidPath::address`]). Its bidirectional controls are shown
/// wherever it goes, never obeyed (ADR-139, 5): a folder `a` + U+202E +
/// `gpj.exe` never reads `aexe.jpg`, in a sentence, a row, a dialog that
/// asks before files are deleted. It goes only into what shows them:
/// - words, as a path (`Arg::Path`, by `From`: unquoted, isolated where
///   the window draws it);
/// - words drawn alone, a row's detail or a tooltip ([`SaidPath::alone`]);
/// - a string the window draws, a cell of a table or a list
///   ([`SaidPath::controls_shown`]);
/// - a field the person edits, which draws them itself and reads the text
///   back as a path (Save as: [`SaidPath::into_field`]).
///
/// It has no `Display`, gives no `String` by `From` or `Deref`: what reads
/// a path as data (a key, a comparison, a file written, a command's
/// argument) takes the `Path`, never this.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SaidPath(String);

impl SaidPath {
    /// The address of a folder on a server (`sftp://me@host/docs`), said
    /// where a local folder is said from `~`.
    pub fn address(location: &crate::Location) -> Self {
        SaidPath(location.to_string())
    }

    /// Drawn alone as words (a row's detail, a tooltip, a heading), as a
    /// name alone is (`Words::name_alone`): its controls shown as tags,
    /// isolated where the window draws it, nothing added.
    pub fn alone(self) -> crate::words::Words {
        crate::words::Words::name_alone(self.0)
    }

    /// As a string the window draws (a cell, a heading, a list's row, a
    /// printed column): its controls shown as tags
    /// (`words::shown_controls`), nothing else added. What it draws is
    /// what is read there, so it is also what a person's typing is matched
    /// against (Jump's rows).
    pub fn controls_shown(&self) -> String {
        crate::words::shown_controls(&self.0).into_owned()
    }

    /// The text a field the person edits holds (Save as's folder, the
    /// folders it offers): the path as written, its controls as they are,
    /// which the field draws as tags itself (`ui::input`), and which is
    /// read back as a path (`form::path`). Never drawn as a string
    /// elsewhere: that is [`SaidPath::controls_shown`].
    pub fn into_field(self) -> String {
        self.0
    }
}

impl From<SaidPath> for crate::words::Arg {
    fn from(said: SaidPath) -> Self {
        crate::words::Arg::Path(said.0)
    }
}

impl From<&SaidPath> for crate::words::Arg {
    fn from(said: &SaidPath) -> Self {
        crate::words::Arg::Path(said.0.clone())
    }
}

/// `text` (a message a program wrote, naming files by their whole path)
/// with each path under the home folder from `~`, as `from_home` says it:
/// words of the program's making, as written, their controls shown, never
/// obeyed, and isolated whole where the window draws them
/// (`Words::shown`), so that no name in them reorders the sentence they
/// are said in.
pub fn from_home_in(text: &str) -> crate::words::Words {
    let written = match home().filter(|home| home.parent().is_some()) {
        Some(home) => {
            let sep = std::path::MAIN_SEPARATOR;
            text.replace(&format!("{}{sep}", home.display()), &format!("~{sep}"))
        }
        None => text.to_owned(),
    };
    crate::words::Words::shown(crate::words::Words::as_written(written))
}

/// `std::fs::canonicalize`, the one way a path is made absolute and freed
/// of its links: on Windows without the `\\?\` the system puts before
/// it where the path reads the same without (`C:\…`, `\\server\share\…`),
/// so it compares, joins and shows as every other path does.
///
/// # Errors
/// As `std::fs::canonicalize`: nothing there, or a link that leads
/// nowhere.
pub fn canonical(path: impl AsRef<Path>) -> std::io::Result<PathBuf> {
    std::fs::canonicalize(path).map(plain)
}

/// A letter as a volume that tells no case apart compares it, as NTFS's
/// table of capitals does, near enough: by its capital where it has one
/// alone (`ß` is no `SS`).
fn capital(c: char) -> char {
    let mut up = c.to_uppercase();
    match (up.next(), up.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

/// Whether `a` and `b` are one name on a volume that tells no case apart
/// (Windows', a Mac's made by default): each letter by its [`capital`]. A
/// name that is no Unicode (a lone surrogate) by its ASCII letters alone.
pub fn same_name_any_case(a: &OsStr, b: &OsStr) -> bool {
    a == b
        || match (a.to_str(), b.to_str()) {
            (Some(a), Some(b)) => a.chars().map(capital).eq(b.chars().map(capital)),
            _ => a
                .as_encoded_bytes()
                .eq_ignore_ascii_case(b.as_encoded_bytes()),
        }
}

/// `path` as its system compares the names on its way, to be compared or
/// looked up as it is: on Windows and a Mac (as their volumes are made by
/// default) with no case told apart ([`same_name_any_case`]), a Mac's in
/// one Unicode form too (NFD: HFS+ keeps names so, and APFS takes either
/// form for the other); elsewhere byte for byte, as it is. What tells two
/// spellings of one place apart where nothing may be read: a plan's paths
/// and a folder shown (`fs::path_provider`).
pub fn as_compared(path: &Path) -> Cow<'_, Path> {
    #[cfg(windows)]
    {
        Cow::Owned(folded(path, false))
    }
    #[cfg(target_os = "macos")]
    {
        Cow::Owned(folded(path, true))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Cow::Borrowed(path)
    }
}

/// `path` with each name on its way (its drive or server too) as
/// [`same_name_any_case`] compares it, each letter by its [`capital`], in
/// NFD first where `nfd`. Tested everywhere.
#[cfg(any(windows, target_os = "macos", test))]
pub(crate) fn folded(path: &Path, nfd: bool) -> PathBuf {
    use std::path::Component;
    use unicode_normalization::UnicodeNormalization;
    path.components()
        .map(|part| match part {
            Component::Prefix(_) | Component::Normal(_) => {
                let name = part.as_os_str();
                match name.to_str() {
                    Some(text) if nfd => {
                        OsString::from(text.nfd().map(capital).collect::<String>())
                    }
                    Some(text) => OsString::from(text.chars().map(capital).collect::<String>()),
                    None => from_bytes(name.as_encoded_bytes().to_ascii_uppercase()),
                }
            }
            other => other.as_os_str().to_os_string(),
        })
        .collect()
}

/// `path` without the `\\?\` Windows puts before a path it resolved
/// (`canonical`, a handle's final path), where it reads the same
/// without; `path` itself elsewhere.
pub fn plain(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    if let Some(plain) = path.to_str().and_then(without_verbatim) {
        return PathBuf::from(plain);
    }
    path
}

/// A Windows path written `\\?\C:\…` or `\\?\UNC\server\…` as it
/// reads without the prefix, when it reads the same: shorter than
/// `MAX_PATH`, and no name the prefix let through that Windows would
/// read otherwise (`CON`, a trailing dot). Tested everywhere.
#[cfg(any(windows, test))]
fn without_verbatim(path: &str) -> Option<String> {
    let (plain, names) = if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        (format!(r"\\{rest}"), rest)
    } else {
        let rest = path.strip_prefix(r"\\?\")?;
        let drive = rest.as_bytes();
        if !(drive.len() >= 3 && drive[0].is_ascii_alphabetic() && drive[1..3] == *b":\\") {
            return None;
        }
        (rest.to_owned(), &rest[3..])
    };
    let reads_the_same = plain.len() < 260
        && names
            .split('\\')
            .filter(|name| !name.is_empty())
            .all(|name| crate::op::windows_name_problem(name).is_none());
    reads_the_same.then_some(plain)
}

/// The executable `program` would run as: a path containing a separator
/// is taken as is, anything else is searched on `PATH`, then where the
/// system's package managers put programs a desktop session's `PATH` may
/// lack (`also_searched`). On Unix only regular files with an execute bit
/// count; on Windows a file counts by its extension, `PATHEXT`'s
/// (`zoxide` runs as `zoxide.exe`).
pub fn find_program(program: impl AsRef<OsStr>) -> Option<PathBuf> {
    let program = Path::new(program.as_ref());
    if program.as_os_str().is_empty() {
        return None;
    }
    if program.components().count() > 1 || program.is_absolute() {
        return names_of(program).into_iter().find(|p| is_executable(p));
    }
    let paths = std::env::var_os("PATH").unwrap_or_default();
    found_in(program, std::env::split_paths(&paths)).or_else(|| found_in(program, also_searched()))
}

/// Every executable `program` may run as, in the order [`find_program`]
/// searches (`PATH`, then where package managers put programs), the
/// first a folder holds of each, each file once: where the one found
/// first may not do what is asked of it (a Mac's own rsync, openrsync,
/// refuses options Homebrew's takes), the caller tries each in turn. A
/// path is itself, if a program. [`find_program`]'s answer is the first.
pub fn find_programs(program: impl AsRef<OsStr>) -> Vec<PathBuf> {
    let program = Path::new(program.as_ref());
    if program.as_os_str().is_empty() {
        return Vec::new();
    }
    if program.components().count() > 1 || program.is_absolute() {
        return find_program(program).into_iter().collect();
    }
    let paths = std::env::var_os("PATH").unwrap_or_default();
    every_in(
        program,
        std::env::split_paths(&paths).chain(also_searched()),
    )
}

/// `program`, a name alone, in each of `dirs` that holds it, a file found
/// again through a link (a folder of `PATH` linking to another's) left
/// out.
fn every_in(program: &Path, dirs: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut files = std::collections::HashSet::new();
    let mut found = Vec::new();
    for dir in dirs {
        let Some(candidate) = names_of(&dir.join(program))
            .into_iter()
            .find(|candidate| is_executable(candidate))
        else {
            continue;
        };
        let file = std::fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
        if files.insert(file) {
            found.push(candidate);
        }
    }
    found
}

/// Where a program named by its name alone is found only beyond `PATH`,
/// in the folders [`find_program`] searches after it (a Mac's Homebrew,
/// which an application started from the Finder or the Dock lacks): the
/// path to start it at, as a start searches `PATH` alone. None for a
/// path, for a name `PATH` finds, and wherever nothing is searched beyond
/// it (Linux, Windows): what is found installed is what starts
/// (`skwir_platform::process::command`).
pub fn found_beyond_path(program: impl AsRef<OsStr>) -> Option<PathBuf> {
    let beyond = also_searched();
    if beyond.is_empty() {
        return None;
    }
    let paths = std::env::var_os("PATH").unwrap_or_default();
    beyond_in(
        Path::new(program.as_ref()),
        std::env::split_paths(&paths),
        beyond,
    )
}

/// [`found_beyond_path`] with the folders `path` and `beyond`.
fn beyond_in(
    program: &Path,
    path: impl IntoIterator<Item = PathBuf>,
    beyond: impl IntoIterator<Item = PathBuf>,
) -> Option<PathBuf> {
    let bare = !program.as_os_str().is_empty()
        && program.components().count() == 1
        && !program.is_absolute()
        && program.file_name().is_some();
    if !bare || found_in(program, path).is_some() {
        return None;
    }
    found_in(program, beyond)
}

/// `program`, a name alone, in the first of `dirs` that holds it.
fn found_in(program: &Path, dirs: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    dirs.into_iter().find_map(|dir| {
        names_of(&dir.join(program))
            .into_iter()
            .find(|candidate| is_executable(candidate))
    })
}

/// Where programs are that a desktop session's `PATH` may lack, searched
/// after it: on macOS an application started from the Finder or the Dock
/// has the system's folders alone, so Homebrew's (`/opt/homebrew/bin` on
/// Apple silicon, `/usr/local/bin` on Intel) and `MacPorts`' (`/opt/local/bin`)
/// are searched too. None elsewhere: a Linux session has them on its
/// `PATH`, and on Windows winget and Scoop put theirs on the user's.
fn also_searched() -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"]
            .into_iter()
            .map(PathBuf::from)
            .collect()
    } else {
        Vec::new()
    }
}

/// The files `program` may be: itself on Unix; on Windows itself when its
/// extension is an executable's, then with each of `PATHEXT`'s.
fn names_of(program: &Path) -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        let pathext = std::env::var("PATHEXT").unwrap_or_default();
        windows_names(program, &pathext)
    }
    #[cfg(not(windows))]
    {
        vec![program.to_path_buf()]
    }
}

/// [`names_of`] on Windows, with `pathext` as `PATHEXT` says it
/// (`.COM;.EXE;.BAT;.CMD` when it says nothing). Tested everywhere.
#[cfg(any(windows, test))]
fn windows_names(program: &Path, pathext: &str) -> Vec<PathBuf> {
    let pathext = if pathext.trim().is_empty() {
        ".COM;.EXE;.BAT;.CMD"
    } else {
        pathext
    };
    let extensions: Vec<&str> = pathext
        .split(';')
        .map(str::trim)
        .filter(|e| e.starts_with('.') && e.len() > 1)
        .collect();
    let mut names = Vec::new();
    let own = program
        .extension()
        .and_then(OsStr::to_str)
        .map(|e| format!(".{e}"));
    if own.is_some_and(|own| extensions.iter().any(|e| e.eq_ignore_ascii_case(&own))) {
        names.push(program.to_path_buf());
    }
    for extension in extensions {
        let mut name = program.as_os_str().to_owned();
        name.push(extension.to_ascii_lowercase());
        names.push(PathBuf::from(name));
    }
    names
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    true
}

#[cfg(test)]
mod tests {
    /// A name in another case is the same name where case is not told
    /// apart, each letter by its one capital: `ß` is no `SS`.
    #[test]
    fn a_name_in_another_case_is_the_same_name() {
        use super::same_name_any_case as same;
        assert!(same(OsStr::new("straße"), OsStr::new("STRAßE")));
        assert!(same(OsStr::new("Été, it's"), OsStr::new("éTÉ, IT'S")));
        assert!(!same(OsStr::new("straße"), OsStr::new("STRASSE")));
        assert!(!same(OsStr::new("été"), OsStr::new("ete")));
    }

    /// A path as its system compares it: in any case on Windows and a Mac,
    /// a Mac's in either Unicode form, byte for byte elsewhere; its names
    /// folded as one name is, the way it is written kept.
    #[test]
    fn a_path_is_compared_as_its_system_compares_names() {
        let typed = Path::new("/Volumes/a USB disk/docs/été");
        let kept = Path::new("/volumes/A USB DISK/Docs/E\u{301}te\u{301}");
        let nfc = Path::new("/volumes/A USB DISK/Docs/ÉTÉ");
        assert_eq!(
            super::as_compared(typed) == super::as_compared(nfc),
            cfg!(any(windows, target_os = "macos"))
        );
        assert_eq!(
            super::as_compared(typed) == super::as_compared(kept),
            cfg!(target_os = "macos")
        );
        assert_eq!(super::folded(typed, true), super::folded(kept, true));
        assert_ne!(super::folded(typed, false), super::folded(kept, false));
        assert_eq!(
            super::folded(typed, false),
            Path::new("/VOLUMES/A USB DISK/DOCS/ÉTÉ")
        );
        assert_eq!(
            super::folded(Path::new("straße"), false),
            Path::new("STRAßE")
        );
    }

    use super::*;

    #[test]
    fn utf8_paths_are_plain_strings() {
        let arg = PathArg::from("/a/b c");
        assert_eq!(
            serde_json::to_value(&arg).unwrap(),
            serde_json::json!("/a/b c")
        );
        let back: PathArg = serde_json::from_value(serde_json::json!("/a/b c")).unwrap();
        assert_eq!(back, arg);
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_paths_round_trip() {
        use std::os::unix::ffi::OsStrExt;
        let raw = Path::new(OsStr::from_bytes(b"/tmp/caf\xe9"));
        let value = serde_json::to_value(PathArg::from(raw)).unwrap();
        assert!(value.get("bytes").is_some());
        let back: PathArg = serde_json::from_value(value).unwrap();
        assert_eq!(&*back, raw);
    }

    #[test]
    fn find_program_needs_an_executable_file() {
        assert!(find_program("").is_none());
        assert!(find_program("/").is_none());
        assert!(find_program("definitely-not-a-skwir-program").is_none());
    }

    /// A name found only beyond `PATH` (a Mac's Homebrew, for an
    /// application started from the Finder) is started at the path found;
    /// a name `PATH` finds, a path and a name found nowhere are left to
    /// the start's own search.
    #[cfg(unix)]
    #[test]
    fn a_program_found_beyond_path_is_started_at_its_path() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let (on_path, beyond) = (tmp.path().join("bin"), tmp.path().join("it's beyond"));
        for (dir, name) in [(&on_path, "both"), (&beyond, "both"), (&beyond, "tool")] {
            std::fs::create_dir_all(dir).unwrap();
            let program = dir.join(name);
            std::fs::write(&program, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::write(beyond.join("plain"), "not a program").unwrap();
        let found = |name: &str| beyond_in(Path::new(name), [on_path.clone()], [beyond.clone()]);
        assert_eq!(found("tool"), Some(beyond.join("tool")));
        assert_eq!(found("both"), None, "PATH finds it: its start does too");
        assert_eq!(found("plain"), None, "no program");
        assert_eq!(found("missing"), None);
        assert_eq!(found(beyond.join("tool").to_str().unwrap()), None, "a path");
        assert_eq!(found("./tool"), None, "a path");
        assert_eq!(found(""), None);
        // Nothing is searched beyond PATH but on macOS.
        assert_eq!(found_beyond_path("definitely-not-a-skwir-program"), None);
    }

    /// Every program of a name is found, in the order a start searches,
    /// each file once: one a folder links to from another is found at the
    /// first; what is no program is left out.
    #[cfg(unix)]
    #[test]
    fn every_program_of_a_name_is_found_once_in_order() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let [first, plain, linked, last] =
            ["bin", "it's plain", "linked", "last"].map(|name| tmp.path().join(name));
        for dir in [&first, &plain, &linked, &last] {
            std::fs::create_dir_all(dir).unwrap();
        }
        for dir in [&first, &last] {
            let program = dir.join("tool");
            std::fs::write(&program, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::write(plain.join("tool"), "not a program").unwrap();
        std::os::unix::fs::symlink(first.join("tool"), linked.join("tool")).unwrap();
        let dirs = [&first, &plain, &linked, &last].map(|dir| (*dir).clone());
        assert_eq!(
            every_in(Path::new("tool"), dirs.clone()),
            [first.join("tool"), last.join("tool")]
        );
        assert!(every_in(Path::new("missing"), dirs).is_empty());
        assert!(find_programs("").is_empty());
        assert_eq!(
            find_programs(last.join("tool")),
            [last.join("tool")],
            "a path is itself"
        );
        assert!(find_programs(plain.join("tool")).is_empty());
    }

    #[test]
    fn windows_runs_a_program_by_its_extensions() {
        let names = |program: &str, pathext: &str| -> Vec<String> {
            windows_names(Path::new(program), pathext)
                .into_iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(
            names("zoxide", ""),
            ["zoxide.com", "zoxide.exe", "zoxide.bat", "zoxide.cmd"]
        );
        assert_eq!(
            names("tool.EXE", ".COM;.EXE"),
            ["tool.EXE", "tool.EXE.com", "tool.EXE.exe"],
            "an executable's name is itself first"
        );
        assert_eq!(
            names("python3.11", ".EXE;;bad;.PY "),
            ["python3.11.exe", "python3.11.py"],
            "a dot that is no executable's extension is part of the name"
        );
    }

    #[test]
    fn a_windows_path_loses_its_prefix_where_it_reads_the_same() {
        assert_eq!(
            without_verbatim(r"\\?\C:\Users\it's me\notes.txt").as_deref(),
            Some(r"C:\Users\it's me\notes.txt")
        );
        assert_eq!(without_verbatim(r"\\?\D:\").as_deref(), Some(r"D:\"));
        assert_eq!(
            without_verbatim(r"\\?\UNC\server\share\a b").as_deref(),
            Some(r"\\server\share\a b")
        );
        assert_eq!(without_verbatim(r"C:\already"), None, "no prefix");
        assert_eq!(without_verbatim(r"\\?\Volume{0-1}\x"), None, "no drive");
        assert_eq!(without_verbatim(r"\\?\C:\a\CON"), None, "a device");
        assert_eq!(without_verbatim(r"\\?\C:\a\dot."), None, "a trailing dot");
        let long = format!(r"\\?\C:\{}", "x".repeat(300));
        assert_eq!(without_verbatim(&long), None, "past MAX_PATH");
    }

    #[test]
    fn windows_names_are_read_from_wtf8_exactly() {
        let units = |bytes: &[u8]| wtf8_units(bytes);
        assert_eq!(units(b"a b"), Some(vec![0x61, 0x20, 0x62]));
        assert_eq!(units("été".as_bytes()), Some(vec![0xE9, 0x74, 0xE9]));
        assert_eq!(units("😀".as_bytes()), Some(vec![0xD83D, 0xDE00]));
        // A lone surrogate, as a Windows name may hold one.
        assert_eq!(units(b"x\xED\xA0\x80y"), Some(vec![0x78, 0xD800, 0x79]));
        assert_eq!(units(b"\xED\xB0\x80"), Some(vec![0xDC00]));
        // Paired surrogates written apart, overlong, truncated, past U+10FFFF.
        assert_eq!(units(b"\xED\xA0\x80\xED\xB0\x80"), None);
        assert_eq!(units(b"\xC0\x80"), None);
        assert_eq!(units(b"\xE0\x80\x80"), None);
        assert_eq!(units(b"\xE2\x82"), None);
        assert_eq!(units(b"\xF4\x90\x80\x80"), None);
        assert_eq!(units(b"\xFF"), None);
    }

    /// A path under the home folder is said from `~`, in a path and in a
    /// message; another whole.
    #[test]
    fn paths_under_the_home_folder_are_said_from_it() {
        let Some(home) = home().filter(|home| home.parent().is_some()) else {
            return;
        };
        let sep = std::path::MAIN_SEPARATOR;
        let file = home.join("grammars").join("x.so");
        assert_eq!(
            from_home(&file).controls_shown(),
            format!("~{sep}grammars{sep}x.so")
        );
        let elsewhere = std::env::temp_dir().join("x.so");
        if !elsewhere.starts_with(&home) {
            assert_eq!(
                from_home(&elsewhere).controls_shown(),
                elsewhere.display().to_string()
            );
        }
        let said = format!("load {}: no such file", file.display());
        assert_eq!(
            from_home_in(&said).say_plain(),
            format!("load ~{sep}grammars{sep}x.so: no such file")
        );
        // A program's text naming a folder that holds U+202E: shown, never
        // obeyed, in a sentence too.
        let spoof = format!(
            "load {}: no such file",
            home.join("a\u{202e}gpj.exe").display()
        );
        assert_eq!(
            from_home_in(&spoof).say_plain(),
            format!("load ~{sep}a⟨RLO⟩gpj.exe: no such file")
        );
        let in_words = crate::words!(
            test_os_path_why = "cannot ({ $why })",
            why = from_home_in(&spoof)
        );
        assert!(in_words.say_plain().contains("⟨RLO⟩"), "{in_words:?}");
        assert!(!in_words.say_plain().contains('\u{202e}'), "{in_words:?}");
    }

    /// A path below a home given is said from `~` with the system's
    /// separator between all its names, never `/` before Windows' `\`;
    /// the home folder itself is `~`, a path beside it whole.
    #[test]
    fn a_path_is_said_from_a_home_given_with_one_separator() {
        let sep = std::path::MAIN_SEPARATOR;
        let home = if cfg!(windows) {
            PathBuf::from(r"C:\Users\u")
        } else {
            PathBuf::from("/home/u")
        };
        let said = |path: &Path, home: Option<&Path>| from_home_given(path, home).into_field();
        let nested = home.join("wip").join("one").join("l'été");
        assert_eq!(
            said(&nested, Some(&home)),
            format!("~{sep}wip{sep}one{sep}l'été")
        );
        assert_eq!(said(&home, Some(&home)), "~");
        let beside = home.with_file_name("u2").join("x");
        assert_eq!(said(&beside, Some(&home)), beside.display().to_string());
        assert_eq!(said(&nested, None), nested.display().to_string());
    }

    /// A path said for a person shows a folder's U+202E as a tag wherever
    /// it goes: in words as a path, drawn alone, drawn as a string; only a
    /// field the person edits holds it as it is, drawing it itself.
    #[test]
    fn a_path_said_shows_its_controls_wherever_it_goes() {
        let sep = std::path::MAIN_SEPARATOR;
        let home = if cfg!(windows) {
            PathBuf::from(r"C:\Users\u")
        } else {
            PathBuf::from("/home/u")
        };
        let spoof = home.join("a\u{202e}gpj.exe");
        let said = from_home_given(&spoof, Some(&home));
        let shown = format!("~{sep}a⟨RLO⟩gpj.exe");
        assert_eq!(said.controls_shown(), shown);
        assert_eq!(said.clone().alone().say_plain(), shown);
        let arg: crate::words::Arg = said.clone().into();
        assert!(matches!(arg, crate::words::Arg::Path(_)), "{arg:?}");
        let words = crate::words!(test_os_path_in = "In { $folder }", folder = &said);
        assert_eq!(words.say_plain(), format!("In {shown}"));
        assert_eq!(words.english(), format!("In {shown}"));
        assert_eq!(said.into_field(), format!("~{sep}a\u{202e}gpj.exe"));
        // A server's folder, said by its address, alike.
        let address = crate::Location::new("sftp", "//me@host/a\u{202e}gpj.exe");
        assert!(
            SaidPath::address(&address)
                .controls_shown()
                .ends_with("a⟨RLO⟩gpj.exe")
        );
    }
}
