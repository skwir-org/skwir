//! What the address field asks of the query language while it is typed
//! in: the pieces of the text and what each is ([`tokens_at`], for its
//! colours), what the term at the caret can go on with ([`complete`]),
//! whether the text parses ([`check`], [`problem`]), and a reading of
//! plain words as terms ([`interpret`], the rule half of `query.ask`).
//!
//! Pure. The field draws what these answer and knows no syntax: a term is
//! split as the parser splits it, and checked by parsing it alone, so a
//! message is the parser's own. A term still being typed at the caret (a
//! key with no value yet, the start of a value offered, the digits of a
//! date) is not an error until the caret leaves it.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use parking_lot::Mutex;
use serde::Serialize;
use skwir_core::app::App;
use skwir_core::command::{Invocation, Outcome};
use skwir_core::metadata::tag_leaf;
use skwir_core::reference::floor_boundary;
use skwir_core::words;
use skwir_core::words::{List, Name, Tag, Words};
use skwir_core::workspace::PaneId;
use skwir_platform::mime::Kind;

use crate::facets::{PERIODS, Presets, periods, sizes};
use crate::lang;

/// A key of the language: its name, the icon its values are drawn with,
/// what it takes (said beside it when offered), and whether it is an
/// option (where and how a search looks) rather than a test.
struct KeyInfo {
    name: &'static str,
    /// What it tests or sets, in words (the reference's, ADR-137).
    means: fn() -> Words,
    icon: &'static str,
    /// Examples of its values: as written, or words around them.
    example: fn() -> Words,
    option: bool,
}

/// Every key the parser knows, in the order they are offered: what is
/// asked most first.
static KEYS: [KeyInfo; 22] = [
    key(
        "kind",
        || {
            words!(
                query_key_kind = "Of a kind",
                note = "What the key kind: of a search tests, in its reference and beside it when offered."
            )
        },
        "grid",
        || Words::as_written("image, video, document…"),
        false,
    ),
    key(
        "modified",
        || {
            words!(
                query_key_modified = "Modified",
                note = "What the key modified: of a search tests: when files were last changed."
            )
        },
        "calendar",
        || Words::as_written("today, last-week, 2026-05, <7d"),
        false,
    ),
    key(
        "size",
        || {
            words!(
                query_key_size = "Of a size",
                note = "What the key size: of a search tests."
            )
        },
        "sliders",
        || Words::as_written(">100M, <1M, 1M..100M"),
        false,
    ),
    key(
        "tag",
        || {
            words!(
                query_key_tag = "With a tag",
                note = "What the key tag: of a search tests."
            )
        },
        "tag",
        || {
            words!(
                query_key_tag_example = "a tag, or * for any; #tag too",
                note = "The values of the key tag: of a search; * and #tag are written as the search language writes them: keep them."
            )
        },
        false,
    ),
    key(
        "content",
        || {
            words!(
                query_key_content = "Holding text",
                note = "What the key content: of a search tests: text the files hold."
            )
        },
        "contents",
        || {
            words!(
                query_key_content_example = "\"words\" or /regex/",
                note = "The values of the key content: of a search: words in quotes, or a pattern between slashes; keep the quotes and the slashes."
            )
        },
        false,
    ),
    key(
        "taken",
        || {
            words!(
                query_key_taken = "Taken, pictures and videos",
                note =
                    "What the key taken: of a search tests: when a picture or a video was taken."
            )
        },
        "calendar",
        || {
            words!(
                query_key_taken_example = "2023, last-year, by the camera's clock",
                note = "The values of the key taken: of a search; 2023 and last-year are written as the search language writes them: keep them."
            )
        },
        false,
    ),
    key(
        "name",
        || {
            words!(
                query_key_name = "Named",
                note = "What the key name: of a search tests."
            )
        },
        "search",
        || Words::as_written("*.pdf, report-??"),
        false,
    ),
    key(
        "ext",
        || {
            words!(
                query_key_ext = "With an extension",
                note = "What the key ext: of a search tests."
            )
        },
        "search",
        || Words::as_written("pdf,jpg"),
        false,
    ),
    key(
        "type",
        || {
            words!(
                query_key_type = "Files, folders or links",
                note = "What the key type: of a search tests."
            )
        },
        "search",
        || Words::as_written("file, dir, symlink"),
        false,
    ),
    key(
        "created",
        || {
            words!(
                query_key_created = "Made",
                note = "What the key created: of a search tests: when files were made."
            )
        },
        "calendar",
        || Words::as_written("this-month, >1y"),
        false,
    ),
    key(
        "accessed",
        || {
            words!(
                query_key_accessed = "Last opened",
                note = "What the key accessed: of a search tests."
            )
        },
        "calendar",
        || Words::as_written("yesterday, <3d"),
        false,
    ),
    key(
        "page",
        || {
            words!(
                query_key_page = "An archive with a page tagged",
                note = "What the key page: of a search tests: a comic one of whose pages has the tags after it, another archive one of whose files has them."
            )
        },
        "tag",
        || Words::as_written("#beach, (#beach #sunset)"),
        false,
    ),
    key(
        "rating",
        || {
            words!(
                query_key_rating = "Rated",
                note = "What the key rating: of a search tests."
            )
        },
        "star",
        || Words::as_written(">=3, 2..4"),
        false,
    ),
    key(
        "comment",
        || {
            words!(
                query_key_comment = "With a comment holding",
                note = "What the key comment: of a search tests: words a file's comment holds."
            )
        },
        "comment",
        || {
            words!(
                query_key_comment_example = "words in a file's comment",
                note = "The values of the key comment: of a search."
            )
        },
        false,
    ),
    key(
        "mime",
        || {
            words!(
                query_key_mime = "Of a type",
                note = "What the key mime: of a search tests: a file's type (image/png)."
            )
        },
        "search",
        || Words::as_written("image/*, application/pdf"),
        false,
    ),
    key(
        "near",
        || {
            words!(
                query_key_near = "Made near a point",
                note = "What the key near: of a search tests: where a picture was taken."
            )
        },
        "map",
        || Words::as_written("45.0,6.0~5km"),
        false,
    ),
    key(
        "inside",
        || {
            words!(
                query_key_inside = "Made inside a box",
                note = "What the key inside: of a search tests: where a picture was taken."
            )
        },
        "map",
        || {
            words!(
                query_key_inside_example = "south,west,north,east",
                note = "The values of the key inside: of a search: the box's edges, in that order, separated by commas as the search language writes them."
            )
        },
        false,
    ),
    key(
        "in",
        || {
            words!(
                query_key_in = "Where to look",
                note = "What the option in: of a search sets."
            )
        },
        "folder",
        || {
            words!(
                query_key_in_example = "a folder, \"~/My Files\"",
                note = "The values of the option in: of a search; \"~/My Files\" is a folder written as the search language writes it."
            )
        },
        true,
    ),
    key(
        "depth",
        || {
            words!(
                query_key_depth = "How deep to look",
                note = "What the option depth: of a search sets."
            )
        },
        "layers",
        || {
            words!(
                query_key_depth_example = "how many folders down it looks: 2",
                note =
                    "The values of the option depth: of a search: how many folders down it looks."
            )
        },
        true,
    ),
    key(
        "hidden",
        || {
            words!(
                query_key_hidden = "Hidden files too, or never",
                note = "What the option hidden: of a search sets."
            )
        },
        "eye",
        || Words::as_written("true, false"),
        true,
    ),
    key(
        "excluded",
        || {
            words!(
                query_key_excluded = "Excluded folders too",
                note = "What the option excluded: of a search sets: whether it looks in the folders searches leave out."
            )
        },
        "folder",
        || {
            words!(
                query_key_excluded_example =
                    "what your exclusions leave out too: { $yes }, { $no }",
                yes = "true",
                no = "false",
                note = "The values of the option excluded: of a search; yes and no are its values, as written."
            )
        },
        true,
    ),
    key(
        "case",
        || {
            words!(
                query_key_case = "Capitals told apart, or not",
                note = "What the option case: of a search sets."
            )
        },
        "code",
        || Words::as_written("sensitive, insensitive"),
        true,
    ),
];

const fn key(
    name: &'static str,
    means: fn() -> Words,
    icon: &'static str,
    example: fn() -> Words,
    option: bool,
) -> KeyInfo {
    KeyInfo {
        name,
        means,
        icon,
        example,
        option,
    }
}

/// Every key, as the reference says it: written before its value
/// (`kind:`), what it means, examples of its values, and whether it is an
/// option rather than a test.
pub fn keys_said() -> impl Iterator<Item = (String, Words, Words, bool)> {
    KEYS.iter()
        .map(|k| (format!("{}:", k.name), (k.means)(), (k.example)(), k.option))
}

fn key_info(name: &str) -> Option<&'static KeyInfo> {
    KEYS.iter().find(|k| k.name == name)
}

/// Keys written before a comparison with no colon (`size>10M`).
const COMPARED: [&str; 6] = ["size", "rating", "modified", "created", "accessed", "taken"];

