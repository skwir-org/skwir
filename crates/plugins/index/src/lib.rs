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
//! the file was held whole. Everything is read on demand, on a worker, by
//! whoever asks (a search's `content:`, Properties, the harvest), never at
//! hydration.

use std::ffi::OsStr;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::entry::{Value, keys};
use skwir_core::fields::{FieldProvider, text_of};
use skwir_core::plugin::{Group, Plugin};
use skwir_core::preview::{self, Held};
use skwir_core::words;

mod closed;
mod folders;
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

/// What is read at a time from a file streamed for its hash: a cancel is
/// answered within one.
const CHUNK: usize = 1 << 20;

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
}

/// A text file's text, as `content:` reads its bytes: up to its first NUL,
/// a UTF-16 byte order mark decoded first, anything else as UTF-8 (what is
/// not, replaced). A file with a NUL in its first bytes is no text: it
/// says nothing. A file past what is held whole is not read here: an
/// error, so nothing is kept as its answer (the harvest counts it unread).
fn text_of_bytes(held: &Arc<Held>, cancel: &CancelToken) -> anyhow::Result<Option<Value>> {
    if held.head().contains(&0) && !has_utf16_mark(held.head()) {
        return Ok(None);
    }
    let Some(bytes) = held.whole(preview::WHOLE, cancel)? else {
        anyhow::bail!("larger than what is read of a file for its text");
    };
    anyhow::ensure!(!cancel.is_cancelled(), "cancelled");
    Ok(text_of([decode(&bytes)]))
}

fn has_utf16_mark(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF])
}

/// The text of a file's bytes, as grep reads them for `content:`.
fn decode(bytes: &[u8]) -> String {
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

    fn keys(&self) -> &'static [&'static str] {
        &[keys::TEXT]
    }

    fn accepts(&self, _key: &str, name: &OsStr) -> bool {
        skwir_platform::mime::by_name(name).is_some_and(|mime| PDF.contains(mime.as_str()))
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
}
