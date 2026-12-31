//! A notes file (ADR-181, 3), one machine's for one folder: UTF-8 JSON
//! Lines, a first line saying what it is, its version, the folder's name
//! and the machine, then one line a file with notes, its path relative to
//! the folder (`/` between names, in NFC), sorted by path. Each tag, the
//! rating and the comment stand beside the time they were last changed, a
//! removal written as one: what a line does not say was never told, and
//! removes nothing. A field Skwir does not know is kept as read.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use skwir_core::words;
use skwir_core::words::Words;
use unicode_normalization::UnicodeNormalization as _;

/// The first line's field, whose value is the version.
const HEADER: &str = "skwir-notes";
/// The name of the folder whose notes it holds, and the machine's.
const FOLDER: &str = "folder";
const MACHINE: &str = "machine";
/// The version Skwir writes, and the newest it writes over.
pub(crate) const VERSION: u64 = 1;
/// The latest time written: what JSON's readers hold exactly.
const TIME_MAX: u64 = (1 << 53) - 1;

/// A note and when it was last changed, in milliseconds since 1970: of
/// two, the later stands. Compared in that order, and by value where both
/// say the same time, so that every machine keeps the same one whatever
/// the order it reads them in.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Stamped<T> {
    pub at: u64,
    /// `None`: removed, or never given (`at` 0).
    pub value: Option<T>,
}

impl<T> Default for Stamped<T> {
    fn default() -> Self {
        Stamped { at: 0, value: None }
    }
}

impl<T> Stamped<T> {
    /// `value`, changed at `at`, and after `known`: a change made knowing
    /// another is later than it, whatever the clocks say.
    pub(crate) fn changed(value: Option<T>, at: u64, known: u64) -> Self {
        Stamped {
            at: at.max(known.saturating_add(1)).min(TIME_MAX),
            value,
        }
    }
}

/// A tag, as spelled, and whether the file has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tag {
    pub name: String,
    pub given: Stamped<()>,
}

/// One file's notes, as a notes file keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Line {
    /// By the tag as tags are compared ([`folded`]).
    pub tags: BTreeMap<String, Tag>,
    /// From 1 to 10, half stars, as Skwir's notes are.
    pub rating: Stamped<u64>,
    pub comment: Stamped<String>,
    /// What another version wrote that this one does not know, kept.
    pub rest: Map<String, Value>,
}

