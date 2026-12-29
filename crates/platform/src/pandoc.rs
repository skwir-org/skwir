//! Pandoc, where it is installed: what it reads, and how it is run on a
//! file nobody vouched for. It runs in its own sandbox (`--sandbox`, from
//! Pandoc 2.15: it reads the file it is named and nothing else, and
//! fetches nothing), and in the converters' where the system has one; a
//! Pandoc too old for its own runs only in the system's (ADR-039). Its
//! readers' documents' preview (ADR-030) and Convert To (ADR-179) ask it
//! here alike.
use crate::{process, sandbox};
use parking_lot::Mutex;
use skwir_core::CancelToken;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

/// How long Pandoc may take to say what it is.
const ASKING: Duration = Duration::from_secs(10);

/// The installed Pandoc, the formats it reads, and whether it has its own
/// sandbox.
#[derive(Clone, Debug)]
pub struct Pandoc {
    pub path: PathBuf,
    formats: Vec<String>,
    version: (u32, u32),
    sandboxes: bool,
}

/// What each installed Pandoc said of itself, by its path and date: asked
/// once, not for every file.
type Said = (Vec<String>, (u32, u32));

fn known() -> &'static Mutex<HashMap<(PathBuf, SystemTime), Said>> {
    static KNOWN: OnceLock<Mutex<HashMap<(PathBuf, SystemTime), Said>>> = OnceLock::new();
    KNOWN.get_or_init(Mutex::default)
}

/// The version a Pandoc's `--version` says, its major and minor numbers:
/// its first line names it, `pandoc 3.7.0.2`. None for what says none.
fn version_of(version: &str) -> (u32, u32) {
    let number = version.lines().next().and_then(|line| {
        line.split_whitespace()
            .find(|word| word.starts_with(|c: char| c.is_ascii_digit()))
    });
    let mut parts = number.into_iter().flat_map(|n| n.split('.'));
    let major = parts.next().and_then(|p| p.parse::<u32>().ok());
    let minor = parts
        .next()
        .and_then(|p| p.parse::<u32>().ok())
        .unwrap_or(0);
    major.map_or((0, 0), |major| (major, minor))
}

/// Whether a Pandoc of `version` has its own sandbox (`--sandbox`, from
/// Pandoc 2.15).
fn has_sandbox(version: (u32, u32)) -> bool {
    version >= (2, 15)
}

/// What the Pandoc at `path` says of itself: the formats it reads, and
/// whether it has its own sandbox.
fn ask_about(path: &Path) -> Option<Said> {
    let ask = |argument: &str| {
        process::run(
            process::command(path).arg(argument),
            &CancelToken::new(),
            ASKING,
        )
        .ok()
        .map(|said| String::from_utf8_lossy(&said).into_owned())
    };
    let formats: Vec<String> = ask("--list-input-formats")?
        .lines()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect();
    let version = ask("--version").map_or((0, 0), |v| version_of(&v));
    Some((formats, version))
}

impl Pandoc {
    /// Pandoc, if it is installed and can run: in its own sandbox, or in
    /// the system's. Asks it, the first time, its version and which
    /// formats it reads: call from a worker.
    pub fn find() -> Option<Pandoc> {
        let path = process::required("pandoc").ok()?;
        let modified = path.metadata().ok()?.modified().ok()?;
        let key = (path.clone(), modified);
        let known_now = known().lock().get(&key).cloned();
        let (formats, version) = if let Some(said) = known_now {
            said
        } else {
            let said = ask_about(&path)?;
            known().lock().insert(key, said.clone());
            said
        };
        let sandboxes = has_sandbox(version);
        (sandboxes || sandbox::available()).then_some(Pandoc {
            path,
            formats,
            version,
            sandboxes,
        })
    }

    /// Whether it reads `format`, by its reader's name (`rtf`, `rst`).
    pub fn reads(&self, format: &str) -> bool {
        self.formats.iter().any(|f| f == format)
    }

    /// Whether it has a sandbox of its own (Pandoc 2.15 and later).
    pub fn sandboxes(&self) -> bool {
        self.sandboxes
    }

