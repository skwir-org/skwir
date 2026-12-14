//! The fonts a text needs, made ready before it is drawn (ADR-120, amended
//! 2026-12-14): a folder appears whole, the fonts of its names included.
//!
//! Where the window's text system ranks the system's fonts for each
//! language a line is asked in (Linux's fontconfig index: 8 to 20 ms a
//! language, the first time in a run), a name in a script the window's
//! languages are not written in (a folder's Thai names) would have its
//! language ranked on the window's thread as it is first laid out. The
//! characters of the names a listing brings are handed instead to what the
//! window installs (`set_preparer`: its text system's), on the thread that
//! keys those names for the order (`location::EventSink`), before the
//! listing takes them: a folder's, a search's, the trash's, each batch as it
//! is sent. A preview's text is handed to it on the worker that reads it.
//! The window then ranks no font for them, and no name is drawn twice:
//! never first in boxes or another face. What the window lays out unprepared
//! (a name typed) is ranked where it is laid out, as before.
//!
//! The window's text system is the process's, so what makes the fonts ready
//! is too: installed once, as the window starts. With none installed
//! (headless tests, the command line, a Mac and Windows, whose systems find
//! a character's font themselves) nothing is collected nor done.

use std::ffi::OsStr;
use std::sync::OnceLock;

/// What makes the fonts drawing some characters ready, from any thread:
/// cheap once they are (a check a script).
pub type Preparer = Box<dyn Fn(&[char]) + Send + Sync>;

static PREPARER: OnceLock<Preparer> = OnceLock::new();

/// Install what makes the fonts ready, once: the window does as it starts.
/// A later call is ignored.
pub fn set_preparer(preparer: Preparer) {
    let _ = PREPARER.set(preparer);
}

/// Whether anything makes the fonts ready: else what would be handed to it
/// is not collected.
pub fn prepares() -> bool {
    PREPARER.get().is_some()
}

/// The characters of some texts, each once, to be made ready together:
/// ASCII left out, which the fonts ranked for the window's own language as
/// it starts draw.
#[derive(Debug, Default)]
pub struct Characters {
    seen: crate::hashing::Set<char>,
    list: Vec<char>,
}

impl Characters {
    /// Characters to collect, or none where nothing makes the fonts ready.
    pub fn collecting() -> Option<Self> {
        prepares().then(Self::default)
    }

    /// The characters of `text` not collected before: a text all ASCII is
    /// one look at its bytes.
    pub fn add(&mut self, text: &str) {
        if text.is_ascii() {
            return;
        }
        for character in text.chars() {
            if !character.is_ascii() && self.seen.insert(character) {
                self.list.push(character);
            }
        }
    }

    /// The characters of a name, its bytes read as UTF-8 where they are
    /// (a name that is not is shown with its other bytes replaced).
    pub fn add_name(&mut self, name: &OsStr) {
        let bytes = name.as_encoded_bytes();
        if bytes.is_ascii() {
            return;
        }
        for chunk in bytes.utf8_chunks() {
            self.add(chunk.valid());
        }
    }

    /// Those collected, in the order first met.
    pub fn as_slice(&self) -> &[char] {
        &self.list
    }

    /// Make the fonts drawing them ready, on this thread.
    pub fn prepare(&self) {
        if self.list.is_empty() {
            return;
        }
        if let Some(prepare) = PREPARER.get() {
            prepare(&self.list[..]);
        }
    }
}

/// Make the fonts drawing `text` ready, on this thread: a preview's text,
/// on the worker reading it.
pub fn prepare(text: &str) {
    if let Some(mut characters) = Characters::collecting() {
        characters.add(text);
        characters.prepare();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_are_collected_once_without_ascii() {
        let mut characters = Characters::default();
        characters.add("plain.txt");
        characters.add("αβγ.txt");
        characters.add("βγδ ไทย");
        characters.add_name(OsStr::new("caf\u{e9}"));
        assert_eq!(
            characters.as_slice(),
            ['α', 'β', 'γ', 'δ', 'ไ', 'ท', 'ย', '\u{e9}']
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_name_that_is_no_utf8_gives_what_is() {
        use std::os::unix::ffi::OsStrExt as _;
        let mut characters = Characters::default();
        characters.add_name(OsStr::from_bytes(b"\xffna\xc3\xafve"));
        assert_eq!(characters.as_slice(), ['\u{ef}']);
    }

    #[test]
    fn nothing_is_collected_where_nothing_prepares() {
        // Its own process (nextest), where nothing installed a preparer.
        crate::locale::alone_in_process("what makes the fonts ready");
        assert!(!prepares());
        assert!(Characters::collecting().is_none());
        prepare("ไทย");
    }
}
