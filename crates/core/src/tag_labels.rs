//! The labels tags are shown by (ADR-175): what the user's dictionaries
//! call a tag written in another language (`blue_hair` shown "蓝发").
//! The tag stays the data everywhere (files, plans, a query's text, the
//! index, settings, agents); a label is only drawn, and nothing here is
//! ever written.
//!
//! Core holds the one table because the window and the `query` plugin ask
//! it both, as they ask what the system calls a folder
//! ([`crate::folder_names`]). The `tags` plugin fills it from the files the
//! user chose and empties it when it is switched off ([`install`]). With
//! none, every function answers the tag itself, asking one atomic.
//!
//! What is drawn takes a tag through [`drawn`], [`drawn_among`] or
//! [`in_full`], and a sentence through [`crate::words::Tag`]; what is
//! written, compared or handed on takes [`crate::metadata::tag_leaf`] and
//! the tag itself.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use parking_lot::RwLock;

use crate::metadata::{TAG_SEPARATOR, same_tag, tag_leaf, tag_lineage};

/// A label longer than this (in bytes) is none: a name beside a file, not
/// a text.
const LONGEST: usize = 1024;

/// How tags that have a label are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Showing {
    /// By their label.
    #[default]
    Label,
    /// By their label, the tag beside it.
    Both,
    /// By the tag itself: the labels still find it as it is typed.
    Tag,
}

/// One tag and its label, by where they are in the text.
#[derive(Clone, Copy, Debug)]
struct Row {
    at: u32,
    tag: u16,
    label: u16,
}

/// A dictionary: each tag's label, held as one text and a sorted table of
/// where each is, so that a hundred thousand of them take little more than
/// their own letters.
#[derive(Debug, Default)]
pub struct Labels {
    text: Box<str>,
    rows: Box<[Row]>,
}

/// A tag as a dictionary's are compared: its case ignored, as `same_tag`
/// compares tags, an underscore and a space alike (programs write one tag
/// both ways).
fn key(tag: &str) -> String {
    tag.trim()
        .chars()
        .map(|c| if c == '_' { ' ' } else { c })
        .flat_map(char::to_lowercase)
        .collect()
}

/// `label` as it is drawn: one line, its bidirectional controls shown as a
/// name's are.
fn cleaned(label: &str) -> String {
    let line = label.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::words::shown_controls(&line).into_owned()
}

impl Labels {
    /// The dictionary of `pairs`, each a tag and its label. An empty tag or
    /// label is none, and of a tag met twice the first label is kept.
    pub fn new(pairs: impl IntoIterator<Item = (String, String)>) -> Labels {
        let mut text = String::new();
        let mut rows = Vec::new();
        for (tag, label) in pairs {
            let (tag, label) = (key(&tag), cleaned(&label));
            if tag.is_empty() || label.is_empty() || label.len() > LONGEST {
                continue;
            }
            let (Ok(at), Ok(tag_len), Ok(label_len)) = (
                u32::try_from(text.len()),
                u16::try_from(tag.len()),
                u16::try_from(label.len()),
            ) else {
                continue;
            };
            text.push_str(&tag);
            text.push_str(&label);
            rows.push(Row {
                at,
                tag: tag_len,
                label: label_len,
            });
        }
        // Stable: of a tag met twice, the first stays the first.
        rows.sort_by(|a, b| tag_at(&text, *a).cmp(tag_at(&text, *b)));
        rows.dedup_by(|later, kept| tag_at(&text, *later) == tag_at(&text, *kept));
        Labels {
            text: text.into_boxed_str(),
            rows: rows.into_boxed_slice(),
        }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// What the dictionary calls `name`, a whole tag or a part of one.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.find(&key(name))
    }

    fn find(&self, key: &str) -> Option<&str> {
        let at = self
            .rows
            .binary_search_by(|row| tag_at(&self.text, *row).cmp(key))
            .ok()?;
        let row = self.rows[at];
        let from = row.at as usize + usize::from(row.tag);
        Some(&self.text[from..from + usize::from(row.label)])
    }
}

