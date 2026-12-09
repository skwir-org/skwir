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

/// How a file's text is cut into passages ([`passages`]): advanced when
/// that changes, so that the vectors made before are told apart from the
/// new ones (`vectors::Shape`) and every file's text is embedded again.
pub const PASSAGES_VERSION: u32 = 1;

/// About how many tokens a passage holds (ADR-094, 2), counted as
/// [`units`] reckons them: the model's tokenizer is not asked, so that
/// cutting reads no model.
pub const PASSAGE_UNITS: usize = 256;

/// The most of the passage before that a passage begins with: its last
/// piece where it is this short, so a thought cut between two passages
/// is whole in one of them.
const OVERLAP_UNITS: usize = PASSAGE_UNITS / 4;

/// The passages of `text`, of its first `cap` bytes (cut where a
/// character ends): each about [`PASSAGE_UNITS`] tokens, ended where a
/// sentence or a line ends, a sentence longer than that cut between its
/// words (between its characters in a script written without spaces, or
/// a run of letters as long); each begins with the last sentence of the
/// one before where that is short ([`OVERLAP_UNITS`]), a line's end after
/// it or not. Each is its byte range in `text`, spaces at
/// its ends left out, and its text; one with no letter nor digit is left
/// out.
pub fn passages(text: &str, cap: usize) -> Vec<(std::ops::Range<u32>, &str)> {
    let text = &text[..text.floor_char_boundary(cap.min(text.len()))];
    let mut out = Vec::new();
    // The pieces of the passage being made: (start, end, units).
    let mut held: Vec<(usize, usize, usize)> = Vec::new();
    let mut units_held = 0;
    let emit = |held: &[(usize, usize, usize)], out: &mut Vec<_>| {
        if let (Some(first), Some(last)) = (held.first(), held.last()) {
            push_passage(text, first.0, last.1, out);
        }
    };
    for (start, end) in sentences(text) {
        for piece in pieces(text, start, end) {
            if units_held + piece.2 > PASSAGE_UNITS && !held.is_empty() {
                emit(&held, &mut out);
                // The last piece that says something again, where short,
                // with the line ends after it: the overlap. A sentence
                // ended at a line's end is followed by that end alone
                // (`\n`, `\r\n`, blank lines), which says nothing.
                let last = held.iter().rposition(|held| held.2 > 0);
                let kept = last.filter(|&at| held[at].2 <= OVERLAP_UNITS);
                units_held = kept.map_or(0, |at| held[at].2);
                held.drain(..kept.unwrap_or(held.len()));
            }
            units_held += piece.2;
            held.push(piece);
        }
    }
    // What is left: never the overlap alone, a piece always follows it.
    emit(&held, &mut out);
    out
}

/// `text[start..end]`, spaces at its ends left out, as a passage, where it
/// holds a letter or a digit.
fn push_passage<'a>(
    text: &'a str,
    start: usize,
    end: usize,
    out: &mut Vec<(std::ops::Range<u32>, &'a str)>,
) {
    let raw = &text[start..end];
    let trimmed = raw.trim();
    if !trimmed.chars().any(char::is_alphanumeric) {
        return;
    }
    let from = start + (raw.len() - raw.trim_start().len());
    let to = from + trimmed.len();
    // A text is at most `fields::TEXT_MAX` bytes: its offsets fit.
    let range = u32::try_from(from).unwrap_or(u32::MAX)..u32::try_from(to).unwrap_or(u32::MAX);
    out.push((range, trimmed));
}

/// The sentences of `text`, as byte ranges one after the other: each
/// ended after a full stop, a question or an exclamation mark followed by
/// a space (a CJK one by anything), or at the end of a line.
fn sentences(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let next = chars.peek().map(|&(_, next)| next);
        let ends = match c {
            '\n' | '。' | '！' | '？' => true,
            '.' | '!' | '?' | '…' => next.is_none_or(char::is_whitespace),
            _ => false,
        };
        if ends {
            let end = at + c.len_utf8();
            out.push((start, end));
            start = end;
        }
    }
    if start < text.len() {
        out.push((start, text.len()));
    }
    out
}

