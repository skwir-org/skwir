//! The query language: parser, printer, and matcher. Pure; no I/O except
//! content matching, which reads the file it is asked about.
//!
//! Grammar (whitespace-separated terms, implicit AND):
//!
//! ```text
//! query   := or_expr | options
//! or_expr := and_expr ("OR" and_expr)*
//! and_expr:= unary+
//! unary   := "NOT" unary | "-" unary | "(" or_expr ")" | term
//! term    := word | "name:" pat | "ext:" list | "type:" kind | "mime:" glob
//!          | "kind:" kinds | "size" cmp | "modified" cmp | "created" cmp | "accessed" cmp
//!          | "taken" cmp
//!          | "tag:" word | "tag:*" (any tag) | "comment:" text | "rating" cmp
//!          | "page:" unary (of tags alone)
//!          | "content:" text | "content:/" regex "/" flags?
//!          | "near:" lat "," lon ("~" distance)? | "inside:" south "," west "," north "," east
//!          | "about:" text | "like:" path
//! options := "in:" path | "depth:" n | "hidden:" bool | "excluded:" bool | "case:" ("sensitive"|"insensitive")
//! ```
//!
//! `cmp` is `>`, `<`, `>=`, `<=`, `=`/`:` a value, or `:` `a..b`. Sizes take
//! `k`, `M`, `G` (1024-based). Ratings are stars, halves allowed
//! (`rating>=4`, `rating:3.5`, `rating:2..4`); `rating:0` is unrated.
//! `comment:` holds when the file's comment contains the text, whatever
//! its case. Times take dates (`2026`, `2026-05`,
//! `2026-05-01`), periods named from now (`today`, `yesterday`,
//! `this-week`, `last-week`, `this-month`, `last-month`, `this-year`,
//! `last-year`), or durations relative to now
//! (`7d`, `2h30m`, `3w`, `1mo`). A date or a named period is a period of
//! the user's calendar, in their time zone with its clock changes, weeks
//! from their locale's first day (ADR-017; the timeline's bars are the
//! same days): `modified:this-week` is within it, `modified<today` before
//! it. Durations are counted back on the calendar too: `modified<7d` is
//! within the last seven days, this time of day; `modified>7d` older.
//!
//! `taken` is when a picture or a video was taken, as its camera's clock
//! said (the field `taken`, read on demand from its content, so decided
//! last, as a place is). The clock says no zone, so its date is read as
//! it is written, a day of the user's calendar never moved by a zone:
//! `taken:2023-04-15` holds a picture of that morning wherever it was
//! taken. It takes what the other times take
//! (`taken:2023-04`, `taken>=last-year`, `taken<30d`, from the clock the
//! user's calendar shows now); a file whose content says no such clock
//! (not a picture, or none written) is never taken.
//!
//! `page:` holds of an archive one page of which has the tags written
//! after it (a file in it, where it is no comic), as a tag or a group of
//! them in parentheses says: `page:#beach`, `page:(#beach -#draft)`. Two
//! of them may hold by two pages; what one page has together is one group
//! (ADR-186). Read from the archive, so decided last, as `content:` is. A
//! bare `#beach` is a tag of the file itself.
//!
//! `kind:` takes what the desktop's MIME database groups files into
//! (`image`, `video`, `audio`, `document`, `spreadsheet`, `presentation`,
//! `text`, `archive`, `font`, `program`, `folder`; plurals and synonyms
//! such as `music` or `photos` too), several separated by commas:
//! `kind:image,video`. See [`skwir_platform::mime::Kind`].
//!
//! Links: a link is matched as what it opens, as it is shown. `type:`,
//! `kind:`, `mime:`, the sizes and times, `content:` and the places are
//! what it leads to (a link to a folder is `type:dir`, and `type:symlink`
//! still), while `name:`, `ext:` and bare words match its own name. A link
//! that leads nowhere is `mime:inode/symlink` and of no kind; a pipe, a
//! socket or a device (or a link to one) is `mime:inode/fifo` and so on,
//! of no kind and never read, whatever its name says. A search
//! does not go down into a folder through a link: no loops, and no file
//! found twice.
//!
//! Quoting: a quote opens only at the start of a word, after a leading `-`,
//! or right after one of the keys above (`name:"a b"`), so `don't` is an
//! ordinary word. A quoted word is always literal: `"OR"`, `"-draft"` and
//! `"in:x"` are names, not an operator, a negation or an option. Inside
//! quotes `\` escapes the next character, and `\xNN` stands for one byte, so
//! `in:` can name a folder whose name is not UTF-8. [`quote`] and
//! [`quote_os`] write a literal back in this form.
//!
//! Places (ADR-022, ADR-023): `near:10.12,20.12~5km` holds the files that
//! say they were made within 5 km of that point (1 km without a
//! distance; `m` or `km`), `inside:9.9,19.9,10.2,20.3` those inside the
//! box of those edges in degrees (south, west, north, east; west past
//! east crosses ±180°). A file says where it was made through the field
//! `position`, read on demand from its content (a picture's EXIF), so
//! these terms are decided last, as `content:` is.
//!
//! Meaning (ADR-094, 5): `about:bills` holds the files an index of
//! meaning ranks nearest to those words, `like:"Q3 report.pdf"` those it
//! ranks nearest to that file (a path below the search's folder, or a
//! whole path), never the file itself. Either is where the search starts,
//! not a test: one of them, once, among the terms the search ANDs, every
//! other term then filtering what was ranked ([`Query::ranking`]).
//!
//! Regexes: `content:/re/` runs to the first `/` not escaped with `\` (so
//! it may hold spaces and parentheses), followed by flags: `i` ignores
//! case, `c` matches it; without a flag `case:` decides. The printer always
//! writes the flag, so a query prints and parses back to the same meaning.

use std::ffi::OsStr;
use std::fmt::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use globset::{Glob, GlobMatcher};
use grep_regex::RegexMatcher;
use skwir_core::entry::{EntryKind, Metadata, Value, keys};
use skwir_core::name_match::{Name, NameMatch};
use skwir_core::words;
use skwir_core::words::Words;
use skwir_platform::calendar::{Calendar, Period, civil_day, civil_from_days};

/// Types asked by name once per suffix (`mime::BySuffix`): the filter
/// typed over a folder tests every name at each key.
pub use skwir_platform::mime::BySuffix as Types;

/// A parsed query: the boolean expression plus walk options.
#[derive(Clone, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent options, each a word of the query: hidden:, excluded:, case:, and whether in: was written"
)]
pub struct Query {
    pub expr: Option<Expr>,
    pub root: PathBuf,
    /// `None` = unlimited.
    pub depth: Option<usize>,
    pub hidden: bool,
    /// What the text said of hidden files (`hidden:`): none follows the
    /// pane's switch, as the search opens (`hidden` then says which).
    pub hidden_asked: Option<bool>,
    /// The folders searches leave out walked too (`excluded:yes`, ADR-125):
    /// those of the list and caches, never a trash nor a network mount.
    pub excluded: bool,
    pub case_sensitive: bool,
    /// Whether `in:` was given explicitly.
    pub root_given: bool,
    /// A place whose files are searched instead of a folder's
    /// (`in:recent:`, ADR-098): what it lists, never below.
    pub within: Option<skwir_core::location::Location>,
}

#[derive(Clone, Debug)]
pub enum Expr {
    And(Vec<Expr>),
    Or(Vec<Expr>),
    Not(Box<Expr>),
    Term(Term),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeField {
    Modified,
    Created,
    Accessed,
}

impl TimeField {
    const ALL: [TimeField; 3] = [TimeField::Modified, TimeField::Created, TimeField::Accessed];

    fn key(self) -> &'static str {
        match self {
            TimeField::Modified => keys::MODIFIED,
            TimeField::Created => keys::CREATED,
            TimeField::Accessed => keys::ACCESSED,
        }
    }
    /// Its key in the query, and the facet it sets.
    pub fn name(self) -> &'static str {
        match self {
            TimeField::Modified => "modified",
            TimeField::Created => "created",
            TimeField::Accessed => "accessed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KindSel {
    File,
    Dir,
    Symlink,
}

/// A name pattern: substring (case-insensitive unless `case:sensitive`) or
/// glob, in its forms, as typed, composed and decomposed, as every place
/// matches a name ([`NameMatch`]).
#[derive(Clone, Debug)]
pub struct NamePat {
    pub text: String,
    pub case_sensitive: bool,
    matcher: NameMatch,
}

impl NamePat {
    /// A pattern with glob characters is a glob; one that does not compile
    /// as a glob (a name like `a[b`) is searched for as written.
    fn new(text: &str, case_sensitive: bool) -> Self {
        NamePat {
            text: text.to_owned(),
            case_sensitive,
            matcher: NameMatch::term(text, case_sensitive),
        }
    }

    /// What finds the names it matches, made once.
    pub fn matcher(&self) -> &NameMatch {
        &self.matcher
    }

    fn matches(&self, c: &Candidate<'_>) -> bool {
        self.matcher.finds(&c.named) || c.shown.as_ref().is_some_and(|s| self.matcher.finds(s))
    }
}

/// Text or a regex to find in a file, compiled once when the query is parsed.
#[derive(Clone, Debug)]
pub struct ContentPat {
    /// The needle, or the regex's source.
    pub text: String,
    pub regex: bool,
    pub case_sensitive: bool,
    matcher: RegexMatcher,
}

impl ContentPat {
    /// A literal needle.
    pub fn text(needle: &str, case_sensitive: bool) -> Result<Self, ParseError> {
        Self::build(needle, false, case_sensitive)
    }

    /// A regular expression (the `regex` crate's syntax).
    pub fn regex(pattern: &str, case_sensitive: bool) -> Result<Self, ParseError> {
        Self::build(pattern, true, case_sensitive)
    }

    /// What an index of contents is asked (`hints::CONTENT`): the pattern
    /// as a regular expression, a needle's text escaped, `(?i)` where case
    /// does not count. The index names every file it may match; the search
    /// matches each with this pattern itself.
    pub fn as_regex(&self) -> String {
        let pattern = if self.regex {
            self.text.clone()
        } else {
            regex_syntax::escape(&self.text)
        };
        if self.case_sensitive {
            pattern
        } else {
            format!("(?i){pattern}")
        }
    }

    fn build(text: &str, regex: bool, case_sensitive: bool) -> Result<Self, ParseError> {
        let matcher = grep_regex::RegexMatcherBuilder::new()
            .case_insensitive(!case_sensitive)
            .fixed_strings(!regex)
            .build(text)
            .map_err(|e| {
                ParseError::new(words!(
                    query_bad_regex = "bad regex `{ $regex }`: { $error }",
                    regex = text,
                    error = e.to_string(),
                    note = "An error in a search's text. regex: the pattern as written; error: what the regex library said of it."
                ))
            })?;
        Ok(ContentPat {
            text: text.to_owned(),
            regex,
            case_sensitive,
            matcher,
        })
    }
}

#[derive(Clone, Debug)]
pub enum Term {
    Name(NamePat),
    Ext(Vec<String>),
    Type(KindSel),
    Mime(GlobMatcher, String),
    /// Any of these kinds.
    Kind(Vec<skwir_platform::mime::Kind>),
    Size {
        min: Option<u64>,
        max: Option<u64>,
        text: String,
    },
    Time {
        field: TimeField,
        after: Option<SystemTime>,
        before: Option<SystemTime>,
        /// When the term means another period: a named one (`today`)
        /// changes at its next start.
        changes: Option<SystemTime>,
        text: String,
    },
    /// Taken (`keys::TAKEN`) in `[after, before)`, clocks written as the
    /// field writes them (`20260701083000`): civil, in no zone.
    Taken {
        after: Option<u64>,
        before: Option<u64>,
        /// When the term means another period, as for [`Term::Time`].
        changes: Option<SystemTime>,
        text: String,
    },
    Tag(String),
    /// Any tag: `tag:*`, the star unquoted (`tag:"*"` is a tag named so).
    AnyTag,
    /// The comment contains this, whatever its case (held lowercase).
    Comment(String),
    /// A rating between these, inclusive, in half stars (`keys::RATING`);
    /// 0 is unrated.
    Rating {
        min: u64,
        max: u64,
        text: String,
    },
    Content(ContentPat),
    /// Within `radius` metres of `at`.
    Near {
        at: skwir_core::geo::LatLon,
        radius: f64,
        text: String,
    },
    /// Inside the box of these edges, in degrees; `west > east` crosses
    /// ±180°.
    Inside {
        south: f64,
        west: f64,
        north: f64,
        east: f64,
        text: String,
    },
    /// One page of an archive (a file in it, where it is no comic) whose own
    /// tags are these (ADR-186): tags alone, joined as a search joins them
    /// ([`Expr::only_tags`]), which a page with no tag never holds.
    Page(Box<Expr>),
    /// About this, by meaning (ADR-094, 5): the files an index of meaning
    /// ranks nearest to it (`hints::MEANING`), as written. Not a test of a
    /// file but where the search starts: once in a query, and only among
    /// the terms it ANDs ([`Query::ranking`]), every other term then
    /// filtering what was ranked. Holds of every file it is asked of.
    About(String),
    /// Like this file, by meaning (ADR-094, 5): the files an index of
    /// meaning ranks nearest to it (`hints::LIKE`), never itself. Its path
    /// as written: below the search's folder when relative. Where the
    /// search starts, as [`Term::About`] is, and never with it.
    Like(String),
}

/// Where a search by meaning starts ([`Query::ranking`]), as written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ranking<'a> {
    /// `about:`: the files nearest in meaning to these words.
    About(&'a str),
    /// `like:`: the files nearest in meaning to this file, below the
    /// search's folder when relative.
    Like(&'a str),
}

impl Ranking<'_> {
    /// Its key, as written.
    pub fn key(self) -> &'static str {
        match self {
            Ranking::About(_) => "about:",
            Ranking::Like(_) => "like:",
        }
    }
}

/// Why no search for files like `path` can be made: an index of meaning
/// is asked a path as text (`hints::LIKE`), and `like:` takes one.
pub(crate) fn like_not_utf8(path: &Path) -> Words {
    words!(
        query_like_not_utf8 = "files like { $path } cannot be searched for: its path is not UTF-8",
        path = path,
        note = "Why a search for files like a file (like:, Find Similar › By Meaning) cannot be made: an index of meaning is asked the file's path as text, and this one has bytes that are not UTF-8. path: the file."
    )
}

/// What is wrong in a search's text: its words, said in the reader's
/// language where it is shown (`words.say()`) and inside an error's
/// chain, and what the field needs to know of it as data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub words: Words,
    /// A parenthesis is left open: the text reads once it is closed, as
    /// it is while still being typed.
    pub unclosed: bool,
}

impl ParseError {
    fn new(words: Words) -> Self {
        ParseError {
            words,
            unclosed: false,
        }
    }
}

impl fmt::Display for ParseError {
    /// In English, but while an error's chain is said: then in the
    /// language it is said in (`Words`'s `Display`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.words, f)
    }
}
impl std::error::Error for ParseError {}

// ---------------------------------------------------------------- tokenizer

/// The keys a word can start with. Only these open a quote after their
/// colon; any other word with a colon (`http://x`, `a:'b`) is a name.
const KEYS: [&str; 23] = [
    "name", "ext", "type", "mime", "kind", "tag", "comment", "rating", "content", "size",
    "modified", "created", "accessed", "taken", "in", "depth", "hidden", "excluded", "case",
    "near", "inside", "about", "like",
];

/// The key in front of a term or a group rather than a word: what holds of
/// a page of an archive ([`Term::Page`]).
pub(crate) const PAGE: &str = "page:";

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(Word),
    /// `NOT`, or a `-` in front of a word or a group.
    Not,
    /// `page:` in front of a word or a group.
    Page,
    Or,
    LParen,
    RParen,
}

#[derive(Debug, Clone, PartialEq)]
struct Word {
    /// The key before the colon, as written outside quotes.
    key: Option<&'static str>,
    /// Bytes, because `\xNN` can name bytes that are not UTF-8.
    value: Vec<u8>,
    /// Some of the value was quoted: it is a literal, never an operator,
    /// an option or a comparison.
    quoted: bool,
}

impl Word {
    fn text(&self) -> Result<&str, ParseError> {
        std::str::from_utf8(&self.value)
            .map_err(|_| {
                ParseError::new(words!(
                    query_only_in_bytes = "only { $key } accepts bytes that are not UTF-8 (\\xNN)",
                    key = "in:",
                    note = "An error in a search's text. key: a key of the search language, as written; \\xNN is how such a byte is written: keep it."
                ))
            })
    }
}

fn is_break(c: char) -> bool {
    c.is_whitespace() || c == '(' || c == ')'
}

fn push_char(out: &mut Vec<u8>, c: char) {
    out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
}

fn hex_byte(hi: Option<&char>, lo: Option<&char>) -> Option<u8> {
    let hi = hi?.to_digit(16)?;
    let lo = lo?.to_digit(16)?;
    u8::try_from(hi * 16 + lo).ok()
}

/// The index of the `/` closing a regex whose body starts at `from`: the
/// first one not escaped with `\`.
fn regex_end(cs: &[char], from: usize) -> Option<usize> {
    let mut i = from;
    while let Some(&c) = cs.get(i) {
        match c {
            '\\' => i += 2,
            '/' => return Some(i),
            _ => i += 1,
        }
    }
    None
}

fn tokenize(s: &str) -> Result<Vec<Tok>, ParseError> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&c) = cs.get(i) {
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '(' || c == ')' {
            out.push(if c == '(' { Tok::LParen } else { Tok::RParen });
            i += 1;
            continue;
        }
        if c == '-'
            && cs
                .get(i + 1)
                .is_some_and(|&n| !n.is_whitespace() && n != ')')
        {
            out.push(Tok::Not);
            i += 1;
            continue;
        }
        if cs[i..].iter().copied().take(PAGE.len()).eq(PAGE.chars()) {
            i += PAGE.len();
            // Nothing right after it: no term of its own, as `kind:` alone.
            if cs.get(i).is_none_or(|&n| n.is_whitespace() || n == ')') {
                return Err(ParseError::new(expects_value(PAGE)));
            }
            out.push(Tok::Page);
            continue;
        }
        let mut word = Word {
            key: None,
            value: Vec::new(),
            quoted: false,
        };
        if let Some(key) = KEYS.iter().find(|k| {
            let n = k.len();
            cs.get(i..i + n)
                .is_some_and(|w| w.iter().copied().eq(k.chars()))
                && cs.get(i + n) == Some(&':')
        }) {
            word.key = Some(key);
            i += key.len() + 1;
        } else if c == '#' {
            // `#print` is `tag:print`, as tags are written elsewhere.
            word.key = Some("tag");
            i += 1;
        }
        let first = cs.get(i).copied();
        if word.key == Some("content")
            && first == Some('/')
            && let Some(end) = regex_end(&cs, i + 1)
        {
            // The regex, delimiters included, as written; flags follow.
            for &c in &cs[i..=end] {
                push_char(&mut word.value, c);
            }
            i = end + 1;
        } else if let Some(q @ ('"' | '\'')) = first {
            word.quoted = true;
            i += 1;
            loop {
                match cs.get(i) {
                    None => return Err(unterminated()),
                    Some(&c) if c == q => {
                        i += 1;
                        break;
                    }
                    Some('\\') => {
                        if let Some(b) = (cs.get(i + 1) == Some(&'x'))
                            .then(|| hex_byte(cs.get(i + 2), cs.get(i + 3)))
                            .flatten()
                        {
                            word.value.push(b);
                            i += 4;
                        } else if let Some(&n) = cs.get(i + 1) {
                            push_char(&mut word.value, n);
                            i += 2;
                        } else {
                            return Err(unterminated());
                        }
                    }
                    Some(&c) => {
                        push_char(&mut word.value, c);
                        i += 1;
                    }
                }
            }
        }
        // The rest of the word is literal: quotes inside a word are characters.
        while let Some(&c) = cs.get(i).filter(|c| !is_break(**c)) {
            push_char(&mut word.value, c);
            i += 1;
        }
        let bare = !word.quoted && word.key.is_none();
        out.push(match &word.value[..] {
            b"OR" if bare => Tok::Or,
            b"NOT" if bare => Tok::Not,
            _ => Tok::Word(word),
        });
    }
    Ok(out)
}

/// A quote opened and never closed.
pub(crate) fn unterminated() -> ParseError {
    ParseError::new(words!(
        query_unterminated_quote = "unterminated quote",
        note = "An error in a search's text: a quote is opened and never closed."
    ))
}

// ---------------------------------------------------------------- parser

struct Parser<'a> {
    toks: &'a [Tok],
    pos: usize,
    case_sensitive: bool,
    now: SystemTime,
    calendar: &'a Calendar,
}

/// Parse with the current time as the reference for relative dates.
pub fn parse(text: &str) -> Result<Query, ParseError> {
    parse_in(text, SystemTime::now(), &Calendar::system())
}

