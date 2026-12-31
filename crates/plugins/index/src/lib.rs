//! skwir plugin: what files read as text, and their hashes (ADR-091).
//!
//! A document's text is core's field (`keys::TEXT`), answered by the
//! plugin that previews that kind of document. This plugin answers it for
//! what no other plugin reads:
//! - any text file, from its bytes as `content:` reads them (the
//!   fallback: a reader of documents answers before it,
//!   `FieldProvider::fallback`);
//! - a PDF's text layer, which the platform's reader helpers give
//!   (`skwir_platform::document`), page by page.
//!
//! It also answers `keys::HASH`, a file's BLAKE3, from the same read where
//! the file was held whole, and a picture's looks (`keys::PHASH`, `looks`)
//! from its thumbnail. Everything is read on demand, on a worker, by
//! whoever asks (a search's `content:`, Properties, the harvest, the
//! cleaners), never at hydration.

use std::ffi::OsStr;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::entry::{Value, keys};
use skwir_core::fields::{FieldProvider, PART, own_text, text_of};
use skwir_core::plugin::{Group, Plugin};
use skwir_core::preview::{self, Held};
use skwir_core::words;

mod closed;
mod folders;
mod looks;
mod run;

/// The plugin's id.
pub const ID: &str = "index";

/// The plugin: the providers read what they are asked; the runner reads
/// the indexed folders when the settings or the user say so.
#[derive(Default)]
pub struct IndexPlugin {
    runner: Arc<run::Runner>,
    /// Whether a window of this program was looked at: the switch's entry
    /// is made sure of then, never by a program without a window.
    looked: AtomicBool,
    /// Whether it is to be made sure of at the next look.
    to_check: AtomicBool,
}

impl Plugin for IndexPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> words::Words {
        words!(index_plugin_title = "Index")
    }

    fn description(&self) -> words::Words {
        words!(
            index_plugin_description = "Searches by content find words in PDFs and in any text file; what files read as text, kept for searches"
        )
    }

    fn group(&self) -> Option<Group> {
        Some(Group::Finding)
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Read])
    }

    fn register(&self, app: &App) {
        app.fields.register(ID, Arc::new(Bytes));
        app.fields.register(ID, Arc::new(Pages));
        app.fields.register(ID, Arc::new(looks::Looks::new(app)));
        // The folders first, then how they are read.
        folders::register(&self.runner.folders, app);
        run::declare(app);
        closed::declare(app);
        run::commands(&self.runner, app);
        // Skwir's own plans reach the indexes at once (ADR-089, 5).
        let harvest = Arc::clone(&app.harvest);
        app.executor
            .observe(ID, Arc::new(move |changes| harvest.observe(changes)));
        self.runner.follow_settings(app);
        // With the switch on, its entry is made sure of where a window
        // looks (ADR-089, 3): at once where one did (turned on again),
        // else at the first look. Never by a program without a window:
        // `skwir index` is what the entry runs, and a manager failing
        // there (at logout) would take the entry away, stopping that very
        // run, and turn the user's switch off.
        if app
            .settings
            .get::<bool>(closed::WHILE_CLOSED)
            .unwrap_or(false)
        {
            if self.looked.load(Ordering::Acquire) {
                closed::follow(app);
            } else {
                self.to_check.store(true, Ordering::Release);
            }
        }
    }

    fn on_looked_at(&self, app: &App) {
        self.looked.store(true, Ordering::Release);
        // A window of this program: it holds what says so to `skwir index`.
        self.runner.hold_window(app);
        if self.to_check.swap(false, Ordering::AcqRel)
            && app
                .settings
                .get::<bool>(closed::WHILE_CLOSED)
                .unwrap_or(false)
        {
            closed::follow(app);
        }
    }

    fn follows_settings(&self) -> &'static [&'static str] {
        &[
            skwir_core::settings::ENCRYPTED_PREVIEWS,
            skwir_core::settings::ENCRYPTED_PREVIEWS_OF,
        ]
    }

    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys.iter().any(|key| key == closed::WHILE_CLOSED) {
            closed::follow(app);
        }
        if keys
            .iter()
            .any(|key| key.starts_with("index.") && key != closed::WHILE_CLOSED)
        {
            self.runner.follow_settings(app);
        }
        // An encrypted drive left as any other was read as one: protected
        // again, what was read of it goes now, not at the next run, which
        // may find it locked (ADR-172, 15).
        if keys
            .iter()
            .any(|key| self.follows_settings().contains(&key.as_str()))
        {
            self.runner.forget_private(app);
        }
    }

    fn on_disable(&self, app: &App) {
        self.runner.stop();
        self.to_check.store(false, Ordering::Release);
        // Its entry goes with it (ADR-089, 3).
        if app
            .settings
            .get::<bool>(closed::WHILE_CLOSED)
            .unwrap_or(false)
        {
            closed::take_away(app);
        }
    }
}

impl IndexPlugin {
    /// `skwir index`: read the indexed folders without a window, as the
    /// session's idle signal allows (ADR-089, 4), and say what was done.
    /// The plugin is registered in the app first.
    pub fn windowless(&self, app: &App) -> skwir_core::harvest::Summary {
        self.runner.windowless(app)
    }
}

/// What is read at a time from a file streamed for its hash or its text:
/// a cancel is answered within one.
const CHUNK: usize = 1 << 20;

/// The largest text file whose text the field holds whole whatever its
/// bytes (one decodes to three at most: what is not UTF-8, replaced), so
/// read whole. A larger one the harvest reads as a stream, to its end
/// ([`Bytes::stream_held`]), where the field keeps `fields::TEXT_MAX`.
const WHOLE_TEXT: u64 = skwir_core::fields::TEXT_MAX as u64 / 3;

