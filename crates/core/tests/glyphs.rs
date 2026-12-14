//! The fonts a folder's names need, made ready before the folder is shown
//! (`skwir_core::glyphs`, ADR-120): handed to what the window installs on
//! the thread that keys the names, before the listing takes them.

mod common;

use std::collections::HashSet;
use std::sync::Mutex;

/// What the stand-in for the window's text system was handed.
static SEEN: Mutex<Vec<char>> = Mutex::new(Vec::new());

#[test]
fn a_folder_s_names_have_their_fonts_ready_once_it_is_whole() {
    skwir_core::glyphs::set_preparer(Box::new(|characters: &[char]| {
        SEEN.lock().unwrap().extend_from_slice(characters);
    }));
    let dir = common::home_tempdir();
    for name in [
        "\u{3b1}\u{3b2} notes.txt",
        "\u{e44}\u{e17}\u{e22}.md",
        "plain.txt",
        "\u{65e5}\u{672c}\u{8a9e}",
    ] {
        std::fs::write(dir.path().join(name), b"").unwrap();
    }
    let root = common::home_tempdir();
    let app = common::app(root.path());
    // Until its listing is whole: what the pane shows then.
    common::navigate(&app, dir.path());
    let seen: HashSet<char> = SEEN.lock().unwrap().iter().copied().collect();
    let names = "\u{3b1}\u{3b2}\u{e44}\u{e17}\u{e22}\u{65e5}\u{672c}\u{8a9e}";
    let missing: String = names.chars().filter(|c| !seen.contains(c)).collect();
    assert!(missing.is_empty(), "not made ready: {missing:?}");
}