/// Parse with an explicit "now" and calendar: dates and periods are days
/// of `cal`, durations are counted back from `now` on it.
pub fn parse_in(text: &str, now: SystemTime, cal: &Calendar) -> Result<Query, ParseError> {
    let toks = tokenize(text)?;
    // Options first, since `case:` changes how patterns compile.
    let mut root = None;
    let mut within = None;
    let mut depth = None;
    let mut hidden_asked = None;
    let mut excluded = false;
    let mut case_sensitive = false;
    let mut rest: Vec<Tok> = Vec::with_capacity(toks.len());
    for t in toks {
        if let Tok::Word(w) = &t {
            match w.key {
                Some("in") => {
                    if w.value.is_empty() {
                        return Err(ParseError::new(words!(
                            query_expects_folder = "{ $key } expects a folder",
                            key = "in:",
                            note = "An error in a search's text. key: a key of the search language, as written."
                        )));
                    }
                    match place_of(w) {
                        Some(place) => within = Some(place),
                        None => root = Some(expand_root(w)),
                    }
                    continue;
                }
                Some("depth") => {
                    let v = w.text()?;
                    depth =
                        Some(v.parse::<usize>().map_err(|_| {
                            ParseError::new(words!(
                                query_expects_number = "{ $key } expects a number, got `{ $value }`",
                                key = "depth:",
                                value = v,
                                note = "An error in a search's text. key: a key of the search language, as written; value: what was typed after it."
                            ))
                        })?);
                    continue;
                }
                Some("hidden") => {
                    hidden_asked = Some(parse_bool(w.text()?)?);
                    continue;
                }
                Some("excluded") => {
                    excluded = parse_bool(w.text()?)?;
                    continue;
                }
                Some("case") => {
                    case_sensitive = match w.text()? {
                        "sensitive" | "true" | "yes" => true,
                        "insensitive" | "false" | "no" => false,
                        v => {
                            return Err(ParseError::new(words!(
                                query_expects_either =
                                    "{ $key } expects { $one } or { $other }, got `{ $value }`",
                                key = "case:",
                                one = "sensitive",
                                other = "insensitive",
                                value = v,
                                note = "An error in a search's text. key: a key of the search language; one and other: the values it takes; value: what was typed. All as written."
                            )));
                        }
                    };
                    continue;
                }
                _ => {}
            }
        }
        rest.push(t);
    }
    let mut p = Parser {
        toks: &rest,
        pos: 0,
        case_sensitive,
        now,
        calendar: cal,
    };
    let expr = if rest.is_empty() {
        None
    } else {
        Some(p.or_expr()?)
    };
    if p.pos < rest.len() {
        return Err(unexpected_paren());
    }
    if let Some(e) = &expr {
        ranks_once(e)?;
    }
    let root_given = root.is_some();
    let root =
        root.unwrap_or_else(|| skwir_core::os_path::home().unwrap_or_else(|| PathBuf::from("/")));
    Ok(Query {
        expr,
        root,
        depth,
        hidden: hidden_asked == Some(true),
        hidden_asked,
        excluded,
        case_sensitive,
        root_given,
        within,
    })
}

/// Refuse `about:` and `like:` anywhere but among the terms `e` ANDs,
/// and more than one of them there: each says where the search starts
/// (what an index of meaning ranks), which no OR nor NOT can widen, and a
/// search starts from one ranking.
fn ranks_once(e: &Expr) -> Result<(), ParseError> {
    let top: &[Expr] = match e {
        Expr::And(items) => items,
        e => std::slice::from_ref(e),
    };
    let mut at_top = Vec::new();
    for item in top {
        if let Expr::Term(t) = item
            && let Some(ranking) = t.ranking()
        {
            at_top.push(ranking.key());
            continue;
        }
        let inside = ["about:", "like:"]
            .into_iter()
            .find(|&key| item.any_term(&|t| t.ranking().map(Ranking::key) == Some(key)));
        if let Some(key) = inside {
            return Err(ParseError::new(words!(
                query_about_inside = "{ $key } cannot be negated nor joined with OR",
                key = key,
                note = "An error in a search's text: about: or like: (a search by meaning) was put after NOT or beside OR. key: a key of the search language, as written; NOT and OR are the search language's words."
            )));
        }
    }
    match at_top[..] {
        [] | [_] => Ok(()),
        [first, ..] if at_top.iter().all(|&key| key == first) => Err(ParseError::new(words!(
            query_about_once = "{ $key } can be given only once",
            key = first,
            note = "An error in a search's text: a search by meaning has one about: or like: term. key: a key of the search language, as written."
        ))),
        _ => Err(ParseError::new(words!(
            query_about_with_like = "{ $about } and { $like } cannot be given together",
            about = "about:",
            like = "like:",
            note = "An error in a search's text: a search by meaning starts from words (about:) or from a file (like:), not both. about and like: keys of the search language, as written."
        ))),
    }
}