/// A text file's text and any file's hash, from its bytes.
struct Bytes;

impl FieldProvider for Bytes {
    fn id(&self) -> &'static str {
        "index"
    }

    fn keys(&self) -> &'static [&'static str] {
        &[keys::TEXT, keys::HASH]
    }

    /// Every file: a text is told by its bytes (no NUL), which the read
    /// looks at; a document's reader answers before it.
    fn accepts(&self, _key: &str, _name: &OsStr) -> bool {
        true
    }

    fn fallback(&self, key: &str) -> bool {
        key == keys::TEXT
    }

    /// A text file's text is its own bytes, read again as cheaply as from
    /// the cache: never kept there, where a document's text, costly to
    /// read, has the room. Its hash is.
    fn keeps(&self, key: &str) -> bool {
        key != keys::TEXT
    }

    fn read(&self, key: &str, path: &Path, cancel: &CancelToken) -> anyhow::Result<Option<Value>> {
        self.read_keys(&[key], path, cancel)
            .pop()
            .unwrap_or(Ok(None))
    }

    fn read_keys(
        &self,
        keys: &[&str],
        path: &Path,
        cancel: &CancelToken,
    ) -> Vec<anyhow::Result<Option<Value>>> {
        match Held::open(path, preview::WHOLE) {
            Ok(held) => self.read_held(keys, &Arc::new(held), cancel),
            Err(error) => {
                let error = anyhow::Error::from(error);
                keys.iter()
                    .map(|_| Err(anyhow::anyhow!("{error:#}")))
                    .collect()
            }
        }
    }

    fn read_held(
        &self,
        keys: &[&str],
        held: &Arc<Held>,
        cancel: &CancelToken,
    ) -> Vec<anyhow::Result<Option<Value>>> {
        keys.iter()
            .map(|&key| match key {
                keys::TEXT => text_of_bytes(held, cancel),
                keys::HASH => hash_of(held, cancel),
                _ => Ok(None),
            })
            .collect()
    }

    /// A text file's text read to its end a chunk at a time
    /// (`text_streamed`). One whose text the field holds whole whatever it
    /// holds ([`WHOLE_TEXT`]), or no text (a NUL in its head), is answered
    /// as [`Bytes::read_held`] answers it.
    fn stream_held(
        &self,
        keys: &[&str],
        key: &str,
        held: &Arc<Held>,
        text: &mut dyn FnMut(&str),
        cancel: &CancelToken,
    ) -> Option<Vec<anyhow::Result<Option<Value>>>> {
        if key != keys::TEXT || held.len() <= WHOLE_TEXT || !is_text(held.head()) {
            return None;
        }
        Some(text_streamed(keys, held, text, cancel))
    }
}

/// A text file's text, as `content:` reads its bytes: up to its first NUL,
/// a UTF-16 byte order mark decoded first, anything else as UTF-8 (what is
/// not, replaced). A file with a NUL in its first bytes is no text: it
/// says nothing. A file past what is held whole is not read here: an
/// error, so nothing is kept as its answer (the harvest counts it unread).
fn text_of_bytes(held: &Arc<Held>, cancel: &CancelToken) -> anyhow::Result<Option<Value>> {
    if !is_text(held.head()) {
        return Ok(None);
    }
    let Some(bytes) = held.whole(preview::WHOLE, cancel)? else {
        anyhow::bail!("larger than what is read of a file for its text");
    };
    anyhow::ensure!(!cancel.is_cancelled(), "cancelled");
    Ok(own_text(&decode(&bytes)))
}

/// Whether a file whose first bytes are `head` is text: no NUL there, or
/// a UTF-16 byte order mark.
fn is_text(head: &[u8]) -> bool {
    !head.contains(&0) || has_utf16_mark(head)
}

fn has_utf16_mark(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF])
}

/// A text file's text handed to `text` piece by piece as it is read, a
/// chunk at a time (its head first, as held), up to its first NUL, decoded
/// as [`decode`] decodes it whole ([`Decoder`]). The text's answer is its
/// length in bytes, every piece handed; `None` where it is blank, as
/// [`own_text`] says. Held in memory: a chunk and what it decodes to. Its
/// hash, where asked, is read apart ([`hash_of`]): nothing asks the two
/// together yet (the harvest asks only the text; `index/by-hash`, ADR-091,
/// is not built).
fn text_streamed(
    keys: &[&str],
    held: &Arc<Held>,
    text: &mut dyn FnMut(&str),
    cancel: &CancelToken,
) -> Vec<anyhow::Result<Option<Value>>> {
    let mut read = || -> anyhow::Result<Option<u64>> {
        let mut decoder = Decoder::default();
        let (mut len, mut blank) = (0u64, true);
        let mut hand = |piece: &str| {
            blank = blank && piece.chars().all(|c| c == PART || c.is_whitespace());
            len += piece.len() as u64;
            text(piece);
        };
        let mut chunk = vec![0; CHUNK];
        let mut bytes = held.head();
        let mut at = 0u64;
        loop {
            // Its first NUL ends the text.
            let more = decoder.feed(bytes, &mut hand);
            at += bytes.len() as u64;
            if !more || at >= held.len() {
                break;
            }
            anyhow::ensure!(!cancel.is_cancelled(), "cancelled");
            let want = usize::try_from(held.len() - at).map_or(CHUNK, |left| left.min(CHUNK));
            let n = held.read_at(at, &mut chunk[..want])?;
            anyhow::ensure!(n > 0, "shorter than when it was opened");
            bytes = &chunk[..n];
        }
        decoder.finish(&mut hand);
        anyhow::ensure!(!cancel.is_cancelled(), "cancelled");
        Ok((!blank).then_some(len))
    };
    let read = read().map_err(|error| format!("{error:#}"));
    keys.iter()
        .map(|&key| match key {
            keys::TEXT => match &read {
                Ok(len) => Ok(len.map(Value::UInt)),
                Err(error) => Err(anyhow::anyhow!("{error}")),
            },
            keys::HASH => hash_of(held, cancel),
            _ => Ok(None),
        })
        .collect()
}