    /// Whether it puts a page's pictures in it (`--embed-resources`,
    /// from Pandoc 2.19; `--self-contained` before, which a later one may
    /// drop).
    pub fn embeds(&self) -> bool {
        self.version >= (2, 19)
    }

    /// Pandoc set to read `source`, in `work`: isolated where the system
    /// isolates, and in its own sandbox when it has one (which lets it run
    /// where the system has none). The caller adds what it is asked.
    pub fn untrusted(&self, source: &Path, work: &Path) -> anyhow::Result<sandbox::Untrusted> {
        let otherwise = if self.sandboxes {
            sandbox::Otherwise::Run
        } else {
            sandbox::Otherwise::Refuse
        };
        let run = sandbox::untrusted(&self.path, source, work, otherwise)?;
        Ok(self.within(run))
    }

    /// `run`, Pandoc's, kept to its own sandbox when it has one.
    pub fn within(&self, mut run: sandbox::Untrusted) -> sandbox::Untrusted {
        if self.sandboxes {
            run.command.arg("--sandbox");
        }
        run
    }
}

/// Pandoc's reader for a file of type `mime`, among the formats Convert
/// To reads by it: markup, and the word processors' documents it reads
/// (whose other conversions are `LibreOffice`'s). One name a type,
/// matched through the database's aliases.
pub fn reader_of(mime: &str) -> Option<&'static str> {
    READERS
        .iter()
        .find(|(types, _)| types.contains(mime))
        .map(|&(_, reader)| reader)
}

/// Every type `reader_of` knows, with its reader.
pub fn readers() -> impl Iterator<Item = (&'static str, &'static str)> {
    READERS
        .iter()
        .flat_map(|(types, reader)| types.names().iter().map(move |&mime| (mime, *reader)))
}

static READERS: [(crate::mime::Types, &str); 11] = [
    (crate::mime::Types::new(&["text/markdown"]), "markdown"),
    (crate::mime::Types::new(&["text/x-rst"]), "rst"),
    (crate::mime::Types::new(&["text/org"]), "org"),
    (crate::mime::Types::new(&["text/x-tex"]), "latex"),
    (crate::mime::Types::new(&["text/html"]), "html"),
    (
        crate::mime::Types::new(&["application/x-docbook+xml"]),
        "docbook",
    ),
    (
        crate::mime::Types::new(&["application/x-ipynb+json"]),
        "ipynb",
    ),
    (
        crate::mime::Types::new(&["application/x-fictionbook+xml"]),
        "fb2",
    ),
    (
        crate::mime::Types::new(&[
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ]),
        "docx",
    ),
    (
        crate::mime::Types::new(&["application/vnd.oasis.opendocument.text"]),
        "odt",
    ),
    (crate::mime::Types::new(&["application/rtf"]), "rtf"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_own_sandbox_comes_with_pandoc_2_15() {
        let sandboxes = |said: &str| has_sandbox(version_of(said));
        assert!(sandboxes("pandoc 3.7.0.2\nFeatures: +server +lua\n"));
        assert!(sandboxes("pandoc.exe 2.15\n"));
        assert!(sandboxes("pandoc 2.19.2\n"));
        assert!(!sandboxes("pandoc 2.9.2.1\n"));
        assert!(!sandboxes("pandoc 2.14.2\n"));
        assert!(!sandboxes("not pandoc at all"));
        assert!(!sandboxes(""));
        assert_eq!(version_of("pandoc 3.7.0.2\n"), (3, 7));
    }

    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn every_reader_s_type_is_one_the_database_knows() {
        let known: std::collections::HashSet<_> = crate::mime::known().into_iter().collect();
        for (mime, reader) in readers() {
            let mime = crate::mime::unalias(&crate::mime::Mime(mime.to_owned()));
            assert!(known.contains(&mime), "{mime:?} ({reader})");
        }
        assert_eq!(reader_of("text/x-markdown"), Some("markdown"), "an alias");
        assert_eq!(reader_of("text/plain"), None);
    }
}