/// The dictionaries in use, in the user's order: of a name several have,
/// the first one's label counts, as if they were one file after another.
#[derive(Clone, Debug, Default)]
pub struct Dictionaries {
    files: Arc<[Arc<Labels>]>,
    shipped: Arc<Labels>,
}

impl Dictionaries {
    pub fn new(files: impl IntoIterator<Item = Arc<Labels>>) -> Self {
        Dictionaries {
            files: files.into_iter().filter(|file| !file.is_empty()).collect(),
            shipped: Arc::default(),
        }
    }

    /// And, after the user's, what Skwir itself calls the few tags it gives
    /// (ADR-182): each a whole tag, never the last part of one of the
    /// user's in a category (`Wine/Red`).
    #[must_use]
    pub fn shipped(mut self, labels: Arc<Labels>) -> Self {
        self.shipped = labels;
        self
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.shipped.is_empty()
    }

    fn entry(&self, name: &str) -> Option<&str> {
        let key = key(name);
        self.files.iter().find_map(|file| file.find(&key))
    }

    /// The label of `tag`: of the whole of it first (`fate/grand_order` may
    /// be one entry, its slash no category to the dictionary), whichever
    /// file has it, else of its own name. `None` where it has none, or is
    /// called what it is named.
    pub fn of(&self, tag: &str) -> Option<&str> {
        let leaf = tag_leaf(tag);
        let label = self
            .entry(tag)
            .or_else(|| (leaf.len() != tag.len()).then(|| self.entry(leaf))?)
            .or_else(|| self.shipped.get(tag))?;
        (!same_tag(label, leaf)).then_some(label)
    }

    /// `tag` with its categories, each by its label where it has one; the
    /// whole by one label where a dictionary has the whole.
    pub fn in_full(&self, tag: &str) -> Option<String> {
        if let Some(label) = self.entry(tag) {
            return Some(label.to_owned());
        }
        let mut any = false;
        let mut parts: Vec<&str> = tag_lineage(tag)
            .map(|within| match self.of(within) {
                Some(label) => {
                    any = true;
                    label
                }
                None => tag_leaf(within),
            })
            .collect();
        parts.reverse();
        any.then(|| parts.join(&TAG_SEPARATOR.to_string()))
    }
}

/// The tag of `row`, as [`key`] makes it.
fn tag_at(text: &str, row: Row) -> &str {
    &text[row.at as usize..row.at as usize + usize::from(row.tag)]
}

/// The dictionaries held, and how their labels are shown.
struct Held {
    labels: Option<Dictionaries>,
    showing: Showing,
}

static HELD: RwLock<Held> = RwLock::new(Held {
    labels: None,
    showing: Showing::Label,
});
/// Whether any is held: all that is asked where none is.
static ON: AtomicBool = AtomicBool::new(false);
static REVISION: AtomicU64 = AtomicU64::new(0);

/// Show tags by `labels`, as `showing` says; by themselves again with
/// none. Whoever calls it wakes the windows.
pub fn install(labels: Dictionaries, showing: Showing) {
    crate::locale::alone_in_process("the tags' labels");
    let labels = (!labels.is_empty()).then_some(labels);
    let mut held = HELD.write();
    ON.store(labels.is_some(), Ordering::Release);
    *held = Held { labels, showing };
    REVISION.fetch_add(1, Ordering::AcqRel);
}

/// Moves whenever a tag's label may have: what is kept of labels keys on
/// it.
pub fn revision() -> u64 {
    REVISION.load(Ordering::Acquire)
}

/// Those held, and how they are shown; `None` where there are none.
fn held() -> Option<(Dictionaries, Showing)> {
    if !ON.load(Ordering::Acquire) {
        return None;
    }
    let held = HELD.read();
    held.labels
        .as_ref()
        .map(|labels| (labels.clone(), held.showing))
}