/// What a file's notes are, their times aside: as its stores hold them.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
        self.tags.is_empty() && self.rating.at == 0 && self.comment.at == 0 && self.rest.is_empty()
    }

    /// When the last of its notes was changed.
    pub(crate) fn latest(&self) -> u64 {
        let tags = self.tags.values().map(|tag| tag.given.at);
        tags.chain([self.rating.at, self.comment.at])
            .max()
            .unwrap_or(0)
    }

    /// Take what `other` says of the same file, the later of each: another
    /// machine's line, or a second one of the same path. Taken in any
    /// order, any number of times, the same is said.
    pub(crate) fn take(&mut self, other: Line) {
        for (key, tag) in other.tags {
            match self.tags.entry(key) {
                std::collections::btree_map::Entry::Vacant(at) => {
                    at.insert(tag);
                }
                std::collections::btree_map::Entry::Occupied(mut at) => {
                    // Said alike, one spelling whichever is read first.
                    let known = at.get();
                    if (&tag.given, &tag.name) > (&known.given, &known.name) {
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
    /// The name every machine gives the folder.
    pub folder: String,
    /// The machine whose file it is.
    pub machine: String,
    /// What the first line holds besides, kept.
    pub header: Map<String, Value>,
    /// Each file's line, by its path.
    pub lines: BTreeMap<String, Line>,
}

impl Default for NotesFile {
    fn default() -> Self {
        NotesFile {
            version: VERSION,
            folder: String::new(),
            machine: String::new(),
            header: Map::new(),
            lines: BTreeMap::new(),
        }
    }
}

impl NotesFile {
    /// Take what `lines` say, the later of each note.
    pub(crate) fn take(&mut self, lines: BTreeMap<String, Line>) {
        for (key, line) in lines {
            self.lines.entry(key).or_default().take(line);
        }
    }
}

/// A path as a notes file keeps it: NFC, so that a Mac's name (NFD) and
/// another system's find the same line.
pub(crate) fn key(path: &str) -> String {
    path.nfc().collect()
}

/// The longest path of a line kept, in bytes: Windows' longest.
const LONGEST_PATH: usize = 32_767;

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
    let mut said = |field| match header.remove(field) {
        Some(Value::String(said)) => said,
        _ => String::new(),
    };
    let mut file = NotesFile {
        version,
        folder: said(FOLDER),
        machine: said(MACHINE),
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
        // No system has such a path: what another machine wrote is not
        // trusted to be one.
        if path.len() > LONGEST_PATH {
            continue;
        }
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
            for (name, at) in tags {
                let at = at.as_i64().filter(|at| *at != 0)?;
                let given = Stamped {
                    at: at.unsigned_abs(),
                    value: (at > 0).then_some(()),
                };
                if name.trim().is_empty() || given.at > TIME_MAX {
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
        line.rating = stamped(rating)?;
        let range = 1..=skwir_core::notes::RATING_MAX;
        if line.rating.value.is_some_and(|r| !range.contains(&r)) {
            return None;
        }
    }
    if let Some(comment) = fields.remove("comment") {
        line.comment = stamped(comment)?;
    }
    line.rest = fields;
    Some((key(&path), line))
}

/// `[value, time]`, the value null where it was removed.
fn stamped<T: serde::de::DeserializeOwned>(value: Value) -> Option<Stamped<T>> {
    let (value, at): (Option<T>, u64) = serde_json::from_value(value).ok()?;
    (1..=TIME_MAX)
        .contains(&at)
        .then_some(Stamped { at, value })
}

/// The text of a notes file: its first line, then its lines by path, each
/// field in one order, what another version wrote after Skwir's own.
pub(crate) fn write(file: &NotesFile) -> String {
    let mut out = String::new();
    let mut first = Object::begun(&mut out);
    first.field(HEADER, &file.version);
    for (field, said) in [(FOLDER, &file.folder), (MACHINE, &file.machine)] {
        if !said.is_empty() {
            first.field(field, said);
        }
    }
    first.rest(&file.header);
    first.end();
    for (path, line) in &file.lines {
        if line.is_empty() {
            continue;
        }
        let mut fields = Object::begun(&mut out);
        fields.field("path", path);
        if !line.tags.is_empty() {
            // 2^53 at most is held exactly either way.
            let tags: BTreeMap<&str, i64> = line
                .tags
                .values()
                .map(|tag| {
                    let at = i64::try_from(tag.given.at).unwrap_or(i64::MAX);
                    let given = tag.given.value.is_some();
                    (tag.name.as_str(), if given { at } else { -at })
                })
                .collect();
            fields.field("tags", &tags);
        }
        if line.rating.at > 0 {
            fields.field("rating", &(&line.rating.value, line.rating.at));
        }
        if line.comment.at > 0 {
            fields.field("comment", &(&line.comment.value, line.comment.at));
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
            "{\"skwir-notes\":1,\"folder\":\"Été\",\"machine\":\"m-1\",\"made_by\":\"x\"}\n",
            "{\"path\":\"b/é.jpg\",\"tags\":{\"alps\":1,\"old\":-2,\"Été\":3},\"rating\":[8,1],\"comment\":[\"a \\\"b\\\"\",2],\"later\":[1]}\n",
            "\n",
            "{\"path\":\"a.txt\",\"rating\":[null,4],\"comment\":[\"line\\nnext\",1]}\n",
        );
        let file = parse(text.as_bytes()).unwrap();
        assert_eq!(file.version, 1);
        assert_eq!((&*file.folder, &*file.machine), ("Été", "m-1"));
        assert_eq!(file.lines.len(), 2);
        let line = &file.lines["b/é.jpg"];
        let values = line.values();
        assert_eq!(values.tags, ["alps", "Été"], "a tag removed is none");
        assert_eq!(values.rating, Some(8));
        assert_eq!(values.comment.as_deref(), Some("a \"b\""));
        assert_eq!(line.tags["old"].given.at, 2);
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

    /// A tool that merges two files may keep both lines of one path.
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
                rating: Stamped::changed(Some(i % 10 + 1), 1, 0),
                ..Line::default()
            };
            file.lines.insert(format!("folder/{i:06}.jpg"), line);
        }
        let begun = std::time::Instant::now();
        assert_eq!(parse(write(&file).as_bytes()).unwrap(), file);
        assert!(begun.elapsed() < std::time::Duration::from_secs(20));
    }
}
