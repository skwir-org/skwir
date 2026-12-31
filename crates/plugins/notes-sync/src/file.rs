//! A notes file (ADR-181, 3): UTF-8 JSON Lines, a first line saying what
//! it is and its version, then one line a file with notes, its path
//! relative to the folder (`/` between names, in NFC), sorted by path so
//! that two machines changing different files make a change git merges.
//! Each tag, the rating and the comment stand beside how many times they
//! were changed, a removal written as one: what a line does not say was
//! never told, and removes nothing. A field Skwir does not know is kept as
//! read.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use skwir_core::words;
use skwir_core::words::Words;
use unicode_normalization::UnicodeNormalization as _;

/// The first line's field, whose value is the version.
const HEADER: &str = "skwir-notes";
/// The version Skwir writes, and the newest it writes over.
pub(crate) const VERSION: u64 = 1;
/// The most times a note is counted changed: what JSON's readers hold
/// exactly.
const CHANGES_MAX: u64 = (1 << 53) - 1;

/// A note and how many times it was changed: of two, the one changed more
/// is the later. Compared in that order, and by value where both were
/// changed as often on machines that did not meet, so that every machine
/// keeps the same one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Counted<T> {
    pub changes: u64,
    /// `None`: removed, or never given (`changes` 0).
    pub value: Option<T>,
}

impl<T> Default for Counted<T> {
    fn default() -> Self {
        Counted {
            changes: 0,
            value: None,
        }
    }
}

impl<T> Counted<T> {
    /// `value`, changed once more than the most changed of `of`.
    pub(crate) fn changed(value: Option<T>, of: [u64; 2]) -> Self {
        Counted {
            changes: (of[0].max(of[1]) + 1).min(CHANGES_MAX),
            value,
        }
    }
}

/// A tag, as spelled, and whether the file has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tag {
    pub name: String,
    pub given: Counted<()>,
}

/// One file's notes, as a notes file keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Line {
    /// By the tag as tags are compared ([`folded`]).
    pub tags: BTreeMap<String, Tag>,
    /// From 1 to 10, half stars, as Skwir's notes are.
    pub rating: Counted<u64>,
    pub comment: Counted<String>,
    /// What another version wrote that this one does not know, kept.
    pub rest: Map<String, Value>,
}

/// What a file's notes are, their changes aside: as its stores hold them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Values {
    pub tags: Vec<String>,
    pub rating: Option<u64>,
    pub comment: Option<String>,
}

impl Values {
    pub(crate) fn is_empty(&self) -> bool {
        self.tags.is_empty() && self.rating.is_none() && self.comment.is_none()
    }

    /// Whether it has the tag `folded`.
    pub(crate) fn has(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| folded(t) == tag)
    }
}

impl Line {
    /// The notes it says the file has now.
    pub(crate) fn values(&self) -> Values {
        Values {
            tags: self
                .tags
                .values()
                .filter(|tag| tag.given.value.is_some())
                .map(|tag| tag.name.clone())
                .collect(),
            rating: self.rating.value,
            comment: self.comment.value.clone(),
        }
    }

    /// Whether it says nothing at all: no line is written for it. One
    /// saying that a note was removed says something.
    pub(crate) fn is_empty(&self) -> bool {
        self.tags.is_empty()
            && self.rating.changes == 0
            && self.comment.changes == 0
            && self.rest.is_empty()
    }

    /// Take what `other` says of the same file, the later of each: two
    /// lines of one path, as a merge keeping both sides leaves them.
    pub(crate) fn take(&mut self, other: Line) {
        for (key, tag) in other.tags {
            match self.tags.entry(key) {
                std::collections::btree_map::Entry::Vacant(at) => {
                    at.insert(tag);
                }
                std::collections::btree_map::Entry::Occupied(mut at) => {
                    if tag.given > at.get().given {
                        at.insert(tag);
                    }
                }
            }
        }
        if other.rating > self.rating {
            self.rating = other.rating;
        }
        if other.comment > self.comment {
            self.comment = other.comment;
        }
        for (key, value) in other.rest {
            self.rest.entry(key).or_insert(value);
        }
    }
}

/// A tag as tags are compared: case aside.
pub(crate) fn folded(tag: &str) -> String {
    tag.to_lowercase()
}

/// A notes file read, or to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NotesFile {
    pub version: u64,
    /// What the first line holds besides the version, kept.
    pub header: Map<String, Value>,
    /// Each file's line, by its path.
    pub lines: BTreeMap<String, Line>,
}

impl Default for NotesFile {
    fn default() -> Self {
        NotesFile {
            version: VERSION,
            header: Map::new(),
            lines: BTreeMap::new(),
        }
    }
}

/// A path as a notes file keeps it: NFC, so that a Mac's name (NFD) and
/// another system's find the same line.
pub(crate) fn key(path: &str) -> String {
    path.nfc().collect()
}