/// The label of `tag`, however tags are shown: what finds it as it is
/// typed, and what stands beside it where there is room for both.
pub fn label(tag: &str) -> Option<String> {
    held()?.0.of(tag).map(str::to_owned)
}

/// A tag as it is drawn, by its own name, without its categories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    /// What it is called: its label, or the tag's own name.
    pub name: String,
    /// The tag's own name, dimmed after its label.
    pub beside: Option<String>,
}

impl Drawn {
    fn of(tag: &str, held: Option<&(Dictionaries, Showing)>) -> Drawn {
        let leaf = tag_leaf(tag);
        let label = held
            .filter(|(_, showing)| *showing != Showing::Tag)
            .and_then(|(labels, showing)| Some((labels.of(tag)?, *showing)));
        match label {
            Some((label, showing)) => Drawn {
                name: label.to_owned(),
                beside: (showing == Showing::Both).then(|| leaf.to_owned()),
            },
            None => Drawn {
                name: leaf.to_owned(),
                beside: None,
            },
        }
    }

    /// Both in one line, for what holds a text alone (a menu's row):
    /// "蓝发 · `blue_hair`".
    pub fn in_line(&self) -> String {
        match &self.beside {
            Some(beside) => format!("{} · {beside}", self.name),
            None => self.name.clone(),
        }
    }

    /// Whether it is drawn by its label.
    fn is_labelled(&self, tag: &str) -> bool {
        self.name != tag_leaf(tag)
    }
}

/// `tag` as it is drawn on its own.
pub fn drawn(tag: &str) -> Drawn {
    Drawn::of(tag, held().as_ref())
}

/// `tags` as they are drawn in one list, in its order: one whose label is
/// not its alone there (another tag's too, or another's own name) has its
/// own name beside it however tags are shown, so no two read the same.
pub fn drawn_among<T: AsRef<str>>(tags: &[T]) -> Vec<Drawn> {
    among(tags, held().as_ref())
}

/// [`drawn_among`] where there is no room for that: the labels without the
/// tags beside them, but where a label alone would not tell one. `None`
/// where that is no shorter.
pub fn drawn_shorter<T: AsRef<str>>(tags: &[T]) -> Option<Vec<Drawn>> {
    let (labels, showing) = held()?;
    if showing != Showing::Both {
        return None;
    }
    let short = among(tags, Some(&(labels, Showing::Label)));
    let shorter = |(one, tag): (&Drawn, &T)| one.beside.is_none() && one.is_labelled(tag.as_ref());
    short.iter().zip(tags).any(shorter).then_some(short)
}

fn among<T: AsRef<str>>(tags: &[T], held: Option<&(Dictionaries, Showing)>) -> Vec<Drawn> {
    let mut all: Vec<Drawn> = tags
        .iter()
        .map(|tag| Drawn::of(tag.as_ref(), held))
        .collect();
    if held.is_none() {
        return all;
    }
    let mut named: HashMap<String, usize> = HashMap::with_capacity(all.len());
    for one in &all {
        *named.entry(key(&one.name)).or_default() += 1;
    }
    for (one, tag) in all.iter_mut().zip(tags) {
        let tag = tag.as_ref();
        if one.beside.is_none() && one.is_labelled(tag) && named[&key(&one.name)] > 1 {
            one.beside = Some(tag_leaf(tag).to_owned());
        }
    }
    all
}

