//! What chosen entries are, as their names say, asked of words that name
//! types: a menu's `kind:` and `has:` (`skwir_core::registry::MenuItem`
//! has the vocabulary) and what a custom action applies to (ADR-152) ask
//! this one matcher.

use super::{Kind, Mime};
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;

/// What the chosen entries are, as their names say (`mime::by_names`).
/// Made when a menu opens or an action runs, never per frame: typing names
/// costs.
#[derive(Clone, Debug, Default)]
pub struct SelectionTypes {
    /// Each distinct type of the selection once, in no order: what is
    /// asked of them holds of all or of one.
    types: Vec<EntryType>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct EntryType {
    dir: bool,
    /// The type and those it descends from, nearest first; empty when the
    /// name says nothing.
    lineage: Vec<Mime>,
    /// The last extension in lower case: `gpx`.
    extension: String,
}

impl SelectionTypes {
    /// The types of entries, each given by the name that says its type
    /// (`Entry::type_name`) and the type it has whatever its name
    /// (`Entry::inode_type`: a folder, a pipe, a device), which wins.
    pub fn of<'a>(entries: impl IntoIterator<Item = (&'a OsStr, Option<&'a str>)>) -> Self {
        let (inodes, files): (Vec<_>, Vec<_>) =
            entries.into_iter().partition(|(_, inode)| inode.is_some());
        // Each type once, by a set: a selection of 100,000 may hold as
        // many extensions (a split archive's `.001`…).
        let mut types: HashSet<EntryType> = HashSet::new();
        for inode in inodes.into_iter().filter_map(|(_, inode)| inode) {
            types.insert(EntryType {
                dir: inode == "inode/directory",
                lineage: vec![Mime(inode.to_owned())],
                extension: String::new(),
            });
        }
        let names: Vec<&OsStr> = files.iter().map(|(name, _)| *name).collect();
        let mut lineages: HashMap<Mime, Vec<Mime>> = HashMap::new();
        for (name, mime) in names.iter().zip(super::by_names(names.iter().copied())) {
            let extension = std::path::Path::new(name)
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            let lineage = mime.map_or_else(Vec::new, |m| {
                lineages.entry(m).or_insert_with_key(super::lineage).clone()
            });
            types.insert(EntryType {
                dir: false,
                lineage,
                extension,
            });
        }
        SelectionTypes {
            types: types.into_iter().collect(),
        }
    }

    /// Whether a `kind:` or `has:` token holds of these types; `None` for
    /// a token about something else.
    #[must_use]
    pub fn token(&self, token: &str) -> Option<bool> {
        match token.split_once(':') {
            Some(("kind", what)) => Some(self.every(what)),
            Some(("has", what)) => Some(self.some(what)),
            _ => None,
        }
    }

    /// `kind:`: every entry is `what`, or one of its types when it lists
    /// several after commas (`application/pdf,image/png`).
    #[must_use]
    pub fn every(&self, what: &str) -> bool {
        !self.types.is_empty()
            && self
                .types
                .iter()
                .all(|t| what.split(',').any(|one| t.is(one)))
    }

    /// `has:`: one entry at least is `what`, or one of its types.
    #[must_use]
    pub fn some(&self, what: &str) -> bool {
        self.types
            .iter()
            .any(|t| what.split(',').any(|one| t.is(one)))
    }
}

/// Whether `word` names types as [`SelectionTypes`] reads them: an
/// extension (`.gpx`, its last one alone, as a name's is read), a MIME
/// type or `image/*`, or a kind's word (`image`, `pictures`). Asked of what
/// someone wrote before it is put among a menu's tokens, which it then
/// cannot be more than.
#[must_use]
pub fn names_types(word: &str) -> bool {
    let plain = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '.'))
    };
    if let Some(extension) = word.strip_prefix('.') {
        return plain(extension) && !extension.contains('.');
    }
    if let Some((top, sub)) = word.split_once('/') {
        return plain(top) && !top.contains('.') && (sub == "*" || plain(sub));
    }
    Kind::from_name(word).is_some()
}

impl EntryType {
    /// Of `what`: an extension (`.gpx`), a MIME type or `image/*`, or a
    /// kind's word (`image`, `pictures`).
    fn is(&self, what: &str) -> bool {
        if let Some(extension) = what.strip_prefix('.') {
            return !self.dir && self.extension.eq_ignore_ascii_case(extension);
        }
        if let Some((top, sub)) = what.split_once('/') {
            if sub == "*" {
                return self.lineage.iter().any(|m| m.top_level() == top);
            }
            // By any of its names, whichever the database calls canonical
            // (a disc image is `application/x-cd-image` in one, an alias
            // of `application/vnd.efi.iso` in another).
            let named = super::unalias(&Mime(what.to_ascii_lowercase()));
            return self.lineage.iter().any(|m| {
                m.as_str().eq_ignore_ascii_case(what)
                    || m.as_str().eq_ignore_ascii_case(named.as_str())
            });
        }
        match Kind::from_name(what) {
            Some(Kind::Folder) => self.dir,
            Some(kind) => {
                !self.dir
                    && self
                        .lineage
                        .first()
                        .is_some_and(|m| super::is_kind(m, kind))
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_name_types_are_told_from_others() {
        for word in [
            ".gpx",
            ".tar",
            "image",
            "Pictures",
            "image/*",
            "application/pdf",
            "text/x-c++src",
        ] {
            assert!(names_types(word), "{word:?}");
        }
        for word in [
            "",
            ".",
            ".tar.gz",
            "image/",
            "/png",
            "imag",
            "kind:image",
            "image dir",
            "a|b",
            "!dir",
            "image,video",
            ".gp x",
        ] {
            assert!(!names_types(word), "{word:?}");
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn every_and_some_entry_are_asked_alike() {
        let types = SelectionTypes::of([
            (OsStr::new("a.jpg"), None),
            (OsStr::new("walk.GPX"), None),
            (OsStr::new("src"), Some("inode/directory")),
        ]);
        assert!(types.some("image") && types.some(".gpx") && types.some("folder"));
        assert!(!types.every("image") && types.every("image,.gpx,folder"));
        assert!(
            !SelectionTypes::default().every("image"),
            "nothing is of no kind"
        );
    }
}