/// The place an `in:` names when it is not a folder: a scheme of two
/// letters at least before its colon (`recent:`, `tags:/Places`); one
/// letter is a Windows drive, and a path is a folder.
fn place_of(w: &Word) -> Option<skwir_core::location::Location> {
    let text = std::str::from_utf8(&w.value).ok()?;
    let (scheme, _) = text.split_once(':')?;
    (scheme.len() >= 2
        && scheme
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
    .then(|| skwir_core::location::Location::parse(text))
}

/// The `in:` folder; an unquoted `~` is the home folder (`~/`, and on
/// Windows `~\\` too, starts a path in it).
fn expand_root(w: &Word) -> PathBuf {
    let v = &w.value[..];
    if !w.quoted
        && (v == b"~" || v.starts_with(b"~/") || (cfg!(windows) && v.starts_with(b"~\\")))
        && let Some(home) = skwir_core::os_path::home()
    {
        return if v == b"~" {
            home
        } else {
            home.join(skwir_core::os_path::from_bytes(v[2..].to_vec()))
        };
    }
    PathBuf::from(skwir_core::os_path::from_bytes(v.to_vec()))
}

/// The file `like:` names, as written: an unquoted `~` the home folder,
/// as `in:` takes it ([`expand_root`]); a path below the search's folder
/// where relative (`provider::like_file`).
fn like_path(w: &Word) -> Result<String, ParseError> {
    expand_root(w)
        .into_os_string()
        .into_string()
        .map_err(|path| ParseError::new(like_not_utf8(Path::new(&path))))
}

fn parse_bool(v: &str) -> Result<bool, ParseError> {
    match v {
        "true" | "yes" | "1" => Ok(true),
        "false" | "no" | "0" => Ok(false),
        _ => Err(ParseError::new(words!(
            query_expected_bool = "expected { $yes } or { $no }, got `{ $value }`",
            yes = "true",
            no = "false",
            value = v,
            note = "An error in a search's text. yes and no: the values an option takes; value: what was typed. All as written."
        ))),
    }
}

/// A key with nothing after it.
fn expects_value(key: &str) -> Words {
    words!(
        query_expects_value = "{ $key } expects a value",
        key = key,
        note =
            "An error in a search's text. key: a key of the search language, as written (kind:)."
    )
}

/// What `page:` takes, where something else was written after it.
fn expects_page_tags() -> ParseError {
    ParseError::new(words!(
        query_page_expects_tags =
            "{ $key } expects tags: { $one }, or { $group } for one page with both",
        key = PAGE,
        one = "page:#beach",
        group = "page:(#beach #sunset)",
        note = "An error in a search's text: page: finds archives by the tags of their pages, and something that is no tag follows it. key, one and group: as the search language writes them."
    ))
}

/// `page:` with nothing but tags a page is not to have: every archive with
/// an untagged page would be found.
fn page_asks_no_tag() -> ParseError {
    ParseError::new(words!(
        query_page_without_tag = "{ $key } expects a tag the page has; { $none } leaves out the archives with a page tagged so",
        key = PAGE,
        none = "-page:#draft",
        note = "An error in a search's text: page: was followed only by tags a page is not to have (page:-#draft). key and none: as the search language writes them."
    ))
}

/// A term was looked for and none was there (`a OR`, `()`).
fn expected_term() -> ParseError {
    ParseError::new(words!(
        query_expected_term = "expected a term",
        note = "An error in a search's text: something to look for is missing (after OR, in parentheses)."
    ))
}

/// A `)` with no `(` before it.
fn unexpected_paren() -> ParseError {
    ParseError::new(words!(
        query_unexpected_paren = "unexpected `)`",
        note = "An error in a search's text: a closing parenthesis with none opened."
    ))
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn or_expr(&mut self) -> Result<Expr, ParseError> {
        let mut alts = vec![self.and_expr()?];
        while matches!(self.peek(), Some(Tok::Or)) {
            self.pos += 1;
            alts.push(self.and_expr()?);
        }
        Ok(if alts.len() == 1 {
            alts.pop().unwrap()
        } else {
            Expr::Or(alts)
        })
    }

    fn and_expr(&mut self) -> Result<Expr, ParseError> {
        let mut items = Vec::new();
        loop {
            match self.peek() {
                None | Some(Tok::RParen | Tok::Or) => break,
                // A group ANDed is ANDed with the rest, one list: what
                // reads the terms a search ANDs (`about:` and `like:`,
                // `ranks_once`) finds them in a group too.
                _ => match self.unary()? {
                    Expr::And(group) => items.extend(group),
                    e => items.push(e),
                },
            }
        }
        if items.is_empty() {
            return Err(expected_term());
        }
        Ok(if items.len() == 1 {
            items.pop().unwrap()
        } else {
            Expr::And(items)
        })
    }

    fn unary(&mut self) -> Result<Expr, ParseError> {
        let Some(tok) = self.peek() else {
            return Err(expected_term());
        };
        match tok {
            Tok::Not => {
                self.pos += 1;
                Ok(Expr::Not(Box::new(self.unary()?)))
            }
            Tok::Page => {
                self.pos += 1;
                let asked = self.unary()?;
                if !asked.only_tags() {
                    return Err(expects_page_tags());
                }
                if asked.holds_of(&[]) {
                    return Err(page_asks_no_tag());
                }
                Ok(Expr::Term(Term::Page(Box::new(asked))))
            }
            Tok::LParen => {
                self.pos += 1;
                let e = self.or_expr()?;
                match self.peek() {
                    Some(Tok::RParen) => {
                        self.pos += 1;
                        Ok(e)
                    }
                    _ => Err(ParseError {
                        unclosed: true,
                        ..ParseError::new(words!(
                            query_missing_paren = "missing `)`",
                            note = "An error in a search's text: a parenthesis opened and never closed."
                        ))
                    }),
                }
            }
            Tok::RParen => Err(unexpected_paren()),
            Tok::Or => Err(expected_term()),
            Tok::Word(w) => {
                let term = self.term(w)?;
                self.pos += 1;
                Ok(Expr::Term(term))
            }
        }
    }

    fn term(&self, w: &Word) -> Result<Term, ParseError> {
        let cs = self.case_sensitive;
        let v = w.text()?;
        let Some(key) = w.key else {
            if !w.quoted {
                if let Some(rest) = v.strip_prefix("size")
                    && rest.starts_with(['<', '>', '='])
                {
                    return parse_size(rest);
                }
                if let Some(rest) = v.strip_prefix("rating")
                    && rest.starts_with(['<', '>', '='])
                {
                    return parse_rating(rest);
                }
                for field in TimeField::ALL {
                    if let Some(rest) = v.strip_prefix(field.name())
                        && rest.starts_with(['<', '>', '='])
                    {
                        return parse_time(field, rest, self.now, self.calendar);
                    }
                }
                if let Some(rest) = v.strip_prefix("taken")
                    && rest.starts_with(['<', '>', '='])
                {
                    return parse_taken(rest, self.now, self.calendar);
                }
            }
            return Ok(Term::Name(NamePat::new(v, cs)));
        };
        if v.is_empty() {
            return Err(ParseError::new(expects_value(&format!("{key}:"))));
        }
        match key {
            "name" => Ok(Term::Name(NamePat::new(v, cs))),
            "ext" => {
                let exts: Vec<String> = v
                    .split(',')
                    .filter(|e| !e.is_empty())
                    // Folded as the name it is matched with is
                    // (`Name::lowered`): a final sigma a sigma.
                    .map(|e| skwir_core::name_match::fold(e.trim_start_matches('.')))
                    .collect();
                if exts.is_empty() {
                    return Err(ParseError::new(words!(
                        query_expects_extension = "{ $key } expects at least one extension",
                        key = "ext:",
                        note = "An error in a search's text. key: a key of the search language, as written."
                    )));
                }
                Ok(Term::Ext(exts))
            }
            "type" => match v {
                "file" | "f" => Ok(Term::Type(KindSel::File)),
                "dir" | "d" | "directory" | "folder" => Ok(Term::Type(KindSel::Dir)),
                "symlink" | "link" | "l" => Ok(Term::Type(KindSel::Symlink)),
                _ => Err(ParseError::new(words!(
                    query_expects_type =
                        "{ $key } expects { $file }, { $dir }, or { $link }, got `{ $value }`",
                    key = "type:",
                    file = "file",
                    dir = "dir",
                    link = "symlink",
                    value = v,
                    note = "An error in a search's text. key: a key of the search language; file, dir and link: the values it takes; value: what was typed. All as written."
                ))),
            },
            "mime" => {
                let g =
                    Glob::new(v).map_err(|e| {
                        ParseError::new(words!(
                            query_bad_glob = "bad { $key } glob `{ $glob }`: { $error }",
                            key = "mime",
                            glob = v,
                            error = e.to_string(),
                            note = "An error in a search's text. key: a key of the search language (mime, a file's type); glob: the pattern typed; error: what the pattern library said of it."
                        ))
                    })?;
                Ok(Term::Mime(g.compile_matcher(), v.to_owned()))
            }
            "kind" => {
                let mut kinds = Vec::new();
                for word in v.split(',').filter(|w| !w.is_empty()) {
                    let kind = skwir_platform::mime::Kind::from_name(word).ok_or_else(|| {
                        ParseError::new(words!(
                            query_expects_kind = "{ $key } expects { $kinds }, got `{ $value }`",
                            key = "kind:",
                            kinds = kind_words(),
                            value = word,
                            note = "An error in a search's text. key: a key of the search language; kinds: the words it takes, as written, a list (folder, image… or program); value: what was typed."
                        ))
                    })?;
                    if !kinds.contains(&kind) {
                        kinds.push(kind);
                    }
                }
                if kinds.is_empty() {
                    return Err(ParseError::new(words!(
                        query_expects_kinds = "{ $key } expects { $kinds }",
                        key = "kind:",
                        kinds = kind_words(),
                        note = "An error in a search's text. key: a key of the search language; kinds: the words it takes, as written, a list (folder, image… or program)."
                    )));
                }
                Ok(Term::Kind(kinds))
            }
            "tag" if v == "*" && !w.quoted => Ok(Term::AnyTag),
            "tag" => Ok(Term::Tag(v.to_owned())),
            "comment" => Ok(Term::Comment(v.to_lowercase())),
            "rating" => parse_rating(&format!(":{v}")),
            "content" => Ok(Term::Content(parse_content(v, w.quoted, cs)?)),
            "about" => Ok(Term::About(v.to_owned())),
            "like" => like_path(w).map(Term::Like),
            "near" => parse_near(v),
            "inside" => parse_inside(v),
            "size" => parse_size(&format!(":{v}")),
            "taken" => parse_taken(&format!(":{v}"), self.now, self.calendar),
            _ => {
                let field = TimeField::ALL
                    .into_iter()
                    .find(|f| f.name() == key)
                    .ok_or_else(|| {
                        ParseError::new(words!(
                            query_not_allowed = "{ $key } is not allowed here",
                            key = format!("{key}:"),
                            note = "An error in a search's text. key: a key of the search language, as written."
                        ))
                    })?;
                parse_time(field, &format!(":{v}"), self.now, self.calendar)
            }
        }
    }
}

/// A number of degrees as the printer writes it: at most 5 decimals (a
/// metre), no trailing zeros.
fn degrees(value: f64) -> String {
    let text = format!("{value:.5}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

/// `5km`, `500m`, `2.5km`; a bare number is kilometres. Metres, and the
/// text the printer writes back.
fn parse_distance(text: &str) -> Result<(f64, String), ParseError> {
    let text = text.trim();
    let (number, metres_per) = if let Some(n) = text.strip_suffix("km") {
        (n, 1000.)
    } else if let Some(n) = text.strip_suffix('m') {
        (n, 1.)
    } else {
        (text, 1000.)
    };
    let value: f64 = number.trim().parse().map_err(|_| {
        ParseError::new(words!(
            query_expects_distance = "{ $key } expects a distance such as 5km or 500m, got `{ $value }`",
            key = "near:",
            value = text,
            note = "An error in a search's text. key: a key of the search language; 5km and 500m are distances as the search language writes them: keep them; value: what was typed."
        ))
    })?;
    let metres = value * metres_per;
    if !(metres > 0. && metres <= 20_037_509.) {
        return Err(ParseError::new(words!(
            query_not_on_earth = "{ $key } a distance of `{ $value }` is not one on the Earth",
            key = "near:",
            value = text,
            note = "An error in a search's text. key: a key of the search language, as written; value: the distance typed."
        )));
    }
    let written = if metres >= 1000. {
        format!("{}km", degrees(metres / 1000.))
    } else {
        format!("{}m", degrees(metres))
    };
    Ok((metres, written))
}

/// Numbers separated by commas, as many as asked; `refused` says what
/// was expected.
fn numbers(
    text: &str,
    count: usize,
    refused: fn(&str) -> ParseError,
) -> Result<Vec<f64>, ParseError> {
    let values: Vec<f64> = text
        .split(',')
        .map(|n| n.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .map_err(|_| refused(text))?;
    if values.len() != count || values.iter().any(|v| !v.is_finite()) {
        return Err(refused(text));
    }
    Ok(values)
}

/// `near:` given what is not a point.
fn not_a_point(text: &str) -> ParseError {
    ParseError::new(words!(
        query_expects_point =
            "{ $key } expects a latitude and a longitude, such as 45.1,6.2, got `{ $value }`",
        key = "near:",
        value = text,
        note = "An error in a search's text. key: a key of the search language; 45.1,6.2 is a point as the search language writes it: keep it; value: what was typed."
    ))
}

/// `inside:` given what is not an area.
fn not_an_area(text: &str) -> ParseError {
    ParseError::new(words!(
        query_expects_edges = "{ $key } expects south, west, north and east edges, such as 9.9,19.9,10.2,20.3, got `{ $value }`",
        key = "inside:",
        value = text,
        note = "An error in a search's text. key: a key of the search language; 9.9,19.9,10.2,20.3 is an area as the search language writes it: keep it; value: what was typed."
    ))
}

/// `near:10.12,20.12~5km`: a point, and how far from it (1 km unsaid).
fn parse_near(v: &str) -> Result<Term, ParseError> {
    let (point, distance) = v.split_once('~').map_or((v, None), |(p, d)| (p, Some(d)));
    let values = numbers(point, 2, not_a_point)?;
    let at = skwir_core::geo::LatLon::new(values[0], values[1])
        .filter(|_| (-90. ..=90.).contains(&values[0]))
        .ok_or_else(|| {
            ParseError::new(words!(
                query_not_a_place = "{ $key } `{ $value }` is not a place",
                key = "near:",
                value = point,
                note = "An error in a search's text. key: a key of the search language, as written; value: the point typed, not one on the Earth."
            ))
        })?;
    let (radius, written) = match distance {
        Some(d) => parse_distance(d)?,
        None => (1000., "1km".into()),
    };
    Ok(Term::Near {
        at,
        radius,
        text: format!("near:{},{}~{written}", degrees(at.lat), degrees(at.lon)),
    })
}

/// `inside:9.9,19.9,10.2,20.3`: south, west, north, east.
fn parse_inside(v: &str) -> Result<Term, ParseError> {
    let values = numbers(v, 4, not_an_area)?;
    let (south, west, north, east) = (values[0], values[1], values[2], values[3]);
    let latitude = |x: f64| (-90. ..=90.).contains(&x);
    let longitude = |x: f64| (-180. ..=180.).contains(&x);
    if !(latitude(south) && latitude(north) && south <= north && longitude(west) && longitude(east))
    {
        return Err(not_an_area(v));
    }
    Ok(Term::Inside {
        south,
        west,
        north,
        east,
        text: format!(
            "inside:{},{},{},{}",
            degrees(south),
            degrees(west),
            degrees(north),
            degrees(east)
        ),
    })
}

/// The words `kind:` takes, for an error message: words of the search
/// language, as written, a list.
fn kind_words() -> words::List {
    words::List::or(skwir_platform::mime::Kind::ALL.iter().map(|k| k.name()))
}

fn parse_content(v: &str, quoted: bool, cs: bool) -> Result<ContentPat, ParseError> {
    let regex = (!quoted)
        .then(|| v.strip_prefix('/'))
        .flatten()
        .and_then(|rest| {
            let body: Vec<char> = rest.chars().collect();
            let end = regex_end(&body, 0)?;
            Some((
                body[..end].iter().collect::<String>(),
                body[end + 1..].iter().collect::<String>(),
            ))
        });
    let Some((pattern, flags)) = regex else {
        return ContentPat::text(v, cs);
    };
    if pattern.is_empty() {
        return Err(ParseError::new(words!(
            query_empty_regex = "{ $key } empty regex",
            key = "content:",
            note = "An error in a search's text: content:// holds no pattern. key: a key of the search language, as written."
        )));
    }
    let mut case_sensitive = cs;
    for flag in flags.chars() {
        let Some((_, sensitive)) = REGEX_FLAGS.iter().find(|(f, _)| *f == flag) else {
            return Err(ParseError::new(words!(
                query_unknown_flag = "{ $key } unknown regex flag `{ $flag }` ({ $i }: capitals or not, { $c }: capitals told apart; quote text that starts with /)",
                key = "content:",
                flag = flag.to_string(),
                i = REGEX_FLAGS[0].0.to_string(),
                c = REGEX_FLAGS[1].0.to_string(),
                note = "An error in a search's text: what follows content:/…/ is no flag. key: a key of the search language; flag: what was typed; i and c: the flags, as written."
            )));
        };
        case_sensitive = *sensitive;
    }
    ContentPat::regex(&pattern, case_sensitive)
}

/// What may follow a `content:/…/` regex: each flag, and whether capitals
/// are then told apart; without one, `case:` decides. What
/// [`parse_content`] reads, and what the reference says (ADR-137): `i`
/// capitals or not, `c` capitals told apart, in that order.
pub const REGEX_FLAGS: [(char, bool); 2] = [('i', false), ('c', true)];

fn split_cmp(rest: &str) -> Result<(&str, &str), ParseError> {
    for op in [">=", "<=", ">", "<", "=", ":"] {
        if let Some(v) = rest.strip_prefix(op) {
            return Ok((op, v));
        }
    }
    Err(ParseError::new(words!(
        query_expected_comparison = "expected a comparison after `{ $text }`",
        text = rest,
        note = "An error in a search's text: a comparison (>, <, =) was expected after what was typed."
    )))
}

/// What a size may end with, capitals or not, and what it counts
/// (ADR-139, 9): `k`, `M`, `G` and `T` alone 1024 times the one before, as
/// saved searches hold them; `kB` to `TB` a thousand, and `KiB` to `TiB`
/// 1024, whatever the setting shows; `B`, bytes, said or not. What
/// [`parse_bytes`] reads, and what the reference says (ADR-137).
pub const SIZE_UNITS: [(&str, u64); 13] = [
    ("k", 1 << 10),
    ("M", 1 << 20),
    ("G", 1 << 30),
    ("T", 1 << 40),
    ("kB", 1_000),
    ("MB", 1_000_000),
    ("GB", 1_000_000_000),
    ("TB", 1_000_000_000_000),
    ("KiB", 1 << 10),
    ("MiB", 1 << 20),
    ("GiB", 1 << 30),
    ("TiB", 1 << 40),
    ("B", 1),
];

/// `10M`, `1k`, `512`, `1.5G`, `10MB`, `1.5GiB`.
pub fn parse_bytes(s: &str) -> Result<u64, ParseError> {
    let s = s.trim();
    // The longest unit it ends with: `MB` before `B`.
    let unit = SIZE_UNITS
        .iter()
        .filter(|(unit, _)| {
            s.len() > unit.len()
                && s.is_char_boundary(s.len() - unit.len())
                && s[s.len() - unit.len()..].eq_ignore_ascii_case(unit)
        })
        .max_by_key(|(unit, _)| unit.len());
    let (num, mult) = match unit {
        Some((unit, mult)) => (&s[..s.len() - unit.len()], *mult),
        None => (s, 1),
    };
    let bad = || {
        ParseError::new(words!(
            query_bad_size = "bad size `{ $value }`",
            value = s,
            note = "An error in a search's text: what was typed is no size (10M, 1.5GB)."
        ))
    };
    let n: f64 = num.parse().map_err(|_| bad())?;
    // `inf` and `nan` parse as floats; they are not sizes.
    if !n.is_finite() || n < 0.0 {
        return Err(bad());
    }
    // Saturating: a size beyond u64 is "as large as it gets".
    Ok((n * mult as f64) as u64)
}

/// `rest` is what follows `size`: an operator and a value.
fn parse_size(rest: &str) -> Result<Term, ParseError> {
    let (op, v) = split_cmp(rest)?;
    let (min, max) = match op {
        ">" => (Some(parse_bytes(v)?.saturating_add(1)), None),
        ">=" => (Some(parse_bytes(v)?), None),
        "<" => {
            let n = parse_bytes(v)?;
            if n == 0 {
                return Err(matches_nothing("size<0"));
            }
            (None, Some(n - 1))
        }
        "<=" => (None, Some(parse_bytes(v)?)),
        _ => {
            if let Some((a, b)) = v.split_once("..") {
                (Some(parse_bytes(a)?), Some(parse_bytes(b)?))
            } else {
                let n = parse_bytes(v)?;
                (Some(n), Some(n))
            }
        }
    };
    Ok(Term::Size {
        min,
        max,
        text: format!("size{rest}"),
    })
}

/// A term that can match no file (`size<0`).
fn matches_nothing(term: &str) -> ParseError {
    ParseError::new(words!(
        query_matches_nothing = "{ $term } matches nothing",
        term = term,
        note = "An error in a search's text. term: the term typed, as written (size<0)."
    ))
}

/// A number of stars (`4`, `3.5`) in half stars.
fn half_stars(v: &str) -> Result<u64, ParseError> {
    let stars: f64 = v
        .trim()
        .parse()
        .ok()
        .filter(|s: &f64| (0.0..=5.0).contains(s) && (s * 2.).fract() == 0.)
        .ok_or_else(|| {
            ParseError::new(words!(
                query_expects_stars = "{ $key } expects stars from 0 to 5 (halves allowed), got `{ $value }`",
                key = "rating",
                value = v,
                note = "An error in a search's text. key: a key of the search language, as written; value: what was typed."
            ))
        })?;
    Ok((stars * 2.) as u64)
}

/// `rest` is what follows `rating`: an operator and a number of stars.
fn parse_rating(rest: &str) -> Result<Term, ParseError> {
    const MAX: u64 = 10;
    let (op, v) = split_cmp(rest)?;
    let (min, max) = match op {
        ">" => (half_stars(v)? + 1, MAX),
        ">=" => (half_stars(v)?, MAX),
        "<" => match half_stars(v)? {
            0 => return Err(matches_nothing("rating<0")),
            n => (0, n - 1),
        },
        "<=" => (0, half_stars(v)?),
        _ => {
            if let Some((a, b)) = v.split_once("..") {
                (half_stars(a)?, half_stars(b)?)
            } else {
                let n = half_stars(v)?;
                (n, n)
            }
        }
    };
    Ok(Term::Rating {
        min,
        max,
        text: format!("rating{rest}"),
    })
}

/// A calendar period `[start, end)` in civil days.
type Days = (i64, i64);

/// A date literal (`2026`, `2026-05`, `2026-05-01`) as the period it
/// names, in civil days.
fn parse_date(s: &str, cal: &Calendar) -> Option<Days> {
    let mut parts = s.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    if !(1970..=9999).contains(&y) {
        return None;
    }
    let number = |part: &str| part.parse::<u32>().ok();
    let (period, day) = match (parts.next(), parts.next(), parts.next()) {
        (None, _, _) => (Period::Year, civil_day(y, 1, 1)?),
        (Some(m), None, _) => (Period::Month, civil_day(y, number(m)?, 1)?),
        (Some(m), Some(d), None) => (Period::Day, civil_day(y, number(m)?, number(d)?)?),
        _ => return None,
    };
    Some(period.around(day, cal))
}

/// A period named from `today` (`today`, `this-week`, `last-month`), and
/// the day it next means another period: when the one holding today ends.
/// The periods named from now: each name, its period, and whether it is
/// the one before (`last-week`) rather than the one holding today. What
/// [`named_period`] reads, and what the reference says (ADR-137).
pub const NAMED_PERIODS: [(&str, Period, bool); 8] = [
    ("today", Period::Day, false),
    ("yesterday", Period::Day, true),
    ("this-week", Period::Week, false),
    ("last-week", Period::Week, true),
    ("this-month", Period::Month, false),
    ("last-month", Period::Month, true),
    ("this-year", Period::Year, false),
    ("last-year", Period::Year, true),
];

fn named_period(s: &str, today: i64, cal: &Calendar) -> Option<(Days, i64)> {
    let (_, period, last) = *NAMED_PERIODS
        .iter()
        .find(|(name, ..)| name.eq_ignore_ascii_case(s))?;
    let days = if last {
        period.before(today, cal)
    } else {
        period.around(today, cal)
    };
    Some((days, period.next(today, cal)))
}

enum TimeLit {
    /// An instant in the past, `now - duration`.
    Ago(SystemTime),
    /// A calendar period `[start, end)` in civil days, and the day it
    /// means another (named periods only).
    Period(Days, Option<i64>),
}

/// The units a duration back from now is written in (`7d`, `2h30m`), as
/// the calendar reads them (`Calendar::ago`): minutes, hours, days, weeks,
/// months and years, in that order, as the reference says (ADR-137), each
/// read back by a test.
pub const DURATION_UNITS: [&str; 6] = ["m", "h", "d", "w", "mo", "y"];

fn parse_time_lit(s: &str, now: SystemTime, cal: &Calendar) -> Result<TimeLit, ParseError> {
    if let Some(days) = parse_date(s, cal) {
        return Ok(TimeLit::Period(days, None));
    }
    if let Some((days, changes)) = named_period(s, cal.day_of(now), cal) {
        return Ok(TimeLit::Period(days, Some(changes)));
    }
    // On the calendar (`7d` across a clock change is seven days), as jiff
    // reads a span: the reference's units, and their names written out
    // (`1month`, `2hours`, `15days 2min`).
    if let Some(t) = cal.ago(now, s) {
        return Ok(TimeLit::Ago(t));
    }
    Err(ParseError::new(words!(
        query_bad_time = "bad date or duration `{ $value }` (try 2026-05-01, this-week or 7d)",
        value = s,
        note = "An error in a search's text. value: what was typed; 2026-05-01, this-week and 7d are written as the search language writes them: keep them."
    )))
}

/// An end of a time term's span: the start of a civil day, or an instant
/// (a duration back from now).
#[derive(Clone, Copy)]
enum Bound {
    Day(i64),
    At(SystemTime),
}

/// What a time term's comparison names, whatever time it compares:
/// `[after, before)`, and the day it means another (named periods only).
struct Span {
    after: Option<Bound>,
    before: Option<Bound>,
    changes: Option<i64>,
}

/// `rest` is what follows a time's key: an operator and a value.
fn parse_span(rest: &str, now: SystemTime, cal: &Calendar) -> Result<Span, ParseError> {
    use Bound::{At, Day};
    let (op, v) = split_cmp(rest)?;
    let span = |after, before, changes| Span {
        after,
        before,
        changes,
    };
    let changes = |lit: &TimeLit| match lit {
        TimeLit::Period(_, changes) => *changes,
        TimeLit::Ago(_) => None,
    };
    if let Some((a, b)) = v.split_once("..") {
        let (a, b) = (parse_time_lit(a, now, cal)?, parse_time_lit(b, now, cal)?);
        let first = [changes(&a), changes(&b)].into_iter().flatten().min();
        let start = match a {
            TimeLit::Ago(t) => At(t),
            TimeLit::Period((s, _), _) => Day(s),
        };
        let end = match b {
            TimeLit::Ago(t) => At(t),
            TimeLit::Period((_, e), _) => Day(e),
        };
        return Ok(span(Some(start), Some(end), first));
    }
    let lit = parse_time_lit(v, now, cal)?;
    let changes = changes(&lit);
    Ok(match (op, lit) {
        // "within the last 7d" / "before the date"
        ("<", TimeLit::Period((s, _), _)) => span(None, Some(Day(s)), changes),
        ("<=", TimeLit::Period((_, e), _)) => span(None, Some(Day(e)), changes),
        // "older than 7d" / "after the date"
        (">" | ">=", TimeLit::Ago(t)) => span(None, Some(At(t)), None),
        (">", TimeLit::Period((_, e), _)) => span(Some(Day(e)), None, changes),
        (">=", TimeLit::Period((s, _), _)) => span(Some(Day(s)), None, changes),
        (_, TimeLit::Period((s, e), _)) => span(Some(Day(s)), Some(Day(e)), changes),
        // "within the last 7d" (also the bare `modified:7d` form)
        (_, TimeLit::Ago(t)) => span(Some(At(t)), None, None),
    })
}

/// `rest` is what follows the field's name: an operator and a value. A
/// day starts at its first instant in the user's zone.
fn parse_time(
    field: TimeField,
    rest: &str,
    now: SystemTime,
    cal: &Calendar,
) -> Result<Term, ParseError> {
    let span = parse_span(rest, now, cal)?;
    let instant = |bound| match bound {
        Bound::Day(day) => cal.day_start(day),
        Bound::At(t) => t,
    };
    Ok(Term::Time {
        field,
        after: span.after.map(instant),
        before: span.before.map(instant),
        changes: span.changes.map(|day| cal.day_start(day)),
        text: format!("{}{rest}", field.name()),
    })
}

/// `rest` is what follows `taken`: an operator and a value, as clocks. A
/// day starts at its midnight on the clock, whatever the zone; a duration
/// goes back from the clock the user's calendar shows now.
fn parse_taken(rest: &str, now: SystemTime, cal: &Calendar) -> Result<Term, ParseError> {
    let span = parse_span(rest, now, cal)?;
    let clock = |bound| match bound {
        Bound::Day(day) => day_clock(day),
        Bound::At(t) => clock_at(t, cal),
    };
    Ok(Term::Taken {
        after: span.after.map(clock),
        before: span.before.map(clock),
        // What it lists is listed again at the user's midnight.
        changes: span.changes.map(|day| cal.day_start(day)),
        text: format!("taken{rest}"),
    })
}

/// A civil date and time as the camera's clock is kept (`keys::TAKEN`):
/// year, month, day, hour, minute and second as digits
/// (`20260701083000`), which order as the clocks do.
fn clock(parts: [i64; 6]) -> u64 {
    u64::try_from(parts.iter().fold(0, |n, p| n * 100 + p)).unwrap_or(0)
}

/// The clock at the midnight that starts civil day `day`.
fn day_clock(day: i64) -> u64 {
    let (y, m, d) = civil_from_days(day);
    clock([y, m.into(), d.into(), 0, 0, 0])
}

/// The clock the user's calendar showed at `t`, in their zone. Before
/// what a calendar holds, before every clock.
fn clock_at(t: SystemTime, cal: &Calendar) -> u64 {
    let (day, seconds) = cal.clock_of(t);
    let (y, m, d) = civil_from_days(day);
    let seconds = i64::from(seconds);
    clock([
        y,
        m.into(),
        d.into(),
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
    ])
}

// ---------------------------------------------------------------- printing

impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Term::Name(p) => write!(f, "name:{}", quote(&p.text)),
            Term::Ext(e) => write!(f, "ext:{}", quote(&e.join(","))),
            Term::Type(KindSel::File) => f.write_str("type:file"),
            Term::Type(KindSel::Dir) => f.write_str("type:dir"),
            Term::Type(KindSel::Symlink) => f.write_str("type:symlink"),
            Term::Mime(_, s) => write!(f, "mime:{}", quote(s)),
            Term::Kind(kinds) => {
                let words: Vec<&str> = kinds.iter().map(|k| k.name()).collect();
                write!(f, "kind:{}", words.join(","))
            }
            Term::Size { text, .. }
            | Term::Rating { text, .. }
            | Term::Time { text, .. }
            | Term::Taken { text, .. }
            | Term::Near { text, .. }
            | Term::Inside { text, .. } => f.write_str(text),
            Term::Tag(t) if t == "*" => f.write_str("tag:\"*\""),
            Term::Tag(t) => write!(f, "tag:{}", quote(t)),
            Term::AnyTag => f.write_str("tag:*"),
            Term::Page(asked) => match &**asked {
                Expr::Term(t) => write!(f, "{PAGE}{t}"),
                group => write!(f, "{PAGE}({group})"),
            },
            Term::Comment(t) => write!(f, "comment:{}", quote(t)),
            Term::Content(p) if p.regex => {
                // Escape a `/` the source left bare, so the regex ends where it should.
                f.write_str("content:/")?;
                let mut chars = p.text.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => {
                            f.write_str("\\")?;
                            if let Some(n) = chars.next() {
                                write!(f, "{n}")?;
                            }
                        }
                        '/' => f.write_str("\\/")?,
                        c => write!(f, "{c}")?,
                    }
                }
                write!(f, "/{}", if p.case_sensitive { "c" } else { "i" })
            }
            // Unquoted, a needle starting with `/` would read as a regex.
            Term::Content(p) if p.text.starts_with('/') => {
                write!(f, "content:{}", quoted(p.text.as_bytes()))
            }
            Term::Content(p) => write!(f, "content:{}", quote(&p.text)),
            Term::About(text) => write!(f, "about:{}", quote(text)),
            Term::Like(path) => write!(f, "like:{}", quote(path)),
        }
    }
}

/// Whether `s` reads back as itself, unquoted, as a word or after a key.
fn is_plain(s: &str) -> bool {
    let Some(first) = s.chars().next() else {
        return false;
    };
    let comparison = |prefix: &str| {
        s.strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(['<', '>', '=']))
    };
    !s.contains(is_break)
        && !matches!(first, '"' | '\'' | '-' | '~' | '#')
        && s != "OR"
        && s != "NOT"
        && !s.starts_with(PAGE)
        && !KEYS
            .iter()
            .any(|k| s.strip_prefix(k).is_some_and(|rest| rest.starts_with(':')))
        && !comparison("size")
        && !comparison("rating")
        && !TimeField::ALL.iter().any(|f| comparison(f.name()))
        && !comparison("taken")
}

/// `bytes` in double quotes: `\` and `"` escaped, bytes that are not UTF-8
/// written `\xNN`.
fn quoted(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() + 2);
    out.push('"');
    for chunk in bytes.utf8_chunks() {
        for c in chunk.valid().chars() {
            if matches!(c, '\\' | '"') {
                out.push('\\');
            }
            out.push(c);
        }
        for b in chunk.invalid() {
            let _ = write!(out, "\\x{b:02x}");
        }
    }
    out.push('"');
    out
}

/// Encode a literal using the tokenizer's quoting and escape rules. All query
/// builders must use this so paths and values survive parsing unchanged:
/// `quote(x)` always parses back to the word `x`, whatever it contains.
pub fn quote(s: &str) -> String {
    if is_plain(s) {
        s.to_owned()
    } else {
        quoted(s.as_bytes())
    }
}

/// [`quote`] for a path or a name that may not be UTF-8 (`in:` roots).
pub fn quote_os(s: &OsStr) -> String {
    match s.to_str() {
        Some(text) => quote(text),
        None => quoted(s.as_encoded_bytes()),
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Term(t) => write!(f, "{t}"),
            Expr::Not(e) => match &**e {
                Expr::Term(t) => write!(f, "NOT {t}"),
                other => write!(f, "NOT ({other})"),
            },
            Expr::And(items) => {
                for (i, e) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" ")?;
                    }
                    match e {
                        Expr::Or(_) => write!(f, "({e})")?,
                        _ => write!(f, "{e}")?,
                    }
                }
                Ok(())
            }
            Expr::Or(alts) => {
                for (i, e) in alts.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" OR ")?;
                    }
                    write!(f, "{e}")?;
                }
                Ok(())
            }
        }
    }
}

impl Expr {
    /// The expression for a label (a saved search's name): as printed, but
    /// a name as it was written, without its key or quotes. Never parsed
    /// back.
    pub fn label(&self) -> String {
        let term = |t: &Term| match t {
            Term::Name(p) => p.text.clone(),
            other => other.to_string(),
        };
        let join = |items: &[Expr], sep: &str| {
            items
                .iter()
                .map(|e| match e {
                    Expr::Or(_) if sep == " " => format!("({})", e.label()),
                    _ => e.label(),
                })
                .collect::<Vec<_>>()
                .join(sep)
        };
        match self {
            Expr::Term(t) => term(t),
            Expr::Not(e) => match &**e {
                Expr::Term(t) => format!("NOT {}", term(t)),
                other => format!("NOT ({})", other.label()),
            },
            Expr::And(items) => join(items, " "),
            Expr::Or(alts) => join(alts, " OR "),
        }
    }
}

impl fmt::Display for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts: Vec<String> = Vec::new();
        if let Some(e) = &self.expr {
            parts.push(e.to_string());
        }
        if let Some(within) = &self.within {
            parts.push(format!("in:{}", quote(&within.to_string())));
        } else if self.root_given {
            parts.push(format!("in:{}", quote_os(self.root.as_os_str())));
        }
        if let Some(d) = self.depth {
            parts.push(format!("depth:{d}"));
        }
        if let Some(hidden) = self.hidden_asked {
            parts.push(format!("hidden:{hidden}"));
        }
        if self.excluded {
            parts.push("excluded:true".into());
        }
        if self.case_sensitive {
            parts.push("case:sensitive".into());
        }
        f.write_str(&parts.join(" "))
    }
}