/// `tag` with its categories, as it is drawn where there is room for them.
pub fn in_full(tag: &str) -> String {
    held()
        .filter(|(_, showing)| *showing != Showing::Tag)
        .and_then(|(labels, _)| labels.in_full(tag))
        .unwrap_or_else(|| tag.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(pairs: &[(&str, &str)]) -> Arc<Labels> {
        Arc::new(Labels::new(
            pairs
                .iter()
                .map(|(tag, label)| ((*tag).to_owned(), (*label).to_owned())),
        ))
    }

    fn labels(pairs: &[(&str, &str)]) -> Dictionaries {
        Dictionaries::new([file(pairs)])
    }

    fn hair() -> Dictionaries {
        labels(&[
            ("blue_hair", "蓝发"),
            ("Characters", "人物"),
            ("fate/grand_order", "命运/冠位指定"),
            ("azure_hair", "蓝发"),
            ("sky", "ciel"),
            ("empty", "  "),
            ("blue hair", "second"),
        ])
    }

    /// A tag is found whatever its case, its words joined by an underscore
    /// or a space, in a category or not; one the dictionary lacks has no
    /// label, whatever it holds: no part of it is looked up by a colon.
    #[test]
    fn a_tag_is_looked_up_as_tags_are_written() {
        let labels = hair();
        for tag in [
            "blue_hair",
            "Blue Hair",
            "BLUE_HAIR",
            "Characters/blue_hair",
        ] {
            assert_eq!(labels.of(tag), Some("蓝发"), "{tag}");
        }
        for tag in [
            "komi:原创",
            "komi:sky",
            "blue",
            "hair",
            "empty",
            "",
            "sky:x",
        ] {
            assert_eq!(labels.of(tag), None, "{tag}");
        }
        assert_eq!(
            labels.files[0].len(),
            5,
            "an empty label is none, a tag once"
        );
    }

    /// Skwir's own labels come after every file of the user's, and are of a
    /// whole tag alone: one of the user's in a category keeps its name.
    #[test]
    fn what_skwir_calls_a_tag_comes_last_and_is_of_the_whole_tag() {
        let shipped = file(&[("Red", "Rouge"), ("Blue", "Bleu")]);
        let alone = Dictionaries::default().shipped(shipped.clone());
        assert!(!alone.is_empty());
        assert_eq!(alone.of("Red"), Some("Rouge"));
        assert_eq!(alone.of("red"), Some("Rouge"), "in any case");
        assert_eq!(alone.of("Wine/Red"), None);
        assert_eq!(alone.of("Green"), None);
        let both = labels(&[("Red", "Urgent")]).shipped(shipped);
        assert_eq!(both.of("Red"), Some("Urgent"), "the user's first");
        assert_eq!(both.of("Wine/Red"), Some("Urgent"));
        assert_eq!(both.of("Blue"), Some("Bleu"));
        assert!(Dictionaries::default().shipped(Arc::default()).is_empty());
    }

    /// An entry of the whole tag comes before its parts', and a tag with
    /// no label in a category that has one keeps its own name.
    #[test]
    fn a_tag_in_full_has_each_part_by_its_label() {
        let labels = hair();
        assert_eq!(
            labels.in_full("Characters/blue_hair").as_deref(),
            Some("人物/蓝发")
        );
        assert_eq!(
            labels.in_full("Characters/anon").as_deref(),
            Some("人物/anon")
        );
        assert_eq!(
            labels.in_full("fate/grand_order").as_deref(),
            Some("命运/冠位指定")
        );
        assert_eq!(labels.in_full("Places/Paris"), None);
    }

    /// Where both do not fit, the label alone, but for two of one label;
    /// nothing shorter where labels are alone already.
    #[test]
    fn the_tag_gives_way_before_its_label() {
        let tags = ["blue_hair", "sky", "none"];
        let beside = |of: &[&str]| {
            drawn_shorter(of).map(|all| all.into_iter().map(|one| one.beside).collect::<Vec<_>>())
        };
        install(hair(), Showing::Both);
        assert_eq!(beside(&tags), Some(vec![None, None, None]));
        let (azure, blue) = ("azure_hair", "blue_hair");
        let told = Some(vec![Some(azure.to_owned()), Some(blue.to_owned())]);
        assert_eq!(beside(&[azure, blue, "sky"]).map(|b| b[..2].to_vec()), told);
        assert_eq!(beside(&[azure, blue]), None, "no shorter");
        assert_eq!(beside(&["none"]), None);
        install(hair(), Showing::Label);
        assert_eq!(beside(&tags), None);
        install(Dictionaries::default(), Showing::Both);
        assert_eq!(beside(&tags), None);
    }

    /// The first file that has a tag names it, however each writes it, as
    /// one file after another would; an entry of the whole tag comes before
    /// one of its own name, whichever file each is in.
    #[test]
    fn the_first_dictionary_that_has_a_tag_names_it() {
        let mine = file(&[("blue hair", "mine"), ("grand_order", "short")]);
        let theirs = file(&[
            ("blue_hair", "theirs"),
            ("sky", "ciel"),
            ("fate/grand_order", "whole"),
        ]);
        let both = Dictionaries::new([Arc::clone(&mine), Arc::clone(&theirs)]);
        assert_eq!(both.of("blue_hair"), Some("mine"));
        assert_eq!(both.of("Characters/blue_hair"), Some("mine"));
        assert_eq!(both.of("sky"), Some("ciel"));
        assert_eq!(both.of("fate/grand_order"), Some("whole"));
        assert_eq!(both.of("other/grand_order"), Some("short"));
        let turned = Dictionaries::new([theirs, mine]);
        assert_eq!(turned.of("blue hair"), Some("theirs"));
        assert!(Dictionaries::new([file(&[("a", " ")])]).is_empty());
    }

    /// A label is one line, its controls shown; one too long is none.
    #[test]
    fn a_label_is_one_line_with_its_controls_shown() {
        let labels = labels(&[
            ("a", " two\nlines\t here "),
            ("b", "x\u{202E}y"),
            ("c", &"x".repeat(LONGEST + 1)),
        ]);
        assert_eq!(labels.of("a"), Some("two lines here"));
        assert!(!labels.of("b").unwrap().contains('\u{202E}'));
        assert_eq!(labels.of("c"), None);
    }

    /// With no dictionary every tag is drawn as it is; with one, as it is
    /// asked to be, and none of it changes the tag.
    #[test]
    fn tags_are_drawn_as_asked() {
        let one = |name: &str, beside: Option<&str>| Drawn {
            name: name.into(),
            beside: beside.map(str::to_owned),
        };
        assert_eq!(drawn("Characters/blue_hair"), one("blue_hair", None));
        assert_eq!(in_full("Characters/blue_hair"), "Characters/blue_hair");
        assert_eq!(label("blue_hair"), None);

        let before = revision();
        let held = hair();
        install(held.clone(), Showing::Label);
        assert_ne!(revision(), before);
        assert_eq!(drawn("Characters/blue_hair"), one("蓝发", None));
        assert_eq!(in_full("Characters/blue_hair"), "人物/蓝发");

        install(held.clone(), Showing::Both);
        assert_eq!(drawn("blue_hair"), one("蓝发", Some("blue_hair")));
        assert_eq!(drawn("blue_hair").in_line(), "蓝发 · blue_hair");
        assert_eq!(drawn("other"), one("other", None));

        install(held, Showing::Tag);
        assert_eq!(drawn("blue_hair"), one("blue_hair", None));
        assert_eq!(label("blue_hair").as_deref(), Some("蓝发"), "still found");

        install(Dictionaries::default(), Showing::Label);
        assert_eq!(label("blue_hair"), None);
    }

    /// Two tags of one label in a list say which is which, as does one
    /// labelled as another is named; the rest are drawn as they are alone.
    #[test]
    fn tags_that_would_read_the_same_say_their_own_names() {
        install(hair(), Showing::Label);
        let read = |tags: &[&str]| -> Vec<String> {
            drawn_among(tags).iter().map(Drawn::in_line).collect()
        };
        assert_eq!(read(&["blue_hair", "sky"]), ["蓝发", "ciel"]);
        assert_eq!(
            read(&["blue_hair", "azure_hair", "sky"]),
            ["蓝发 · blue_hair", "蓝发 · azure_hair", "ciel"]
        );
        assert_eq!(read(&["sky", "Ciel"]), ["ciel · sky", "Ciel"]);
    }
}