/// The times a value is a date or a period of.
const TIMES: [&str; 4] = ["modified", "created", "accessed", "taken"];

/// How many stars, as the field offers them.
fn ratings() -> Presets {
    vec![
        (
            words!(
                query_rating_one = "One star or more",
                note = "A rating a search offers."
            ),
            ">=1".to_owned(),
        ),
        (
            words!(
                query_rating_three = "Three stars or more",
                note = "A rating a search offers."
            ),
            ">=3".to_owned(),
        ),
        (
            words!(
                query_rating_five = "Five stars",
                note = "A rating a search offers."
            ),
            "5".to_owned(),
        ),
        (
            words!(
                query_rating_none = "Unrated",
                note = "A rating a search offers: files not rated."
            ),
            "0".to_owned(),
        ),
    ]
}

/// Kinds by another of their words, offered when no kind's own name
/// starts with what is typed (`pic` for images).
const KIND_SYNONYMS: [(&str, Kind); 12] = [
    ("pictures", Kind::Image),
    ("photos", Kind::Image),
    ("music", Kind::Audio),
    ("songs", Kind::Audio),
    ("movies", Kind::Video),
    ("films", Kind::Video),
    ("docs", Kind::Document),
    ("slides", Kind::Presentation),
    ("code", Kind::Text),
    ("apps", Kind::Program),
    ("dirs", Kind::Folder),
    ("directories", Kind::Folder),
];

// ---------------------------------------------------------------- lexing

/// A piece of the text as the parser reads it.
#[derive(Clone, Debug)]
enum Lexeme {
    /// `(`, `)`, a `-` before a word or a group, `OR`, `NOT`.
    Operator(Range<usize>),
    /// `page:` before a word or a group: a key with no value of its own.
    Page(Range<usize>),
    Word(WordLex),
}

#[derive(Clone, Debug)]
struct WordLex {
    range: Range<usize>,
    /// Its key, and where its value starts: after the colon, or after the
    /// comparison of a key written without one (`size>`).
    key: Option<(&'static str, usize)>,
    quoted: bool,
    /// A quote opened and not closed.
    unterminated: bool,
}

impl WordLex {
    fn value<'a>(&self, text: &'a str) -> &'a str {
        let start = self.key.map_or(self.range.start, |(_, at)| at);
        &text[start..self.range.end]
    }
}

fn is_break(c: char) -> bool {
    c.is_whitespace() || c == '(' || c == ')'
}

/// The pieces of `text`, with their byte ranges, split as `lang`'s
/// tokenizer splits them.
fn lex(text: &str) -> Vec<Lexeme> {
    let cs: Vec<(usize, char)> = text.char_indices().collect();
    let at = |i: usize| cs.get(i).map(|&(_, c)| c);
    let off = |i: usize| cs.get(i).map_or(text.len(), |&(o, _)| o);
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(c) = at(i) {
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '(' || c == ')' {
            out.push(Lexeme::Operator(off(i)..off(i + 1)));
            i += 1;
            continue;
        }
        if c == '-' && at(i + 1).is_some_and(|n| !n.is_whitespace() && n != ')') {
            out.push(Lexeme::Operator(off(i)..off(i + 1)));
            i += 1;
            continue;
        }
        let start = i;
        if text[off(i)..].starts_with(lang::PAGE) {
            i += lang::PAGE.len();
            out.push(Lexeme::Page(off(start)..off(i)));
            continue;
        }
        let mut key = None;
        if let Some(k) = KEYS.iter().find(|k| {
            let n = k.name.len();
            (0..n).all(|j| at(i + j) == k.name[j..].chars().next()) && at(i + n) == Some(':')
        }) {
            i += k.name.len() + 1;
            key = Some((k.name, off(i)));
        } else if c == '#' {
            i += 1;
            key = Some(("tag", off(i)));
        }
        let mut quoted = false;
        let mut unterminated = false;
        let first = at(i);
        if key.is_some_and(|(k, _)| k == "content")
            && first == Some('/')
            && let Some(end) = regex_end(&cs, i + 1)
        {
            i = end + 1;
        } else if let Some(q @ ('"' | '\'')) = first {
            quoted = true;
            i += 1;
            loop {
                match at(i) {
                    None => {
                        unterminated = true;
                        break;
                    }
                    Some(c) if c == q => {
                        i += 1;
                        break;
                    }
                    Some('\\') => {
                        if at(i + 1).is_none() {
                            unterminated = true;
                            i += 1;
                            break;
                        }
                        i += 2;
                    }
                    Some(_) => i += 1,
                }
            }
        }
        while at(i).is_some_and(|c| !is_break(c)) {
            i += 1;
        }
        let range = off(start)..off(i);
        let word = &text[range.clone()];
        if key.is_none() && !quoted {
            if word == "OR" || word == "NOT" {
                out.push(Lexeme::Operator(range));
                continue;
            }
            key = compared(word).map(|(k, op)| (k, range.start + k.len() + op.len()));
        }
        out.push(Lexeme::Word(WordLex {
            range,
            key,
            quoted,
            unterminated,
        }));
    }
    out
}

/// The `/` closing a regex whose body starts at `from`.
fn regex_end(cs: &[(usize, char)], from: usize) -> Option<usize> {
    let mut i = from;
    while let Some(&(_, c)) = cs.get(i) {
        match c {
            '\\' => i += 2,
            '/' => return Some(i),
            _ => i += 1,
        }
    }
    None
}

/// A key written before a comparison (`size>=`), and the comparison.
fn compared(word: &str) -> Option<(&'static str, &'static str)> {
    COMPARED.iter().find_map(|k| {
        let rest = word.strip_prefix(k)?;
        [">=", "<=", ">", "<", "="]
            .into_iter()
            .find(|op| rest.starts_with(op))
            .map(|op| (*k, op))
    })
}

/// Where a whole term goes that is written at `caret` (the reference's
/// rows, ADR-137): past the end of the word, the quoted or `/…/` value or
/// the operator the caret stands inside, never within it; and whether a
/// term written there joins what is before it, as a `-`, a `(` or a
/// `page:` that begins a term (`-kind:image`), rather than standing apart.
pub(crate) fn term_place(text: &str, caret: usize) -> (usize, bool) {
    let caret = floor_boundary(text, caret);
    let lexemes = lex(text);
    let inside = lexemes.iter().find_map(|l| {
        let range = match l {
            Lexeme::Operator(range) | Lexeme::Page(range) | Lexeme::Word(WordLex { range, .. }) => {
                range
            }
        };
        (range.start < caret && caret < range.end).then_some(range.end)
    });
    let at = inside.unwrap_or(caret);
    let before = &text[..at];
    let joins = before.ends_with('(')
        || matches!(lex(before).last(), Some(Lexeme::Page(range)) if range.end == at)
        || before
            .strip_suffix('-')
            .is_some_and(|rest| rest.is_empty() || rest.ends_with(is_break));
    (at, joins)
}

/// The word that ends at `caret`, if one does.
fn word_at(lexemes: &[Lexeme], caret: usize) -> Option<&WordLex> {
    lexemes.iter().find_map(|l| match l {
        Lexeme::Word(w) if w.range.end == caret && w.range.start < caret => Some(w),
        _ => None,
    })
}

/// Whether `w` parses on its own, else the parser's message.
fn verdict(text: &str, w: &WordLex) -> Result<(), Words> {
    if w.unterminated {
        return Err(lang::unterminated().words);
    }
    lang::parse(&text[w.range.clone()])
        .map(|_| ())
        .map_err(|e| e.words)
}

/// Whether `w`, at the caret, is a term still being typed: a key with no
/// value yet, a value that starts one offered, the digits of a date, a
/// quote not closed yet.
fn typing(text: &str, w: &WordLex, caret: usize) -> bool {
    if w.range.end != caret {
        return false;
    }
    if w.unterminated {
        return true;
    }
    let Some((key, _)) = w.key else {
        return false;
    };
    let value = w.value(text);
    value.is_empty()
        || !values(text, w, key, &TagList::default(), &mut 0).is_empty()
        || (TIMES.contains(&key)
            && value
                .chars()
                .all(|c| c.is_ascii_digit() || c == '-' || c == '.'))
}

// ---------------------------------------------------------------- tokens

/// What a piece of the text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SpanKind {
    /// A word matched against names.
    Word,
    /// A term's key with its colon or comparison (`kind:`, `size>`).
    Key,
    /// What follows a key.
    Value,
    /// An option's key (`in:`, `depth:`, `hidden:`, `case:`): where and
    /// how a search looks, not a test.
    Option,
    /// `(`, `)`, `-`, `OR`, `NOT`.
    Operator,
    /// A term that does not parse; `message` says why.
    Error,
}

/// A piece of the text: its byte range, what it is, the key it belongs
/// to, and why it is an error (said where it is shown; in English to
/// agents).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Span {
    pub range: Range<usize>,
    pub kind: SpanKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub facet: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Words>,
}