/// A text file's bytes decoded as [`decode`] decodes them whole, handed a
/// chunk at a time: the pieces it hands, joined, are what `decode` gives of
/// the chunks joined. A UTF-16 byte order mark is read first (a mark told
/// by the first bytes, whichever chunks hold them); the text ends at its
/// first NUL; what is not UTF-8 is replaced, a character cut between two
/// chunks taken whole from both; a UTF-16 surrogate pair likewise.
#[derive(Default)]
struct Decoder {
    form: Form,
    /// Bytes held over: the first ones while the form is not known, the
    /// start of a character a chunk ended within, a byte of a UTF-16 unit.
    carry: Vec<u8>,
    /// A high surrogate whose low one begins the next chunk (UTF-16).
    high: Option<u16>,
    /// The text ended: a NUL, or every chunk handed.
    ended: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Form {
    #[default]
    Unknown,
    Utf8,
    Utf16 {
        le: bool,
    },
}

impl Decoder {
    /// The next of the file's bytes, decoded and handed to `out`: false
    /// once the text ended (its first NUL), when no more is needed.
    fn feed(&mut self, bytes: &[u8], out: &mut dyn FnMut(&str)) -> bool {
        if self.ended {
            return false;
        }
        if self.form != Form::Unknown {
            return self.decode(bytes, out);
        }
        // The form is told by the first three bytes.
        if self.carry.len() + bytes.len() < 3 {
            self.carry.extend_from_slice(bytes);
            return true;
        }
        let need = 3 - self.carry.len();
        let mut first = std::mem::take(&mut self.carry);
        first.extend_from_slice(&bytes[..need]);
        let after = self.mark(&first);
        self.decode(&first[after..], out) && self.decode(&bytes[need..], out)
    }

    /// Every chunk was handed: what was held over, decoded.
    fn finish(&mut self, out: &mut dyn FnMut(&str)) {
        if self.form == Form::Unknown {
            let first = std::mem::take(&mut self.carry);
            let after = self.mark(&first);
            self.decode(&first[after..], out);
        }
        match self.form {
            // A character the file ends within: one replaced, as
            // `from_utf8_lossy` replaces it.
            Form::Utf8 if !self.carry.is_empty() => out("\u{FFFD}"),
            // A high surrogate unpaired; an odd last byte is no unit.
            Form::Utf16 { .. } if self.high.is_some() => out("\u{FFFD}"),
            _ => {}
        }
        self.carry.clear();
        self.high = None;
        self.ended = true;
    }

    /// The form the file's first bytes say: how many of them its mark takes.
    fn mark(&mut self, first: &[u8]) -> usize {
        let (form, len) = match first {
            [0xFF, 0xFE, ..] => (Form::Utf16 { le: true }, 2),
            [0xFE, 0xFF, ..] => (Form::Utf16 { le: false }, 2),
            [0xEF, 0xBB, 0xBF, ..] => (Form::Utf8, 3),
            _ => (Form::Utf8, 0),
        };
        self.form = form;
        len
    }

    fn decode(&mut self, bytes: &[u8], out: &mut dyn FnMut(&str)) -> bool {
        if self.ended {
            return false;
        }
        match self.form {
            Form::Utf16 { le } => self.utf16(bytes, le, out),
            _ => self.utf8(bytes, out),
        }
    }

    fn utf8(&mut self, bytes: &[u8], out: &mut dyn FnMut(&str)) -> bool {
        let nul = bytes.iter().position(|&b| b == 0);
        let mut bytes = &bytes[..nul.unwrap_or(bytes.len())];
        // The character the last chunk ended within, completed from this
        // one (at most four bytes in all).
        if !self.carry.is_empty() && !bytes.is_empty() {
            let width: usize = match self.carry[0] {
                0xF0.. => 4,
                0xE0.. => 3,
                _ => 2,
            };
            let take = width.saturating_sub(self.carry.len()).min(bytes.len());
            let mut seq = std::mem::take(&mut self.carry);
            let held_over = seq.len();
            seq.extend_from_slice(&bytes[..take]);
            match std::str::from_utf8(&seq) {
                Ok(c) => {
                    out(c);
                    bytes = &bytes[take..];
                }
                Err(error) => match error.error_len() {
                    // Still cut short: this chunk is all of it.
                    None => {
                        self.carry = seq;
                        bytes = &[];
                    }
                    // Not a character: replaced, as far as it went.
                    Some(n) => {
                        out("\u{FFFD}");
                        bytes = &bytes[n.saturating_sub(held_over)..];
                    }
                },
            }
        }
        if let Ok(text) = std::str::from_utf8(bytes) {
            out(text);
        } else {
            let end = bytes.as_ptr_range().end;
            let mut piece = String::with_capacity(bytes.len() + 16);
            for chunk in bytes.utf8_chunks() {
                piece.push_str(chunk.valid());
                let invalid = chunk.invalid();
                if invalid.is_empty() {
                    continue;
                }
                // The chunk ends within a character: held over.
                if invalid.as_ptr_range().end == end
                    && std::str::from_utf8(invalid).is_err_and(|e| e.error_len().is_none())
                {
                    self.carry = invalid.to_vec();
                } else {
                    piece.push(char::REPLACEMENT_CHARACTER);
                }
            }
            out(&piece);
        }
        if nul.is_some() {
            self.ended = true;
            return false;
        }
        true
    }