/// `text[start..end]` as pieces of at most [`PASSAGE_UNITS`]: itself where
/// it is that short, else cut between its words, a word longer than that
/// (a script without spaces, a run of letters) between its characters,
/// each piece of it counted as [`units`] counts a word. Each with its
/// units.
fn pieces(text: &str, start: usize, end: usize) -> Vec<(usize, usize, usize)> {
    let whole = units(&text[start..end]);
    if whole <= PASSAGE_UNITS {
        return vec![(start, end, whole)];
    }
    let mut out = Vec::new();
    let mut from = start;
    let mut held = 0;
    let mut at = start;
    for word in text[start..end].split_inclusive(char::is_whitespace) {
        let word_units = units(word);
        if word_units > PASSAGE_UNITS {
            // A run of characters with no space: cut between them.
            if at > from {
                out.push((from, at, held));
            }
            let mut piece_from = at;
            let mut piece = Word::default();
            for (offset, c) in word.char_indices() {
                let longer = piece.and(c);
                if longer.units() > PASSAGE_UNITS && piece.units() > 0 {
                    out.push((piece_from, at + offset, piece.units()));
                    piece_from = at + offset;
                    piece = Word::default().and(c);
                } else {
                    piece = longer;
                }
            }
            at += word.len();
            from = piece_from;
            held = piece.units();
            continue;
        }
        if held + word_units > PASSAGE_UNITS && at > from {
            out.push((from, at, held));
            from = at;
            held = 0;
        }
        held += word_units;
        at += word.len();
    }
    if at > from {
        out.push((from, at, held));
    }
    out
}

/// About how many tokens a multilingual word-piece tokenizer makes of `text`:
/// a word one, and one more for each eight letters past its first eight;
/// a Chinese or Japanese character one each.
fn units(text: &str) -> usize {
    text.split_whitespace()
        .map(|word| word.chars().fold(Word::default(), Word::and).units())
        .sum()
}

/// The characters of a word, or of a piece of one, as [`units`] counts
/// them: what a word cut between its characters ([`pieces`]) counts too,
/// so that its pieces are as long as the rest of a passage reckons.
#[derive(Clone, Copy, Default)]
struct Word {
    /// Chinese characters and kana: a token each.
    wide: usize,
    /// Other letters, digits and marks.
    narrow: usize,
}

impl Word {
    /// With `c` after it; a space counts for nothing.
    fn and(self, c: char) -> Word {
        if is_wide(c) {
            Word {
                wide: self.wide + 1,
                ..self
            }
        } else if c.is_whitespace() {
            self
        } else {
            Word {
                narrow: self.narrow + 1,
                ..self
            }
        }
    }

    /// Its units: a wide character one, and its other characters one, and
    /// one more for each eight past their first eight.
    fn units(self) -> usize {
        self.wide + usize::from(self.narrow > 0) * (1 + self.narrow.saturating_sub(1) / 8)
    }
}

