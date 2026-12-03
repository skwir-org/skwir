//! Packages (ADR-158): folders the system shows and opens as one file, as
//! macOS does an application (`.app`) or a document (`.rtfd`). On disk a
//! package is a folder (`EntryKind::Directory`), which is what copies,
//! moves and counts go by; it is shown and opened as a file
//! (`Entry::is_dir` is false, `Entry::is_package` true).
//!
//! What makes a folder one is its name's extension, asked of the system
//! through a test the binary installs once at start (`set_test`: macOS's
//! asks whether the type declared for the extension conforms to
//! `com.apple.package`). Where none is installed (Linux, Windows) no
//! folder is a package. The answer is worked out from the name each time
//! it is asked, never stored on an entry, so no listing, stat, rename or
//! search result can leave it behind.
//!
//! Each thread keeps the answers it was given, by extension: a name with
//! no extension is answered without a lookup; one with the extension
//! asked last on this thread (a folder's names often share one) by a
//! comparison; any other by a map no other thread touches. The system is
//! asked once an extension a thread. The test never changes once
//! installed, so what a thread keeps is never wrong.

use std::cell::RefCell;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Whether a folder named with this extension (without its dot, ASCII
/// letters lowercased) is a package.
pub type Test = fn(&str) -> bool;

static TEST: OnceLock<Test> = OnceLock::new();

/// How many extensions a thread keeps before it forgets them all and
/// starts again: a folder of folders named with made-up extensions
/// (`x.3f9a…`) cannot grow what a thread keeps without bound. Ordinary
/// trees hold a few dozen extensions.
const KEPT: usize = 4096;

/// The longest extension lowercased on the stack, and kept as the one
/// asked last; a longer one (no package's) is lowercased into a vector.
const ON_STACK: usize = 32;

/// What a thread was told.
struct Answers {
    /// The extension asked last, its length and its answer.
    last: ([u8; ON_STACK], usize, bool),
    by_extension: crate::hashing::Map<Box<[u8]>, bool>,
}

thread_local! {
    static ANSWERS: RefCell<Answers> = RefCell::new(Answers {
        last: ([0; ON_STACK], 0, false),
        by_extension: crate::hashing::Map::default(),
    });
}

impl Answers {
    /// The answer for `extension`, lowercased: kept, or asked of `test`.
    fn answer(&mut self, extension: &[u8], test: Test) -> bool {
        let (last, len, answer) = &self.last;
        if *len == extension.len() && &last[..*len] == extension {
            return *answer;
        }
        let answer = if let Some(&known) = self.by_extension.get(extension) {
            known
        } else {
            let answer = asked(test, extension);
            if self.by_extension.len() >= KEPT {
                self.by_extension.clear();
            }
            self.by_extension.insert(extension.into(), answer);
            answer
        };
        if extension.len() <= ON_STACK {
            self.last.0[..extension.len()].copy_from_slice(extension);
            self.last.1 = extension.len();
            self.last.2 = answer;
        }
        answer
    }
}

/// The test's answer for `extension`: one that is no text (a name's
/// bytes no string holds, on Windows) names no type.
fn asked(test: Test, extension: &[u8]) -> bool {
    std::str::from_utf8(extension).is_ok_and(test)
}

/// Install the system's test, once, before the first entry is made: the
/// binary does, first thing at start. A later call is ignored, as what an
/// entry is must not change while it is shown.
pub fn set_test(test: Test) {
    let _ = TEST.set(test);
}

/// Whether the system here has packages: a test is installed.
pub fn known() -> bool {
    TEST.get().is_some()
}

/// Whether a folder named `name` is a package: the test's answer for its
/// extension, after its last dot (none for a name begun by its only dot,
/// `.app`, as `Path::extension` has it). `false` where no test is
/// installed.
pub fn named(name: &OsStr) -> bool {
    let Some(&test) = TEST.get() else {
        return false;
    };
    let name = name.as_encoded_bytes();
    let Some(dot) = name.iter().rposition(|&b| b == b'.') else {
        return false;
    };
    let extension = &name[dot + 1..];
    if dot == 0 || extension.is_empty() {
        return false;
    }
    let mut stack = [0u8; ON_STACK];
    let long;
    let lower: &[u8] = if extension.len() <= ON_STACK {
        let lower = &mut stack[..extension.len()];
        lower.copy_from_slice(extension);
        lower.make_ascii_lowercase();
        lower
    } else {
        long = extension.to_ascii_lowercase();
        &long
    };
    ANSWERS
        .try_with(|answers| answers.borrow_mut().answer(lower, test))
        // A thread ending, its own already gone: asked again.
        .unwrap_or_else(|_| asked(test, lower))
}

/// The topmost package below `root` holding `path`, where a walk of `root`,
/// which never enters one (`walks::Below`), would not find `path`. Neither
/// is asked itself: a walk asked of a package walks what it holds, and a
/// package is found itself. The names on the way alone are asked.
pub fn above(root: &Path, path: &Path) -> Option<PathBuf> {
    if !known() {
        return None;
    }
    let folders = path.strip_prefix(root).ok()?.parent()?;
    let at = folders.components().position(|c| named(c.as_os_str()))?;
    Some(root.join(folders.components().take(at + 1).collect::<PathBuf>()))
}

/// For tests and the bench on any system: install a test standing for
/// macOS's, where an application (`app`) and a document (`rtfd`) are
/// packages, whatever their case. Process-wide, as the binary's: in
/// core's own tests, it refuses in a process other tests share
/// (`locale::alone_in_process`).
#[doc(hidden)]
pub fn stand_in() {
    crate::locale::alone_in_process("which folders are packages");
    set_test(|extension| matches!(extension, "app" | "rtfd"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_a_package_by_its_extension() {
        stand_in();
        assert!(known());
        for name in ["Mail.app", "Ünïcode Notes.APP", "Report.rtfd", "x.y.App"] {
            assert!(named(OsStr::new(name)), "{name}");
        }
        for name in [
            ".app",
            "app",
            "Mail.app.d",
            "Mail",
            "notes.txt",
            "Mail.apps",
        ] {
            assert!(!named(OsStr::new(name)), "{name}");
        }
        // A long extension, past what is lowercased on the stack.
        let long = format!("x.{}", "A".repeat(ON_STACK + 1));
        assert!(!named(OsStr::new(&long)));
    }

    #[test]
    fn no_folder_is_one_without_a_test() {
        // Its own process (nextest), where nothing installed a test.
        crate::locale::alone_in_process("packages");
        assert!(!known());
        assert!(!named(OsStr::new("Mail.app")));
    }

    #[test]
    fn what_a_thread_keeps_stays_bounded() {
        stand_in();
        for n in 0..KEPT + 10 {
            assert!(!named(OsStr::new(&format!("x.e{n}"))));
        }
        assert!(ANSWERS.with(|a| a.borrow().by_extension.len()) <= KEPT);
        assert!(named(OsStr::new("Mail.app")));
    }
}