// ---------------------------------------------------------------- needs

impl Expr {
    /// Whether it asks tags alone: what a page of an archive can be asked
    /// ([`Term::Page`]), which has no more of a file than its tags.
    pub fn only_tags(&self) -> bool {
        match self {
            Expr::Term(t) => matches!(t, Term::Tag(_) | Term::AnyTag),
            Expr::Not(e) => e.only_tags(),
            Expr::And(v) | Expr::Or(v) => v.iter().all(Expr::only_tags),
        }
    }

    /// Whether what has just `tags` holds it, where it asks tags alone
    /// ([`Expr::only_tags`]); any other term holds of nothing.
    pub fn holds_of(&self, tags: &[Arc<str>]) -> bool {
        match self {
            Expr::Term(Term::AnyTag) => !tags.is_empty(),
            Expr::Term(Term::Tag(tag)) => has_tag(tags.iter().map(|t| &**t), tag),
            Expr::Term(_) => false,
            Expr::Not(e) => !e.holds_of(tags),
            Expr::And(v) => v.iter().all(|e| e.holds_of(tags)),
            Expr::Or(v) => v.iter().any(|e| e.holds_of(tags)),
        }
    }

    /// Whether one of its terms is what `pred` asks. What [`Term::Page`]
    /// asks is a page's, not the file's: not looked into.
    pub fn any_term(&self, pred: &dyn Fn(&Term) -> bool) -> bool {
        match self {
            Expr::Term(t) => pred(t),
            Expr::Not(e) => e.any_term(pred),
            Expr::And(v) | Expr::Or(v) => v.iter().any(|e| e.any_term(pred)),
        }
    }
}

impl Term {
    /// Where a search by meaning starts, said by a term that ranks
    /// (`about:`, `like:`); `None` for a term that tests.
    pub fn ranking(&self) -> Option<Ranking<'_>> {
        match self {
            Term::About(text) => Some(Ranking::About(text)),
            Term::Like(path) => Some(Ranking::Like(path)),
            _ => None,
        }
    }
}

impl Query {
    fn any(&self, pred: &dyn Fn(&Term) -> bool) -> bool {
        self.expr.as_ref().is_some_and(|e| e.any_term(pred))
    }

    /// When the query next means other periods (`today`, at midnight):
    /// what it listed is to be listed again then. `None` when none of its
    /// terms moves on the calendar.
    pub fn next_change(&self) -> Option<SystemTime> {
        fn visit(e: &Expr, first: &mut Option<SystemTime>) {
            match e {
                Expr::Term(
                    Term::Time {
                        changes: Some(t), ..
                    }
                    | Term::Taken {
                        changes: Some(t), ..
                    },
                ) => *first = Some(first.map_or(*t, |f| f.min(*t))),
                Expr::Term(_) => {}
                Expr::Not(e) => visit(e, first),
                Expr::And(v) | Expr::Or(v) => v.iter().for_each(|e| visit(e, first)),
            }
        }
        let mut first = None;
        visit(self.expr.as_ref()?, &mut first);
        first
    }

    /// Size or time terms: a stat is needed to evaluate.
    pub fn needs_stat(&self) -> bool {
        self.any(&|t| matches!(t, Term::Size { .. } | Term::Time { .. }))
    }

    /// Tag, comment and rating terms: metadata providers must run.
    pub fn needs_metadata(&self) -> bool {
        self.any(&|t| {
            matches!(
                t,
                Term::Tag(_) | Term::AnyTag | Term::Comment(_) | Term::Rating { .. }
            )
        })
    }

    /// What the page of a hit is asked that its tags were found by
    /// (ADR-186): the query's terms that ask tags alone, all together, as
    /// `page:(…)` would ask them. `None` where a term of its own says where
    /// it matched ([`Query::notes_matches`]), where it asks no tag, or only
    /// tags to leave out.
    pub fn tags_of_a_page(&self) -> Option<Expr> {
        if self.notes_matches() {
            return None;
        }
        let mut asked: Vec<Expr> = match self.expr.as_ref()? {
            Expr::And(items) => items.iter().filter(|e| e.only_tags()).cloned().collect(),
            e if e.only_tags() => vec![e.clone()],
            _ => return None,
        };
        let asked = if asked.len() == 1 {
            asked.pop()?
        } else {
            Expr::And(asked)
        };
        // None at all holds of no tag too (`all` of nothing).
        (!asked.holds_of(&[])).then_some(asked)
    }

    /// Whether its hits may say where they matched (ADR-178), by a term of
    /// its own that is not left out: in a document's text, or on a page of
    /// an archive.
    pub fn notes_matches(&self) -> bool {
        fn asked(e: &Expr) -> bool {
            match e {
                Expr::Term(t) => matches!(t, Term::Content(_) | Term::Page(_)),
                Expr::Not(_) => false,
                Expr::And(v) | Expr::Or(v) => v.iter().any(asked),
            }
        }
        self.expr.as_ref().is_some_and(asked)
    }

    /// Terms that read the file itself: what it contains, the tags of an
    /// archive's pages, where and when it says it was taken, what it is
    /// about (what an index read of it).
    /// What a listing knows of a file cannot decide them.
    pub fn reads_files(&self) -> bool {
        self.any(&|t| {
            matches!(
                t,
                Term::Content(_)
                    | Term::Page(_)
                    | Term::Near { .. }
                    | Term::Inside { .. }
                    | Term::Taken { .. }
                    | Term::About(_)
                    | Term::Like(_)
            )
        })
    }

    /// Where a search by meaning starts (`about:` or `like:`, ADR-094, 5),
    /// as written: once at most, among the terms it ANDs, as the parser
    /// holds it. It then shows what an index of meaning ranks, never
    /// walking.
    pub fn ranking(&self) -> Option<Ranking<'_>> {
        match self.expr.as_ref()? {
            Expr::And(items) => items.iter().find_map(|item| match item {
                Expr::Term(t) => t.ranking(),
                _ => None,
            }),
            Expr::Term(t) => t.ranking(),
            _ => None,
        }
    }

    /// The substrings every match's name contains, when the expression is
    /// exactly that: one substring, or an AND of them. This is what a
    /// locate database answers (it ANDs its patterns); an OR, a NOT, a
    /// glob or any other term needs the walk.
    /// A tag every match has: the query is a `tag:` term, or an AND with
    /// one. What an index of tags can answer first (ADR-026).
    pub fn required_tag(&self) -> Option<&str> {
        fn tag(e: &Expr) -> Option<&str> {
            match e {
                Expr::Term(Term::Tag(t)) => Some(t.as_str()),
                _ => None,
            }
        }
        match self.expr.as_ref()? {
            Expr::And(items) => items.iter().find_map(tag),
            e => tag(e),
        }
    }

    /// The content every match holds: the query's `content:` term when it
    /// is one, or one of an AND of terms.
    pub fn required_content(&self) -> Option<&ContentPat> {
        fn content(e: &Expr) -> Option<&ContentPat> {
            match e {
                Expr::Term(Term::Content(c)) => Some(c),
                _ => None,
            }
        }
        match self.expr.as_ref()? {
            Expr::And(items) => items.iter().find_map(content),
            e => content(e),
        }
    }

    /// A part every match's name holds, for the system's index to hint
    /// (`hints::NAME`): the longest run every match holds of the query's
    /// name terms (`name_match::required_run`) when it is one, or of an
    /// AND of terms, at least two characters; `None` where it has none.
    /// What the index names is matched as any other file is.
    pub fn hinted_name(&self) -> Option<String> {
        fn name(e: &Expr) -> Option<&str> {
            match e {
                Expr::Term(Term::Name(p)) => Some(skwir_core::name_match::required_run(
                    &p.text,
                    p.matcher().is_glob(),
                )),
                _ => None,
            }
        }
        let longest = match self.expr.as_ref()? {
            Expr::And(items) => items
                .iter()
                .filter_map(name)
                .max_by_key(|n| n.chars().count()),
            e => name(e),
        }?;
        (longest.chars().count() >= 2).then(|| longest.to_owned())
    }

    /// Every tag each match has: the query's `tag:` terms when it is one,
    /// or an AND of terms. A tag within one of them matches too, so a
    /// match has these, or a tag within them.
    pub fn required_tags(&self) -> Vec<&str> {
        fn tag(e: &Expr) -> Option<&str> {
            match e {
                Expr::Term(Term::Tag(t)) => Some(t.as_str()),
                _ => None,
            }
        }
        match self.expr.as_ref() {
            Some(Expr::And(items)) => items.iter().filter_map(tag).collect(),
            Some(e) => tag(e).into_iter().collect(),
            None => Vec::new(),
        }
    }

    /// What of the query a names index can answer (ADR-150, 2), below
    /// `root` (its real path): the name terms and kinds of its AND, a name
    /// as written and matched as [`NamePat`] matches it, and its sizes and
    /// modification times (D2), each kind of term one range, what they all
    /// allow. A kind asked is the entry's own or what a link to it is
    /// (`type:dir` finds a link to a folder), so links are asked for too.
    /// `None` where it asks none of these: an index would name every file,
    /// which the walk does better. `whole` where those are all it asks.
    pub fn named(&self, root: PathBuf) -> Option<skwir_core::names::Query> {
        let items: Vec<&Expr> = match self.expr.as_ref()? {
            Expr::And(items) => items.iter().collect(),
            e => vec![e],
        };
        let mut names = Vec::new();
        let mut kinds: Option<Vec<EntryKind>> = None;
        let mut size: Option<(u64, u64)> = None;
        let mut modified: Option<skwir_core::names::Times> = None;
        let mut whole = true;
        for e in items {
            match e {
                Expr::Term(Term::Size { min, max, .. }) => {
                    let (lo, hi) = size.unwrap_or((0, u64::MAX));
                    size = Some((lo.max(min.unwrap_or(0)), hi.min(max.unwrap_or(u64::MAX))));
                }
                Expr::Term(Term::Time {
                    field: TimeField::Modified,
                    after,
                    before,
                    ..
                }) => {
                    // `[after, before)`: the last instant before `before`.
                    let to = before.and_then(last_before);
                    let was = modified.unwrap_or(skwir_core::names::Times {
                        from: None,
                        to: None,
                    });
                    modified = Some(skwir_core::names::Times {
                        from: was.from.max(*after),
                        to: match (was.to, to) {
                            (Some(a), Some(b)) => Some(a.min(b)),
                            (a, b) => a.or(b),
                        },
                    });
                }
                Expr::Term(Term::Name(p)) if !p.text.is_empty() => {
                    names.push(skwir_core::names::NameTerm {
                        text: p.text.clone(),
                        case_sensitive: p.case_sensitive,
                    });
                }
                Expr::Term(Term::Type(sel)) => {
                    let these = match sel {
                        // A package is a file as shown (ADR-158), a folder
                        // to an index: the term keeps it of the folders.
                        KindSel::File if skwir_core::package::known() => {
                            vec![EntryKind::File, EntryKind::Symlink, EntryKind::Directory]
                        }
                        KindSel::File => vec![EntryKind::File, EntryKind::Symlink],
                        KindSel::Dir => vec![EntryKind::Directory, EntryKind::Symlink],
                        KindSel::Symlink => vec![EntryKind::Symlink],
                    };
                    kinds = Some(match kinds {
                        None => these,
                        Some(before) => before.into_iter().filter(|k| these.contains(k)).collect(),
                    });
                    // What a folder is, the term says of each, where a
                    // package is one to the index and a file to the term.
                    if skwir_core::package::known() {
                        whole = false;
                    }
                }
                _ => whole = false,
            }
        }
        (!names.is_empty() || kinds.is_some() || size.is_some() || modified.is_some()).then_some(
            skwir_core::names::Query {
                root,
                names,
                kinds,
                size,
                modified,
                whole,
            },
        )
    }
}

// ---------------------------------------------------------------- matching

/// What the late terms read with: the fields a file gives when asked
/// (`near:`, `inside:`, `taken`), on the search's worker, and the search's
/// token.
#[derive(Clone, Copy)]
pub struct Late<'a> {
    pub fields: &'a skwir_core::fields::Fields,
    pub cancel: &'a skwir_core::CancelToken,
    /// Where the files it could not read for `content:` are noted
    /// ([`Grep::Unread`]): a search that rests on the index of contents
    /// says how many.
    pub unread: Option<&'a Unread>,
    /// Where a `content:` term matched in a document's text, or a `page:`
    /// term in an archive, is noted (ADR-178), for the hit to carry: the
    /// first term that matched, of those the hit holds by (`Expr::eval`).
    pub matched: Option<&'a Noted>,
}

/// Where a term matched in the file being evaluated ([`Late::matched`]).
pub type Noted = std::cell::RefCell<Option<skwir_core::fields::Matched>>;

impl<'a> Late<'a> {
    /// The same, noting where a term matched in `matched`.
    pub fn noting(self, matched: &'a Noted) -> Self {
        Late {
            matched: Some(matched),
            ..self
        }
    }
}

/// The files a search could not read for `content:` ([`Grep::Unread`]),
/// each once whatever its terms.
#[derive(Default)]
pub struct Unread(parking_lot::Mutex<std::collections::HashSet<PathBuf>>);

impl Unread {
    pub fn note(&self, path: &Path) {
        self.0.lock().insert(path.to_path_buf());
    }

    pub fn count(&self) -> u64 {
        self.0.lock().len() as u64
    }
}

/// What the matcher looks at. `metadata` is `None` before stat.
pub struct Candidate<'a> {
    /// The entry's own name, which name terms (`name:`, `ext:`) match.
    pub name: &'a OsStr,
    /// The entry's own kind: a link is `Symlink`.
    pub kind: EntryKind,
    pub path: &'a Path,
    pub metadata: Option<&'a Metadata>,
    /// What it opens, which type terms (`type:`, `kind:`, `mime:`) and the
    /// terms that read the file match: its kind and the name that says
    /// its type. A link's is where it leads (`Entry::target`), and it
    /// stays `Symlink` for a link that leads nowhere. `None` for a link
    /// not yet stat-ed: those terms wait for the stat.
    opens: Option<(EntryKind, &'a OsStr)>,
    /// Whether what it opens is a package (ADR-158): a folder the type
    /// terms take for the file it is shown as, typed as the system types
    /// it.
    package: bool,
    /// Without it, a place or `taken` term is never decided.
    late: Option<Late<'a>>,
    /// Types asked once per suffix, for many names at each key ([`Types`]).
    types: Option<&'a Types>,
    /// The name as text, and lowercased, computed once for all the terms,
    /// and only once one asks.
    named: Name<'a>,
    /// What the system shows the folder as, where it names it (ADR-139,
    /// 16): a name term matches either.
    shown: Option<Name<'a>>,
}

impl<'a> Candidate<'a> {
    pub fn new(
        name: &'a OsStr,
        kind: EntryKind,
        path: &'a Path,
        metadata: Option<&'a Metadata>,
    ) -> Self {
        Candidate {
            name,
            kind,
            path,
            metadata,
            opens: (kind != EntryKind::Symlink).then_some((kind, name)),
            package: kind == EntryKind::Directory && skwir_core::package::named(name),
            late: None,
            types: None,
            named: Name::new(name),
            shown: (kind == EntryKind::Directory)
                .then(|| skwir_core::folder_names::at(path))
                .flatten()
                .map(|shown| Name::new(OsStr::new(shown))),
        }
    }

    /// A stat-ed entry: a link is matched as what it leads to.
    pub fn of_entry(entry: &'a skwir_core::Entry, path: &'a Path) -> Self {
        Candidate {
            opens: Some((entry.opens(), entry.type_name())),
            package: entry.is_package(),
            // A tag's place by its label too (ADR-175).
            shown: (entry.drawn_name() != entry.name).then(|| Name::new(entry.drawn_name())),
            ..Candidate::new(&entry.name, entry.kind, path, Some(&entry.metadata))
        }
    }

    /// The same candidate, its type asked of `types`.
    #[must_use]
    pub fn with_types(mut self, types: &'a Types) -> Self {
        self.types = Some(types);
        self
    }

    /// The type the name that says it gives, asked of the candidate's
    /// [`Types`] when it has them.
    fn type_of(&self, name: &OsStr) -> Option<skwir_platform::mime::Mime> {
        match self.types {
            Some(types) => types.of(name),
            None => skwir_platform::mime::by_name(name),
        }
    }

    /// The same candidate, able to read fields for the late terms.
    #[must_use]
    pub fn with_late(mut self, late: Late<'a>) -> Self {
        self.late = Some(late);
        self
    }

    /// Where the file says it was made, read now.
    fn position(&self) -> Option<skwir_core::geo::LatLon> {
        let late = self.late?;
        late.fields
            .get(keys::POSITION, self.path, late.cancel)
            .as_ref()
            .and_then(skwir_core::geo::LatLon::from_value)
    }

    /// Whether what the file reads as text matches `p` (ADR-090): a
    /// document's text as the plugin that previews it reads it
    /// (`keys::TEXT`, read on the search's worker), any other file's bytes
    /// as they are, and so a file the reader of its name declines (a
    /// protein's `.pdb`, `fields::NotMine`). A document whose reader fails
    /// to read it matches nothing, as a file that cannot be opened does.
    fn content_matches(&self, p: &ContentPat) -> bool {
        if let Some(late) = self.late
            && let Some((_, name)) = self.opens
            && late.fields.read_by_reader(keys::TEXT, name)
        {
            match late.fields.get_read(keys::TEXT, self.path, late.cancel) {
                skwir_core::fields::Read::Answered(text) => {
                    let Some(text) = text.as_ref().and_then(Value::as_str) else {
                        return false;
                    };
                    if !text_matches(text, p) {
                        return false;
                    }
                    // Where, in its parts, for the hit to say (ADR-178).
                    if let Some(noted) = late.matched
                        && noted.borrow().is_none()
                        && let Some(kind) = late.fields.parts(keys::TEXT, name)
                    {
                        *noted.borrow_mut() =
                            skwir_core::fields::Matched::in_text(text, kind, |part| {
                                text_matches(part, p)
                            });
                    }
                    return true;
                }
                skwir_core::fields::Read::Declined => {}
                // Its reader could not read it (encrypted, damaged,
                // denied): not read, as a file the grep cannot read.
                skwir_core::fields::Read::Unanswered => {
                    if let Some(unread) = late.unread {
                        unread.note(self.path);
                    }
                    return false;
                }
            }
        }
        let never = skwir_core::CancelToken::new();
        let cancel = self.late.map_or(&never, |late| late.cancel);
        match content_read(self.path, p, cancel) {
            Grep::Matched => true,
            Grep::NotMatched => false,
            Grep::Unread => {
                if let Some(unread) = self.late.and_then(|late| late.unread) {
                    unread.note(self.path);
                }
                false
            }
        }
    }

    /// Whether the archive has a page whose tags hold `asked` (ADR-186),
    /// its pages' tags read now: noted, for the hit to say which.
    fn page_holds(&self, asked: &Expr) -> bool {
        let (Some(late), Some((_, name))) = (self.late, self.opens) else {
            return false;
        };
        // No reader of pages' tags takes it: nothing of it is read.
        let Some(kind) = late.fields.parts(keys::PART_TAGS, name) else {
            return false;
        };
        let pages = match late
            .fields
            .get_read(keys::PART_TAGS, self.path, late.cancel)
        {
            skwir_core::fields::Read::Answered(pages) => pages,
            skwir_core::fields::Read::Declined => None,
            // Encrypted, damaged, denied: not read.
            skwir_core::fields::Read::Unanswered => {
                if let Some(unread) = late.unread {
                    unread.note(self.path);
                }
                None
            }
        };
        let Some(found) = pages.as_ref().and_then(|pages| page_of(pages, kind, asked)) else {
            return false;
        };
        if let Some(noted) = late.matched {
            noted.borrow_mut().get_or_insert(found);
        }
        true
    }

    /// When the file says it was taken, read now: its camera's clock.
    fn taken(&self) -> Option<u64> {
        let late = self.late?;
        late.fields
            .get(keys::TAKEN, self.path, late.cancel)
            .as_ref()
            .and_then(Value::as_u64)
    }

    /// The verdict of a term that reads a file, for what is not one (or
    /// not known yet to lead to one): `None` for a file, read through a
    /// link.
    fn unless_file(&self) -> Option<Verdict> {
        match self.opens {
            Some((EntryKind::File, _)) => None,
            Some(_) => Some(Verdict::No),
            None => Some(Verdict::Unknown),
        }
    }

    fn lowered(&self) -> &str {
        self.named.lowered()
    }
}

/// Three-valued: some terms cannot be decided before stat/content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Yes,
    No,
    Unknown,
}

