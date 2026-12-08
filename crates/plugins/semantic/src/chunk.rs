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

/// How chunks are made: advanced when what is embedded of a file changes,
/// so that the vectors made before are told apart from the new ones as
/// another model's are (`vectors::Shape`), and every file is embedded
/// again.
/// 2: the root's own name is no longer read.
pub const VERSION: u32 = 2;

/// The chunk of `path`, a file under `root`, as [`of_path`] makes it of
/// what is below the root: nothing of the root is read with it, its own
/// name included. A vector is kept by its path below the root, so a root
/// renamed, or a drive mounted elsewhere, keeps vectors right; and the
/// root's name says nothing of one file it holds (a home folder's is its
/// user's).
pub fn of_file(root: &Path, path: &Path) -> String {
    of_path(path.strip_prefix(root).unwrap_or(path))
}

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

    /// Nothing of the root is read with a file's name, its own name
    /// included: rows are kept by their path below it, so a root renamed
    /// or a drive mounted elsewhere keeps vectors right, and a home
    /// folder's name (its user's) is in none.
    #[test]
    fn a_chunk_never_reads_the_root() {
        let root = Path::new("/home/someone/Documents");
        let chunk = |rel: &str| of_file(root, &root.join(rel));
        assert_eq!(chunk("CV.pdf"), "CV");
        assert_eq!(chunk("Factures/FactureEau.pdf"), "Factures / Facture Eau");
        assert_eq!(chunk("a/b/c/l'été.txt"), "b / c / l'été");
        assert_eq!(of_file(Path::new("/"), Path::new("/notes.md")), "notes");
        let elsewhere = Path::new("/media/drive/Documents copy");
        assert_eq!(
            of_file(elsewhere, &elsewhere.join("Factures/FactureEau.pdf")),
            chunk("Factures/FactureEau.pdf")
        );
        // Vectors made of the root's name are told apart.
        assert_eq!(VERSION, 2);
    }
}
