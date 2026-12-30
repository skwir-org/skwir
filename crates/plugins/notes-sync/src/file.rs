//! A notes file (ADR-181, 3): UTF-8 JSON Lines, a first line saying what
//! it is and its version, then one line a file with notes, its path
//! relative to the folder (`/` between names, in NFC), sorted by path so
//! that two machines changing different files make a change git merges.
//! A field Skwir does not know is kept as read.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use skwir_core::words;
use skwir_core::words::Words;
use unicode_normalization::UnicodeNormalization as _;

/// The first line's field, whose value is the version.
const HEADER: &str = "skwir-notes";
/// The version Skwir writes, and the newest it writes over.
pub(crate) const VERSION: u64 = 1;

/// One file's notes, as a notes file keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Line {
    pub tags: Vec<String>,
    /// From 1 to 10, half stars, as Skwir's notes are.
    pub rating: Option<u64>,
    pub comment: Option<String>,
    /// What another version wrote that this one does not know, kept.
    pub rest: Map<String, Value>,
}

impl Line {
    /// Whether it says nothing of its file: no line is written for it.
    pub(crate) fn is_empty(&self) -> bool {
        self.tags.is_empty() && self.rating.is_none() && self.comment.is_none()
    }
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
    for (at, text) in lines {
        let mut fields: Map<String, Value> = serde_json::from_str(text).map_err(|_| wrong(at))?;
        let Some(Value::String(path)) = fields.remove("path") else {
            return Err(wrong(at));
        };
        let tags = match fields.remove("tags") {
            None => Vec::new(),
            Some(Value::Array(tags)) => tags
                .into_iter()
                .map(|t| match t {
                    Value::String(t) => Ok(t),
                    _ => Err(wrong(at)),
                })
                .collect::<Result<_, _>>()?,
            Some(_) => return Err(wrong(at)),
        };
        let rating = match fields.remove("rating") {
            None | Some(Value::Null) => None,
            Some(Value::Number(n)) => Some(
                n.as_u64()
                    .filter(|r| (1..=skwir_core::notes::RATING_MAX).contains(r))
                    .ok_or_else(|| wrong(at))?,
            ),
            Some(_) => return Err(wrong(at)),
        };
        let comment = match fields.remove("comment") {
            None | Some(Value::Null) => None,
            Some(Value::String(c)) => Some(c),
            Some(_) => return Err(wrong(at)),
        };
        file.lines.insert(
            key(&path),
            Line {
                tags,
                rating,
                comment,
                rest: fields,
            },
        );
    }
    Ok(file)
}

/// The text of a notes file: its first line, then its lines by path, each
/// field in one order, what another version wrote after Skwir's own.
pub(crate) fn write(file: &NotesFile) -> String {
    let json = |value: &Value| serde_json::to_string(value).unwrap_or_default();
    let rest = |map: &Map<String, Value>| -> String {
        let mut keys: Vec<&String> = map.keys().collect();
        keys.sort();
        keys.into_iter().fold(String::new(), |mut out, k| {
            use std::fmt::Write as _;
            let _ = write!(
                out,
                ",{}:{}",
                json(&Value::String(k.clone())),
                json(&map[k])
            );
            out
        })
    };
    let mut out = format!(
        "{{{}:{}{}}}\n",
        json(&Value::String(HEADER.into())),
        file.version,
        rest(&file.header)
    );
    for (path, line) in &file.lines {
        if line.is_empty() && line.rest.is_empty() {
            continue;
        }
        let mut fields = format!("{{\"path\":{}", json(&Value::String(path.clone())));
        if !line.tags.is_empty() {
            let tags = Value::Array(line.tags.iter().cloned().map(Value::String).collect());
            fields = format!("{fields},\"tags\":{}", json(&tags));
        }
        if let Some(rating) = line.rating {
            fields = format!("{fields},\"rating\":{rating}");
        }
        if let Some(comment) = &line.comment {
            fields = format!(
                "{fields},\"comment\":{}",
                json(&Value::String(comment.clone()))
            );
        }
        out = format!("{out}{fields}{}}}\n", rest(&line.rest));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_reads_back_as_written_its_unknown_fields_kept() {
        let text = concat!(
            "{\"skwir-notes\":1,\"made_by\":\"x\"}\n",
            "{\"path\":\"b/é.jpg\",\"tags\":[\"alps\",\"Été\"],\"rating\":8,\"comment\":\"a \\\"b\\\"\",\"later\":[1]}\n",
            "\n",
            "{\"path\":\"a.txt\",\"comment\":\"line\\nnext\"}\n",
        );
        let file = parse(text.as_bytes()).unwrap();
        assert_eq!(file.version, 1);
        assert_eq!(file.lines.len(), 2);
        let line = &file.lines["b/é.jpg"];
        assert_eq!(line.tags, ["alps", "Été"]);
        assert_eq!(line.rating, Some(8));
        assert_eq!(line.comment.as_deref(), Some("a \"b\""));
        assert!(line.rest.contains_key("later"));
        let again = parse(write(&file).as_bytes()).unwrap();
        assert_eq!(again, file);
        // Sorted by path, the header first.
        let written = write(&file);
        let order: Vec<&str> = written.lines().collect();
        assert!(order[0].starts_with("{\"skwir-notes\":1"));
        assert!(order[1].contains("a.txt") && order[2].contains("b/"));
    }

    #[test]
    fn a_mac_s_name_finds_the_same_line() {
        let nfd = "e\u{301}t\u{e9}.jpg";
        let text = format!("{{\"skwir-notes\":1}}\n{{\"path\":\"{nfd}\",\"tags\":[\"a\"]}}\n");
        let file = parse(text.as_bytes()).unwrap();
        assert!(file.lines.contains_key(&key("\u{e9}t\u{e9}.jpg")));
    }

    #[test]
    fn what_is_not_a_notes_file_is_refused_and_nothing_is_empty() {
        assert!(parse(b"").unwrap().lines.is_empty());
        assert!(parse(b"{\"other\":1}\n").is_err());
        assert!(parse(b"{\"skwir-notes\":1}\n{\"tags\":[\"a\"]}\n").is_err());
        assert!(parse(b"{\"skwir-notes\":1}\n{\"path\":\"a\",\"rating\":11}\n").is_err());
        assert!(parse(b"{\"skwir-notes\":1}\nnot json\n").is_err());
        assert!(parse(&[0xff, 0xfe]).is_err());
    }
}
