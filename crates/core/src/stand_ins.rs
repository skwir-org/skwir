//! The names of the files that stand for a folder ([`StandIns`]): its
//! preview shows the first it holds (the UI's), and its cover in the grid
//! is the first that is a picture (ADR-177, the thumbnails plugin's): one
//! list, two readers, so its matcher is core's.

use std::sync::Arc;

use crate::settings::Settings;

/// The setting holding the names, the UI's (Settings › Views › Previews).
pub const KEY: &str = "ui.folder_preview_names";
/// [`KEY`]'s records to start with: READMEs as forges show them, then the
/// covers music players and the desktops' file managers read.
pub const DEFAULT: [&str; 8] = [
    "README.md",
    "README.org",
    "README.rst",
    "README.txt",
    "README",
    "cover.*",
    "folder.*",
    ".folder.*",
];

/// The names of the files that stand for a folder in its preview
/// ([`KEY`], a list of records each a `name`): a README,
/// an album's or a photo folder's cover, or any name the user lists. In
/// the order they are looked for, letter case ignored, `*` standing for any
/// run of characters (`cover.*`). A name without one is found through a
/// map, so a long list costs a folder's read only its patterns.
#[derive(Clone, Debug)]
pub struct StandIns(Arc<Wanted>);

#[derive(Debug)]
struct Wanted {
    /// The names as listed, lowered (`lowered`): what two lists are told
    /// apart by.
    names: Vec<String>,
    /// The names without a `*`, to their place in the list, the first
    /// place of one listed twice.
    exact: std::collections::HashMap<String, usize>,
    /// The names with one, with their places, in the list's order.
    patterns: Vec<(usize, String)>,
}

impl PartialEq for StandIns {
    fn eq(&self, other: &Self) -> bool {
        self.0.names == other.0.names
    }
}

impl Eq for StandIns {}

impl StandIns {
    /// The names given, in their order, an empty one passed over; `None`
    /// when none is left.
    pub fn of_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let names: Vec<String> = names
            .into_iter()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(lowered)
            .collect();
        if names.is_empty() {
            return None;
        }
        let mut exact = std::collections::HashMap::with_capacity(names.len());
        let mut patterns = Vec::new();
        for (at, name) in names.iter().enumerate() {
            if name.contains('*') {
                patterns.push((at, name.clone()));
            } else {
                exact.entry(name.clone()).or_insert(at);
            }
        }
        Some(Self(Arc::new(Wanted {
            names,
            exact,
            patterns,
        })))
    }

    /// The names a setting's records hold, as the dialog's text says them
    /// (JSON, `SettingSpec::format_value`): each record's `name`.
    pub fn of_records(text: &str) -> Option<Self> {
        let records: Vec<serde_json::Value> = serde_json::from_str(text).unwrap_or_default();
        Self::of_names(
            records
                .iter()
                .filter_map(|record| record.get("name")?.as_str()),
        )
    }

    /// The names the setting holds now, its default where none was set.
    pub fn of_settings(settings: &Settings) -> Option<Self> {
        settings.text(KEY).map_or_else(
            || Self::of_names(DEFAULT),
            |records| Self::of_records(&records),
        )
    }

    /// Whether none is listed: never, as an empty list is `None`.
    pub fn is_empty(&self) -> bool {
        self.0.names.is_empty()
    }

    /// How many names are listed: the places `rank` gives are below it.
    pub fn len(&self) -> usize {
        self.0.names.len()
    }

    /// The first place among the names that `name`, lowered (`lowered`),
    /// takes, the first being 0: `None` when it is none of them. Only the
    /// patterns before the name it is, if any, are tried.
    pub fn rank(&self, name: &str) -> Option<usize> {
        let exact = self.0.exact.get(name).copied();
        let before = exact.unwrap_or(usize::MAX);
        self.0
            .patterns
            .iter()
            .take_while(|(at, _)| *at < before)
            .find(|(_, pattern)| name_matches(pattern, name))
            .map(|(at, _)| *at)
            .or(exact)
    }
}

