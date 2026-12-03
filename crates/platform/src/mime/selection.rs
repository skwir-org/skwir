//! What chosen entries are, as their names say, asked of words that name
//! types: a menu's `kind:`, `has:` and `runs` (`skwir_core::registry::MenuItem`
//! has the vocabulary) and what a custom action applies to (ADR-152) ask
//! this one matcher.

use super::{Kind, Mime};
use skwir_core::Typed;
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
    /// The one entry chosen, which the user may run by its mode
    /// (`Entry::may_run`, `with_run`): `runs` asks its type too.
    may_run: bool,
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
    /// The types of entries, each as it is typed (`Entry::typed`): what it
    /// is whatever its name (a folder, a pipe, a device), a package as the
    /// system types it, a file by the name that says its type.
    pub fn of<'a>(entries: impl IntoIterator<Item = &'a Typed>) -> Self {
        let entries: Vec<&Typed> = entries.into_iter().collect();
        let extension = |name: &OsStr| {
            std::path::Path::new(name)
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase()
        };
        // Each type once, by a set: a selection of 100,000 may hold as
        // many extensions (a split archive's `.001`…).
        let mut types: HashSet<EntryType> = HashSet::new();
        let mut lineages: HashMap<Mime, Vec<Mime>> = HashMap::new();
        for (typed, mime) in entries.iter().zip(super::of_all(entries.iter().copied())) {
            types.insert(match typed {
                Typed::Inode(inode) => EntryType {
                    dir: *inode == "inode/directory",
                    lineage: vec![Mime((*inode).to_owned())],
                    extension: String::new(),
                },
                // No bytes to read: its type alone, none of those a file's
                // implies (`application/octet-stream`, what any file is).
                Typed::Package(name) => EntryType {
                    dir: false,
                    lineage: mime.into_iter().collect(),
                    extension: extension(name),
                },
                Typed::Name(name) => EntryType {
                    dir: false,
                    lineage: mime.map_or_else(Vec::new, |m| {
                        lineages.entry(m).or_insert_with_key(super::lineage).clone()
                    }),
                    extension: extension(name),
                },
            });
        }
        SelectionTypes {
            types: types.into_iter().collect(),
            may_run: false,
        }
    }

    /// These types, of one entry the user may run by its mode where
    /// `may_run` (`Entry::may_run`, asked by whoever holds the entries).
    #[must_use]
    pub fn with_run(mut self, may_run: bool) -> Self {
        self.may_run = may_run;
        self
    }

    /// Whether a `kind:` or `has:` token holds of these types, or `runs`:
    /// one entry chosen, which the user may run (`with_run`) and whose
    /// name types it as what may be a program (`may_be_a_program`,
    /// ADR-159); `None` for a token about something else.
    #[must_use]
    pub fn token(&self, token: &str) -> Option<bool> {
        if token == "runs" {
            return Some(
                self.may_run
                    && matches!(&self.types[..], [one] if !one.dir
                        && super::lineage_of_a_program(&one.lineage)),
            );
        }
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
        let types = SelectionTypes::of(&[
            Typed::Name("a.jpg".into()),
            Typed::Name("walk.GPX".into()),
            Typed::Inode("inode/directory"),
        ]);
        assert!(types.some("image") && types.some(".gpx") && types.some("folder"));
        assert!(!types.every("image") && types.every("image,.gpx,folder"));
        assert!(
            !SelectionTypes::default().every("image"),
            "nothing is of no kind"
        );
    }

    /// A package (ADR-158) is by its extension, never a folder nor what
    /// any file is: nothing offered to read bytes takes it.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_package_is_no_folder_and_no_bytes() {
        let types = SelectionTypes::of(&[Typed::Package("Mail ü.app".into())]);
        assert!(types.every(".app"));
        assert!(!types.some("folder"));
        assert!(!types.some("application/octet-stream"));
        let file = SelectionTypes::of(&[Typed::Name("notes.txt".into())]);
        assert!(file.some("application/octet-stream"), "a file is bytes");
    }

    /// `runs` (ADR-159): one entry the user may run, whose name types it as
    /// a program, a script or an `AppImage`, or says nothing of it; never a
    /// picture or a library, whatever their mode says, nor a folder, nor
    /// two entries, nor one the user may not run.
    #[test]
    #[cfg(target_os = "linux")]
    fn runs_is_one_program_the_user_may_run() {
        let runs = |typed: &[Typed], may_run: bool| {
            SelectionTypes::of(typed)
                .with_run(may_run)
                .token("runs")
                .unwrap()
        };
        let named = |name: &str| Typed::Name(name.into());
        for program in [
            "it's a script.sh",
            "tool.py",
            "Some App-x86_64.AppImage",
            "backup",
            "setup.bin",
        ] {
            assert!(runs(&[named(program)], true), "{program}");
            assert!(!runs(&[named(program)], false), "{program}: not runnable");
        }
        for other in ["photo.jpg", "libthing.so", "notes.txt", "page.html"] {
            assert!(!runs(&[named(other)], true), "{other}");
        }
        assert!(!runs(&[Typed::Inode("inode/directory")], true));
        assert!(!runs(&[named("a.sh"), named("b.py")], true), "two types");
    }
}