    fn utf16(&mut self, bytes: &[u8], le: bool, out: &mut dyn FnMut(&str)) -> bool {
        let unit = |pair: [u8; 2]| {
            if le {
                u16::from_le_bytes(pair)
            } else {
                u16::from_be_bytes(pair)
            }
        };
        let mut units = Vec::with_capacity(bytes.len() / 2 + 2);
        units.extend(self.high.take());
        let mut bytes = bytes;
        if let (Some(&odd), Some(&next)) = (self.carry.first(), bytes.first()) {
            units.push(unit([odd, next]));
            self.carry.clear();
            bytes = &bytes[1..];
        }
        let (pairs, rest) = bytes.as_chunks::<2>();
        units.extend(pairs.iter().map(|&pair| unit(pair)));
        self.carry.extend_from_slice(rest);
        // A high surrogate last waits for the unit after it.
        if units.last().is_some_and(|u| (0xD800..0xDC00).contains(u)) {
            self.high = units.pop();
        }
        let mut piece = String::with_capacity(units.len() + units.len() / 2);
        for c in char::decode_utf16(units) {
            let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
            if c == '\0' {
                self.ended = true;
                self.carry.clear();
                self.high = None;
                break;
            }
            piece.push(c);
        }
        out(&piece);
        !self.ended
    }
}

/// The text of a file's bytes, as grep reads them for `content:`: what the
/// [`Decoder`] hands of them in one piece, as it hands a stream's.
fn decode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    let mut out = |piece: &str| text.push_str(piece);
    let mut decoder = Decoder::default();
    decoder.feed(bytes, &mut out);
    decoder.finish(&mut out);
    text
}

/// A file's BLAKE3, lowercase hex: from what was held where it was held
/// whole, else read through, a chunk at a time.
fn hash_of(held: &Arc<Held>, cancel: &CancelToken) -> anyhow::Result<Option<Value>> {
    let mut hasher = blake3::Hasher::new();
    if let Some(bytes) = held.held_whole() {
        hasher.update(bytes);
    } else {
        let mut file = skwir_platform::file::open_regular(&held.whereabouts().now())?;
        let mut chunk = vec![0; CHUNK];
        loop {
            anyhow::ensure!(!cancel.is_cancelled(), "cancelled");
            let read = file.read(&mut chunk)?;
            if read == 0 {
                break;
            }
            hasher.update(&chunk[..read]);
        }
    }
    Ok(Some(Value::Text(
        hasher.finalize().to_hex().as_str().into(),
    )))
}

/// The PDFs the platform's reader helpers read.
static PDF: skwir_platform::mime::Types = skwir_platform::mime::Types::new(&["application/pdf"]);

/// A PDF's text layer, page by page.
struct Pages;

impl FieldProvider for Pages {
    fn id(&self) -> &'static str {
        "index.pdf"
    }

    /// 2: a page's own form feeds part it no more (`fields::text_of`),
    /// which the texts kept by 0.11 may hold: their pages were counted
    /// wrong.
    fn version(&self) -> u32 {
        2
    }

    fn keys(&self) -> &'static [&'static str] {
        &[keys::TEXT]
    }

    fn accepts(&self, _key: &str, name: &OsStr) -> bool {
        skwir_platform::mime::by_name(name).is_some_and(|mime| PDF.contains(mime.as_str()))
    }

    /// A page a part, from the first (ADR-178).
    fn parts(&self, _name: &OsStr) -> Option<skwir_core::fields::Part> {
        Some(skwir_core::fields::Part::Page)
    }

    fn read(&self, _key: &str, path: &Path, cancel: &CancelToken) -> anyhow::Result<Option<Value>> {
        pdf_text(path, cancel)
    }

    fn read_held(
        &self,
        keys: &[&str],
        held: &Arc<Held>,
        cancel: &CancelToken,
    ) -> Vec<anyhow::Result<Option<Value>>> {
        let text = held
            .path_for_program(cancel)
            .map_err(anyhow::Error::from)
            .and_then(|path| pdf_text(&path, cancel));
        let mut text = Some(text);
        keys.iter()
            .map(|_| {
                text.take()
                    .unwrap_or_else(|| Err(anyhow::anyhow!("asked twice")))
            })
            .collect()
    }
}