/// `name` in lower case, letter by letter: what a listed name and a file's
/// are compared in, so both are lowered alike (`İ` and `ΑΣ` included).
pub fn lowered(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    lowered_into(name, &mut out);
    out
}

/// `lowered`, into a buffer kept for every name of a folder's read.
pub fn lowered_into(name: &str, out: &mut String) {
    out.clear();
    out.extend(name.chars().flat_map(char::to_lowercase));
}

/// Whether `name` is the name `pattern` gives, its `*` standing for any run
/// of characters (none included); both lowered (`lowered`). Compared byte
/// by byte, which UTF-8 allows: a byte after a `*` starts a character, so
/// none of a character's continuation bytes is ever taken for it. Greedy,
/// stepping back only to the last `*`: at worst the pattern's length times
/// the name's, for the few patterns a list holds.
pub fn name_matches(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.as_bytes(), name.as_bytes());
    let (mut p, mut n) = (0, 0);
    // The last `*` seen, and where in the name it was tried from.
    let mut star: Option<(usize, usize)> = None;
    while n < name.len() {
        if p < pattern.len() && pattern[p] == b'*' {
            star = Some((p, n));
            p += 1;
        } else if p < pattern.len() && pattern[p] == name[n] {
            p += 1;
            n += 1;
        } else if let Some((at, from)) = star {
            // The `*` takes one more byte.
            p = at + 1;
            n = from + 1;
            star = Some((at, from + 1));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == b'*')
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder's file is found by its names in their order, letter case
    /// ignored, `*` taking any run of characters, none included.
    #[test]
    fn a_folder_s_file_is_found_by_its_names_in_their_order() {
        let matches = |pattern: &str, name: &str| name_matches(&lowered(pattern), &lowered(name));
        assert!(matches("readme.md", "README.md"));
        assert!(matches("README.md", "ReadMe.MD"));
        assert!(!matches("readme.md", "README.md.bak"));
        assert!(!matches("readme", "README.md"), "a name, not a prefix");
        assert!(matches("cover.*", "Cover.jpg"));
        assert!(matches("cover.*", "cover."), "a run of none");
        assert!(!matches("cover.*", "covers.jpg"));
        assert!(matches("*.nfo", "Album (2001).nfo"));
        assert!(matches("a*b*c", "aXbYbZc"), "steps back to the last star");
        assert!(!matches("a*b*c", "aXbYbZ"));
        assert!(matches("léame", "LÉAME"), "letter case beyond ASCII");
        // Lowered letter by letter, both alike: a final capital sigma, which
        // a whole string lowers to ς, is the same σ in each.
        assert!(matches("ΑΣ.md", "ΑΣ.md"));
        assert!(matches("İNDEX.html", "İndex.HTML"));
        assert!(matches("*", ""));
        // A star takes whole characters: what follows it starts one.
        assert!(matches("*é", "aéé"));
        assert!(!matches("*é.md", "ae.md"));
        let names = StandIns::of_names([" README.md ", "", "cover.*", "*.md"]).unwrap();
        assert_eq!(names.len(), 3);
        assert_eq!(names.rank("readme.md"), Some(0));
        assert_eq!(names.rank("cover.png"), Some(1));
        assert_eq!(names.rank("notes.md"), Some(2));
        assert_eq!(names.rank("notes.txt"), None);
        // A pattern before the name it is comes first; one after, not.
        let names = StandIns::of_names(["*.md", "README.md"]).unwrap();
        assert_eq!(names.rank("readme.md"), Some(0));
        assert!(
            StandIns::of_names([" ", ""]).is_none(),
            "no names: nothing looked for"
        );
        // The setting's records, as the dialog's text says them.
        let names = StandIns::of_records(
            r#"[{"id":"1","name":"index.html"},{"id":"2"},{"id":"x","name":"README"}]"#,
        )
        .unwrap();
        assert_eq!(names.rank("index.html"), Some(0));
        assert_eq!(names.rank("readme"), Some(1));
        assert_eq!(
            names,
            StandIns::of_names(["INDEX.html", "readme"]).unwrap(),
            "lists told apart by their names, lowered"
        );
    }
}