/// Read a notes file's bytes; none at all is an empty file.
///
/// # Errors
/// Bytes that are not one: what is wrong, and on which line.
pub(crate) fn parse(bytes: &[u8]) -> Result<NotesFile, Words> {
    let text = std::str::from_utf8(bytes).map_err(|_| {
        words!(
            notes_sync_not_utf8 = "it is not UTF-8 text",
            note = "Why a notes file could not be read, after its path and a colon."
        )
    })?;
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty());
    let Some((_, first)) = lines.next() else {
        return Ok(NotesFile::default());
    };
    let wrong = |at: usize| {
        words!(
            notes_sync_wrong_line = "line { $line } is not a file's notes",
            line = at + 1,
            note = "Why a notes file could not be read, after its path and a colon. line: its number, from 1."
        )
    };
    let mut header: Map<String, Value> = serde_json::from_str(first).map_err(|_| wrong(0))?;
    let version = header
        .remove(HEADER)
        .and_then(|v| v.as_u64())
        .ok_or_else(|| {
            words!(
                notes_sync_no_header = "it is not a notes file of Skwir's",
                note = "Why a file named as a folder's notes file could not be read, after its path and a colon: its first line does not say it is one."
            )
        })?;
    let mut file = NotesFile {
        version,
        header,
        lines: BTreeMap::new(),
    };
    // A later version's lines may be of another shape: it is refused by
    // its version, never by a line.
    if version > VERSION {
        return Ok(file);
    }
    for (at, text) in lines {
        let (path, line) = line_from(text).ok_or_else(|| wrong(at))?;
        file.lines.entry(path).or_default().take(line);
    }
    Ok(file)
}

/// One file's line read: its path and its notes, `None` for what is none.
fn line_from(text: &str) -> Option<(String, Line)> {
    let mut fields: Map<String, Value> = serde_json::from_str(text).ok()?;
    let Some(Value::String(path)) = fields.remove("path") else {
        return None;
    };
    let mut line = Line::default();
    match fields.remove("tags") {
        None => {}
        Some(Value::Object(tags)) => {
            for (name, changes) in tags {
                let changes = changes.as_i64().filter(|n| *n != 0)?;
                let given = Counted {
                    changes: changes.unsigned_abs(),
                    value: (changes > 0).then_some(()),
                };
                if name.trim().is_empty() || given.changes > CHANGES_MAX {
                    return None;
                }
                // Two spellings of one tag: the later.
                let mut alone = Line::default();
                alone.tags.insert(folded(&name), Tag { name, given });
                line.take(alone);
            }
        }
        Some(_) => return None,
    }
    if let Some(rating) = fields.remove("rating") {
        line.rating = counted(rating)?;
        let range = 1..=skwir_core::notes::RATING_MAX;
        if line.rating.value.is_some_and(|r| !range.contains(&r)) {
            return None;
        }
    }
    if let Some(comment) = fields.remove("comment") {
        line.comment = counted(comment)?;
    }
    line.rest = fields;
    Some((key(&path), line))
}

/// `[value, changes]`, the value null where it was removed.
fn counted<T: serde::de::DeserializeOwned>(value: Value) -> Option<Counted<T>> {
    let (value, changes): (Option<T>, u64) = serde_json::from_value(value).ok()?;
    (1..=CHANGES_MAX)
        .contains(&changes)
        .then_some(Counted { changes, value })
}

/// The text of a notes file: its first line, then its lines by path, each
/// field in one order, what another version wrote after Skwir's own.
pub(crate) fn write(file: &NotesFile) -> String {
    let mut out = String::new();
    let mut first = Object::begun(&mut out);
    first.field(HEADER, &file.version);
    first.rest(&file.header);
    first.end();
    for (path, line) in &file.lines {
        if line.is_empty() {
            continue;
        }
        let mut fields = Object::begun(&mut out);
        fields.field("path", path);
        if !line.tags.is_empty() {
            // A count of 2^53 at most is held exactly either way.
            let tags: BTreeMap<&str, i64> = line
                .tags
                .values()
                .map(|tag| {
                    let changes = i64::try_from(tag.given.changes).unwrap_or(i64::MAX);
                    let given = tag.given.value.is_some();
                    (tag.name.as_str(), if given { changes } else { -changes })
                })
                .collect();
            fields.field("tags", &tags);
        }
        if line.rating.changes > 0 {
            fields.field("rating", &(&line.rating.value, line.rating.changes));
        }
        if line.comment.changes > 0 {
            fields.field("comment", &(&line.comment.value, line.comment.changes));
        }
        fields.rest(&line.rest);
        fields.end();
    }
    out
}

/// A JSON object written on one line at the end of a text, its fields in
/// the order given.
struct Object<'a> {
    out: &'a mut String,
    empty: bool,
}

impl<'a> Object<'a> {
    fn begun(out: &'a mut String) -> Self {
        out.push('{');
        Object { out, empty: true }
    }