impl Span {
    fn new(range: Range<usize>, kind: SpanKind, facet: Option<&str>) -> Self {
        Span {
            range,
            kind,
            facet: facet.map(str::to_owned),
            message: None,
        }
    }
}

/// The pieces of `text`, the caret at its end.
pub fn tokens(text: &str) -> Vec<Span> {
    tokens_at(text, text.len())
}

/// The pieces of `text`: words, keys and values, operators, and terms
/// that do not parse, each with the parser's message. The term the caret
/// ends while it is still being typed is a key and a value, not an error.
pub fn tokens_at(text: &str, caret: usize) -> Vec<Span> {
    let mut out = Vec::new();
    for lexeme in lex(text) {
        let w = match lexeme {
            Lexeme::Operator(range) => {
                out.push(Span::new(range, SpanKind::Operator, None));
                continue;
            }
            Lexeme::Page(range) => {
                out.push(Span::new(range, SpanKind::Key, Some("page")));
                continue;
            }
            Lexeme::Word(w) => w,
        };
        if let Err(message) = verdict(text, &w)
            && !typing(text, &w, caret)
        {
            out.push(Span {
                message: Some(message),
                ..Span::new(w.range, SpanKind::Error, w.key.map(|(k, _)| k))
            });
            continue;
        }
        match w.key {
            None => out.push(Span::new(w.range, SpanKind::Word, None)),
            Some((key, at)) => {
                let option = key_info(key).is_some_and(|k| k.option);
                let kind = if option {
                    SpanKind::Option
                } else {
                    SpanKind::Key
                };
                out.push(Span::new(w.range.start..at, kind, Some(key)));
                if at < w.range.end {
                    out.push(Span::new(at..w.range.end, SpanKind::Value, Some(key)));
                }
            }
        }
    }
    out
}

/// Why `text` does not parse, as the parser says it; `None` when it does.
pub fn check(text: &str) -> Option<Words> {
    lang::parse(text).err().map(|e| e.words)
}

/// Whether `text` is words alone: no key, comparison or operator.
pub fn only_words(text: &str) -> bool {
    lex(text)
        .iter()
        .all(|l| matches!(l, Lexeme::Word(w) if w.key.is_none()))
}

/// `text` with each tag written `#tag` searched as a name instead
/// (`"#3"`), for a name that has one; `None` when it has none, or where a
/// page is asked its tags (`page:#3`), which takes no name.
pub fn hashes_as_names(text: &str) -> Option<String> {
    let lexemes = lex(text);
    if lexemes.iter().any(|l| matches!(l, Lexeme::Page(_))) {
        return None;
    }
    let mut out = String::with_capacity(text.len() + 2);
    let mut at = 0;
    for lexeme in lexemes {
        if let Lexeme::Word(w) = lexeme
            && !w.quoted
            && w.range.len() > 1
            && text[w.range.clone()].starts_with('#')
        {
            out.push_str(&text[at..w.range.start]);
            out.push_str(&lang::quote(&text[w.range.clone()]));
            at = w.range.end;
        }
    }
    (at > 0).then(|| out + &text[at..])
}

/// Why `text` cannot be searched yet, as the field shows it with the
/// caret at `caret`: the first term that does not parse, else what the
/// parser says of the whole. A term still being typed at the caret, an
/// operator or an open parenthesis just typed, is not a problem yet.
pub fn problem(text: &str, caret: usize) -> Option<Words> {
    let spans = tokens_at(text, caret);
    if let Some(span) = spans.iter().find(|s| s.kind == SpanKind::Error) {
        return span.message.clone();
    }
    let error = lang::parse(text).err()?;
    let at_end = caret >= text.trim_end().len();
    let last = lex(text).pop();
    let still_typing = match &last {
        Some(Lexeme::Operator(r)) => {
            at_end && r.end == text.trim_end().len() && &text[r.clone()] != ")"
        }
        Some(Lexeme::Page(r)) => at_end && r.end == text.len(),
        Some(Lexeme::Word(w)) => typing(text, w, caret) || (at_end && error.unclosed),
        None => false,
    };
    (!still_typing).then_some(error.words)
}

// ---------------------------------------------------------------- complete

/// Whether the last term of `text` opens a quote it does not close: what
/// is still typed then is the quoted text, not a value.
pub fn quote_open(text: &str) -> bool {
    matches!(lex(text).last(), Some(Lexeme::Word(w)) if w.unterminated)
}

/// What the term ending at the caret can go on with.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Completed {
    /// The bytes of the text an item's `text` replaces.
    pub range: Range<usize>,
    pub items: Vec<Item>,
    /// The term there is still being typed: not an error yet.
    pub typing: bool,
    /// How many more tags go on with what is typed than `items` offers
    /// ([`MOST_TAGS_OFFERED`]): typing more of a name narrows them.
    #[serde(skip_serializing_if = "is_zero")]
    pub more: usize,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde hands it a reference.
fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// The most tags `tag:` and `#` offer at once: no one reads further down
/// a list, and every row offered is made, sent and drawn at each key.
pub const MOST_TAGS_OFFERED: usize = 200;

/// One way to go on: what it reads as, the term it writes in place of
/// `Completed::range`, a word on it, its icon, and the tag it names. Its
/// label and detail are said where they are shown, in English to agents.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Item {
    pub label: Words,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<Words>,
    pub icon: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
}

/// What the term ending at `caret` (a byte offset) can go on with: a word
/// of two letters or more that starts a key's name offers the key; a key
/// offers its values (kinds, `tags`, periods, sizes, stars, the words an
/// option takes) that go on with what is typed, after the last comma of a
/// list. A term already whole offers only what goes on from it.
pub fn complete(text: &str, caret: usize, tags: &[String]) -> Completed {
    complete_in(text, caret, &TagList::new(tags.to_vec()))
}

/// [`complete`], the tags offered made once ([`TagList`]).
pub fn complete_in(text: &str, caret: usize, tags: &TagList) -> Completed {
    let caret = floor_boundary(text, caret);
    let lexemes = lex(text);
    let Some(w) = word_at(&lexemes, caret) else {
        return Completed {
            range: caret..caret,
            ..Completed::default()
        };
    };
    let range = w.range.clone();
    let mut more = 0;
    let items = match w.key {
        _ if w.unterminated => Vec::new(),
        None if w.quoted => Vec::new(),
        None => keys(&text[range.clone()]),
        Some((key, _)) => values(text, w, key, tags, &mut more),
    };
    // Any tag parses, so a tag is still being typed while it only starts
    // the names of the tags offered (`#pr`): Enter takes the first.
    let unnamed = w.key.is_some_and(|(k, _)| k == "tag")
        && !items.is_empty()
        && !tags.is_named(w.value(text));
    let typing = (verdict(text, w).is_err() && typing(text, w, caret)) || unnamed;
    Completed {
        range,
        items,
        typing,
        more,
    }
}

/// The keys a word starts: `ki` offers `kind:`.
fn keys(word: &str) -> Vec<Item> {
    let word = word.to_ascii_lowercase();
    if word.chars().count() < 2 {
        return Vec::new();
    }
    KEYS.iter()
        .filter(|k| k.name.starts_with(&word))
        .map(|k| Item {
            label: Words::as_written(format!("{}:", k.name)),
            text: format!("{}:", k.name),
            detail: Some((k.example)()),
            icon: k.icon.to_owned(),
            tag: None,
        })
        .collect()
}

