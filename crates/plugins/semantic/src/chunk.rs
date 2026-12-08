//! What of a file is embedded for a search of names by meaning: its name
//! without its extension, after the names of the two folders above it,
//! each made words (`_`, `-` and `.` read as spaces, words run together
//! split where a lowercase letter meets a capital): `Factures/2024/
//! FactureEau_mars.pdf` is "Factures / 2024 / Facture Eau mars". The
//! folders say what a name alone does not (`IMG_0412.jpg` in `Vacances
//! Bretagne`); more of them blur what the name says (measured by
//! `skwir-bench embed`, 2026-12-08).

use std::path::Path;

/// How many folders above a file are read with its name.
pub const FOLDERS: usize = 2;

/// The chunk of `path`: its name's stem after its last [`FOLDERS`]
/// folders' names, each as words. Names that are not UTF-8 are read with
/// their invalid bytes replaced.
pub fn of_path(path: &Path) -> String {
    let mut parts: Vec<String> = path
        .components()
        .filter_map(|part| match part {
            std::path::Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let name = parts.pop().unwrap_or_default();
    let stem = stem_of(&name);
    let from = parts.len().saturating_sub(FOLDERS);
    let mut out = String::new();
    for part in parts[from..].iter().map(String::as_str).chain([stem]) {
        if !out.is_empty() {
            out.push_str(" / ");
        }
        out.push_str(&words_of(part));
    }
    out
}

/// `name` without its extension (`.tar.gz` as one); a name that is all
/// extension (`.bashrc`) is kept whole.
fn stem_of(name: &str) -> &str {
    if let Some(stem) = name.strip_suffix(".tar.gz").filter(|stem| !stem.is_empty()) {
        return stem;
    }
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    }
}

/// `s` with `_`, `-` and `.` made spaces, and words run together
/// (`FactureEau`) split where a lowercase letter meets a capital, the
/// spaces at its ends left out (a hidden file's dot).
fn words_of(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    let mut prev: Option<char> = None;
    for c in s.chars() {
        let c = if matches!(c, '_' | '-' | '.') { ' ' } else { c };
        if c.is_uppercase() && prev.is_some_and(char::is_lowercase) {
            out.push(' ');
        }
        out.push(c);
        prev = Some(c);
    }
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_is_the_name_after_two_folders_as_words() {
        let chunk = |path: &str| of_path(Path::new(path));
        assert_eq!(
            chunk("/home/someone/Factures/2024/FactureEau_mars.pdf"),
            "Factures / 2024 / Facture Eau mars"
        );
        assert_eq!(
            chunk("Vacances-Bretagne/IMG_0412.jpg"),
            "Vacances Bretagne / IMG 0412"
        );
        assert_eq!(chunk("l'été/notes.tar.gz"), "l'été / notes");
        assert_eq!(chunk("/.bashrc"), "bashrc");
        assert_eq!(chunk("CV.pdf"), "CV");
    }
}