/// The text of the PDF at `path`, a page a part, as the reader's helper
/// reads it without drawing the pages (`document::text_of`); bounded by
/// what `keys::TEXT` keeps.
fn pdf_text(path: &Path, cancel: &CancelToken) -> anyhow::Result<Option<Value>> {
    // The helper ends with the token: once read, or when the asker gives up.
    let lifetime = cancel.child();
    let session = skwir_platform::document::open(path, &skwir_platform::document::AUTO, &lifetime)?;
    let Some(session) = session else {
        lifetime.cancel();
        anyhow::bail!("no helper reads PDFs here");
    };
    let parts = skwir_core::document::text_of(&*session, skwir_core::fields::TEXT_MAX, cancel)?;
    drop(session);
    lifetime.cancel();
    Ok(text_of(parts))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(path: &Path) -> Arc<Held> {
        Arc::new(Held::open(path, preview::WHOLE).unwrap())
    }

    #[test]
    fn a_text_files_text_is_its_bytes_as_content_reads_them() {
        let tmp = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let write = |name: &str, bytes: &[u8]| {
            let path = tmp.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        // Windows refuses `"` in a name: there typographic quotes.
        let plain = write(
            if cfg!(windows) {
                "l'été “notes”.txt"
            } else {
                "l'été \"notes\".txt"
            },
            "café au lait\nsecond line".as_bytes(),
        );
        assert_eq!(
            text_of_bytes(&held(&plain), &cancel).unwrap(),
            Some(Value::Text("café au lait\nsecond line".into()))
        );
        // UTF-16 with its mark, little and big endian.
        let mut le = vec![0xFF, 0xFE];
        le.extend("thé".encode_utf16().flat_map(u16::to_le_bytes));
        let le = write("utf16le.txt", &le);
        assert_eq!(
            text_of_bytes(&held(&le), &cancel).unwrap(),
            Some(Value::Text("thé".into()))
        );
        let mut be = vec![0xFE, 0xFF];
        be.extend("thé".encode_utf16().flat_map(u16::to_be_bytes));
        let be = write("utf16be.txt", &be);
        assert_eq!(
            text_of_bytes(&held(&be), &cancel).unwrap(),
            Some(Value::Text("thé".into()))
        );
        // A NUL in its first bytes: no text. Empty: nothing.
        let binary = write("picture.bin", &[0x89, b'P', 0, 0, 1, 2]);
        assert_eq!(text_of_bytes(&held(&binary), &cancel).unwrap(), None);
        let empty = write("empty.txt", b"");
        assert_eq!(text_of_bytes(&held(&empty), &cancel).unwrap(), None);
    }

    #[test]
    fn a_hash_is_the_same_held_whole_or_read_through() {
        let tmp = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let path = tmp.path().join("data.bin");
        let bytes: Vec<u8> = (0..(3 * CHUNK + 17)).map(|i| (i % 251) as u8).collect();
        std::fs::write(&path, &bytes).unwrap();
        let want = Value::Text(blake3::hash(&bytes).to_hex().as_str().into());
        assert_eq!(hash_of(&held(&path), &cancel).unwrap(), Some(want.clone()));
        // Held only in part: read through.
        let part = Arc::new(Held::open(&path, 1024).unwrap());
        assert!(part.held_whole().is_none());
        assert_eq!(hash_of(&part, &cancel).unwrap(), Some(want));
    }

    #[test]
    fn a_reader_of_documents_answers_before_the_bytes_and_a_pdf_is_the_helpers() {
        let fields = skwir_core::fields::Fields::default();
        fields.register(ID, Arc::new(Bytes));
        fields.register(ID, Arc::new(Pages));
        assert!(!fields.read_by_reader(keys::TEXT, OsStr::new("notes.txt")));
        assert!(fields.read_by_reader(keys::TEXT, OsStr::new("Report 2026.pdf")));
        assert!(fields.read_by_reader(keys::TEXT, OsStr::new("REPORT.PDF")));
    }

    /// Bytes made up, the same at every run.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, n: usize) -> usize {
            usize::try_from(self.next() % n as u64).unwrap()
        }
    }

    /// A text file's bytes as grep reads them, decoded whole another way
    /// than the [`Decoder`]: what it is held to.
    fn reference(bytes: &[u8]) -> String {
        let utf16 = |rest: &[u8], le: bool| {
            let units = rest.as_chunks::<2>().0.iter().map(|pair| {
                if le {
                    u16::from_le_bytes([pair[0], pair[1]])
                } else {
                    u16::from_be_bytes([pair[0], pair[1]])
                }
            });
            char::decode_utf16(units)
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .take_while(|&c| c != '\0')
                .collect()
        };
        match bytes {
            [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
            [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
            _ => {
                let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
                let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
                String::from_utf8_lossy(&bytes[..end]).into_owned()
            }
        }
    }

    /// What a [`Decoder`] hands of `bytes` cut at `cuts` (in order), joined.
    fn decoded_in_pieces(bytes: &[u8], cuts: &[usize]) -> String {
        let mut decoder = Decoder::default();
        let mut text = String::new();
        let mut out = |piece: &str| text.push_str(piece);
        let mut from = 0;
        for &cut in cuts.iter().chain(std::iter::once(&bytes.len())) {
            let cut = cut.clamp(from, bytes.len());
            if !decoder.feed(&bytes[from..cut], &mut out) {
                break;
            }
            from = cut;
        }
        decoder.finish(&mut out);
        text
    }

    /// UTF-16 of `text`, with its mark.
    fn utf16(text: &str, le: bool) -> Vec<u8> {
        let mut bytes = if le {
            vec![0xFF, 0xFE]
        } else {
            vec![0xFE, 0xFF]
        };
        for unit in text.encode_utf16() {
            bytes.extend(if le {
                unit.to_le_bytes()
            } else {
                unit.to_be_bytes()
            });
        }
        bytes
    }

    /// Cut anywhere, once or twice, and at random, a text's bytes decode
    /// piece by piece to what `decode` reads whole: a mark cut, a
    /// character cut, a surrogate pair cut, a unit cut in two, what is not
    /// UTF-8, a NUL.
    #[test]
    fn the_decoder_hands_in_pieces_what_decode_reads_whole() {
        let mut cases: Vec<Vec<u8>> = vec![
            Vec::new(),
            b"a".to_vec(),
            b"ab".to_vec(),
            vec![0xFF, 0xFE],
            vec![0xFE, 0xFF],
            vec![0xEF, 0xBB],
            vec![0xEF, 0xBB, 0xBF],
            "café 日本語 😀 naïve\u{c}une page".as_bytes().to_vec(),
            [&[0xEF, 0xBB, 0xBF][..], "thé\0après le NUL".as_bytes()].concat(),
            vec![
                0x61, 0xE2, 0x82, 0x41, 0xF0, 0x90, 0x80, 0xFF, 0xC0, 0xAF, 0xED, 0xA0, 0x80, 0x62,
                0xF4, 0x90, 0x80, 0x80, 0xE2, 0x82,
            ],
            vec![0x61, 0xE2, 0x82, 0x00, 0x62],
            utf16("thé 😀 日本\u{c}x", true),
            utf16("thé 😀 日本\u{c}x", false),
        ];
        // Unpaired surrogates, a NUL unit, an odd last byte.
        let mut odd = utf16("a😀", true);
        odd.extend([0x3D, 0xD8, 0x41, 0x00, 0x00, 0xDE, 0x62, 0x00]);
        odd.extend([0x3D, 0xD8, 0x00, 0x00, 0x63, 0x00, 0x7A]);
        cases.push(odd);
        let mut ends_high = utf16("z", false);
        ends_high.extend([0xD8, 0x3D]);
        cases.push(ends_high.clone());
        ends_high.push(0xDE);
        cases.push(ends_high);
        for bytes in &cases {
            let whole = reference(bytes);
            assert_eq!(decode(bytes), whole, "{bytes:x?} whole");
            for a in 0..=bytes.len() {
                assert_eq!(
                    decoded_in_pieces(bytes, &[a]),
                    whole,
                    "{bytes:x?} cut at {a}"
                );
                for b in a..=bytes.len() {
                    assert_eq!(
                        decoded_in_pieces(bytes, &[a, b]),
                        whole,
                        "{bytes:x?} cut at {a} and {b}"
                    );
                }
            }
        }
        // Made up of what is hardest to cut, a mark first or none.
        let alphabet = [
            0x41, 0x61, 0x0C, 0x20, 0xC3, 0xA9, 0xE2, 0x82, 0xAC, 0xF0, 0x9F, 0x98, 0x80, 0xFF,
            0xFE, 0xD8, 0x3D, 0xDC, 0xDE, 0xBF, 0xBB, 0xEF, 0xED, 0xA0,
        ];
        let mut rng = Rng(0x005E_ED0F_7E47);
        for round in 0..3000 {
            let mut bytes: Vec<u8> = match round % 4 {
                0 => vec![0xFF, 0xFE],
                1 => vec![0xFE, 0xFF],
                2 => vec![0xEF, 0xBB, 0xBF],
                _ => Vec::new(),
            };
            let len = rng.below(60);
            bytes.extend((0..len).map(|_| {
                if rng.below(80) == 0 {
                    0
                } else {
                    alphabet[rng.below(alphabet.len())]
                }
            }));
            let mut cuts: Vec<usize> = (0..rng.below(7))
                .map(|_| rng.below(bytes.len() + 1))
                .collect();
            cuts.sort_unstable();
            assert_eq!(
                decoded_in_pieces(&bytes, &cuts),
                reference(&bytes),
                "{bytes:x?} cut at {cuts:?}"
            );
        }
    }

    /// What [`Bytes::stream_held`] hands of the file at `path`, asked its
    /// text and its hash: the pieces, and the answers.
    fn streamed(path: &Path, cancel: &CancelToken) -> Option<(Vec<String>, Vec<Option<Value>>)> {
        let mut pieces = Vec::new();
        let answers = Bytes.stream_held(
            &[keys::TEXT, keys::HASH],
            keys::TEXT,
            &held(path),
            &mut |piece: &str| pieces.push(piece.to_owned()),
            cancel,
        )?;
        Some((pieces, answers.into_iter().map(Result::unwrap).collect()))
    }

    fn hash(bytes: &[u8]) -> Value {
        Value::Text(blake3::hash(bytes).to_hex().as_str().into())
    }

    /// A text file past what the field holds whole is read to its end, a
    /// chunk at a time: its text what `decode` reads of all of it, where a
    /// whole read keeps `TEXT_MAX`; its hash, asked beside, read apart.
    #[test]
    fn a_text_file_past_what_the_field_holds_is_read_to_its_end_as_a_stream() {
        let tmp = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let path = tmp.path().join("l'été journal.log");
        let mut bytes = Vec::new();
        for i in 0..120_000 {
            bytes.extend(format!("ligne {i} d'un journal, « été » 😀\n").as_bytes());
            if i % 20_000 == 0 {
                bytes.push(0x0C);
            }
        }
        bytes.extend(b"zeppelin");
        assert!(bytes.len() > 2 * skwir_core::fields::TEXT_MAX);
        std::fs::write(&path, &bytes).unwrap();

        let (pieces, answers) = streamed(&path, &cancel).unwrap();
        let text = pieces.concat();
        assert_eq!(text, reference(&bytes));
        assert!(text.ends_with("😀\nzeppelin"));
        assert!(pieces.len() > 3, "read a chunk at a time: {}", pieces.len());
        assert!(pieces.iter().all(|piece| piece.len() <= 3 * CHUNK));
        assert_eq!(answers[0], Some(Value::UInt(text.len() as u64)));
        assert_eq!(answers[1], Some(hash(&bytes)));
        // Read whole, it is cut where the field ends.
        let whole = text_of_bytes(&held(&path), &cancel).unwrap().unwrap();
        let whole = whole.as_str().unwrap();
        assert!(whole.len() <= skwir_core::fields::TEXT_MAX);
        assert!(text.starts_with(whole) && text.len() > whole.len());

        // Through the fields, as the harvest asks: handed, never kept.
        let fields = skwir_core::fields::Fields::default();
        fields.register(ID, Arc::new(Bytes));
        let identity = (
            skwir_core::fs::stat::id_of(&path).unwrap(),
            bytes.len() as u64,
            1,
        );
        let mut handed = 0;
        let (answers, streamed) = fields.answer_all_streamed(
            &[keys::TEXT],
            &held(&path),
            identity,
            keys::TEXT,
            &mut |piece: &str| handed += piece.len(),
            &cancel,
        );
        assert!(streamed);
        assert_eq!(handed, text.len());
        assert_eq!(answers, vec![Some(Some(Value::UInt(text.len() as u64)))]);
        // A file whose text the field holds whole is answered so.
        let small = tmp.path().join("small.txt");
        std::fs::write(&small, "a small note").unwrap();
        let identity = (skwir_core::fs::stat::id_of(&small).unwrap(), 12, 1);
        let (answers, streamed) = fields.answer_all_streamed(
            &[keys::TEXT],
            &held(&small),
            identity,
            keys::TEXT,
            &mut |_: &str| panic!("handed whole"),
            &cancel,
        );
        assert!(!streamed);
        assert_eq!(
            answers,
            vec![Some(Some(Value::Text("a small note".into())))]
        );
    }

    /// UTF-16 whose surrogate pairs the head and a chunk end within, and a
    /// NUL past the first chunk: as `decode` reads them whole.
    #[test]
    fn utf16_across_chunks_and_a_nul_past_the_first_are_read_as_whole() {
        let tmp = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        // A pair from 65 534 (the head ends at 65 536), one from the first
        // chunk's last unit.
        let head = preview::HEAD;
        let mut text = "a".repeat((head - 4) / 2);
        text.push('😀');
        text.push_str(&"é".repeat((CHUNK - 4) / 2));
        text.push('😀');
        text.push_str(&"日本".repeat(100_000));
        let le = utf16(&text, true);
        assert_eq!(&le[head - 2..head + 2], &utf16("😀", true)[2..]);
        assert_eq!(
            &le[head + CHUNK - 2..head + CHUNK + 2],
            &utf16("😀", true)[2..]
        );
        let path = tmp.path().join("utf16 le.txt");
        std::fs::write(&path, &le).unwrap();
        let (pieces, answers) = streamed(&path, &cancel).unwrap();
        assert_eq!(pieces.concat(), reference(&le));
        assert_eq!(pieces.concat(), text);
        assert_eq!(answers[1], Some(hash(&le)));
        let be = utf16(&text, false);
        let path = tmp.path().join("utf16 be.txt");
        std::fs::write(&path, &be).unwrap();
        assert_eq!(streamed(&path, &cancel).unwrap().0.concat(), text);

        // A NUL a chunk and a half in: the text ends there, the hash does
        // not.
        let mut bytes = "words and more words\n".repeat(120_000).into_bytes();
        let at = head + CHUNK + CHUNK / 2;
        bytes[at] = 0;
        let path = tmp.path().join("a nul byte.txt");
        std::fs::write(&path, &bytes).unwrap();
        let (pieces, answers) = streamed(&path, &cancel).unwrap();
        assert_eq!(pieces.concat(), reference(&bytes));
        assert_eq!(pieces.concat().len(), at);
        assert_eq!(answers[0], Some(Value::UInt(at as u64)));
        assert_eq!(answers[1], Some(hash(&bytes)));
    }

    /// The memory and the time a text file takes read as a stream, and read
    /// whole where it can be (`--run-ignored only`, `--release` for the
    /// times; Linux): what the stream holds is a chunk, whatever the file.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "a measurement"]
    fn measure_a_text_read_as_a_stream_and_whole() {
        use std::io::Write as _;
        use std::time::Instant;
        fn peak_kib() -> u64 {
            std::fs::read_to_string("/proc/self/status")
                .unwrap()
                .lines()
                .find_map(|line| line.strip_prefix("VmHWM:"))
                .and_then(|kib| kib.trim().trim_end_matches("kB").trim().parse().ok())
                .unwrap()
        }
        fn write(path: &Path, bytes: usize) {
            let mut out = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
            let (mut written, mut i) = (0, 0u64);
            while written < bytes {
                let line = format!(
                    "ligne {i} : « été », {} rien à signaler\n",
                    i * 7919 % 100_003
                );
                out.write_all(line.as_bytes()).unwrap();
                written += line.len();
                i += 1;
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let stream = |path: &Path| {
            let mut len = 0;
            let answers = Bytes
                .stream_held(
                    &[keys::TEXT, keys::HASH],
                    keys::TEXT,
                    &held(path),
                    &mut |piece: &str| len += piece.len(),
                    &cancel,
                )
                .unwrap();
            assert!(answers.iter().all(Result::is_ok));
            len
        };
        let big = tmp.path().join("big.log");
        write(&big, 100_000_000);
        let before = peak_kib();
        let began = Instant::now();
        let len = stream(&big);
        eprintln!(
            "MEASURE stream 100 MB ({len} B of text, text and hash): {:?}, peak {before} -> {} KiB",
            began.elapsed(),
            peak_kib()
        );
        for mib in [1, 4, 15] {
            let path = tmp.path().join(format!("{mib}.log"));
            write(&path, mib << 20);
            let rounds = 5;
            let began = Instant::now();
            for _ in 0..rounds {
                stream(&path);
            }
            let streamed = began.elapsed() / rounds;
            let began = Instant::now();
            for _ in 0..rounds {
                let held = held(&path);
                text_of_bytes(&held, &cancel).unwrap();
                hash_of(&held, &cancel).unwrap();
            }
            let whole = began.elapsed() / rounds;
            eprintln!(
                "MEASURE {mib} MiB, text and hash: stream {streamed:?}, whole {whole:?} (cut at TEXT_MAX), peak {} KiB",
                peak_kib()
            );
        }
    }

    /// A text file appended to while the harvest reads it as a stream (its
    /// version moved between two chunks) is a read that failed: counted
    /// unread, nothing of it handed, read again whole by the next run
    /// (TX-7).
    #[test]
    fn a_text_file_appended_to_while_streamed_is_unread_then_read_again() {
        use parking_lot::Mutex;
        use skwir_core::harvest::{Always, Harvest, Harvested, Indexer, Run, Scope, TextSink};
        use std::path::PathBuf;
        /// Appends to the file at its first piece, once in all: another
        /// program writing it meanwhile.
        struct Appends {
            path: PathBuf,
            appended: bool,
            len: u64,
        }
        impl TextSink for Appends {
            fn piece(&mut self, text: &str) {
                use std::io::Write as _;
                self.len += text.len() as u64;
                if !self.appended {
                    self.appended = true;
                    let mut file = std::fs::OpenOptions::new()
                        .append(true)
                        .open(&self.path)
                        .unwrap();
                    file.write_all(b"written meanwhile\n").unwrap();
                }
            }
            fn finish(self: Box<Self>) -> Arc<dyn std::any::Any + Send + Sync> {
                Arc::new(self.len)
            }
        }
        /// Takes every text as a stream: what each file's sink counted.
        struct Takes {
            path: PathBuf,
            appended: AtomicBool,
            handed: Mutex<Vec<(PathBuf, Option<u64>)>>,
        }
        impl Indexer for Takes {
            fn id(&self) -> &'static str {
                "takes"
            }
            fn keys(&self) -> &'static [&'static str] {
                &[keys::TEXT]
            }
            fn wants(&self, _: &OsStr, _: u64) -> bool {
                true
            }
            fn text_sink(&self) -> Option<Box<dyn TextSink>> {
                Some(Box::new(Appends {
                    path: self.path.clone(),
                    appended: self.appended.swap(true, Ordering::SeqCst),
                    len: 0,
                }))
            }
            fn index(&self, _: &Path, batch: &[Harvested], _: &CancelToken) -> anyhow::Result<()> {
                let mut handed = self.handed.lock();
                for h in batch {
                    let made = h
                        .streamed("takes")
                        .and_then(|made| made.downcast_ref::<u64>())
                        .copied();
                    handed.push((h.path.clone(), made));
                }
                Ok(())
            }
            fn forget(&self, _: &Path, _: &[PathBuf]) {}
        }
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("journaux");
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("l'été journal.log");
        std::fs::write(&path, "une ligne du journal\n".repeat(150_000)).unwrap();
        let fields = skwir_core::fields::Fields::default();
        fields.register(ID, Arc::new(Bytes));
        let takes = Arc::new(Takes {
            path: path.clone(),
            appended: AtomicBool::new(false),
            handed: Mutex::default(),
        });
        let harvest = Harvest::gated(Arc::default());
        harvest.register("test", Arc::clone(&takes) as Arc<dyn Indexer>);
        let slot = skwir_core::cache::Cache::new(tmp.path().join("cache")).namespace("index");
        let scope = Scope {
            roots: vec![root.clone()],
            hidden: false,
            max_bytes: 16 << 20,
            left_out: Arc::new(skwir_core::walks::LeftOut::none()),
            privacy: skwir_core::permissions::Privacy::folders([]),
        };
        let run = || {
            harvest.run(&Run {
                scope: &scope,
                fields: &fields,
                slot: &slot,
                pace: &Always,
                cancel: &CancelToken::new(),
                names: None,
                only: None,
            })
        };
        run();
        let status = harvest.status(&root);
        assert_eq!(status.unread, 1);
        assert_eq!(
            status.unread_files_below(&root),
            std::slice::from_ref(&path)
        );
        assert!(takes.handed.lock().is_empty());
        // Written no more: read to its end.
        run();
        assert_eq!(harvest.status(&root).unread, 0);
        let len = std::fs::metadata(&path).unwrap().len();
        assert_eq!(*takes.handed.lock(), vec![(path, Some(len))]);
    }

    /// Blank, it has no text; one the field holds whole, or with a NUL in
    /// its head, is not read as a stream; a cancel ends the read.
    #[test]
    fn what_is_not_read_as_a_stream_and_a_text_that_is_blank() {
        let tmp = tempfile::tempdir().unwrap();
        let cancel = CancelToken::new();
        let write = |name: &str, bytes: &[u8]| {
            let path = tmp.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let blank = write("blank.txt", " \n\t\u{c}".repeat(300_000).as_bytes());
        let (pieces, answers) = streamed(&blank, &cancel).unwrap();
        assert!(!pieces.is_empty());
        assert_eq!(answers[0], None);
        assert!(answers[1].is_some());
        let near = write(
            "near.txt",
            &vec![b'w'; usize::try_from(WHOLE_TEXT).unwrap()],
        );
        assert!(streamed(&near, &cancel).is_none());
        let mut binary = vec![b'w'; 3 * usize::try_from(WHOLE_TEXT).unwrap()];
        binary[10] = 0;
        let binary = write("data.bin", &binary);
        assert!(streamed(&binary, &cancel).is_none());
        let large = write(
            "large.txt",
            &vec![b'w'; 3 * usize::try_from(WHOLE_TEXT).unwrap()],
        );
        cancel.cancel();
        let answers = Bytes
            .stream_held(
                &[keys::TEXT],
                keys::TEXT,
                &held(&large),
                &mut |_: &str| {},
                &cancel,
            )
            .unwrap();
        assert!(answers[0].is_err());
    }
}