/// The values of `key` that go on with what `w` holds; how many tags
/// more than are offered go on with it, in `more`.
fn values(
    text: &str,
    w: &WordLex,
    key: &'static str,
    tags: &TagList,
    more: &mut usize,
) -> Vec<Item> {
    if w.quoted || w.unterminated {
        return Vec::new();
    }
    let icon = key_info(key).map_or("search", |k| k.icon);
    let whole = &text[w.range.clone()];
    let value = w.value(text);
    let presets: Presets = match key {
        "size" => sizes(),
        "rating" => ratings(),
        k if TIMES.contains(&k) => periods(),
        _ => Vec::new(),
    };
    if !presets.is_empty() {
        // What follows the key's name, written whole for these (never
        // `#`): the colon or comparison, then the value.
        let after = &whole[key.len()..];
        return presets
            .into_iter()
            .filter_map(|(label, preset)| {
                let form = if preset.starts_with(['<', '>', '=']) {
                    preset
                } else {
                    format!(":{preset}")
                };
                let goes_on = value.is_empty() || (form.starts_with(after) && form != after);
                goes_on.then(|| {
                    let term = format!("{key}{form}");
                    Item {
                        label,
                        text: term.clone(),
                        detail: Some(Words::as_written(term)),
                        icon: icon.to_owned(),
                        tag: None,
                    }
                })
            })
            .collect();
    }
    let prefix = &whole[..whole.len() - value.len()];
    let (head, typed) = match key {
        "kind" => value.rsplit_once(',').map_or(("", value), |(h, t)| (h, t)),
        _ => ("", value),
    };
    let head = if head.is_empty() {
        String::new()
    } else {
        format!("{head},")
    };
    let typed_lower = typed.to_lowercase();
    let item = |label: Words, written: &str, tag: Option<String>| {
        let term = format!("{prefix}{head}{written}");
        Item {
            label,
            detail: Some(Words::as_written(term.clone())),
            text: term,
            icon: icon.to_owned(),
            tag,
        }
    };
    // The words a key takes, as written, each said by its label.
    let values_of = |names: Vec<(&str, Words)>| -> Vec<Item> {
        names
            .into_iter()
            .filter(|(n, _)| n.starts_with(&typed_lower) && *n != typed_lower)
            .map(|(n, label)| item(label, n, None))
            .collect()
    };
    match key {
        "kind" => {
            let listed: Vec<&str> = head.split(',').filter(|h| !h.is_empty()).collect();
            let mut found: Vec<Kind> = Kind::ALL
                .into_iter()
                .filter(|k| k.name().starts_with(&typed_lower) && k.name() != typed_lower)
                .collect();
            if found.is_empty() && !typed_lower.is_empty() {
                for (word, kind) in KIND_SYNONYMS {
                    if word.starts_with(&typed_lower) && !found.contains(&kind) {
                        found.push(kind);
                    }
                }
            }
            found
                .into_iter()
                .filter(|k| !listed.contains(&k.name()))
                .map(|k| item(k.words(), k.name(), None))
                .collect()
        }
        "type" => values_of(vec![
            (
                "file",
                words!(
                    query_value_file = "File",
                    note = "A value of the key type: of a search, offered as it is typed: files."
                ),
            ),
            (
                "dir",
                words!(
                    query_value_dir = "Dir",
                    note = "A value of the key type: of a search, offered as it is typed: folders."
                ),
            ),
            (
                "symlink",
                words!(
                    query_value_symlink = "Symlink",
                    note = "A value of the key type: of a search, offered as it is typed: links."
                ),
            ),
        ]),
        "hidden" | "excluded" => values_of(vec![
            (
                "true",
                words!(
                    query_value_true = "True",
                    note = "A value of an option of a search, offered as it is typed: yes."
                ),
            ),
            (
                "false",
                words!(
                    query_value_false = "False",
                    note = "A value of an option of a search, offered as it is typed: no."
                ),
            ),
        ]),
        "case" => values_of(vec![
            (
                "sensitive",
                words!(
                    query_value_sensitive = "Sensitive",
                    note = "A value of the option case: of a search, offered as it is typed: capitals told apart."
                ),
            ),
            (
                "insensitive",
                words!(
                    query_value_insensitive = "Insensitive",
                    note = "A value of the option case: of a search, offered as it is typed: capitals or not."
                ),
            ),
        ]),
        "tag" => {
            let mut found = Vec::new();
            // One whose label is what is typed first: Enter takes it.
            let labelled = (!tags.is_named(&typed_lower))
                .then(|| tags.by_label.get(&typed_lower).copied())
                .flatten();
            let rest = (0..tags.tags.len()).filter(|at| Some(*at) != labelled);
            for at in labelled.into_iter().chain(rest) {
                let (tag, label) = (&tags.tags[at], &tags.labels[at]);
                let (lower, leaf) = &tags.lower[at];
                let goes_on = *lower != typed_lower
                    && (lower.starts_with(&typed_lower) || leaf.starts_with(&typed_lower));
                // By its label too, typed whole as well: the term takes the
                // tag, never the label (ADR-175).
                let called = !typed_lower.is_empty()
                    && label.as_ref().is_some_and(|l| l.starts_with(&typed_lower));
                if !goes_on && !called {
                    continue;
                }
                if found.len() < MOST_TAGS_OFFERED {
                    found.push(item(
                        Words::tag_in_full(tag.as_str()),
                        &lang::quote(tag),
                        Some(tag.clone()),
                    ));
                } else {
                    *more += 1;
                }
            }
            found
        }
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- interpret

/// Words read as terms: what the field offers below a search of the
/// words themselves ("Did you mean"), applied only when picked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Reading {
    /// What it finds, in words: "PDFs modified last week"; said where it
    /// is shown, in English to agents.
    pub label: Words,
    /// The search, in the language.
    pub expr: String,
}

/// Extensions a word may name (`pdf`, and `pdfs`).
const EXTENSIONS: [&str; 37] = [
    "pdf", "jpg", "jpeg", "png", "gif", "svg", "webp", "heic", "tiff", "mp3", "flac", "ogg", "wav",
    "mp4", "mkv", "mov", "avi", "webm", "docx", "odt", "xlsx", "ods", "pptx", "odp", "txt", "md",
    "csv", "json", "xml", "zip", "tar", "gz", "7z", "iso", "epub", "gpx", "html",
];

/// Words that say nothing once something else was read.
const FILLERS: [&str; 15] = [
    "from", "of", "the", "in", "with", "tagged", "modified", "taken", "files", "on", "my", "all",
    "and", "that", "are",
];

/// The words read as sizes ([`size_read`]).
const SIZE_WORDS: [&str; 6] = ["big", "large", "huge", "small", "tiny", "empty"];

/// What the size word `word` of [`SIZE_WORDS`] searches, in the units
/// sizes are shown in (ADR-139, 9), and how a reading says it after the
/// words before it: `of` is what those words agree with ([`subject_of`]).
fn size_read(word: &str, of: &'static str) -> Option<(String, Words)> {
    let [_, k, m, g, ..] = skwir_core::fs::size_units().names();
    let over_100 = || {
        words!(
            query_reading_over_100 = "{\" \"}over 100\u{a0}{ $unit }",
            unit = m,
            note = "The end of a reading of words as a search (PDFs over 100 MB): it begins with a space. unit: a unit of size as the size setting writes it."
        )
    };
    let under_100 = || {
        words!(
            query_reading_under_100 = "{\" \"}under 100\u{a0}{ $unit }",
            unit = k,
            note = "The end of a reading of words as a search (PDFs under 100 kB): it begins with a space. unit: a unit of size as the size setting writes it."
        )
    };
    Some(match word {
        "big" | "large" => (format!(">100{m}"), over_100()),
        "huge" => (
            format!(">1{g}"),
            words!(
                query_reading_over_1 = "{\" \"}over 1\u{a0}{ $unit }",
                unit = g,
                note = "The end of a reading of words as a search (Videos over 1 GB): it begins with a space. unit: a unit of size as the size setting writes it."
            ),
        ),
        "small" | "tiny" => (format!("<100{k}"), under_100()),
        "empty" => (
            ":0".to_owned(),
            words!(
                query_reading_empty = "{ $of ->
                    [extension] {\" \"}that are empty
                    [folder] {\" \"}that are empty
                    [image] {\" \"}that are empty
                    [video] {\" \"}that are empty
                    [pictures] {\" \"}that are empty
                    [audio] {\" \"}that are empty
                    [document] {\" \"}that are empty
                    [spreadsheet] {\" \"}that are empty
                    [presentation] {\" \"}that are empty
                    [text] {\" \"}that are empty
                    [archive] {\" \"}that are empty
                    [font] {\" \"}that are empty
                    [program] {\" \"}that are empty
                    [several] {\" \"}that are empty
                   *[file] {\" \"}that are empty
                }",
                of = of,
                note = "The end of a reading of words as a search (Files that are empty): it begins with a space. of: what the files named before it are, for these words to agree with (as query_reading_named)."
            ),
        ),
        _ => return None,
    })
}

/// Plain words read as terms, by rules: periods (`last week`, `today`)
/// and years as when files were modified (taken, for pictures and
/// videos), kinds by their words (`photos`), extensions (`pdf`), sizes
/// (`big`), and the tags of `tags`; what is left searches names. `None`
/// when the text holds anything but words, or nothing was read.
pub fn interpret(text: &str, tags: &[String]) -> Option<Reading> {
    interpret_in(text, &TagList::new(tags.to_vec()))
}

/// [`interpret`], the tags words may name made once ([`TagList`]).
pub fn interpret_in(text: &str, tags: &TagList) -> Option<Reading> {
    let mut words: Vec<(String, bool)> = Vec::new();
    for lexeme in lex(text) {
        match lexeme {
            Lexeme::Word(w) if w.key.is_none() && !w.unterminated => {
                words.push((text[w.range].to_owned(), w.quoted));
            }
            _ => return None,
        }
    }
    let mut exts: Vec<String> = Vec::new();
    let mut kinds: Vec<Kind> = Vec::new();
    let mut when: Option<&str> = None;
    let mut year: Option<String> = None;
    let mut size: Option<&str> = None;
    let mut tagged: Vec<String> = Vec::new();
    let mut names: Vec<(String, bool)> = Vec::new();
    let mut read = 0;
    let mut i = 0;
    while i < words.len() {
        let (word, quoted) = &words[i];
        i += 1;
        if *quoted {
            names.push((word.clone(), true));
            continue;
        }
        let lower = word.to_lowercase();
        let single = lower.strip_suffix('s').unwrap_or(&lower);
        if let ("last" | "this", Some((next, false))) = (lower.as_str(), words.get(i))
            && let Some(period) = PERIODS
                .iter()
                .find(|v| **v == format!("{lower}-{}", next.to_lowercase()))
        {
            when = Some(*period);
            read += 1;
            i += 1;
            continue;
        }
        if let Some(period) = PERIODS
            .iter()
            .find(|v| **v == lower && (lower == "today" || lower == "yesterday"))
        {
            when = Some(*period);
        } else if lower.len() == 4
            && lower
                .parse::<u32>()
                .is_ok_and(|y| (1970..=2099).contains(&y))
        {
            year = Some(lower.clone());
        } else if let Some(kind) =
            Kind::from_name(&lower).filter(|_| lower != "text" && lower != "code")
        {
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        } else if let Some(ext) = EXTENSIONS.iter().find(|e| **e == lower || **e == single) {
            if !exts.iter().any(|e| e == ext) {
                exts.push((*ext).to_owned());
            }
        } else if let Some(word) = SIZE_WORDS.iter().find(|w| **w == lower) {
            size = Some(word);
        } else if let Some(tag) = tags.named_by(&lower, single) {
            if !tagged.contains(tag) {
                tagged.push(tag.clone());
            }
        } else {
            names.push((word.clone(), false));
            continue;
        }
        read += 1;
    }
    if read == 0 {
        return None;
    }
    names.retain(|(w, quoted)| *quoted || !FILLERS.contains(&w.to_lowercase().as_str()));
    let pictures =
        !kinds.is_empty() && kinds.iter().all(|k| matches!(k, Kind::Image | Kind::Video));
    let of = subject_of(&exts, &kinds);
    let size = size.and_then(|word| size_read(word, of));

    let mut terms: Vec<String> = names
        .iter()
        .map(|(w, quoted)| if *quoted { w.clone() } else { lang::quote(w) })
        .collect();
    if !exts.is_empty() {
        terms.push(format!("ext:{}", exts.join(",")));
    }
    if !kinds.is_empty() {
        let words: Vec<&str> = kinds.iter().map(|k| k.name()).collect();
        terms.push(format!("kind:{}", words.join(",")));
    }
    if let Some(y) = &year {
        terms.push(format!(
            "{}:{y}",
            if pictures { "taken" } else { "modified" }
        ));
    }
    if let Some(period) = when {
        terms.push(if period.starts_with(['<', '>']) {
            format!("modified{period}")
        } else {
            format!("modified:{period}")
        });
    }
    if let Some((form, _)) = &size {
        terms.push(format!("size{form}"));
    }
    for tag in &tagged {
        terms.push(format!("tag:{}", lang::quote(tag)));
    }

    let subject: Vec<Words> = if !exts.is_empty() {
        exts.iter()
            .map(|e| {
                words!(
                    query_reading_extension = "{ $ext }s",
                    ext = e.to_uppercase(),
                    note = "Files of an extension, as a reading of words as a search names them (PDFs modified last week). ext: the extension in capitals."
                )
            })
            .collect()
    } else if !kinds.is_empty() {
        kinds
            .iter()
            .enumerate()
            .map(|(i, kind)| kind_said(*kind, i == 0))
            .collect()
    } else {
        vec![words!(
            query_reading_files = "Files",
            note = "The start of a reading of words as a search that names no kind (Files modified today)."
        )]
    };
    let by_name = if names.is_empty() {
        Words::default()
    } else {
        let said: Vec<String> = names
            .iter()
            .map(|(w, quoted)| {
                if *quoted {
                    w.trim_matches(['"', '\'']).to_owned()
                } else {
                    w.clone()
                }
            })
            .collect();
        words!(
            query_reading_named = "{ $of ->
                [extension] {\" \"}named { $names }
                [folder] {\" \"}named { $names }
                [image] {\" \"}named { $names }
                [video] {\" \"}named { $names }
                [pictures] {\" \"}named { $names }
                [audio] {\" \"}named { $names }
                [document] {\" \"}named { $names }
                [spreadsheet] {\" \"}named { $names }
                [presentation] {\" \"}named { $names }
                [text] {\" \"}named { $names }
                [archive] {\" \"}named { $names }
                [font] {\" \"}named { $names }
                [program] {\" \"}named { $names }
                [several] {\" \"}named { $names }
               *[file] {\" \"}named { $names }
            }",
            of = of,
            names = Name(said.join(" ")),
            note = "A part of a reading of words as a search (PDFs named “invoice”): it begins with a space. names: the words typed, as written. of: what the files named before it are, for these words to agree with: extension (PDFs, JPGs), one kind (folder, image, video, audio: music and audio, document, spreadsheet, presentation, text: text and code, archive, font, program), pictures (Images and videos), several (other kinds of several, as Images and documents, of any gender), file (any kind)."
        )
    };
    let tagged = if tagged.is_empty() {
        Words::default()
    } else {
        words!(
            query_reading_tagged = "{ $of ->
                [extension] {\" \"}tagged
                [folder] {\" \"}tagged
                [image] {\" \"}tagged
                [video] {\" \"}tagged
                [pictures] {\" \"}tagged
                [audio] {\" \"}tagged
                [document] {\" \"}tagged
                [spreadsheet] {\" \"}tagged
                [presentation] {\" \"}tagged
                [text] {\" \"}tagged
                [archive] {\" \"}tagged
                [font] {\" \"}tagged
                [program] {\" \"}tagged
                [several] {\" \"}tagged
               *[file] {\" \"}tagged
            } { $count ->
                [one] { $tags }
               *[other] { $tags }
            }",
            of = of,
            count = tagged.len(),
            tags = List::and(tagged.into_iter().map(|tag| Tag::quoted(tag).in_full())),
            note = "A part of a reading of words as a search (Images tagged “work”): it begins with a space. tags: the tags' names, a list; count: how many; of: as in query_reading_named."
        )
    };
    let year = year.map_or_else(Words::default, |year| {
        let when = words!(
            query_reading_when_year = "in { $year }",
            year = year,
            note = "When files were modified or taken, placed in query_reading_modified or query_reading_taken: a year, as written (2023)."
        );
        if pictures {
            taken_said(of, when)
        } else {
            modified_said(of, when)
        }
    });
    Some(Reading {
        label: words!(
            query_reading = "{ $subject }{ $named }{ $tagged }{ $year }{ $period }{ $size }",
            subject = List::and(subject),
            named = by_name,
            tagged = tagged,
            year = year,
            period = when.map_or_else(Words::default, |period| modified_said(
                of,
                period_said(period)
            )),
            size = size.map_or_else(Words::default, |(_, says)| says),
            note = "Plain words read as a search, offered below them (Did you mean: PDFs modified last week). subject: what files, a list (Images and videos); each other part is said beginning with a space, or is nothing."
        ),
        expr: terms.join(" "),
    })
}

/// What a reading's subject is, for the words after it to agree with where
/// a language makes them agree (French « Images modifiées »): files of
/// extensions, the kind's own word when one is named, `pictures` for
/// images and videos together, `several` for other kinds of several,
/// `file` for files of any kind.
fn subject_of(exts: &[String], kinds: &[Kind]) -> &'static str {
    match kinds {
        _ if !exts.is_empty() => "extension",
        [] => "file",
        [kind] => kind.name(),
        _ if kinds.iter().all(|k| matches!(k, Kind::Image | Kind::Video)) => "pictures",
        _ => "several",
    }
}

/// When files of `of` ([`subject_of`]) were modified, as a reading says it
/// after the words before it: `when` is a period or a year.
fn modified_said(of: &'static str, when: Words) -> Words {
    words!(
        query_reading_modified = "{ $of ->
            [extension] {\" \"}modified { $when }
            [folder] {\" \"}modified { $when }
            [image] {\" \"}modified { $when }
            [video] {\" \"}modified { $when }
            [pictures] {\" \"}modified { $when }
            [audio] {\" \"}modified { $when }
            [document] {\" \"}modified { $when }
            [spreadsheet] {\" \"}modified { $when }
            [presentation] {\" \"}modified { $when }
            [text] {\" \"}modified { $when }
            [archive] {\" \"}modified { $when }
            [font] {\" \"}modified { $when }
            [program] {\" \"}modified { $when }
            [several] {\" \"}modified { $when }
           *[file] {\" \"}modified { $when }
        }",
        of = of,
        when = when,
        note = "A part of a reading of words as a search (PDFs modified last week): it begins with a space. when: a period (query_reading_when_*) or a year (query_reading_when_year); of: as in query_reading_named."
    )
}

/// When pictures of `of` ([`subject_of`]) were taken, as a reading says it
/// after the words before it: `when` is a year.
fn taken_said(of: &'static str, when: Words) -> Words {
    words!(
        query_reading_taken = "{ $of ->
            [extension] {\" \"}taken { $when }
            [folder] {\" \"}taken { $when }
            [image] {\" \"}taken { $when }
            [video] {\" \"}taken { $when }
            [pictures] {\" \"}taken { $when }
            [audio] {\" \"}taken { $when }
            [document] {\" \"}taken { $when }
            [spreadsheet] {\" \"}taken { $when }
            [presentation] {\" \"}taken { $when }
            [text] {\" \"}taken { $when }
            [archive] {\" \"}taken { $when }
            [font] {\" \"}taken { $when }
            [program] {\" \"}taken { $when }
            [several] {\" \"}taken { $when }
           *[file] {\" \"}taken { $when }
        }",
        of = of,
        when = when,
        note = "A part of a reading of words as a search (Images taken in 2023), said of pictures and videos: it begins with a space. when: a year (query_reading_when_year); of: as in query_reading_named (image, video, pictures, or extension for JPGs and the like)."
    )
}

/// Files of `kind`, as a reading of words says them: first, or after
/// another kind (`Images and videos`).
fn kind_said(kind: Kind, first: bool) -> Words {
    let at = if first { "first" } else { "after" };
    match kind {
        Kind::Folder => words!(
            query_reading_folders = "{ $at ->
                [first] Folders
               *[after] folders
            }",
            at = at,
            note = "Files of a kind, as a reading of words as a search names them: first (at the start of the sentence) or after another kind."
        ),
        Kind::Image => words!(
            query_reading_images = "{ $at ->
                [first] Images
               *[after] images
            }",
            at = at
        ),
        Kind::Video => words!(
            query_reading_videos = "{ $at ->
                [first] Videos
               *[after] videos
            }",
            at = at
        ),
        Kind::Audio => words!(
            query_reading_audio = "{ $at ->
                [first] Music and audio
               *[after] music and audio
            }",
            at = at
        ),
        Kind::Document => words!(
            query_reading_documents = "{ $at ->
                [first] Documents
               *[after] documents
            }",
            at = at
        ),
        Kind::Spreadsheet => words!(
            query_reading_spreadsheets = "{ $at ->
                [first] Spreadsheets
               *[after] spreadsheets
            }",
            at = at
        ),
        Kind::Presentation => words!(
            query_reading_presentations = "{ $at ->
                [first] Presentations
               *[after] presentations
            }",
            at = at
        ),
        Kind::Text => words!(
            query_reading_text = "{ $at ->
                [first] Text and code
               *[after] text and code
            }",
            at = at
        ),
        Kind::Archive => words!(
            query_reading_archives = "{ $at ->
                [first] Archives
               *[after] archives
            }",
            at = at
        ),
        Kind::Font => words!(
            query_reading_fonts = "{ $at ->
                [first] Fonts
               *[after] fonts
            }",
            at = at
        ),
        Kind::Program => words!(
            query_reading_programs = "{ $at ->
                [first] Programs
               *[after] programs
            }",
            at = at
        ),
    }
}

/// When files were changed, as a reading of words places it in
/// [`modified_said`]: a period of [`PERIODS`].
fn period_said(period: &str) -> Words {
    match period {
        "today" => words!(
            query_reading_when_today = "today",
            note =
                "When files were modified, placed in query_reading_modified (PDFs modified today)."
        ),
        "yesterday" => words!(query_reading_when_yesterday = "yesterday"),
        "this-week" => words!(query_reading_when_this_week = "this week"),
        "last-week" => words!(query_reading_when_last_week = "last week"),
        "this-month" => words!(query_reading_when_this_month = "this month"),
        "last-month" => words!(query_reading_when_last_month = "last month"),
        "this-year" => words!(query_reading_when_this_year = "this year"),
        "last-year" => words!(query_reading_when_last_year = "last year"),
        _ => words!(query_reading_when_older = "over a year ago"),
    }
}

// ---------------------------------------------------------------- commands

/// `query.tokens`.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub(crate) struct TokensArgs {
    /// The text as typed.
    pub text: String,
    /// Where the caret is, in bytes; the end when omitted. A term still
    /// being typed there is not an error.
    #[serde(default)]
    pub caret: Option<usize>,
}

/// `query.complete`.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub(crate) struct CompleteArgs {
    /// The text as typed.
    pub text: String,
    /// Where the caret is, in bytes; the end when omitted.
    #[serde(default)]
    pub caret: Option<usize>,
    /// The pane whose files' tags `tag:` offers first, before the user's
    /// others; the active one when omitted.
    #[serde(default)]
    pub pane: Option<PaneId>,
}

/// `query.interpret`.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub(crate) struct InterpretArgs {
    /// Plain words, as typed.
    pub text: String,
    /// The pane whose files' tags words may name; the active one when
    /// omitted.
    #[serde(default)]
    pub pane: Option<PaneId>,
}

/// The tags of the pane's files the listing has read, as the tags plugin
/// counts them (`tags.list`, never reading a file); none without it.
pub(crate) fn pane_tags(app: &App, pane: Option<PaneId>) -> Vec<String> {
    if app.commands.get("tags.list").is_none() {
        return Vec::new();
    }
    let list = Invocation::with_args("tags.list", &serde_json::json!({ "pane": pane }));
    match app.dispatch(&list) {
        Ok(Outcome::Value(v)) => {
            serde_json::from_value::<std::collections::BTreeMap<String, usize>>(v)
                .map(|counts| counts.into_keys().collect())
                .unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

/// Tags offered (`tag:`, `#`, words read as tags), each with what a key
/// typed is compared with made once: its name and its leaf in lower case,
/// the first tag by either, and every name as `same_tag` folds it. Made
/// when the tags change ([`TagOffers`]), never at every key: a user of
/// many thousands of tags pays for them once.
#[derive(Debug, Default)]
pub struct TagList {
    tags: Vec<String>,
    /// Each tag's name and leaf in lower case, as `tags`.
    lower: Vec<(String, String)>,
    /// What the user's dictionaries call each in lower case (ADR-175).
    labels: Vec<Option<String>>,
    /// The first tag by its name or its leaf in lower case.
    by_word: HashMap<String, usize>,
    /// The first tag by its label in lower case.
    by_label: HashMap<String, usize>,
    /// Every name, folded as `same_tag` compares them.
    folded: HashSet<String>,
}

impl TagList {
    pub fn new(tags: Vec<String>) -> TagList {
        let lower: Vec<(String, String)> = tags
            .iter()
            .map(|tag| (tag.to_lowercase(), tag_leaf(tag).to_lowercase()))
            .collect();
        let mut by_word = HashMap::with_capacity(lower.len());
        for (at, (full, leaf)) in lower.iter().enumerate() {
            by_word.entry(full.clone()).or_insert(at);
            by_word.entry(leaf.clone()).or_insert(at);
        }
        let labels: Vec<Option<String>> = tags
            .iter()
            .map(|tag| skwir_core::tag_labels::label(tag).map(|label| label.to_lowercase()))
            .collect();
        let mut by_label = HashMap::new();
        for (at, label) in labels.iter().enumerate() {
            if let Some(label) = label {
                by_label.entry(label.clone()).or_insert(at);
            }
        }
        let folded = tags.iter().map(|tag| fold(tag)).collect();
        TagList {
            tags,
            lower,
            labels,
            by_word,
            by_label,
            folded,
        }
    }

    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    /// Whether a tag is named `name`, as `same_tag` compares names.
    fn is_named(&self, name: &str) -> bool {
        self.folded.contains(&fold(name))
    }

    /// The first tag whose name or leaf is `word` or `single` (each in
    /// lower case): what a word read as a term names. Else the first so
    /// labelled: a word that is a tag's own name is that tag.
    fn named_by(&self, word: &str, single: &str) -> Option<&String> {
        let first = |by: &HashMap<String, usize>| {
            [word, single]
                .iter()
                .filter_map(|w| by.get(*w))
                .min()
                .copied()
        };
        self.tags
            .get(first(&self.by_word).or_else(|| first(&self.by_label))?)
    }
}

/// A tag as `same_tag` compares it.
fn fold(tag: &str) -> String {
    tag.chars().flat_map(char::to_lowercase).collect()
}

/// The tags `tag:` and `#` offer: those of the pane's files the listing
/// has read, by name ([`pane_tags`]), then every other tag the user has,
/// as the tags plugin knows them (`tags.known`, from memory): a search
/// below the folder, or in another scope, finds tags no file shown has,
/// and the listing reads the tags of the rows in view only.
pub(crate) struct Offered {
    /// All of them, the pane's files' first.
    pub all: Arc<TagList>,
    /// Those of the pane's files.
    pub here: Arc<TagList>,
}

/// What the tags offered were last made of, and what they made.
#[derive(Default)]
struct Kept {
    /// The pane's files' tags.
    here_names: Vec<String>,
    /// The number `tags.known` gave the user's tags, and those tags.
    generation: Option<u64>,
    known: Vec<String>,
    /// What the tags were called (`tag_labels::revision`).
    labels: u64,
    offered: Option<Offered>,
}

/// The tags offered, kept between keys while neither the pane's files'
/// tags nor the user's change: `tags.known` is asked with the number of
/// those held, and sends them again only when they changed.
#[derive(Default)]
pub(crate) struct TagOffers {
    kept: Mutex<Kept>,
}

/// What `tags.known` answers.
#[derive(serde::Deserialize)]
struct Known {
    generation: u64,
    #[serde(default)]
    tags: Option<Vec<String>>,
}

impl TagOffers {
    /// The tags offered for `pane` now ([`Offered`]).
    pub(crate) fn offered(&self, app: &App, pane: Option<PaneId>) -> Offered {
        let here_names = pane_tags(app, pane);
        let held = self.kept.lock().generation;
        let known: Option<Known> = app.commands.get("tags.known").and_then(|_| {
            let ask =
                Invocation::with_args("tags.known", &serde_json::json!({ "generation": held }));
            match app.dispatch(&ask) {
                Ok(Outcome::Value(v)) => serde_json::from_value(v).ok(),
                _ => None,
            }
        });
        let mut kept = self.kept.lock();
        let labels = skwir_core::tag_labels::revision();
        let mut moved = kept.here_names != here_names || kept.labels != labels;
        kept.labels = labels;
        match known {
            Some(Known {
                generation,
                tags: Some(tags),
            }) => {
                kept.generation = Some(generation);
                kept.known = tags;
                moved = true;
            }
            // The tags held are current (or another caller's, as new,
            // replaced them since).
            Some(Known { tags: None, .. }) => {}
            // No tags plugin, or no answer: the pane's files' alone.
            None => {
                moved |= kept.generation.is_some();
                kept.generation = None;
                kept.known.clear();
            }
        }
        if moved || kept.offered.is_none() {
            let mut all = here_names.clone();
            let mut named: HashSet<String> = all.iter().map(|t| fold(t)).collect();
            all.extend(kept.known.iter().filter(|t| named.insert(fold(t))).cloned());
            kept.offered = Some(Offered {
                all: Arc::new(TagList::new(all)),
                here: Arc::new(TagList::new(here_names.clone())),
            });
            kept.here_names = here_names;
        }
        let offered = kept.offered.as_ref().expect("made above");
        Offered {
            all: Arc::clone(&offered.all),
            here: Arc::clone(&offered.here),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A user of many tags is offered the first of those that go on with
    /// what is typed, and told how many more there are; typing narrows
    /// them, and a word names one of them as a term, each found by its
    /// name rather than by a walk through them all.
    #[test]
    fn many_tags_are_offered_a_few_hundred_at_a_time() {
        let count = 5_000;
        let tags: Vec<String> = (0..count).map(|i| format!("Lot/tag{i:04}")).collect();
        let all = TagList::new(tags);
        let every = complete_in("tag:", 4, &all);
        assert_eq!(every.items.len(), MOST_TAGS_OFFERED);
        assert_eq!(every.more, count - MOST_TAGS_OFFERED);
        assert_eq!(every.items[0].label.english(), "Lot/tag0000");
        assert!(serde_json::to_value(&every).unwrap()["more"].is_number());
        let narrowed = complete_in("tag:tag49", 9, &all);
        assert_eq!(narrowed.items.len(), 100, "by the leaf");
        assert_eq!(narrowed.more, 0);
        assert!(
            serde_json::to_value(&narrowed)
                .unwrap()
                .get("more")
                .is_none()
        );
        let named = complete_in("#lot/tag4999", 12, &all);
        assert!(named.items.is_empty() && !named.typing, "a tag named whole");
        let reading = interpret_in("tag4999 report", &all).expect("a tag read");
        assert!(reading.expr.contains("Lot/tag4999"), "{}", reading.expr);
    }

    fn kinds(spans: &[Span]) -> Vec<(Range<usize>, SpanKind)> {
        spans.iter().map(|s| (s.range.clone(), s.kind)).collect()
    }

    /// A label typed finds its tag, and the term takes the tag, never the
    /// label (ADR-175); a tag so named comes first.
    #[test]
    fn a_label_typed_completes_to_its_tag() {
        use skwir_core::tag_labels::{Dictionaries, Labels, Showing, install};
        let pairs = [("blue_hair", "蓝发"), ("sky", "蓝天"), ("dyed", "蓝发")];
        install(
            Dictionaries::new([std::sync::Arc::new(Labels::new(
                pairs.map(|(tag, label)| (tag.to_owned(), label.to_owned())),
            ))]),
            Showing::Label,
        );
        let tags = |tags: &[&str]| TagList::new(tags.iter().map(|&t| t.to_owned()).collect());
        let texts = |text: &str, tags: &TagList| -> Vec<String> {
            complete_in(text, text.len(), tags)
                .items
                .into_iter()
                .map(|item| item.text)
                .collect()
        };
        let known = tags(&["sky", "print", "blue_hair", "dyed"]);
        assert_eq!(texts("#蓝", &known), ["#sky", "#blue_hair", "#dyed"]);
        assert_eq!(texts("tag:蓝发", &known), ["tag:blue_hair", "tag:dyed"]);
        let whole = complete_in("#蓝发", "#蓝发".len(), &known);
        assert!(whole.typing, "Enter takes the tag");
        assert_eq!(whole.items[0].label.english(), "blue_hair", "for agents");
        assert!(whole.items[0].label.say().contains("蓝发"));
        // By its own name as before.
        assert_eq!(texts("#blue", &known), ["#blue_hair"]);
        assert_eq!(known.named_by("蓝发", "蓝发").unwrap(), "blue_hair");
        let known = tags(&["blue_hair", "蓝发"]);
        assert_eq!(known.named_by("蓝发", "蓝发").unwrap(), "蓝发");
        assert!(!complete_in("#蓝发", "#蓝发".len(), &known).typing);
    }

    /// `#` is the tag key: drawn as one, offering the tags, which it
    /// writes after itself; the same words as names for the field's row.
    #[test]
    fn a_hash_is_the_tag_key() {
        assert_eq!(
            kinds(&tokens("#print dunes")),
            vec![
                (0..1, SpanKind::Key),
                (1..6, SpanKind::Value),
                (7..12, SpanKind::Word)
            ]
        );
        let tags = vec!["print".to_owned(), "Places/France".to_owned()];
        let texts = |c: Completed| c.items.into_iter().map(|i| i.text).collect::<Vec<_>>();
        assert_eq!(texts(complete("#pr", 3, &tags)), ["#print"]);
        // Still typed while it only starts a tag's name: Enter takes it.
        assert!(complete("#pr", 3, &tags).typing);
        assert!(!complete("#print", 6, &tags).typing);
        assert!(!complete("#elsewhere", 10, &tags).typing);
        // Alone, every tag, and no error while it is typed.
        assert_eq!(complete("#", 1, &tags).items.len(), 2);
        assert!(problem("#", 1).is_none());
        assert!(problem("# dunes", 7).is_some());
        assert_eq!(
            hashes_as_names("#3 dunes -#x").as_deref(),
            Some(r##""#3" dunes -"#x""##)
        );
        assert_eq!(hashes_as_names("C# tag:x"), None);
        assert!(!only_words("#print") && !only_words("size>1M"));
        assert!(only_words("water filter"));
    }

    /// `page:` is a key in front of a tag or a group of them: what follows
    /// is drawn and completed as it is anywhere else.
    #[test]
    fn a_page_is_asked_its_tags_as_a_file_is() {
        assert_eq!(
            kinds(&tokens("page:#beach -page:(tag:sea x)")),
            vec![
                (0..5, SpanKind::Key),
                (5..6, SpanKind::Key),
                (6..11, SpanKind::Value),
                (12..13, SpanKind::Operator),
                (13..18, SpanKind::Key),
                (18..19, SpanKind::Operator),
                (19..23, SpanKind::Key),
                (23..26, SpanKind::Value),
                (27..28, SpanKind::Word),
                (28..29, SpanKind::Operator),
            ]
        );
        let tags = vec!["print".to_owned(), "Places/France".to_owned()];
        let texts = |text: &str| {
            let completed = complete(text, text.len(), &tags);
            let texts = completed.items.into_iter().map(|i| i.text);
            (completed.range.start, texts.collect::<Vec<_>>())
        };
        assert_eq!(texts("dunes pa"), (6, vec!["page:".to_owned()]));
        assert_eq!(texts("page:#pr"), (5, vec!["#print".to_owned()]));
        assert_eq!(texts("page:(#pr"), (6, vec!["#print".to_owned()]));
        // Still typed, no error yet; further on, it is one.
        assert!(problem("page:", 5).is_none());
        assert!(problem("page:#", 6).is_none());
        assert!(problem("page: dunes", 11).is_some());
        assert!(problem("page:dunes x", 12).is_some());
        // A term written after it joins it.
        assert_eq!(term_place("page:", 5), (5, true));
        assert_eq!(term_place("a page:", 4), (7, true));
        assert_eq!(term_place("page:#beach", 11), (11, false));
        assert_eq!(hashes_as_names("page:#3"), None);
        assert!(!only_words("page:#beach"));
    }

    #[test]
    fn tokens_split_as_the_parser_does() {
        let text = r#"dunes kind:image -tag:draft content:"water filter""#;
        let spans = tokens(text);
        assert_eq!(
            kinds(&spans),
            vec![
                (0..5, SpanKind::Word),
                (6..11, SpanKind::Key),
                (11..16, SpanKind::Value),
                (17..18, SpanKind::Operator),
                (18..22, SpanKind::Key),
                (22..27, SpanKind::Value),
                (28..36, SpanKind::Key),
                (36..50, SpanKind::Value),
            ]
        );
        assert_eq!(spans[1].facet.as_deref(), Some("kind"));
        assert_eq!(spans[7].facet.as_deref(), Some("content"));
        assert!(spans.iter().all(|s| s.message.is_none()));
    }

    #[test]
    fn comparisons_options_and_operators_are_told_apart() {
        let text = "(size>=10M OR rating:3) NOT in:~/x";
        let spans = tokens(text);
        assert_eq!(
            kinds(&spans),
            vec![
                (0..1, SpanKind::Operator),
                (1..7, SpanKind::Key),
                (7..10, SpanKind::Value),
                (11..13, SpanKind::Operator),
                (14..21, SpanKind::Key),
                (21..22, SpanKind::Value),
                (22..23, SpanKind::Operator),
                (24..27, SpanKind::Operator),
                (28..31, SpanKind::Option),
                (31..34, SpanKind::Value),
            ]
        );
        // A word with a colon that is no key is a word; quotes in a word's
        // middle are characters.
        assert_eq!(
            kinds(&tokens("http://x don't")),
            vec![(0..8, SpanKind::Word), (9..14, SpanKind::Word)]
        );
        // A regex runs to its closing slash, spaces and all.
        assert_eq!(
            kinds(&tokens("content:/a b/i x")),
            vec![
                (0..8, SpanKind::Key),
                (8..14, SpanKind::Value),
                (15..16, SpanKind::Word)
            ]
        );
    }

    #[test]
    fn a_term_that_does_not_parse_says_why_in_the_parsers_words() {
        let spans = tokens("kind:pix");
        assert_eq!(kinds(&spans), vec![(0..8, SpanKind::Error)]);
        let said = spans[0].message.clone().unwrap();
        let message = said.english();
        assert!(message.starts_with("kind: expects "), "{message}");
        assert!(message.ends_with("got `pix`"), "{message}");
        assert_eq!(Some(said), check("kind:pix"));

        let spans = tokens("dunes size>10X");
        assert_eq!(
            kinds(&spans),
            vec![(0..5, SpanKind::Word), (6..14, SpanKind::Error)]
        );
        assert_eq!(
            spans[1].message.as_ref().map(Words::english).as_deref(),
            Some("bad size `10X`")
        );
        assert_eq!(spans[1].facet.as_deref(), Some("size"));
        // Away from the caret, an empty value is an error too.
        let spans = tokens_at("kind: x", 7);
        assert_eq!(spans[0].kind, SpanKind::Error);
        assert_eq!(spans[0].message, check("kind:"), "the parser's own message");
    }

    #[test]
    fn a_term_typed_at_the_caret_is_no_error_yet() {
        assert_eq!(
            kinds(&tokens("kind:im")),
            vec![(0..5, SpanKind::Key), (5..7, SpanKind::Value)]
        );
        assert_eq!(
            kinds(&tokens("modified:2026-0")),
            vec![(0..9, SpanKind::Key), (9..15, SpanKind::Value)]
        );
        assert_eq!(
            kinds(&tokens("x tag:")),
            vec![(0..1, SpanKind::Word), (2..6, SpanKind::Key)]
        );
        assert_eq!(kinds(&tokens("size>")), vec![(0..5, SpanKind::Key)]);
        assert_eq!(kinds(&tokens("\"water f")), vec![(0..8, SpanKind::Word)]);
        // The caret elsewhere: the same text is an error.
        assert_eq!(tokens_at("kind:im x", 9)[0].kind, SpanKind::Error);
        // And a value that starts nothing offered is an error at once.
        assert_eq!(tokens("kind:pix")[0].kind, SpanKind::Error);
    }

    #[test]
    fn a_problem_waits_for_what_is_still_typed() {
        assert_eq!(problem("kind:im", 7), None);
        assert_eq!(problem("a OR", 4), None);
        assert_eq!(problem("(a", 2), None);
        let said = |words: Option<Words>| words.as_ref().map(Words::english);
        assert_eq!(said(problem("(a b", 2)).as_deref(), Some("missing `)`"));
        assert_eq!(said(problem("a b)", 4)).as_deref(), Some("unexpected `)`"));
        let message = problem("kind:pix dunes", 14).unwrap().english();
        assert!(message.ends_with("got `pix`"), "{message}");
        assert_eq!(check("report kind:image"), None);
        assert_eq!(said(check("(a")).as_deref(), Some("missing `)`"));
    }

    fn texts(c: &Completed) -> Vec<&str> {
        c.items.iter().map(|i| i.text.as_str()).collect()
    }

    #[test]
    fn keys_complete_from_a_word() {
        let c = complete("ki", 2, &[]);
        assert_eq!(c.range, 0..2);
        assert_eq!(texts(&c), ["kind:"]);
        assert!(!c.typing);
        assert_eq!(texts(&complete("dunes ta", 8, &[])), ["tag:", "taken:"]);
        assert!(complete("k", 1, &[]).items.is_empty());
        // The caret inside a word completes nothing.
        assert!(complete("kind", 2, &[]).items.is_empty());
    }

    #[test]
    fn values_complete_after_their_key() {
        let c = complete("dunes kind:im", 13, &[]);
        assert_eq!(c.range, 6..13);
        assert_eq!(texts(&c), ["kind:image"]);
        assert_eq!(c.items[0].label.english(), "Images");
        assert!(c.typing);
        let c = complete("kind:image,vi", 13, &[]);
        assert_eq!(texts(&c), ["kind:image,video"]);
        assert!(complete("kind:image", 10, &[]).items.is_empty());
        assert_eq!(texts(&complete("kind:pic", 8, &[])), ["kind:image"]);

        let tags = [
            "draft".to_owned(),
            "favorite".to_owned(),
            "Places/France".to_owned(),
        ];
        let c = complete("tag:", 4, &tags);
        assert_eq!(
            texts(&c),
            ["tag:draft", "tag:favorite", "tag:Places/France"]
        );
        assert_eq!(c.items[0].tag.as_deref(), Some("draft"));
        assert!(c.typing);
        assert_eq!(texts(&complete("tag:fr", 6, &tags)), ["tag:Places/France"]);

        let c = complete("modified:l", 10, &[]);
        assert_eq!(
            texts(&c),
            [
                "modified:last-week",
                "modified:last-month",
                "modified:last-year"
            ]
        );
        assert_eq!(c.items[0].label.english(), "Last week");
        assert_eq!(
            texts(&complete("size>1", 6, &[])),
            ["size>100MB", "size>1GB"]
        );
        // An operator alone offers every preset, each with its own.
        let c = complete("taken>", 6, &[]);
        assert_eq!(c.items.len(), PERIODS.len());
        assert!(texts(&c).contains(&"taken>1y"));
        assert!(texts(&c).contains(&"taken:today"));
        assert_eq!(texts(&complete("type:d", 6, &[])), ["type:dir"]);
        for item in complete("size:", 5, &[]).items {
            assert!(lang::parse(&item.text).is_ok(), "{}", item.text);
        }
    }

    #[test]
    fn plain_words_are_read_as_terms() {
        let tags = ["print".to_owned(), "Places/France".to_owned()];
        let cases = [
            (
                "pdf last week",
                "ext:pdf modified:last-week",
                "PDFs modified last week",
            ),
            (
                "photos 2023",
                "kind:image taken:2023",
                "Images taken in 2023",
            ),
            (
                "report print",
                "report tag:print",
                "Files named “report” tagged “print”",
            ),
            (
                "big downloads",
                "downloads size>100MB",
                "Files named “downloads” over 100\u{a0}MB",
            ),
            (
                "videos from france",
                "kind:video tag:Places/France",
                "Videos tagged “Places/France”",
            ),
            (
                "invoices 2025 pdfs",
                "invoices ext:pdf modified:2025",
                "PDFs named “invoices” modified in 2025",
            ),
            (
                "photos videos today",
                "kind:image,video modified:today",
                "Images and videos modified today",
            ),
        ];
        for (text, expr, label) in cases {
            let reading = interpret(text, &tags).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(reading.expr, expr, "{text}");
            assert_eq!(reading.label.english(), label, "{text}");
            assert!(lang::parse(&reading.expr).is_ok(), "{}", reading.expr);
        }
        assert_eq!(interpret("dunes", &tags), None);
        assert_eq!(interpret("dunes kind:image", &tags), None);
        assert_eq!(interpret("a OR b", &tags), None);
        // A year the parser takes no date of is a name.
        assert_eq!(interpret("1950", &tags), None);
        let quoted = interpret("\"last week\" pdf", &tags).unwrap();
        assert_eq!(quoted.expr, "\"last week\" ext:pdf");
        assert!(lang::parse(&quoted.expr).is_ok());
    }
}