impl Verdict {
    fn not(self) -> Self {
        match self {
            Verdict::Yes => Verdict::No,
            Verdict::No => Verdict::Yes,
            Verdict::Unknown => Verdict::Unknown,
        }
    }
}

/// The lowercase extension of a lowercased name.
fn ext_of(lowered: &str) -> Option<&str> {
    let (stem, ext) = lowered.rsplit_once('.')?;
    (!stem.is_empty()).then_some(ext)
}

impl Term {
    /// Decide the term for `c`. `content` says whether reading files is allowed now.
    pub fn eval(&self, c: &Candidate<'_>, content: bool) -> Verdict {
        match self {
            Term::Name(p) => yes_no(p.matches(c)),
            Term::Ext(exts) => {
                yes_no(ext_of(c.lowered()).is_some_and(|e| exts.iter().any(|x| x == e)))
            }
            // A link is one whatever it leads to; a link to a folder is a
            // folder too, as it is shown and opened; a package a file
            // (ADR-158).
            Term::Type(sel) => match (sel, c.opens) {
                (KindSel::Symlink, _) => yes_no(c.kind == EntryKind::Symlink),
                (_, None) => Verdict::Unknown,
                (KindSel::File, Some((kind, _))) => yes_no(kind == EntryKind::File || c.package),
                (KindSel::Dir, Some((kind, _))) => {
                    yes_no(kind == EntryKind::Directory && !c.package)
                }
            },
            Term::Mime(g, _) => match c.opens {
                None => Verdict::Unknown,
                Some((EntryKind::Symlink, _)) => yes_no(g.is_match("inode/symlink")),
                // As the system types it, never as a folder.
                Some((_, name)) if c.package => yes_no(
                    skwir_platform::mime::package_type(name)
                        .is_some_and(|m| g.is_match(m.as_str())),
                ),
                // A folder, a pipe, a device: what it is, whatever its name.
                Some((kind, name)) => yes_no(match kind.inode_type() {
                    Some(inode) => g.is_match(inode),
                    None => c.type_of(name).is_some_and(|m| g.is_match(m.as_str())),
                }),
            },
            Term::Kind(kinds) => {
                use skwir_platform::mime::{Kind, is_kind};
                match c.opens {
                    None => Verdict::Unknown,
                    // An application a program, a document package a
                    // document: the system's kinds, never a folder's.
                    Some((_, name)) if c.package => yes_no(
                        skwir_platform::mime::package_type(name)
                            .is_some_and(|m| kinds.iter().any(|k| is_kind(&m, *k))),
                    ),
                    Some((EntryKind::Directory, _)) => yes_no(kinds.contains(&Kind::Folder)),
                    // A link that leads nowhere, a pipe or a device is of
                    // no kind, whatever its name.
                    Some((kind, _)) if kind == EntryKind::Symlink || kind.is_special() => {
                        Verdict::No
                    }
                    Some((_, name)) => yes_no(
                        c.type_of(name)
                            .is_some_and(|m| kinds.iter().any(|k| is_kind(&m, *k))),
                    ),
                }
            }
            Term::Size { min, max, .. } => {
                // A folder has no size (`SortKey::Size::applies_to`): what
                // it opens weighs what it holds, which no stat says and a
                // names index sums apart (`names::Totals`). Its own bytes
                // (a block of names) are never matched, by a walk or by
                // what an index names alike.
                if matches!(c.opens, Some((EntryKind::Directory, _))) {
                    return Verdict::No;
                }
                let Some(m) = c.metadata else {
                    return Verdict::Unknown;
                };
                let Some(size) = m.value(keys::SIZE).and_then(Value::as_u64) else {
                    return Verdict::Unknown;
                };
                yes_no(min.is_none_or(|lo| size >= lo) && max.is_none_or(|hi| size <= hi))
            }
            Term::Time {
                field,
                after,
                before,
                ..
            } => {
                let Some(m) = c.metadata else {
                    return Verdict::Unknown;
                };
                let Some(t) = m.value(field.key()).and_then(Value::as_time) else {
                    return Verdict::No;
                };
                yes_no(after.is_none_or(|a| t >= a) && before.is_none_or(|b| t < b))
            }
            Term::AnyTag => {
                let Some(m) = c.metadata else {
                    return Verdict::Unknown;
                };
                yes_no(matches!(m.value(keys::TAGS), Some(Value::List(tags)) if !tags.is_empty()))
            }
            Term::Tag(tag) => {
                let Some(m) = c.metadata else {
                    return Verdict::Unknown;
                };
                let Some(Value::List(tags)) = m.value(keys::TAGS) else {
                    return Verdict::No;
                };
                yes_no(has_tag(tags.iter().filter_map(Value::as_str), tag))
            }
            Term::Page(asked) => {
                if let Some(verdict) = c.unless_file() {
                    return verdict;
                }
                if !content {
                    return Verdict::Unknown;
                }
                yes_no(c.page_holds(asked))
            }
            Term::Comment(text) => {
                let Some(m) = c.metadata else {
                    return Verdict::Unknown;
                };
                yes_no(
                    m.value(keys::COMMENT)
                        .and_then(Value::as_str)
                        .is_some_and(|comment| comment.to_lowercase().contains(text.as_str())),
                )
            }
            Term::Rating { min, max, .. } => {
                let Some(m) = c.metadata else {
                    return Verdict::Unknown;
                };
                let rating = m.value(keys::RATING).and_then(Value::as_u64).unwrap_or(0);
                yes_no((*min..=*max).contains(&rating))
            }
            Term::Content(p) => {
                if let Some(verdict) = c.unless_file() {
                    return verdict;
                }
                if !content {
                    return Verdict::Unknown;
                }
                yes_no(c.content_matches(p))
            }
            Term::Near { .. } | Term::Inside { .. } => {
                if let Some(verdict) = c.unless_file() {
                    return verdict;
                }
                if !content {
                    return Verdict::Unknown;
                }
                yes_no(c.position().is_some_and(|at| self.holds(at)))
            }
            // Where the search starts, not a test: what reaches a test was
            // ranked (`Query::ranking`).
            Term::About(_) | Term::Like(_) => Verdict::Yes,
            // The clock as it reads: digits order as the clocks do, and a
            // day's bounds are its midnights on the clock.
            Term::Taken { after, before, .. } => {
                if let Some(verdict) = c.unless_file() {
                    return verdict;
                }
                if !content {
                    return Verdict::Unknown;
                }
                yes_no(c.taken().is_some_and(|clock| {
                    after.is_none_or(|a| clock >= a) && before.is_none_or(|b| clock < b)
                }))
            }
        }
    }
}

impl Term {
    /// Whether a place term holds a position; false for any other term.
    fn holds(&self, at: skwir_core::geo::LatLon) -> bool {
        match self {
            Term::Near {
                at: center, radius, ..
            } => center.distance(at) <= *radius,
            Term::Inside {
                south,
                west,
                north,
                east,
                ..
            } => {
                (*south..=*north).contains(&at.lat)
                    && if west <= east {
                        (*west..=*east).contains(&at.lon)
                    } else {
                        at.lon >= *west || at.lon <= *east
                    }
            }
            _ => false,
        }
    }
}

fn yes_no(b: bool) -> Verdict {
    if b { Verdict::Yes } else { Verdict::No }
}

/// Whether `tags` have `tag`, or one within it: a category holds its tags.
fn has_tag<'a>(mut tags: impl Iterator<Item = &'a str>, tag: &str) -> bool {
    tags.any(|t| skwir_core::metadata::tag_within(t, tag))
}

/// Where the pages' tags `pages` (of `keys::PART_TAGS`), each page a `kind`,
/// first hold `asked`, an expression of tags alone, and on how many.
pub(crate) fn page_of(
    pages: &Value,
    kind: skwir_core::fields::Part,
    asked: &Expr,
) -> Option<skwir_core::fields::Matched> {
    skwir_core::fields::Matched::in_tagged(pages, kind, |tags| asked.holds_of(tags))
}

impl Expr {
    /// Whether `c` is one of its hits. Where its terms matched is noted
    /// (`Late::matched`) by what the hit holds by alone: never by words
    /// left out, nor by the part of an OR that does not hold.
    pub fn eval(&self, c: &Candidate<'_>, content: bool) -> Verdict {
        let noted = c.late.and_then(|late| late.matched);
        let before = noted.and_then(|noted| noted.borrow().clone());
        let verdict = self.decide(c, content);
        if let Some(noted) = noted
            && (verdict != Verdict::Yes || matches!(self, Expr::Not(_)))
        {
            noted.replace(before);
        }
        verdict
    }

    fn decide(&self, c: &Candidate<'_>, content: bool) -> Verdict {
        match self {
            Expr::Term(t) => t.eval(c, content),
            Expr::Not(e) => e.eval(c, content).not(),
            Expr::And(items) => {
                let mut unknown = false;
                for e in items {
                    match e.eval(c, content) {
                        Verdict::No => return Verdict::No,
                        Verdict::Unknown => unknown = true,
                        Verdict::Yes => {}
                    }
                }
                if unknown {
                    Verdict::Unknown
                } else {
                    Verdict::Yes
                }
            }
            Expr::Or(alts) => {
                let mut unknown = false;
                for e in alts {
                    match e.eval(c, content) {
                        Verdict::Yes => return Verdict::Yes,
                        Verdict::Unknown => unknown = true,
                        Verdict::No => {}
                    }
                }
                if unknown {
                    Verdict::Unknown
                } else {
                    Verdict::No
                }
            }
        }
    }
}

/// Files larger than this are not content-searched: the largest the index
/// of contents reads (`index.max_mb` goes no further, as far as Full
/// preview holds a file whole), so a search reads every file an index may
/// name, and a walk as far (IX-13).
pub const CONTENT_LIMIT: u64 = skwir_core::preview::WHOLE_FULL;

/// A line longer than this is not searched (its file matches only by what
/// came before it): what a search holds of a file at once, whatever its
/// length, is what a quick preview holds whole.
const LINE_LIMIT: u64 = skwir_core::preview::WHOLE;

/// Does the file's content match? Binary files (NUL byte), large files and
/// anything that is not a regular file once opened (a FIFO would block) never do.
pub fn content_matches(path: &Path, pat: &ContentPat) -> bool {
    content_read(path, pat, &skwir_core::CancelToken::new()) == Grep::Matched
}

/// What a search by content found of a file's bytes ([`content_read`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grep {
    Matched,
    /// Read, and no match: a binary file is read up to its first NUL.
    NotMatched,
    /// Not read, no match before what stopped it: larger than
    /// [`CONTENT_LIMIT`], not opened (not a regular file, denied), a line
    /// past [`LINE_LIMIT`], a read that failed or was cancelled. A search
    /// resting on the index of contents says how many (R2T-1).
    Unread,
}

/// Whether the file's content matches, read as `content:` reads it: up
/// to its first NUL, a UTF-16 mark decoded, a line at most
/// [`LINE_LIMIT`] long, the file at most [`CONTENT_LIMIT`]; stopped
/// within it once `cancel` is cancelled.
pub fn content_read(path: &Path, pat: &ContentPat, cancel: &skwir_core::CancelToken) -> Grep {
    use grep_searcher::{BinaryDetection, SearcherBuilder, sinks};
    let Ok(file) = skwir_platform::file::open_regular(path) else {
        return Grep::Unread;
    };
    if file.metadata().map_or(true, |m| m.len() > CONTENT_LIMIT) {
        return Grep::Unread;
    }
    let mut searcher = SearcherBuilder::new()
        .binary_detection(BinaryDetection::quit(b'\x00'))
        .heap_limit(usize::try_from(LINE_LIMIT).ok())
        .build();
    let mut found = false;
    let r = searcher.search_reader(
        &pat.matcher,
        Cancellable { file, cancel },
        sinks::Bytes(|_, _| {
            found = true;
            Ok(false)
        }),
    );
    match r {
        _ if found => Grep::Matched,
        Ok(()) => Grep::NotMatched,
        Err(_) => Grep::Unread,
    }
}

/// A file read for a search, failing once the search is cancelled: a grep
/// of a long file stops within it (R2T-2), not at its end.
struct Cancellable<'a> {
    file: std::fs::File,
    cancel: &'a skwir_core::CancelToken,
}

impl std::io::Read for Cancellable<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.cancel.is_cancelled() {
            return Err(std::io::Error::other("search cancelled"));
        }
        std::io::Read::read(&mut self.file, buf)
    }
}

/// Does a text read for a file (a document's, `keys::TEXT`) match, as
/// [`content_matches`] matches a file's bytes?
pub fn text_matches(text: &str, pat: &ContentPat) -> bool {
    use grep_searcher::{SearcherBuilder, sinks};
    let mut found = false;
    let r = SearcherBuilder::new().build().search_slice(
        &pat.matcher,
        text.as_bytes(),
        sinks::Bytes(|_, _| {
            found = true;
            Ok(false)
        }),
    );
    r.is_ok() && found
}