    fn field(&mut self, name: &str, value: &impl serde::Serialize) {
        if !std::mem::take(&mut self.empty) {
            self.out.push(',');
        }
        // Strings, numbers and maps of them: always JSON.
        self.out
            .push_str(&serde_json::to_string(name).unwrap_or_default());
        self.out.push(':');
        self.out
            .push_str(&serde_json::to_string(value).unwrap_or_default());
    }

    fn rest(&mut self, fields: &Map<String, Value>) {
        let sorted: BTreeMap<&String, &Value> = fields.iter().collect();
        for (name, value) in sorted {
            self.field(name, value);
        }
    }

    fn end(self) {
        self.out.push_str("}\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_reads_back_as_written_its_unknown_fields_kept() {
        let text = concat!(
            "{\"skwir-notes\":1,\"made_by\":\"x\"}\n",
            "{\"path\":\"b/é.jpg\",\"tags\":{\"alps\":1,\"old\":-2,\"Été\":3},\"rating\":[8,1],\"comment\":[\"a \\\"b\\\"\",2],\"later\":[1]}\n",
            "\n",
            "{\"path\":\"a.txt\",\"rating\":[null,4],\"comment\":[\"line\\nnext\",1]}\n",
        );
        let file = parse(text.as_bytes()).unwrap();
        assert_eq!(file.version, 1);
        assert_eq!(file.lines.len(), 2);
        let line = &file.lines["b/é.jpg"];
        let values = line.values();
        assert_eq!(values.tags, ["alps", "Été"], "a tag removed is none");
        assert_eq!(values.rating, Some(8));
        assert_eq!(values.comment.as_deref(), Some("a \"b\""));
        assert_eq!(line.tags["old"].given.changes, 2);
        assert!(line.rest.contains_key("later"));
        // Sorted by path, the header first, the blank line gone.
        let lines: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(
            write(&file).lines().collect::<Vec<_>>(),
            [lines[0], lines[2], lines[1]]
        );
        assert_eq!(parse(write(&file).as_bytes()).unwrap(), file);
    }

    #[test]
    fn a_mac_s_name_finds_the_same_line() {
        let nfd = "e\u{301}t\u{e9}.jpg";
        let text = format!("{{\"skwir-notes\":1}}\n{{\"path\":\"{nfd}\",\"tags\":{{\"a\":1}}}}\n");
        let file = parse(text.as_bytes()).unwrap();
        assert!(file.lines.contains_key(&key("\u{e9}t\u{e9}.jpg")));
    }

    /// git's union merge keeps both machines' lines of one file.
    #[test]
    fn two_lines_of_one_file_are_the_later_of_each() {
        let text = concat!(
            "{\"skwir-notes\":1}\n",
            "{\"path\":\"a\",\"tags\":{\"x\":1,\"y\":-2},\"rating\":[4,3]}\n",
            "{\"path\":\"a\",\"tags\":{\"X\":-2,\"y\":1,\"z\":1},\"rating\":[8,2]}\n",
        );
        let values = parse(text.as_bytes()).unwrap().lines["a"].values();
        assert_eq!(values.tags, ["z"]);
        assert_eq!(values.rating, Some(4));
    }

    #[test]
    fn what_is_not_a_notes_file_is_refused_and_nothing_is_empty() {
        assert!(parse(b"").unwrap().lines.is_empty());
        assert!(parse(b"{\"other\":1}\n").is_err());
        assert!(parse(&[0xff, 0xfe]).is_err());
        for line in [
            "not json",
            "{\"tags\":{\"a\":1}}",
            "{\"path\":\"a\",\"tags\":[\"a\"]}",
            "{\"path\":\"a\",\"tags\":{\"a\":0}}",
            "{\"path\":\"a\",\"tags\":{\"a\":9223372036854775807}}",
            "{\"path\":\"a\",\"rating\":8}",
            "{\"path\":\"a\",\"rating\":[11,1]}",
            "{\"path\":\"a\",\"rating\":[8,0]}",
        ] {
            let text = format!("{{\"skwir-notes\":1}}\n{line}\n");
            assert!(parse(text.as_bytes()).is_err(), "{line}");
        }
    }

    /// Linear in its lines: a hundred thousand are written in well under
    /// the minutes copying the text for each took.
    #[test]
    fn a_large_file_is_written_and_read_quickly() {
        let mut file = NotesFile::default();
        for i in 0..100_000 {
            let line = Line {
                rating: Counted::changed(Some(i % 10 + 1), [0, 0]),
                ..Line::default()
            };
            file.lines.insert(format!("folder/{i:06}.jpg"), line);
        }
        let begun = std::time::Instant::now();
        assert_eq!(parse(write(&file).as_bytes()).unwrap(), file);
        assert!(begun.elapsed() < std::time::Duration::from_secs(20));
    }
}