/// A Chinese character or kana: a token of its own.
fn is_wide(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}')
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
    /// Passages cover the text in order, each a slice of it at its byte
    /// range, about `PASSAGE_UNITS` long, ended where a sentence ends, the
    /// next begun with the last sentence where it is short.
    #[test]
    fn passages_are_slices_cut_where_sentences_end() {
        let sentence = "Le contrat de location précise le montant du loyer et des charges. ";
        let text = sentence.repeat(60);
        let made = passages(&text, usize::MAX);
        assert!(made.len() > 1, "{} passages", made.len());
        for (range, passage) in &made {
            assert_eq!(&text[range.start as usize..range.end as usize], *passage);
            assert!(passage.ends_with('.'), "{passage:?}");
            assert!(units(passage) <= PASSAGE_UNITS, "{}", units(passage));
        }
        // Each begins with the end of the one before: the overlap.
        for pair in made.windows(2) {
            assert!(
                pair[1].0.start < pair[0].0.end,
                "{:?} {:?}",
                pair[0].0,
                pair[1].0
            );
        }
        assert_eq!(made.first().map(|(r, _)| r.start), Some(0));
        assert_eq!(
            made.last().map(|(r, _)| r.end as usize),
            Some(text.trim_end().len())
        );
    }

    #[test]
    fn passages_keep_to_the_cap_and_to_characters() {
        let text = "Une facture d'électricité. ".repeat(400);
        // A cap inside a character ('é' is two bytes) is cut before it.
        let cap = text.find('é').expect("an é") + 1;
        let made = passages(&text, cap);
        assert!(made.iter().all(|(range, _)| range.end as usize <= cap));
        let made = passages(&text, 1024);
        assert!(made.iter().all(|(range, _)| range.end as usize <= 1024));
        assert!(!made.is_empty());
        assert!(passages("", 1024).is_empty());
        assert!(passages(" \n\t — … \n", 1024).is_empty());
    }

    /// A sentence longer than a passage is cut between its words; a script
    /// without spaces, between its characters.
    #[test]
    fn passages_cut_long_sentences_between_words_and_characters() {
        let long = "mot ".repeat(PASSAGE_UNITS * 3);
        let made = passages(&long, usize::MAX);
        assert!(made.len() >= 3, "{}", made.len());
        assert!(made.iter().all(|(_, p)| units(p) <= PASSAGE_UNITS));
        let han = "電".repeat(PASSAGE_UNITS * 2 + 7);
        let made = passages(&han, usize::MAX);
        assert!(made.len() >= 3, "{}", made.len());
        for (range, passage) in &made {
            assert_eq!(&han[range.start as usize..range.end as usize], *passage);
            assert!(units(passage) <= PASSAGE_UNITS);
        }
        assert_eq!(made.last().map(|(r, _)| r.end as usize), Some(han.len()));
    }

    /// A sentence ended at a line's end (`\n`, `\r\n`, a blank line after
    /// it) is the overlap all the same: the next passage begins with it.
    #[test]
    fn passages_overlap_where_sentences_end_lines() {
        for end in ["\n", "\r\n", "\n\n", " \r\n\r\n"] {
            let mut text = String::new();
            for n in 0..80 {
                text.push_str("Le bail numéro ");
                text.push_str(&n.to_string());
                text.push_str(" précise le loyer et les charges.");
                text.push_str(end);
            }
            let made = passages(&text, usize::MAX);
            assert!(made.len() > 2, "{end:?}: {} passages", made.len());
            for pair in made.windows(2) {
                let (before, after) = (&pair[0], &pair[1]);
                let last = before.1.lines().last().unwrap().trim();
                assert!(
                    after.1.starts_with(last),
                    "{end:?}: {:?} does not begin with {last:?}",
                    after.1.chars().take(40).collect::<String>()
                );
                assert!(after.0.start < before.0.end, "{end:?}");
            }
        }
    }

    /// A run of letters with no space is counted as a word is, a unit for
    /// each eight letters: cut where its units fill a passage, never at
    /// each 256 letters. Just short of a passage it is one; just past, two.
    #[test]
    fn a_run_of_letters_is_cut_as_its_units_count() {
        let run = "abcdefgh".repeat(1000);
        assert_eq!(units(&run), 1000);
        let made = passages(&run, usize::MAX);
        assert_eq!(made.len(), 4, "{} passages", made.len());
        let mut at = 0;
        for (range, passage) in &made {
            assert_eq!(range.start as usize, at);
            assert!(units(passage) <= PASSAGE_UNITS, "{}", units(passage));
            at = range.end as usize;
        }
        assert_eq!(at, run.len());
        let letters = |n: usize| "x".repeat(n);
        assert_eq!(units(&letters(8 * PASSAGE_UNITS)), PASSAGE_UNITS);
        assert_eq!(passages(&letters(8 * PASSAGE_UNITS), usize::MAX).len(), 1);
        assert_eq!(
            passages(&letters(8 * PASSAGE_UNITS + 1), usize::MAX).len(),
            2
        );
        // Within a sentence of words, its pieces as long.
        let text = format!("Une pièce jointe : {} fin.", "q".repeat(5000));
        let made = passages(&text, usize::MAX);
        assert!(made.len() <= 4, "{} passages", made.len());
    }

    #[test]
    fn a_short_text_is_one_passage() {
        let text = "  Compte rendu de la réunion du 3 mars.\nOrdre du jour : budget.  ";
        let made = passages(text, usize::MAX);
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].1, text.trim());
    }
}