/// The last instant before `before` the system's times hold: a nanosecond
/// before it, or where they are coarser, the step they count in (Windows'
/// 100 ns, which a nanosecond taken off leaves as it was); none before the
/// earliest one.
fn last_before(before: std::time::SystemTime) -> Option<std::time::SystemTime> {
    [1, 100].into_iter().find_map(|nanos| {
        before
            .checked_sub(std::time::Duration::from_nanos(nanos))
            .filter(|to| *to < before)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::entry::Provenance;
    use skwir_platform::calendar::{Weekday, days_from_civil};
    use std::time::{Duration, UNIX_EPOCH};

    /// Parse on a UTC calendar with weeks from Monday: what these tests
    /// are about is not the zone, which the ones below vary.
    fn parse_at(s: &str, now: SystemTime) -> Result<Query, ParseError> {
        parse_in(s, now, &Calendar::utc())
    }

    fn civil_to_time(y: i64, m: u32, d: u32) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(days_from_civil(y, m, d).unsigned_abs() * 86_400)
    }

    fn now() -> SystemTime {
        // 2026-09-18T12:00:00Z
        civil_to_time(2026, 9, 18) + Duration::from_hours(12)
    }

    fn q(s: &str) -> Query {
        parse_at(s, now()).unwrap_or_else(|e| panic!("{s}: {e}"))
    }

    /// Answers `position` from a text file holding `lat,lon`.
    struct Written;
    impl skwir_core::fields::FieldProvider for Written {
        fn id(&self) -> &'static str {
            "written"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::POSITION]
        }
        fn accepts(&self, _: &str, _: &OsStr) -> bool {
            true
        }
        fn read(
            &self,
            _: &str,
            path: &Path,
            _: &skwir_core::CancelToken,
        ) -> anyhow::Result<Option<Value>> {
            let text = std::fs::read_to_string(path)?;
            let (lat, lon) = text.trim().split_once(',').unwrap();
            Ok(skwir_core::geo::LatLon::new(lat.parse()?, lon.parse()?)
                .map(skwir_core::geo::LatLon::to_value))
        }
    }

    /// Answers a document's text for names ending `.doc`: what its file
    /// holds, read backwards, as a reader would give what is no bytes of
    /// the file's; one holding `PROTEIN` it declines, as no document.
    struct Backwards;
    impl skwir_core::fields::FieldProvider for Backwards {
        fn id(&self) -> &'static str {
            "backwards"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn accepts(&self, _: &str, name: &OsStr) -> bool {
            name.to_string_lossy().ends_with(".doc")
        }
        fn read(
            &self,
            _: &str,
            path: &Path,
            _: &skwir_core::CancelToken,
        ) -> anyhow::Result<Option<Value>> {
            let raw = std::fs::read_to_string(path)?;
            anyhow::ensure!(!raw.contains("PROTEIN"), skwir_core::fields::NotMine);
            let text: String = raw.chars().rev().collect();
            anyhow::ensure!(!text.contains("liaf"), "a read that fails");
            Ok(skwir_core::fields::text_of([text]))
        }
    }

    #[test]
    fn content_matches_a_documents_text_where_its_reader_gives_it() {
        let tmp = tempfile::tempdir().unwrap();
        let fields = skwir_core::fields::Fields::default();
        let cancel = skwir_core::CancelToken::new();
        let late = Late {
            fields: &fields,
            cancel: &cancel,
            unread: None,
            matched: None,
        };
        let file = |name: &str, holds: &str| {
            let path = tmp.path().join(name);
            std::fs::write(&path, holds).unwrap();
            path
        };
        // Windows refuses `"` in a name: there typographic quotes.
        let doc = file(
            if cfg!(windows) {
                "l'été “draft”.doc"
            } else {
                "l'été \"draft\".doc"
            },
            "xuaedrob",
        );
        let plain = file("notes.txt", "xuaedrob");
        let failing = file("broken.doc", "fail bordeaux");
        let protein = file("synthetic protein.doc", "HEADER PROTEIN\nHETATM");
        let decide = |query: &str, path: &Path, late: Option<Late<'_>>| {
            let mut c = Candidate::new(path.file_name().unwrap(), EntryKind::File, path, None);
            if let Some(late) = late {
                c = c.with_late(late);
            }
            q(query).expr.unwrap().eval(&c, true)
        };
        // No reader yet: the bytes, as before.
        assert_eq!(decide("content:bordeaux", &doc, Some(late)), Verdict::No);
        assert_eq!(decide("content:xuaedrob", &doc, Some(late)), Verdict::Yes);
        fields.register("documents", std::sync::Arc::new(Backwards));
        // Its reader's text, not its bytes.
        assert_eq!(decide("content:bordeaux", &doc, Some(late)), Verdict::Yes);
        assert_eq!(decide("content:xuaedrob", &doc, Some(late)), Verdict::No);
        assert_eq!(decide("content:/b.rd.aux/", &doc, Some(late)), Verdict::Yes);
        // A file no reader takes is matched on its bytes.
        assert_eq!(decide("content:xuaedrob", &plain, Some(late)), Verdict::Yes);
        assert_eq!(decide("content:bordeaux", &plain, Some(late)), Verdict::No);
        // A read that fails matches nothing, bytes included.
        assert_eq!(
            decide("content:bordeaux", &failing, Some(late)),
            Verdict::No
        );
        // A file its name's reader declines is matched on its bytes, with
        // no fallback provider of the text (the index plugin off).
        assert_eq!(decide("content:HETATM", &protein, Some(late)), Verdict::Yes);
        assert_eq!(
            decide("content:bordeaux", &protein, Some(late)),
            Verdict::No
        );
        // Without the fields (a caller that reads none), the bytes.
        assert_eq!(decide("content:xuaedrob", &doc, None), Verdict::Yes);
    }

    /// Answers a document's text for names ending `.pages`: its file's
    /// lines, a page each, as a PDF's reader gives its pages.
    struct Paged;
    impl skwir_core::fields::FieldProvider for Paged {
        fn id(&self) -> &'static str {
            "paged"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TEXT]
        }
        fn accepts(&self, _: &str, name: &OsStr) -> bool {
            name.to_string_lossy().ends_with(".pages")
        }
        fn parts(&self, _: &OsStr) -> Option<skwir_core::fields::Part> {
            Some(skwir_core::fields::Part::Page)
        }
        fn read(
            &self,
            _: &str,
            path: &Path,
            _: &skwir_core::CancelToken,
        ) -> anyhow::Result<Option<Value>> {
            Ok(skwir_core::fields::text_of(
                std::fs::read_to_string(path)?.lines(),
            ))
        }
    }

    #[test]
    fn a_hit_in_a_document_s_pages_notes_where_it_matched() {
        use skwir_core::fields::{Matched, Part};
        let tmp = tempfile::tempdir().unwrap();
        let fields = skwir_core::fields::Fields::default();
        fields.register("documents", std::sync::Arc::new(Paged));
        let cancel = skwir_core::CancelToken::new();
        let late = Late {
            fields: &fields,
            cancel: &cancel,
            unread: None,
            matched: None,
        };
        let file = |name: &str, holds: &str| {
            let path = tmp.path().join(name);
            std::fs::write(&path, holds).unwrap();
            path
        };
        let paged = file(
            "l'été \u{2019}draft\u{2019}.pages",
            "a field\n\ngravel road\nmud\nthe gravel road again\n",
        );
        let plain = file("notes.txt", "gravel road\n\u{c}gravel road");
        let matched = |query: &str, path: &Path| {
            let mut entry = skwir_core::entry::Entry::new(
                skwir_core::entry::EntryId::at_path(skwir_core::FileId::new(1, 1), path),
                path.file_name().unwrap(),
                EntryKind::File,
            );
            crate::provider::full_match(&q(query), &mut entry, path, late)
                .then(|| Matched::of(&entry.metadata))
        };
        assert_eq!(
            matched("content:\"gravel road\"", &paged),
            Some(Some(Matched {
                part: 3,
                parts: 2,
                kind: Part::Page,
                name: None,
            }))
        );
        // Another term first, a regex: the same part noted.
        assert_eq!(
            matched("name:draft content:/m.d/", &paged),
            Some(Some(Matched {
                part: 4,
                parts: 1,
                kind: Part::Page,
                name: None,
            }))
        );
        // Words left out are no place to go to, matched or not; nor are
        // those of the part of an OR that does not hold.
        assert_eq!(matched("-(content:field content:old)", &paged), Some(None));
        let mud = Some(Some(Matched {
            part: 4,
            parts: 1,
            kind: Part::Page,
            name: None,
        }));
        assert_eq!(
            matched("-(content:field content:old) content:mud", &paged),
            mud
        );
        assert_eq!(
            matched("(content:field content:old) OR content:mud", &paged),
            mud
        );
        // Not a hit: nothing noted, nothing kept.
        assert_eq!(matched("content:bordeaux", &paged), None);
        // A match by name alone reads no text and notes nothing.
        assert_eq!(matched("name:draft", &paged), Some(None));
        // A file no reader parts, its bytes matched, says no place in it.
        assert_eq!(matched("content:gravel", &plain), Some(None));
    }

    /// An archive's pages as a text file's lines: each its tags, then the
    /// number of archives read.
    struct TaggedLines(std::sync::atomic::AtomicUsize);
    impl skwir_core::fields::FieldProvider for TaggedLines {
        fn id(&self) -> &'static str {
            "tagged-lines"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::PART_TAGS]
        }
        fn accepts(&self, _: &str, name: &OsStr) -> bool {
            name.to_string_lossy().ends_with(".cbz")
        }
        fn parts(&self, _: &OsStr) -> Option<skwir_core::fields::Part> {
            Some(skwir_core::fields::Part::Page)
        }
        fn read(
            &self,
            _: &str,
            path: &Path,
            _: &skwir_core::CancelToken,
        ) -> anyhow::Result<Option<Value>> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let pages: Vec<_> = (1..)
                .zip(std::fs::read_to_string(path)?.lines())
                .map(|(part, line)| skwir_core::fields::TaggedPart {
                    part,
                    name: "".into(),
                    tags: line.split_whitespace().map(Arc::from).collect(),
                })
                .collect();
            Ok(skwir_core::fields::TaggedPart::value(&pages, false))
        }
    }

    #[test]
    fn a_page_is_asked_its_own_tags_together_in_a_group() {
        use skwir_core::fields::{Matched, Part};
        let tmp = tempfile::tempdir().unwrap();
        let fields = skwir_core::fields::Fields::default();
        let reader = Arc::new(TaggedLines(std::sync::atomic::AtomicUsize::new(0)));
        fields.register("comics", Arc::clone(&reader) as _);
        let cancel = skwir_core::CancelToken::new();
        let late = Late {
            fields: &fields,
            cancel: &cancel,
            unread: None,
            matched: None,
        };
        let file = |name: &str, holds: &str| {
            let path = tmp.path().join(name);
            std::fs::write(&path, holds).unwrap();
            path
        };
        let comic = file(
            "l'été ü.cbz",
            "\nbeach draft\nsea/calm\nbeach\nbeach sunset\n",
        );
        let text = file("beach.txt", "beach");
        let matched = |query: &str, path: &Path| {
            let mut entry = skwir_core::entry::Entry::new(
                skwir_core::entry::EntryId::at_path(skwir_core::FileId::new(1, 1), path),
                path.file_name().unwrap(),
                EntryKind::File,
            );
            crate::provider::full_match(&q(query), &mut entry, path, late)
                .then(|| Matched::of(&entry.metadata).map(|m| (m.part, m.parts, m.kind)))
        };
        let page = |part, parts| Some(Some((part, parts, Part::Page)));
        assert_eq!(matched("page:#beach", &comic), page(2, 3));
        assert_eq!(matched("page:tag:beach", &comic), page(2, 3));
        assert_eq!(matched("page:#BEACH", &comic), page(2, 3));
        // One page with both, or a page with each.
        assert_eq!(matched("page:(#beach #sunset)", &comic), page(5, 1));
        assert_eq!(matched("page:(#beach -#draft)", &comic), page(4, 2));
        assert_eq!(matched("page:(#draft #sunset)", &comic), None);
        assert_eq!(matched("page:#draft page:#sunset", &comic), page(2, 1));
        assert_eq!(matched("page:(#sunset OR #sea)", &comic), page(3, 2));
        // A category holds its tags, and any tag is a tag.
        assert_eq!(matched("page:#sea", &comic), page(3, 1));
        assert_eq!(matched("page:#*", &comic), page(2, 4));
        // Left out, it is no place to go to.
        assert_eq!(matched("-page:#draft", &comic), None);
        assert_eq!(matched("-page:#winter", &comic), Some(None));
        // The page's tags are not the file's, nor the other way round.
        assert_eq!(matched("#beach", &comic), None);
        assert_eq!(matched("page:#winter", &comic), None);
        // Kept: the archive was opened once. What is no archive never is.
        assert_eq!(matched("page:#beach", &text), None);
        assert_eq!(matched("-page:#beach", &text), Some(None));
        assert_eq!(reader.0.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    #[test]
    fn the_tags_of_a_query_are_what_one_page_of_its_hits_is_asked() {
        let asked = |s: &str| q(s).tags_of_a_page().map(|e| e.to_string());
        for (query, page) in [
            ("#beach", Some("tag:beach")),
            ("#beach kind:archive sunny", Some("tag:beach")),
            (
                "#beach #sunset -#draft",
                Some("tag:beach tag:sunset NOT tag:draft"),
            ),
            ("#beach OR #sunset", Some("tag:beach OR tag:sunset")),
            ("(#beach OR #sea) -kind:image", Some("tag:beach OR tag:sea")),
            ("tag:*", Some("tag:*")),
            // No tag a page has to have, or not for every hit.
            ("-#draft", None),
            ("kind:archive", None),
            ("#beach OR kind:archive", None),
            // Another term says where.
            ("#beach content:sand", None),
            ("#beach page:#sunset", None),
        ] {
            assert_eq!(asked(query).as_deref(), page, "{query}");
        }
        assert!(q("page:#beach").notes_matches() && q("page:#beach").reads_files());
        assert!(!q("#beach").notes_matches() && !q("-page:#beach").notes_matches());
    }

    #[test]
    fn places_parse_and_print_back_as_one_meaning() {
        assert_eq!(
            q("near:10.120000,20.12~5km").to_string(),
            "near:10.12,20.12~5km"
        );
        assert_eq!(q("near:10.12,20.12").to_string(), "near:10.12,20.12~1km");
        assert_eq!(
            q("near:10.12,20.12~500m").to_string(),
            "near:10.12,20.12~500m"
        );
        assert_eq!(
            q("near:10.12,20.12~2.5").to_string(),
            "near:10.12,20.12~2.5km"
        );
        assert_eq!(
            q("inside:9.9,19.9,10.2,20.3 kind:image").to_string(),
            "inside:9.9,19.9,10.2,20.3 kind:image"
        );
        for bad in [
            "near:95,20",
            "near:10",
            "near:10,20~-3km",
            "near:10,20~far",
            "inside:10.2,19.9,9.9,20.3",
            "inside:9.9,19.9,10.2",
        ] {
            assert!(parse_at(bad, now()).is_err(), "{bad}");
        }
    }

    #[test]
    fn places_hold_the_files_that_say_they_were_made_there() {
        let tmp = tempfile::tempdir().unwrap();
        let fields = skwir_core::fields::Fields::default();
        fields.register("test", std::sync::Arc::new(Written));
        let cancel = skwir_core::CancelToken::new();
        let late = Late {
            fields: &fields,
            cancel: &cancel,
            unread: None,
            matched: None,
        };
        let file = |name: &str, at: &str| {
            let path = tmp.path().join(name);
            std::fs::write(&path, at).unwrap();
            path
        };
        // 1.1 km apart north to south; across ±180° for the box.
        let here = file("here.jpg", "10.12,20.12");
        let north = file("north.jpg", "10.13,20.12");
        let over = file("over the line.jpg", "60.0,-179.9");
        let decide = |query: &str, path: &Path| {
            let c = Candidate::new(path.file_name().unwrap(), EntryKind::File, path, None)
                .with_late(late);
            let expr = q(query).expr.unwrap();
            // Nothing is read before the late pass.
            assert_eq!(expr.eval(&c, false), Verdict::Unknown, "{query}");
            expr.eval(&c, true)
        };
        assert_eq!(decide("near:10.12,20.12~500m", &here), Verdict::Yes);
        assert_eq!(decide("near:10.12,20.12~500m", &north), Verdict::No);
        assert_eq!(decide("near:10.12,20.12~2km", &north), Verdict::Yes);
        assert_eq!(decide("inside:10,20,10.125,20.2", &here), Verdict::Yes);
        assert_eq!(decide("inside:10,20,10.125,20.2", &north), Verdict::No);
        assert_eq!(decide("inside:59,179.5,61,-179.5", &over), Verdict::Yes);
        assert_eq!(decide("inside:59,-179.5,61,179.5", &over), Verdict::No);
        // A folder, or a candidate that cannot read fields, is never near.
        let dir = Candidate::new(OsStr::new("d"), EntryKind::Directory, tmp.path(), None);
        assert_eq!(
            q("near:10.12,20.12").expr.unwrap().eval(&dir, true),
            Verdict::No
        );
        let blind = Candidate::new(OsStr::new("here.jpg"), EntryKind::File, &here, None);
        assert_eq!(
            q("near:10.12,20.12").expr.unwrap().eval(&blind, true),
            Verdict::No
        );
    }

    /// Answers `taken` from a text file holding the clock's digits; an
    /// empty one says no clock.
    struct Clocked;
    impl skwir_core::fields::FieldProvider for Clocked {
        fn id(&self) -> &'static str {
            "clocked"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[keys::TAKEN]
        }
        fn accepts(&self, _: &str, _: &OsStr) -> bool {
            true
        }
        fn read(
            &self,
            _: &str,
            path: &Path,
            _: &skwir_core::CancelToken,
        ) -> anyhow::Result<Option<Value>> {
            let text = std::fs::read_to_string(path)?;
            Ok(text.trim().parse().ok().map(Value::UInt))
        }
    }

    /// The clocks a `taken` term holds, `[after, before)`.
    fn clocks(expr: &str, now: SystemTime, cal: &Calendar) -> (Option<u64>, Option<u64>) {
        match parse_in(expr, now, cal).unwrap().expr {
            Some(Expr::Term(Term::Taken { after, before, .. })) => (after, before),
            other => panic!("{expr}: {other:?}"),
        }
    }

    #[test]
    fn taken_takes_what_the_other_times_take() {
        let utc = Calendar::utc();
        let span = |expr: &str| clocks(expr, now(), &utc);
        let day = |y, m, d| Some(day_clock(days_from_civil(y, m, d)));
        // Dates, and a range whose end date is included.
        assert_eq!(span("taken:2023"), (day(2023, 1, 1), day(2024, 1, 1)));
        assert_eq!(span("taken:2023-04"), (day(2023, 4, 1), day(2023, 5, 1)));
        assert_eq!(
            span("taken:2023-04-15"),
            (Some(20_230_415_000_000), Some(20_230_416_000_000))
        );
        assert_eq!(
            span("taken:2023-04-15..2023-04-17"),
            (day(2023, 4, 15), day(2023, 4, 18))
        );
        // Comparisons, bare or after a colon.
        assert_eq!(span("taken>=2023-04"), (day(2023, 4, 1), None));
        assert_eq!(span("taken>2023-04"), (day(2023, 5, 1), None));
        assert_eq!(span("taken<2023-04"), (None, day(2023, 4, 1)));
        assert_eq!(span("taken<=2023-04"), (None, day(2023, 5, 1)));
        // Periods named from now (Friday 2026-09-18, noon).
        assert_eq!(span("taken:today"), (day(2026, 9, 18), day(2026, 9, 19)));
        assert_eq!(
            span("taken:this-week"),
            (day(2026, 9, 14), day(2026, 9, 21))
        );
        assert_eq!(span("taken:last-year"), (day(2025, 1, 1), day(2026, 1, 1)));
        assert_eq!(
            span("taken:last-month..yesterday"),
            (day(2026, 8, 1), day(2026, 9, 18))
        );
        // Durations, from the clock now.
        assert_eq!(span("taken<7d"), (Some(20_260_911_120_000), None));
        assert_eq!(span("taken>1y"), (None, Some(20_250_918_120_000)));
        // Printed as written, and read back to the same.
        for text in [
            "taken:2023-04",
            "taken>=last-month",
            "taken<7d",
            "kind:image taken:2023-04-15..2023-04-17",
        ] {
            assert_eq!(q(text).to_string(), text);
        }
        assert_eq!(q("-taken:2023").to_string(), "NOT taken:2023");
        // A word that merely starts so is a name; one that compares is quoted.
        assert!(matches!(q("taken").expr, Some(Expr::Term(Term::Name(_)))));
        assert_eq!(quote("taken<x"), "\"taken<x\"");
        for bad in [
            "taken:2023-02-30",
            "taken:",
            "taken<someday",
            "taken:next-week",
        ] {
            assert!(parse_at(bad, now()).is_err(), "{bad}");
        }
        // Read from the file, so decided last; `today` moves on at midnight.
        let today = q("taken:today");
        assert!(today.reads_files() && !today.needs_stat() && !today.needs_metadata());
        assert_eq!(today.next_change(), Some(civil_to_time(2026, 9, 19)));
        assert_eq!(q("taken:2023").next_change(), None);
    }

    /// A camera's clock says no zone: its date is the day it reads in any
    /// zone, while a duration counts back from the user's clock.
    #[test]
    fn a_taken_clock_is_read_as_it_reads() {
        let cal = paris(Weekday::Monday);
        // 23:30 UTC on the 25th: 01:30 on the 26th in Paris.
        let late = civil_to_time(2026, 9, 25) + Duration::from_mins(23 * 60 + 30);
        let span = |expr: &str| clocks(expr, late, &cal);
        assert_eq!(
            span("taken:2023-04-30"),
            (Some(20_230_430_000_000), Some(20_230_501_000_000)),
            "midnights on the clock, whatever the zone"
        );
        assert_eq!(
            span("taken:today"),
            (Some(20_260_926_000_000), Some(20_260_927_000_000)),
            "the user's day"
        );
        assert_eq!(span("taken<7d"), (Some(20_260_919_013_000), None));
        assert_eq!(
            parse_in("taken:today", late, &cal).unwrap().next_change(),
            Some(civil_to_time(2026, 9, 26) + Duration::from_hours(22)),
            "their next midnight"
        );
    }

    #[test]
    fn taken_holds_the_files_whose_clock_says_so() {
        let tmp = tempfile::tempdir().unwrap();
        let fields = skwir_core::fields::Fields::default();
        fields.register("test", std::sync::Arc::new(Clocked));
        let cancel = skwir_core::CancelToken::new();
        let late = Late {
            fields: &fields,
            cancel: &cancel,
            unread: None,
            matched: None,
        };
        let file = |name: &str, clock: &str| {
            let path = tmp.path().join(name);
            std::fs::write(&path, clock).unwrap();
            path
        };
        let morning = file("a morning's.jpg", "20230415083000");
        let last = file("last of april.jpg", "20230430235959");
        let may = file("may day.mp4", "20230501000000");
        let none = file("no clock.jpg", "");
        let decide = |query: &str, path: &Path| {
            let c = Candidate::new(path.file_name().unwrap(), EntryKind::File, path, None)
                .with_late(late);
            let expr = q(query).expr.unwrap();
            // Nothing is read before the late pass.
            assert_eq!(expr.eval(&c, false), Verdict::Unknown, "{query}");
            expr.eval(&c, true)
        };
        for (query, path, verdict) in [
            ("taken:2023-04", &morning, Verdict::Yes),
            ("taken:2023-04", &last, Verdict::Yes),
            ("taken:2023-04", &may, Verdict::No),
            ("taken:2023-04", &none, Verdict::No),
            ("taken:2023-04-15", &morning, Verdict::Yes),
            ("taken:2023-04-16", &morning, Verdict::No),
            ("taken:2023-04-14..2023-04-15", &morning, Verdict::Yes),
            ("taken:2023-04-30..2023-05-01", &may, Verdict::Yes),
            ("taken<2023-04-15", &morning, Verdict::No),
            ("taken<=2023-04-15", &morning, Verdict::Yes),
            ("taken>=2023-04-15", &morning, Verdict::Yes),
            ("taken>2023-04-15", &morning, Verdict::No),
            ("taken>2023-04-15", &may, Verdict::Yes),
            ("NOT taken:2023", &none, Verdict::Yes),
        ] {
            assert_eq!(decide(query, path), verdict, "{query} of {path:?}");
        }
        // A folder, or a candidate that cannot read fields, was never taken.
        let dir = Candidate::new(OsStr::new("d"), EntryKind::Directory, tmp.path(), None);
        assert_eq!(q("taken:2023").expr.unwrap().eval(&dir, true), Verdict::No);
        let blind = Candidate::new(OsStr::new("a.jpg"), EntryKind::File, &morning, None);
        assert_eq!(
            q("taken:2023").expr.unwrap().eval(&blind, true),
            Verdict::No
        );
        // What the name says is decided first: no clock is read for it.
        let c =
            Candidate::new(OsStr::new("may day.mp4"), EntryKind::File, &may, None).with_late(late);
        assert_eq!(
            q("ext:jpg taken:2023").expr.unwrap().eval(&c, false),
            Verdict::No
        );
    }

    fn cand<'a>(name: &'a str, kind: EntryKind, md: Option<&'a Metadata>) -> Candidate<'a> {
        Candidate::new(OsStr::new(name), kind, Path::new(name), md)
    }

    fn md(size: u64, mtime: SystemTime, tags: &[&str]) -> Metadata {
        let mut m = Metadata::default();
        m.set(keys::SIZE, Value::UInt(size), Provenance::Filesystem);
        m.set(keys::MODIFIED, Value::Time(mtime), Provenance::Filesystem);
        if !tags.is_empty() {
            m.set(
                keys::TAGS,
                Value::List(tags.iter().map(|t| Value::Text((*t).into())).collect()),
                Provenance::User,
            );
        }
        m
    }

    fn word(key: Option<&'static str>, value: &str, quoted: bool) -> Tok {
        Tok::Word(Word {
            key,
            value: value.as_bytes().to_vec(),
            quoted,
        })
    }

    #[test]
    fn tokenizer_handles_quotes_and_parens() {
        assert_eq!(
            tokenize(r#"a "b c" (d OR 'e f') -x -(y) name:"OR" don't"#).unwrap(),
            vec![
                word(None, "a", false),
                word(None, "b c", true),
                Tok::LParen,
                word(None, "d", false),
                Tok::Or,
                word(None, "e f", true),
                Tok::RParen,
                Tok::Not,
                word(None, "x", false),
                Tok::Not,
                Tok::LParen,
                word(None, "y", false),
                Tok::RParen,
                word(Some("name"), "OR", true),
                word(None, "don't", false),
            ]
        );
        assert!(tokenize("\"open").is_err());
        // A regex runs to its closing slash, spaces and parentheses included.
        assert_eq!(
            tokenize(r"content:/(a b)\/c/i x").unwrap(),
            vec![
                word(Some("content"), r"/(a b)\/c/i", false),
                word(None, "x", false)
            ]
        );
    }

    #[test]
    fn ordinary_words_are_names() {
        for (s, name) in [
            ("sizes", "sizes"),
            ("size_chart.png", "size_chart.png"),
            ("size", "size"),
            ("don't", "don't"),
            ("modified", "modified"),
            ("http://x", "http://x"),
            ("a:'b", "a:'b"),
            ("\"OR\"", "OR"),
            ("\"NOT\"", "NOT"),
            ("\"-draft\"", "-draft"),
            ("\"in:x\"", "in:x"),
            ("\"size>1\"", "size>1"),
            ("name:\"a b\"", "a b"),
            ("a[b", "a[b"),
            ("C#", "C#"),
            ("\"#3\"", "#3"),
            ("name:#3", "#3"),
        ] {
            let Some(Expr::Term(Term::Name(p))) = q(s).expr else {
                panic!("`{s}` is not a name");
            };
            assert_eq!(p.text, name, "{s}");
        }
        // Mid-word quotes are characters: nothing is dropped.
        let Some(Expr::And(items)) = q("it's bob's").expr else {
            panic!()
        };
        assert_eq!(items.len(), 2);
        assert!(matches!(&items[0], Expr::Term(Term::Name(p)) if p.text == "it's"));
        assert!(matches!(&items[1], Expr::Term(Term::Name(p)) if p.text == "bob's"));
    }

    /// `#` starting a word is `tag:`, as tags are written elsewhere: one
    /// meaning, written back with its key.
    #[test]
    fn a_hash_is_a_tag() {
        for (s, written) in [
            ("#print", "tag:print"),
            ("#Places/France", "tag:Places/France"),
            ("#\"road trip\"", "tag:\"road trip\""),
            ("-#draft", "NOT tag:draft"),
            ("(#a OR #b) dunes", "(tag:a OR tag:b) name:dunes"),
            ("#*", "tag:*"),
        ] {
            assert_eq!(q(s).to_string(), q(written).to_string(), "{s}");
        }
        assert!(matches!(q("#*").expr, Some(Expr::Term(Term::AnyTag))));
        // Alone, it is a key waiting for its tag.
        assert!(parse_at("#", now()).is_err());
        assert!(parse_at("dunes #", now()).is_err());
    }

    /// `about:` takes a word or a quoted text, read back as written; it
    /// is where a search by meaning starts, so once, and only among the
    /// terms the search ANDs; it holds of every file, reads what an index
    /// read of the files, and is no filter.
    #[test]
    fn about_is_said_once_among_what_the_search_ands() {
        let p = q("about:bills ext:pdf");
        assert_eq!(p.ranking(), Some(Ranking::About("bills")));
        assert!(p.reads_files() && !p.notes_matches());
        let text = "l'été \"bills\" \\ ü";
        let written = Query {
            expr: Some(Expr::Term(Term::About(text.to_owned()))),
            ..q("")
        }
        .to_string();
        assert_eq!(
            q(&written).ranking(),
            Some(Ranking::About(text)),
            "{written}"
        );
        assert_eq!(
            q(&format!("{written} type:file")).ranking(),
            Some(Ranking::About(text))
        );
        assert_eq!(q("bills").ranking(), None);
        // In a group ANDed with the rest: one list of terms.
        for written in [
            "ext:pdf (about:bills report)",
            "(about:bills ext:pdf) report",
            "((ext:pdf about:bills)) (report)",
        ] {
            let p = q(written);
            assert_eq!(p.ranking(), Some(Ranking::About("bills")), "{written}");
            assert!(
                matches!(&p.expr, Some(Expr::And(items)) if items.len() == 3),
                "{written}"
            );
        }
        let path = "sub dir/l'été \"x\" \\ ü.pdf";
        let written = Query {
            expr: Some(Expr::Term(Term::Like(path.to_owned()))),
            ..q("")
        }
        .to_string();
        assert_eq!(
            q(&written).ranking(),
            Some(Ranking::Like(path)),
            "{written}"
        );
        assert_eq!(
            q(&format!("ext:pdf {written}")).ranking(),
            Some(Ranking::Like(path))
        );
        for (bad, says) in [
            ("about:bills about:taxes", "can be given only once"),
            (
                "about:bills OR ext:pdf",
                "cannot be negated nor joined with OR",
            ),
            (
                "(about:bills OR x) y",
                "cannot be negated nor joined with OR",
            ),
            ("-about:bills", "cannot be negated nor joined with OR"),
            ("about:", "expects a value"),
        ] {
            let e = parse_at(bad, now()).unwrap_err().to_string();
            assert!(e.contains(says), "{bad}: {e}");
        }
        let path = Path::new("/x/it's é.txt");
        let c = Candidate::new(path.file_name().unwrap(), EntryKind::File, path, None);
        assert_eq!(q("about:bills").expr.unwrap().eval(&c, false), Verdict::Yes);
    }

    /// `like:` names a file, below the search's folder or whole, read back
    /// as written whatever its name holds. It ranks as `about:` does:
    /// never beside it, once, only among the terms the search ANDs; it
    /// holds of every file, reads what an index read of the files, and is
    /// no filter.
    #[test]
    fn like_names_a_file_ranked_once_as_about_is() {
        for written in [
            "like:notes.txt",
            r#"like:"it's é \"x\" \\ ü.pdf" ext:pdf"#,
            r#"like:"sub dir/l'été.pdf""#,
            "type:file like:/x/OR.txt",
        ] {
            let p = q(written);
            assert_eq!(p.to_string(), written);
            assert!(p.reads_files() && !p.notes_matches(), "{written}");
        }
        for (bad, says) in [
            (
                "like:a.txt about:bills",
                "about: and like: cannot be given together",
            ),
            (
                "about:bills like:a.txt",
                "about: and like: cannot be given together",
            ),
            ("like:a.txt like:b.txt", "like: can be given only once"),
            (
                "like:a.txt OR ext:pdf",
                "like: cannot be negated nor joined with OR",
            ),
            (
                "NOT (like:a.txt ext:pdf)",
                "like: cannot be negated nor joined with OR",
            ),
            ("-like:a.txt", "like: cannot be negated nor joined with OR"),
            ("like:", "like: expects a value"),
        ] {
            let e = parse_at(bad, now()).unwrap_err().to_string();
            assert!(e.contains(says), "{bad}: {e}");
        }
        let path = Path::new("/x/it's é.txt");
        let c = Candidate::new(path.file_name().unwrap(), EntryKind::File, path, None);
        assert_eq!(q("like:a.txt").expr.unwrap().eval(&c, false), Verdict::Yes);

        // An unquoted `~` is the home folder, as `in:` takes it; quoted, a
        // name.
        let home = skwir_core::os_path::home().expect("a home folder");
        let at_home = home.join("été-ü.pdf");
        let at_home = at_home.to_str().expect("UTF-8");
        assert_eq!(
            q(r#"like:"~/l'été ü.pdf""#).ranking(),
            Some(Ranking::Like("~/l'été ü.pdf"))
        );
        let tilde = "like:~/été-ü.pdf";
        assert_eq!(q(tilde).ranking(), Some(Ranking::Like(at_home)));
        assert_eq!(
            q("like:~").ranking(),
            Some(Ranking::Like(home.to_str().expect("UTF-8")))
        );
        // Read back whole: it names the file whatever folder is searched.
        assert_eq!(q(tilde).to_string(), format!("like:{}", quote(at_home)));
    }

    #[test]
    fn negation_applies_to_groups() {
        let p = q("-(a OR b)");
        let Some(Expr::Not(inner)) = &p.expr else {
            panic!("{p:?}")
        };
        assert!(matches!(&**inner, Expr::Or(v) if v.len() == 2));
        assert_eq!(p.to_string(), "NOT (name:a OR name:b)");
        let f = cand("a.txt", EntryKind::File, None);
        assert_eq!(p.expr.unwrap().eval(&f, false), Verdict::No);
    }

    #[test]
    fn regexes_keep_their_text_and_case() {
        for (s, printed) in [
            ("content:/a b/", "content:/a b/i"),
            ("content:/(x|y)/c", "content:/(x|y)/c"),
            ("content:/a\\/b/i", "content:/a\\/b/i"),
            ("content:/x/ case:sensitive", "content:/x/c case:sensitive"),
            ("content:/x/i case:sensitive", "content:/x/i case:sensitive"),
            ("content:\"/etc/\"", "content:\"/etc/\""),
        ] {
            let parsed = q(s);
            assert_eq!(parsed.to_string(), printed, "{s}");
            let again = q(printed);
            assert_eq!(again.to_string(), printed, "{s}");
        }
        let Some(Expr::Term(Term::Content(p))) = q("content:/x/c").expr else {
            panic!()
        };
        assert!(p.regex && p.case_sensitive);
        let Some(Expr::Term(Term::Content(p))) = q("content:\"/etc/\"").expr else {
            panic!()
        };
        assert!(!p.regex && p.text == "/etc/");
        assert!(
            parse_at("content:/usr/bin", now()).is_err(),
            "unknown flags"
        );
    }

    /// A duration's units written out (`1month`, `2hours`) are read as jiff
    /// reads a span, on the calendar, the same instant as their short
    /// forms; what no span says is refused (humantime's `M`, gone with it).
    #[test]
    fn durations_written_out_count_as_their_short_forms() {
        let now = civil_to_time(2026, 9, 20) + Duration::from_hours(12);
        let cal = Calendar::utc();
        let ago = |s: &str| match parse_time_lit(s, now, &cal) {
            Ok(TimeLit::Ago(t)) => Some(t),
            _ => None,
        };
        for (long, short) in [
            ("1month", "1mo"),
            ("2hours", "2h"),
            ("15days2min", "15d2m"),
            ("3weeks", "3w"),
            ("1year", "1y"),
            ("90min", "90m"),
        ] {
            assert!(ago(long).is_some(), "{long} is read");
            assert_eq!(ago(long), ago(short), "{long} as {short}");
        }
        assert!(
            parse_time_lit("1M", now, &cal).is_err(),
            "humantime's month"
        );
        assert!(parse_time_lit("soon", now, &cal).is_err());
    }

    #[test]
    fn parses_and_prints_round_trip() {
        for s in [
            "name:report ext:pdf,jpg",
            "*.png OR *.jpg",
            "NOT type:dir size>10M",
            "(a OR b) c",
            "modified<7d",
            "modified:2026-05",
            "created:2026-01-01..2026-02-01",
            "tag:work content:hello",
            "content:/foo.*bar/i",
            "mime:image/*",
            "kind:image,video",
            "modified:this-week",
            "modified>=last-month",
            "report in:/tmp/x depth:2 hidden:true case:sensitive",
            "name:\"two words\"",
            "rating>=4 comment:\"from the trip\"",
            "rating:2.5..4 NOT rating:0",
            "page:#beach page:tag:sunset",
            "page:(#beach -#draft) OR NOT page:tag:*",
            "page:(tag:\"two words\" (#a OR #b))",
            "name:\"page:#beach\" \"page:\"",
        ] {
            let parsed = q(s);
            let printed = parsed.to_string();
            let again = parse_at(&printed, now()).unwrap_or_else(|e| panic!("{printed}: {e}"));
            assert_eq!(again.to_string(), printed, "round trip of `{s}`");
        }
        assert_eq!(q("*.png").to_string(), "name:*.png");
        assert_eq!(q("-ext:tmp").to_string(), "NOT ext:tmp");
    }

    #[test]
    fn options_are_extracted() {
        let p = q("foo in:~ depth:3 hidden:yes case:sensitive");
        assert!(p.root_given);
        assert_eq!(Some(p.root), skwir_core::os_path::home());
        assert_eq!(p.depth, Some(3));
        assert!(p.hidden && p.case_sensitive);
        assert_eq!(p.hidden_asked, Some(true));
        // What hidden files are is said only where it is: `hidden:false`
        // stands apart from nothing said, which follows the pane.
        assert_eq!(q("foo").hidden_asked, None);
        let refused = q("foo hidden:false");
        assert_eq!(refused.hidden_asked, Some(false));
        assert!(refused.to_string().contains("hidden:false"));
        assert!(!q("foo").to_string().contains("hidden"));
        let p = q("foo");
        assert!(!p.root_given && p.depth.is_none() && !p.hidden);
        let p = q("in:/tmp");
        assert!(p.expr.is_none());
    }

    #[test]
    fn errors_are_helpful() {
        for (s, needle) in [
            ("(a", "missing"),
            ("a)", "unexpected"),
            ("depth:x", "number"),
            ("size>1x", "bad size"),
            ("modified<someday", "bad date"),
            ("type:blob", "type:"),
            ("content:/[/", "bad regex"),
            ("OR a", "term"),
            ("a OR", "term"),
            ("size<0", "nothing"),
            ("size>inf", "bad size"),
            ("size>nan", "bad size"),
            ("modified:2026-02-31", "bad date"),
            ("tag:", "expects"),
            ("in:", "folder"),
            ("page:", "page: expects a value"),
            ("page: #beach", "page: expects a value"),
            ("(page:)", "page: expects a value"),
            ("page:beach", "page: expects tags"),
            ("page:(#beach kind:image)", "page: expects tags"),
            ("page:page:#beach", "page: expects tags"),
            ("page:-#draft", "-page:#draft"),
            ("page:(#beach OR -#draft)", "-page:#draft"),
        ] {
            let e = parse_at(s, now()).unwrap_err().to_string();
            assert!(
                e.contains(needle),
                "`{s}` -> `{e}` should mention `{needle}`"
            );
        }
    }

    #[test]
    fn sizes_and_needs() {
        // A unit alone counts 1024, as saved searches hold it; spelled out,
        // as it says, whatever the setting shows (ADR-139, 9).
        assert_eq!(parse_bytes("10M").unwrap(), 10 << 20);
        assert_eq!(parse_bytes("1.5k").unwrap(), 1536);
        assert_eq!(parse_bytes("512").unwrap(), 512);
        assert_eq!(parse_bytes("512B").unwrap(), 512);
        assert_eq!(parse_bytes("10MB").unwrap(), 10_000_000);
        assert_eq!(parse_bytes("10mb").unwrap(), 10_000_000);
        assert_eq!(parse_bytes("1.5kB").unwrap(), 1500);
        assert_eq!(parse_bytes("10MiB").unwrap(), 10 << 20);
        assert_eq!(parse_bytes("2GiB").unwrap(), 2 << 30);
        assert_eq!(parse_bytes("1TB").unwrap(), 1_000_000_000_000);
        assert!(parse_bytes("10XB").is_err());
        assert!(parse_bytes("MB").is_err());
        let p = q("size>10M");
        assert!(p.needs_stat() && !p.needs_metadata() && !p.notes_matches());
        assert!(q("tag:x").needs_metadata());
        assert_eq!(q("tag:x").required_tag(), Some("x"));
        // Any tag, and a tag named so, each written back as it reads.
        assert!(q("tag:*").needs_metadata());
        assert_eq!(q("tag:*").required_tag(), None);
        assert_eq!(q("tag:*").expr.unwrap().to_string(), "tag:*");
        assert_eq!(q("tag:\"*\"").required_tag(), Some("*"));
        assert_eq!(q("tag:\"*\"").expr.unwrap().to_string(), "tag:\"*\"");
        assert_eq!(q("ext:pdf tag:\"to do\"").required_tag(), Some("to do"));
        assert_eq!(q("tag:x OR tag:y").required_tag(), None);
        assert_eq!(q("-tag:x").required_tag(), None);
        assert_eq!(q("ext:pdf").required_tag(), None);
        // Every tag each match has, as a place shown says them.
        assert_eq!(q("tag:x ext:pdf tag:y").required_tags(), ["x", "y"]);
        assert_eq!(q("tag:x").required_tags(), ["x"]);
        assert!(q("tag:x OR tag:y").required_tags().is_empty());
        assert!(q("-tag:x tag:*").required_tags().is_empty());
        assert!(q("content:x").notes_matches());
    }

    /// What a names index is asked (ADR-150): the names and kinds of the
    /// AND, links asked for with folders and files, and whether they are
    /// all the search asks.
    #[test]
    fn a_names_index_is_asked_the_names_and_kinds_of_the_and() {
        use skwir_core::names::NameTerm;
        let named = |s: &str| q(s).named(PathBuf::from("/r"));
        let term = |text: &str| NameTerm {
            text: text.into(),
            case_sensitive: false,
        };
        let foo = named("foo").unwrap();
        assert_eq!(foo.root, PathBuf::from("/r"));
        assert_eq!(foo.names, [term("foo")]);
        assert_eq!((foo.kinds, foo.whole), (None, true));
        let both = named("foo *.png").unwrap();
        assert_eq!(both.names, [term("foo"), term("*.png")]);
        assert!(both.whole);
        let partly = named("foo ext:png tag:x").unwrap();
        assert_eq!(partly.names, [term("foo")]);
        assert!(!partly.whole, "the rest is the search's to check");
        let folders = named("type:dir").unwrap();
        assert_eq!(
            folders.kinds,
            Some(vec![EntryKind::Directory, EntryKind::Symlink])
        );
        assert!(folders.whole && folders.names.is_empty());
        assert_eq!(
            named("report type:file type:dir").unwrap().kinds,
            Some(vec![EntryKind::Symlink]),
            "only a link can be both"
        );
        assert!(named("Foo case:sensitive").unwrap().names[0].case_sensitive);
        // Nothing an index can answer: the walk does better than naming
        // every file.
        for s in [
            "foo OR bar",
            "NOT foo",
            "-foo",
            "tag:x",
            "ext:pdf",
            "created>=2026-01-01",
        ] {
            assert!(named(s).is_none(), "{s}");
        }
    }

    /// Sizes and modification times are asked of a names index too (ADR-150,
    /// D2), each kind of term one range, both ends included: what all its
    /// terms allow, a date's end the last instant before it.
    #[test]
    fn a_names_index_is_asked_the_sizes_and_times_of_the_and() {
        let at = |text: &str| q(text).named(PathBuf::from("/r")).unwrap();
        let sized = at("size>=1000 size<=2000");
        assert_eq!(sized.size, Some((1000, 2000)));
        assert!(sized.whole && sized.names.is_empty() && sized.modified.is_none());
        assert_eq!(at("size>=1kB").size, Some((1000, u64::MAX)));
        let dated = at("report modified>=2026-01-01 modified<2026-02-01");
        let times = dated.modified.expect("dated");
        let (from, to) = (times.from.unwrap(), times.to.unwrap());
        let february = from + std::time::Duration::from_hours(31 * 24);
        assert!(to < february, "February left out");
        // The last instant the system's times hold: a nanosecond before,
        // on Windows the 100 ns they count in.
        let step = if cfg!(windows) { 100 } else { 1 };
        assert_eq!(
            february.duration_since(to).unwrap(),
            std::time::Duration::from_nanos(step),
            "January, its last instant included"
        );
        assert!(dated.whole && dated.names.len() == 1);
        let after = at("modified>=2026-01-01").modified.unwrap();
        assert!(after.from.is_some() && after.to.is_none());
        assert!(
            !at("size>=1000 created>=2026-01-01").whole,
            "a creation date is the search's"
        );
    }

    /// A package (ADR-158) is a file to the type terms, as it is shown,
    /// typed as the system types it (no type here, so no kind); a names
    /// index is asked its folders for `type:file`, the term the last word.
    #[test]
    fn a_package_is_a_file_to_the_type_terms() {
        skwir_core::package::stand_in();
        let app = cand("Mail ü.app", EntryKind::Directory, None);
        let is = |text: &str, c: &Candidate<'_>| q(text).expr.unwrap().eval(c, false);
        assert_eq!(is("type:file", &app), Verdict::Yes);
        assert_eq!(is("type:dir", &app), Verdict::No);
        assert_eq!(is("kind:folder", &app), Verdict::No);
        assert_eq!(is("mime:inode/directory", &app), Verdict::No);
        assert_eq!(is("ext:app", &app), Verdict::Yes);
        let folder = cand("Mail", EntryKind::Directory, None);
        assert_eq!(is("kind:folder", &folder), Verdict::Yes);
        let file = cand("Mail ü.app", EntryKind::File, None);
        assert_eq!(is("type:file", &file), Verdict::Yes);
        let named = q("type:file").named(PathBuf::from("/r")).unwrap();
        assert_eq!(
            named.kinds,
            Some(vec![
                EntryKind::File,
                EntryKind::Symlink,
                EntryKind::Directory
            ])
        );
        assert!(!named.whole, "the term checks what the index names");
    }

    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn name_ext_type_mime_match() {
        let f = cand("Report-Final.PDF", EntryKind::File, None);
        assert_eq!(q("report").expr.unwrap().eval(&f, false), Verdict::Yes);
        assert_eq!(
            q("report case:sensitive").expr.unwrap().eval(&f, false),
            Verdict::No
        );
        assert_eq!(q("*.pdf").expr.unwrap().eval(&f, false), Verdict::Yes);
        assert_eq!(q("ext:pdf,jpg").expr.unwrap().eval(&f, false), Verdict::Yes);
        assert_eq!(q("ext:txt").expr.unwrap().eval(&f, false), Verdict::No);
        assert_eq!(q("type:file").expr.unwrap().eval(&f, false), Verdict::Yes);
        assert_eq!(q("type:dir").expr.unwrap().eval(&f, false), Verdict::No);
        assert_eq!(
            q("mime:application/pdf").expr.unwrap().eval(&f, false),
            Verdict::Yes
        );
        assert_eq!(q("mime:image/*").expr.unwrap().eval(&f, false), Verdict::No);
        let d = cand("photos", EntryKind::Directory, None);
        assert_eq!(
            q("mime:inode/directory").expr.unwrap().eval(&d, false),
            Verdict::Yes
        );
        assert_eq!(q("NOT report").expr.unwrap().eval(&f, false), Verdict::No);
        assert_eq!(
            q("nope OR report").expr.unwrap().eval(&f, false),
            Verdict::Yes
        );
    }

    /// A name term, a word or a glob, finds a name in either form, composed
    /// or decomposed, typed either way: lowercased first, then normalized,
    /// a glob in its literal parts alone.
    #[test]
    fn a_name_term_finds_a_name_in_either_form() {
        let yes = |expr: &str, name: &str| {
            q(expr)
                .expr
                .unwrap()
                .eval(&cand(name, EntryKind::File, None), false)
                == Verdict::Yes
        };
        for expr in [
            "caf\u{e9}",
            "cafe\u{301}",
            "CAF\u{c9}",
            "name:CAFE\u{301}",
            "caf\u{e9}*",
            "*\u{c9}.TXT",
        ] {
            for name in ["caf\u{e9}.txt", "cafe\u{301}.txt", "CAFE\u{301}.TXT"] {
                assert!(yes(expr, name), "{expr:?} for {name:?}");
            }
            assert!(!yes(expr, "cafe.txt"), "{expr:?}");
        }
        assert!(yes("CAF\u{c9} case:sensitive", "CAFE\u{301}.txt"));
        assert!(!yes("CAF\u{c9} case:sensitive", "caf\u{e9}.txt"));
        assert!(yes("report", "Report.txt"), "an ASCII word");
        // As typed too, where neither form keeps it.
        assert!(yes("\u{f900}", "\u{f900}.txt"));
        assert!(yes("\u{f900}*", "\u{f900}.txt"));
        assert!(yes("\u{958} case:sensitive", "\u{958}.txt"));
        // A final sigma is a sigma, case ignored, the name's and an
        // extension's alike.
        assert!(yes(
            "\u{39f}\u{394}\u{39f}\u{3a3}",
            "\u{39f}\u{394}\u{39f}\u{3a3}.txt"
        ));
        assert!(yes(
            "\u{3bb}\u{3bf}\u{3b3}\u{3b1}\u{3c1}\u{3b9}\u{3b1}\u{3c3}\u{3bc}\u{3bf}\u{3c2}",
            "\u{39b}\u{39f}\u{393}\u{391}\u{3a1}\u{399}\u{391}\u{3a3}\u{39c}\u{39f}\u{3a3}.pdf"
        ));
        for ext in [
            "ext:\u{3b1}\u{3a3}",
            "ext:\u{3b1}\u{3c2}",
            "ext:\u{391}\u{3a3}",
        ] {
            assert!(yes(ext, "a.\u{391}\u{3a3}"), "{ext}");
            assert!(yes(ext, "a.\u{3b1}\u{3c2}"), "{ext}");
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn kinds_come_from_the_mime_database() {
        let yes = |expr: &str, name: &str, kind: EntryKind| {
            q(expr).expr.unwrap().eval(&cand(name, kind, None), false) == Verdict::Yes
        };
        assert!(yes("kind:document", "Report-Final.PDF", EntryKind::File));
        assert!(
            yes("kind:documents", "notes.md", EntryKind::File),
            "a plural"
        );
        assert!(
            yes("kind:text", "notes.md", EntryKind::File),
            "and text too"
        );
        assert!(yes("kind:image,video", "clip.mp4", EntryKind::File));
        assert!(yes("kind:photos", "cat.JPG", EntryKind::File));
        assert!(yes("kind:music", "song.flac", EntryKind::File));
        assert!(yes("kind:archive", "backup.tar.gz", EntryKind::File));
        assert!(yes("kind:folder", "photos", EntryKind::Directory));
        assert!(
            !yes("kind:image", "photos", EntryKind::Directory),
            "a folder is a folder"
        );
        assert!(!yes("kind:image", "Report-Final.PDF", EntryKind::File));
        assert!(!yes("kind:document", "no-extension", EntryKind::File));
        assert!(yes("-kind:image", "Report-Final.PDF", EntryKind::File));
        assert_eq!(
            q("kind:Photos,images,video").to_string(),
            "kind:image,video"
        );
        for bad in ["kind:pdf", "kind:", "kind:,"] {
            let error = parse_at(bad, now()).unwrap_err().to_string();
            assert!(error.starts_with("kind:"), "{bad}: {error}");
        }
    }

    /// The instants a named period covers, `[start, end)`, from `now`.
    fn period(expr: &str, now: SystemTime) -> (SystemTime, SystemTime) {
        match parse_at(expr, now).unwrap().expr {
            Some(Expr::Term(Term::Time {
                after: Some(a),
                before: Some(b),
                ..
            })) => (a, b),
            other => panic!("{expr}: {other:?}"),
        }
    }

    #[test]
    fn named_periods_are_calendar_periods_from_now() {
        let at = |y, m, d| civil_to_time(y, m, d);
        // Friday 2026-09-25, 23:59:59 UTC.
        let friday = at(2026, 9, 26) - Duration::from_secs(1);
        let p = |name: &str| period(&format!("modified:{name}"), friday);
        assert_eq!(p("today"), (at(2026, 9, 25), at(2026, 9, 26)));
        assert_eq!(p("yesterday"), (at(2026, 9, 24), at(2026, 9, 25)));
        assert_eq!(
            p("this-week"),
            (at(2026, 9, 21), at(2026, 9, 28)),
            "from Monday"
        );
        assert_eq!(p("last-week"), (at(2026, 9, 14), at(2026, 9, 21)));
        assert_eq!(p("this-month"), (at(2026, 9, 1), at(2026, 10, 1)));
        assert_eq!(p("last-month"), (at(2026, 8, 1), at(2026, 9, 1)));
        assert_eq!(p("this-year"), (at(2026, 1, 1), at(2027, 1, 1)));
        assert_eq!(p("Last-Year"), (at(2025, 1, 1), at(2026, 1, 1)), "any case");
        // On a Monday at midnight the week has just begun.
        let monday = at(2026, 9, 21);
        assert_eq!(
            period("modified:this-week", monday),
            (at(2026, 9, 21), at(2026, 9, 28))
        );
        assert_eq!(
            period("modified:this-week", monday - Duration::from_secs(1)),
            (at(2026, 9, 14), at(2026, 9, 21)),
            "one second before, the week before"
        );
        // A week across the new year, and last month in January.
        let new_year = at(2027, 1, 1);
        assert_eq!(
            period("modified:this-week", new_year),
            (at(2026, 12, 28), at(2027, 1, 4))
        );
        assert_eq!(
            period("modified:last-month", new_year),
            (at(2026, 12, 1), at(2027, 1, 1))
        );
        // The comparisons read them as they read dates.
        let t = |expr: &str, instant: SystemTime| {
            let m = md(1, instant, &[]);
            parse_at(expr, friday)
                .unwrap()
                .expr
                .unwrap()
                .eval(&cand("f", EntryKind::File, Some(&m)), false)
        };
        let monday_noon = at(2026, 9, 21) + Duration::from_hours(12);
        assert_eq!(t("modified:this-week", monday_noon), Verdict::Yes);
        assert_eq!(t("modified<this-week", monday_noon), Verdict::No);
        assert_eq!(t("modified<today", monday_noon), Verdict::Yes);
        assert_eq!(t("modified>=this-month", at(2026, 8, 31)), Verdict::No);
        assert_eq!(
            t("modified:last-month..yesterday", at(2026, 9, 24)),
            Verdict::Yes
        );
        assert!(parse_at("modified:next-week", friday).is_err());
    }

    fn paris(week_start: Weekday) -> Calendar {
        Calendar::named("Europe/Paris", week_start).expect("the tz database has Paris")
    }

    /// The user's day, not UTC's: late on the 25th in UTC is already the
    /// 26th in Paris, and a day of the clocks changing is 23 or 25 hours.
    #[test]
    fn dates_and_periods_are_days_of_the_users_zone() {
        let cal = paris(Weekday::Monday);
        let hour = |y, m, d, h: u64| civil_to_time(y, m, d) + Duration::from_secs(h * 3600);
        let span = |expr: &str, now: SystemTime| match parse_in(expr, now, &cal).unwrap().expr {
            Some(Expr::Term(Term::Time {
                after: Some(a),
                before: Some(b),
                ..
            })) => (a, b),
            other => panic!("{expr}: {other:?}"),
        };
        // 23:30 UTC on the 25th: 01:30 on the 26th in Paris.
        let late = hour(2026, 9, 25, 23) + Duration::from_mins(30);
        assert_eq!(
            span("modified:today", late),
            (hour(2026, 9, 25, 22), hour(2026, 9, 26, 22))
        );
        assert_eq!(
            span("modified:2026-09-26", late),
            span("modified:today", late),
            "a date is the same day"
        );
        // The day the clocks go back is 25 hours long.
        let (a, b) = span("modified:2026-10-25", late);
        assert_eq!(b.duration_since(a).unwrap().as_secs(), 25 * 3600);
        // A month begins at its local midnight, in winter time here.
        assert_eq!(
            span("modified:2026-12", late),
            (hour(2026, 11, 30, 23), hour(2026, 12, 31, 23))
        );
        // Weeks start on the locale's day.
        let sunday = paris(Weekday::Sunday);
        let friday = hour(2026, 9, 25, 10);
        let week = |cal: &Calendar| match parse_in("modified:this-week", friday, cal).unwrap().expr
        {
            Some(Expr::Term(Term::Time { after: Some(a), .. })) => a,
            other => panic!("{other:?}"),
        };
        assert_eq!(week(&cal), hour(2026, 9, 20, 22), "Monday the 21st");
        assert_eq!(week(&sunday), hour(2026, 9, 19, 22), "Sunday the 20th");
    }

    #[test]
    fn a_named_period_says_when_it_moves_on() {
        let cal = paris(Weekday::Monday);
        let hour = |y, m, d, h: u64| civil_to_time(y, m, d) + Duration::from_secs(h * 3600);
        let friday = hour(2026, 9, 25, 10);
        let next = |expr: &str| parse_in(expr, friday, &cal).unwrap().next_change();
        // The next local midnight, week, month.
        assert_eq!(next("modified:today"), Some(hour(2026, 9, 25, 22)));
        assert_eq!(next("modified:yesterday"), Some(hour(2026, 9, 25, 22)));
        assert_eq!(next("modified>=this-week"), Some(hour(2026, 9, 27, 22)));
        assert_eq!(next("modified:last-month"), Some(hour(2026, 9, 30, 22)));
        // The first of several; nothing for dates and durations.
        assert_eq!(
            next("kind:image (modified:this-year OR created:today)"),
            Some(hour(2026, 9, 25, 22))
        );
        assert_eq!(next("modified:2026-09 size>1M"), None);
        assert_eq!(next("modified<7d"), None);
        assert_eq!(next("NOT modified:this-month"), Some(hour(2026, 9, 30, 22)));
    }

    #[test]
    fn ratings_and_comments_are_what_the_file_says() {
        let rated = |rating: Option<u64>, comment: Option<&str>| {
            let mut m = md(1, now(), &[]);
            if let Some(r) = rating {
                m.set(keys::RATING, Value::UInt(r), Provenance::User);
            }
            if let Some(c) = comment {
                m.set(keys::COMMENT, Value::Text(c.into()), Provenance::User);
            }
            m
        };
        let holds = |expr: &str, m: &Metadata| {
            q(expr)
                .expr
                .unwrap()
                .eval(&cand("a.jpg", EntryKind::File, Some(m)), false)
        };
        let four = rated(Some(8), Some("From the Trip, day 2"));
        let half = rated(Some(7), None);
        let none = rated(None, None);
        assert_eq!(holds("rating>=4", &four), Verdict::Yes);
        assert_eq!(holds("rating>=4", &half), Verdict::No);
        assert_eq!(holds("rating:3.5", &half), Verdict::Yes);
        assert_eq!(holds("rating>3", &half), Verdict::Yes, "3½ is more than 3");
        assert_eq!(holds("rating:3..4", &half), Verdict::Yes);
        assert_eq!(holds("rating:0", &none), Verdict::Yes, "unrated");
        assert_eq!(holds("rating<1", &four), Verdict::No);
        assert_eq!(holds("comment:trip", &four), Verdict::Yes, "any case");
        assert_eq!(holds("comment:\"day 3\"", &four), Verdict::No);
        assert_eq!(holds("comment:trip", &none), Verdict::No);
        for bad in ["rating:6", "rating>=x", "rating:2.2", "rating<0"] {
            assert!(parse_at(bad, now()).is_err(), "{bad}");
        }
        assert!(q("rating>=4").needs_metadata() && q("comment:x").needs_metadata());
        let unread = cand("a.jpg", EntryKind::File, None);
        assert_eq!(
            q("rating>=4").expr.unwrap().eval(&unread, false),
            Verdict::Unknown
        );
    }

    #[test]
    fn stat_terms_are_unknown_before_stat_then_decided() {
        let f = cand("a.txt", EntryKind::File, None);
        let e = q("size>1k").expr.unwrap();
        assert_eq!(e.eval(&f, false), Verdict::Unknown);
        let m = md(2048, now() - Duration::from_secs(3600), &["work"]);
        let f = cand("a.txt", EntryKind::File, Some(&m));
        assert_eq!(e.eval(&f, false), Verdict::Yes);
        assert_eq!(q("size<1k").expr.unwrap().eval(&f, false), Verdict::No);
        assert_eq!(q("size:2k").expr.unwrap().eval(&f, false), Verdict::Yes);
        assert_eq!(q("tag:*").expr.unwrap().eval(&f, false), Verdict::Yes);
        let untagged = md(2048, now(), &[]);
        let u = cand("b.txt", EntryKind::File, Some(&untagged));
        assert_eq!(q("tag:*").expr.unwrap().eval(&u, false), Verdict::No);
        // A category holds the tags within it, not the other way.
        let nested = md(2048, now(), &["Places/France/Paris"]);
        let n = cand("c.jpg", EntryKind::File, Some(&nested));
        for (query, verdict) in [
            ("tag:places", Verdict::Yes),
            ("tag:Places/France", Verdict::Yes),
            ("tag:Places/France/Paris", Verdict::Yes),
            ("tag:Paris", Verdict::No),
            ("tag:Place", Verdict::No),
            ("tag:Places/France/Paris/Louvre", Verdict::No),
        ] {
            assert_eq!(q(query).expr.unwrap().eval(&n, false), verdict, "{query}");
        }
        assert_eq!(q("size:1k..3k").expr.unwrap().eval(&f, false), Verdict::Yes);
        assert_eq!(q("modified<7d").expr.unwrap().eval(&f, false), Verdict::Yes);
        assert_eq!(q("modified>7d").expr.unwrap().eval(&f, false), Verdict::No);
        assert_eq!(
            q("modified:2026-09").expr.unwrap().eval(&f, false),
            Verdict::Yes
        );
        assert_eq!(
            q("modified:2026-08").expr.unwrap().eval(&f, false),
            Verdict::No
        );
        assert_eq!(
            q("modified>2026-09-01").expr.unwrap().eval(&f, false),
            Verdict::Yes
        );
        assert_eq!(
            q("modified<2026-09-01").expr.unwrap().eval(&f, false),
            Verdict::No
        );
        assert_eq!(
            q("modified:2026-09-18..2026-09-19")
                .expr
                .unwrap()
                .eval(&f, false),
            Verdict::Yes
        );
        assert_eq!(q("tag:WORK").expr.unwrap().eval(&f, false), Verdict::Yes);
        assert_eq!(q("size<=2k").expr.unwrap().eval(&f, false), Verdict::Yes);
        assert_eq!(q("tag:home").expr.unwrap().eval(&f, false), Verdict::No);
        // AND with an unknown stays unknown; a definite No short-circuits.
        assert_eq!(
            q("a size>1k")
                .expr
                .unwrap()
                .eval(&cand("a.txt", EntryKind::File, None), false),
            Verdict::Unknown
        );
        assert_eq!(
            q("zzz size>1k")
                .expr
                .unwrap()
                .eval(&cand("a.txt", EntryKind::File, None), false),
            Verdict::No
        );
    }

    #[test]
    fn content_matching_reads_files() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("t.txt");
        std::fs::write(&p, "Hello World\nsecond line\n").unwrap();
        assert!(content_matches(
            &p,
            &ContentPat::text("world", false).unwrap()
        ));
        assert!(!content_matches(
            &p,
            &ContentPat::text("world", true).unwrap()
        ));
        assert!(content_matches(
            &p,
            &ContentPat::regex("^second", true).unwrap()
        ));
        let b = tmp.path().join("b.bin");
        std::fs::write(&b, b"Hello\x00World").unwrap();
        assert!(!content_matches(
            &b,
            &ContentPat::text("Hello", false).unwrap()
        ));
    }

    /// A content search tells a file it read from one it could not: past
    /// what it reads, not there; and stops within a file once cancelled
    /// (R2T-1, R2T-2).
    #[test]
    fn content_reading_says_what_it_could_not_read_and_stops_when_cancelled() {
        let tmp = tempfile::tempdir().unwrap();
        let pat = ContentPat::text("zeppelin", false).unwrap();
        let cancel = skwir_core::CancelToken::new();
        let p = tmp.path().join("l'été notes.txt");
        std::fs::write(&p, "a zeppelin\n".repeat(100_000)).unwrap();
        assert_eq!(content_read(&p, &pat, &cancel), Grep::Matched);
        let other = ContentPat::text("dirigeable", false).unwrap();
        assert_eq!(content_read(&p, &other, &cancel), Grep::NotMatched);
        let beyond = tmp.path().join("beyond.log");
        let file = std::fs::File::create(&beyond).unwrap();
        file.set_len(CONTENT_LIMIT + 1).unwrap();
        assert_eq!(content_read(&beyond, &pat, &cancel), Grep::Unread);
        let gone = tmp.path().join("gone.txt");
        assert_eq!(content_read(&gone, &pat, &cancel), Grep::Unread);
        // Cancelled: nothing more is read, not even its first bytes.
        cancel.cancel();
        assert_eq!(content_read(&p, &pat, &cancel), Grep::Unread);
    }

    /// A text file is read as far as the index of contents reads one, a
    /// word near the end of 12 MB found; a line longer than a quick
    /// preview holds is not searched, what came before it is.
    #[test]
    fn content_matching_reads_large_files_line_by_line() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("l'été journal.log");
        let mut text = "rien à signaler\n".repeat(12_000_000 / 17).into_bytes();
        text.extend(b"zeppelin\n");
        std::fs::write(&p, &text).unwrap();
        assert!(content_matches(
            &p,
            &ContentPat::text("zeppelin", false).unwrap()
        ));
        let line = tmp.path().join("one line.txt");
        let mut text = b"before\n".to_vec();
        text.resize(text.len() + usize::try_from(LINE_LIMIT).unwrap() + 1, b'w');
        text.extend(b" zeppelin\n");
        std::fs::write(&line, &text).unwrap();
        assert!(content_matches(
            &line,
            &ContentPat::text("before", false).unwrap()
        ));
        assert!(!content_matches(
            &line,
            &ContentPat::text("zeppelin", false).unwrap()
        ));
    }

    #[test]
    fn a_date_names_its_period() {
        let date = |s| parse_date(s, &Calendar::utc());
        let (a, b) = date("2026-02").unwrap();
        assert_eq!(b - a, 28, "days");
        let (a, b) = date("2024").unwrap();
        assert_eq!(b - a, 366);
        assert_eq!(
            date("2026-12-31"),
            Some((days_from_civil(2026, 12, 31), days_from_civil(2027, 1, 1)))
        );
        assert!(date("2024-02-29").is_some());
        for bad in [
            "2026-13",
            "2026-02-31",
            "2026-02-29",
            "2026-04-31",
            "2026-",
            "2026-05-01-02",
            "1969",
        ] {
            assert!(date(bad).is_none(), "{bad}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_roots_round_trip() {
        use std::os::unix::ffi::OsStrExt;
        let root = Path::new(OsStr::from_bytes(b"/data/caf\xe9 \"x\"\\y"));
        let text = format!("type:file in:{}", quote_os(root.as_os_str()));
        let parsed = q(&text);
        assert_eq!(parsed.root, root);
        assert_eq!(q(&parsed.to_string()).root, root);
        // A name term cannot hold such bytes; the error says where they can go.
        assert!(parse_at("\"\\xff\"", now()).is_err());
        // `\x41` is a byte in quotes, and a literal backslash survives quoting.
        assert_eq!(q("in:\"/\\x41\"").root, Path::new("/A"));
        assert_eq!(
            q(&format!("in:{}", quote("/\\x41"))).root,
            Path::new("/\\x41")
        );
        // Only an unquoted `~` is home.
        assert_eq!(q("in:\"~\"").root, Path::new("~"));
    }

    proptest::proptest! {
        /// Whatever a name contains, quoting it and parsing it back yields
        /// the same name: keywords, dashes, keys, quotes, backslashes.
        #[test]
        fn quote_round_trips(
            s in "(OR|NOT|-|#|in:|name:|content:/|size>|modified<|taken>|~|\"|'|\\\\|\\\\x41|\\\\xff|\\(|\\)| |\t|\n|a|é|\\*|/){1,8}"
        ) {
            let parsed = parse_at(&quote(&s), now()).unwrap();
            let Some(Expr::Term(Term::Name(p))) = parsed.expr else {
                panic!("`{s}` quoted as `{}` is not a name", quote(&s));
            };
            proptest::prop_assert_eq!(&p.text, &s);
            // After a key too, and as an `in:` root.
            let parsed = parse_at(&format!("name:{}", quote(&s)), now()).unwrap();
            let Some(Expr::Term(Term::Name(p))) = parsed.expr else { panic!() };
            proptest::prop_assert_eq!(&p.text, &s);
            let root = format!("/{s}");
            let parsed = parse_at(&format!("x in:{}", quote(&root)), now()).unwrap();
            proptest::prop_assert_eq!(parsed.root, PathBuf::from(&root));
        }

        #[test]
        fn quote_round_trips_any_text(s in "\\PC{1,12}") {
            let parsed = parse_at(&quote(&s), now()).unwrap();
            let Some(Expr::Term(Term::Name(p))) = parsed.expr else {
                panic!("`{s}` quoted as `{}` is not a name", quote(&s));
            };
            proptest::prop_assert_eq!(&p.text, &s);
        }
    }
}
