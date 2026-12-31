//! Editing a file's notes: one step writes every store its policy allows,
//! the file's own attributes first, and records the bytes each held; its
//! inverse puts them back.

use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::raw::{self, Raw, RawKey};
use super::{Kept, NoteStores, Notes, Policy, Probe, Tag, Write, Wrote, stars};
use crate::entry::keys;
use crate::metadata::same_tag;
use crate::op::{
    Change, EntryRef, Operation, Rename, ResolveError, StepContext, StepStatus, Tenses,
};
use crate::words;
use crate::words::{Name, Words};

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Why notes cannot be written: no stores were given.
fn no_stores() -> Words {
    words!(notes_no_stores = "no notes stores to write with")
}

/// A rating out of its range.
fn rating_range() -> Words {
    words!(
        notes_rating_range = "a rating is from 1 to { $max }",
        max = super::RATING_MAX,
        note = "The most a rating is, counted in half stars."
    )
}

/// A file not there any more, by its name.
fn gone(path: &Path) -> Words {
    words!(
        notes_gone = "{ $name } is not there any more",
        name = Name::of(path)
    )
}

/// A file's notes changed by another since an edit: where it is (its name
/// or its path), as written.
fn changed_since(what: String) -> Words {
    words!(
        notes_changed_since = "the notes of { $what } changed since, elsewhere",
        what = what,
        note = "Undo of an edit of notes refused: another program changed them since. The file's name or path."
    )
}

/// Tags' names as a message's list argument, each a name (ADR-139).
fn tag_list<'a>(tags: impl IntoIterator<Item = &'a String>) -> words::Arg {
    words::List::and(tags.into_iter().map(|tag| Name(tag.clone()))).into()
}

fn same_set(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.iter().any(|y| same_tag(x, y)))
}

/// What an edit does to one field: leaves it, or sets it (`None`
/// removes it).
enum Field<T> {
    Left,
    Set(Option<T>),
}

impl<T: PartialEq> Field<T> {
    /// Whether `now` is already what this makes it.
    fn holds(&self, now: Option<&T>) -> bool {
        match self {
            Field::Left => true,
            Field::Set(to) => to.as_ref() == now,
        }
    }
}

/// Tags given and taken, applied to what a file holds when the step is
/// applied (`metadata::edited_tags`): an edit of several files changes
/// what the user changed, never writes one list over each, and needs
/// nothing read when it is made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct TagChange {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub add: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove: Vec<String>,
    /// Categories every tag within which is taken, the category's own
    /// too (`metadata::tag_within`): a file taken out of `Places` with
    /// what is under it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub within: Vec<String>,
    /// The categories holding one tag at a time when the plan was made.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclusive: Vec<String>,
    /// Tags renamed (a category with what is within it), or taken away,
    /// first, on what the file holds then: a tag renamed everywhere
    /// leaves what else the file was given or lost since the plan was
    /// made (`metadata::renamed_tags`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rename: Vec<TagRename>,
}

/// A tag renamed `to`, or taken away when `None`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct TagRename {
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl TagChange {
    /// The tags a file holding `current` has once it is made.
    pub fn applied(&self, current: &[String]) -> Vec<String> {
        let mut renamed = current.to_vec();
        for r in &self.rename {
            renamed = crate::metadata::renamed_tags(&renamed, &r.from, r.to.as_deref());
        }
        let kept: Vec<String> = renamed
            .iter()
            .filter(|t| {
                !self
                    .within
                    .iter()
                    .any(|w| crate::metadata::tag_within(t, w))
            })
            .cloned()
            .collect();
        crate::metadata::edited_tags(&kept, &self.add, &self.remove, &self.exclusive)
    }
}

/// What a file's notes were as a plan of many files was made
/// (`SetNotes::over`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Over {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

/// Set some of a file's notes: its tags (the whole list, or a change of
/// them), its rating (0 removes it), its comment (empty removes it); what
/// is left out stays.
#[derive(Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SetNotes {
    pub entry: EntryRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_tags: Option<TagChange>,
    /// From 1 to 10, half stars; 0 removes the rating.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<u64>,
    /// Empty removes the comment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Write every store even where the notes already say this, so the
    /// stores that differ agree again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sync: bool,
    /// How the stores were set to be read and written when the plan was
    /// made.
    #[serde(default)]
    pub policy: Policy,
    /// What it says it does, when the plan that made it knows better than
    /// the tags it ends with ("remove the tag “France” from “a.jpg”", not
    /// "tag “a.jpg” family").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<Tenses>,
    /// A step of a plan of many files, which goes on past one it cannot
    /// set: a file holding other notes than the plan was made over (of
    /// those it sets), gone, or whose notes cannot be written, is left
    /// out, said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<Over>,
    /// It brings here what was changed elsewhere: no edit of the user's,
    /// nor is its undo ([`NoteStores::observe_edits`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub elsewhere: bool,
    #[serde(skip)]
    #[schemars(skip)]
    stores: Option<Arc<NoteStores>>,
}

impl std::fmt::Debug for SetNotes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetNotes")
            .field("entry", &self.entry)
            .field("tags", &self.tags)
            .field("change_tags", &self.change_tags)
            .field("rating", &self.rating)
            .field("comment", &self.comment)
            .finish_non_exhaustive()
    }
}

impl PartialEq for SetNotes {
    fn eq(&self, other: &Self) -> bool {
        self.entry == other.entry
            && self.tags == other.tags
            && self.change_tags == other.change_tags
            && self.rating == other.rating
            && self.comment == other.comment
            && self.sync == other.sync
            && self.policy == other.policy
    }
}

impl SetNotes {
    pub fn new(stores: Arc<NoteStores>, entry: EntryRef, policy: Policy) -> Self {
        SetNotes {
            entry,
            tags: None,
            change_tags: None,
            rating: None,
            comment: None,
            sync: false,
            policy,
            words: None,
            over: None,
            elsewhere: false,
            stores: Some(stores),
        }
    }

    /// What it says it will do, did, and found done already, as words, in
    /// place of what its fields say.
    #[must_use]
    pub fn saying_tenses(mut self, tenses: Tenses) -> Self {
        self.words = Some(tenses);
        self
    }

    /// Set over these, and left out where it cannot be (`over`).
    #[must_use]
    pub fn over(mut self, over: Over) -> Self {
        self.over = Some(over);
        self
    }

    /// What it sets was changed elsewhere (`elsewhere`).
    #[must_use]
    pub fn elsewhere(mut self) -> Self {
        self.elsewhere = true;
        self
    }

    /// Whether a note it sets is no longer what the plan was made over.
    fn moved_since(&self, notes: &Notes) -> bool {
        let said = |comment: &Option<String>| {
            let comment = comment.as_deref().map(str::trim);
            comment.filter(|c| !c.is_empty()).map(str::to_owned)
        };
        self.over.as_ref().is_some_and(|over| {
            (self.tags.is_some() && !same_set(&notes.tag_names(), &over.tags))
                || (self.rating.is_some() && notes.rating != over.rating)
                || (self.comment.is_some() && said(&notes.comment) != said(&over.comment))
        })
    }

    /// Write every store, so those that differ agree.
    #[must_use]
    pub fn sync(mut self) -> Self {
        self.sync = true;
        self
    }

    /// The stores it writes with, given once it was read from data.
    #[must_use]
    pub fn with_stores(mut self, stores: Arc<NoteStores>) -> Self {
        self.stores = Some(stores);
        self
    }

    #[must_use]
    pub fn tags(mut self, tags: Vec<String>) -> Self {
        self.tags = Some(tags);
        self
    }

    /// Give `change`'s tags and take its others, from what the file holds
    /// when the step is applied.
    #[must_use]
    pub fn change_tags(mut self, change: TagChange) -> Self {
        self.change_tags = Some(change);
        self
    }

    /// The tags it leaves on a file holding `current`, if it changes them.
    fn tags_for(&self, current: &[String]) -> Option<Vec<String>> {
        match (&self.tags, &self.change_tags) {
            (Some(tags), _) => Some(tags.clone()),
            (None, Some(change)) => Some(change.applied(current)),
            (None, None) => None,
        }
    }

    #[must_use]
    pub fn rating(mut self, rating: Option<u64>) -> Self {
        self.rating = Some(rating.unwrap_or(0));
        self
    }

    #[must_use]
    pub fn comment(mut self, comment: Option<String>) -> Self {
        self.comment = Some(comment.unwrap_or_default());
        self
    }

    fn stores(&self) -> anyhow::Result<&Arc<NoteStores>> {
        self.stores
            .as_ref()
            .ok_or_else(|| anyhow::Error::new(no_stores()))
    }

    fn rating_to(&self) -> Field<u64> {
        match self.rating {
            None => Field::Left,
            Some(r) => Field::Set((r > 0).then_some(r)),
        }
    }

    fn comment_to(&self) -> Field<String> {
        match &self.comment {
            None => Field::Left,
            Some(c) => {
                let c = c.trim();
                Field::Set((!c.is_empty()).then(|| c.to_owned()))
            }
        }
    }

    /// Whether `notes` already say what this sets.
    fn holds_in(&self, notes: &Notes) -> bool {
        let current = notes.tag_names();
        self.tags_for(&current)
            .is_none_or(|t| same_set(&current, &t))
            && self.rating_to().holds(notes.rating.as_ref())
            && self.comment_to().holds(notes.comment.as_ref())
    }

    /// `notes` with this edit made: a tag kept keeps its color.
    fn applied_to(&self, notes: &Notes) -> Notes {
        let mut out = notes.clone();
        if let Some(tags) = &self.tags_for(&notes.tag_names()) {
            out.tags = tags
                .iter()
                .map(|name| Tag {
                    name: name.clone(),
                    color: notes.tag(name).and_then(|t| t.color.clone()),
                })
                .collect();
        }
        if let Field::Set(rating) = self.rating_to() {
            out.rating = rating;
        }
        if let Field::Set(comment) = self.comment_to() {
            out.comment = comment;
        }
        out
    }

    /// What it says it will do, did, and found done already, and the
    /// field it is about.
    fn words(&self) -> (Tenses, &'static str) {
        if let Some(words) = &self.words {
            let field = if self.tags.is_some() || self.change_tags.is_some() {
                keys::TAGS
            } else if self.rating.is_some() {
                keys::RATING
            } else {
                keys::COMMENT
            };
            return (words.clone(), field);
        }
        self.said()
    }

    /// What its fields say it will do, did, and found done already, and
    /// the field it is about.
    fn said(&self) -> (Tenses, &'static str) {
        let name = || Name::of(&self.entry.path);
        let said = |will: Words, did: Words, already: Words| Tenses {
            will,
            did,
            already: Some(already),
        };
        if self.sync {
            return (
                said(
                    words!(
                        notes_agree = "make the notes of { $name } agree",
                        name = name(),
                        note = "A step of a plan: write a file's notes alike to every place that keeps them. Begins in lower case."
                    ),
                    words!(
                        notes_agreed = "made the notes of { $name } agree",
                        name = name(),
                        note = "A step of a plan, done. Begins in lower case."
                    ),
                    words!(
                        notes_agreed_already = "the notes of { $name } already agreed",
                        name = name(),
                        note = "A step of a plan found done already. Begins in lower case."
                    ),
                ),
                keys::TAGS,
            );
        }
        if let Some(change) = &self.change_tags {
            // Each part said every way at once: a name or a tag may hold
            // any word.
            let mut parts: Vec<Tenses> = Vec::new();
            for r in &change.rename {
                parts.push(match &r.to {
                    Some(to) => said(
                        words!(
                            notes_rename_tag = "rename the tag { $tag } to { $to } on { $name }",
                            tag = Name(r.from.clone()),
                            to = Name(to.clone()),
                            name = name(),
                            note = "A step of a plan: a tag's name, its new name, the file. Begins in lower case."
                        ),
                        words!(
                            notes_renamed_tag = "renamed the tag { $tag } to { $to } on { $name }",
                            tag = Name(r.from.clone()),
                            to = Name(to.clone()),
                            name = name()
                        ),
                        words!(
                            notes_renamed_tag_already = "the tag { $tag } was already { $to } on { $name }",
                            tag = Name(r.from.clone()),
                            to = Name(to.clone()),
                            name = name()
                        ),
                    ),
                    None => said(
                        words!(
                            notes_take_tag = "take { $tag } off { $name }",
                            tag = Name(r.from.clone()),
                            name = name(),
                            note = "A step of a plan: take a tag (its name) off a file. Begins in lower case."
                        ),
                        words!(
                            notes_took_tag = "took { $tag } off { $name }",
                            tag = Name(r.from.clone()),
                            name = name()
                        ),
                        words!(
                            notes_took_tag_already = "{ $tag } was already off { $name }",
                            tag = Name(r.from.clone()),
                            name = name()
                        ),
                    ),
                });
            }
            if !change.add.is_empty() {
                let added: words::Arg = tag_list(&change.add);
                parts.push(said(
                    words!(
                        notes_tag = "tag { $name } { $tags }",
                        name = name(),
                        tags = added.clone(),
                        note = "A step of a plan: give a file tags (their names, as a list). Begins in lower case."
                    ),
                    words!(
                        notes_tagged = "tagged { $name } { $tags }",
                        name = name(),
                        tags = added.clone()
                    ),
                    words!(
                        notes_tagged_already = "{ $name } was already tagged { $tags }",
                        name = name(),
                        tags = added
                    ),
                ));
            }
            let taken: Vec<&String> = change.remove.iter().chain(&change.within).collect();
            if !taken.is_empty() {
                let count = taken.len();
                let taken: words::Arg = tag_list(taken);
                parts.push(said(
                    words!(
                        notes_take_tags = "{ $count ->
                            [1] take the tag { $tags } off { $name }
                           *[other] take the tags { $tags } off { $name }
                        }",
                        count = count,
                        tags = taken.clone(),
                        name = name(),
                        note = "A step of a plan: take tags off a file. count: how many; tags: their names, as a list. Begins in lower case."
                    ),
                    words!(
                        notes_took_tags = "{ $count ->
                            [1] took the tag { $tags } off { $name }
                           *[other] took the tags { $tags } off { $name }
                        }",
                        count = count,
                        tags = taken.clone(),
                        name = name(),
                        note = "A step of a plan, done: tags taken off a file. count: how many; tags: their names, as a list. Begins in lower case."
                    ),
                    words!(
                        notes_took_tags_already = "{ $count ->
                            [1] the tag { $tags } was already off { $name }
                           *[other] the tags { $tags } were already off { $name }
                        }",
                        count = count,
                        tags = taken,
                        name = name(),
                        note = "Tags found already off a file. count: how many; tags: their names, as a list. Begins in lower case."
                    ),
                ));
            }
            // Each part after the one before, as English joins them by
            // "and".
            let joined = |part: fn(&Tenses) -> Words| {
                parts
                    .iter()
                    .map(part)
                    .reduce(|first, then| {
                        words!(
                            notes_and = "{ $first } and { $then }",
                            first = first,
                            then = then,
                            note = "Two changes of a file's tags, each a step's words (rename the tag “a” to “b” on “x.txt”), one after the other."
                        )
                    })
                    .unwrap_or_default()
            };
            return (
                said(
                    joined(|w| w.will.clone()),
                    joined(|w| w.did.clone()),
                    joined(|w| w.already.clone().unwrap_or_default()),
                ),
                keys::TAGS,
            );
        }
        if let Some(tags) = &self.tags {
            return if tags.is_empty() {
                (
                    said(
                        words!(
                            notes_untag = "remove the tags of { $name }",
                            name = name(),
                            note = "A step of a plan. Begins in lower case."
                        ),
                        words!(
                            notes_untagged = "removed the tags of { $name }",
                            name = name()
                        ),
                        words!(
                            notes_untagged_already = "{ $name } already had no tags",
                            name = name()
                        ),
                    ),
                    keys::TAGS,
                )
            } else {
                let tags: words::Arg = tag_list(tags);
                (
                    said(
                        words!(
                            notes_tag = "tag { $name } { $tags }",
                            name = name(),
                            tags = tags.clone(),
                            note = "A step of a plan: give a file tags (their names, as a list). Begins in lower case."
                        ),
                        words!(
                            notes_tagged = "tagged { $name } { $tags }",
                            name = name(),
                            tags = tags.clone()
                        ),
                        words!(
                            notes_tagged_already = "{ $name } was already tagged { $tags }",
                            name = name(),
                            tags = tags
                        ),
                    ),
                    keys::TAGS,
                )
            };
        }
        if let Field::Set(rating) = self.rating_to() {
            return match rating {
                Some(r) => (
                    said(
                        words!(
                            notes_rate = "rate { $name } { $stars }",
                            name = name(),
                            stars = stars(r),
                            note = "A step of a plan: rate a file, in stars (4 stars). Begins in lower case."
                        ),
                        words!(
                            notes_rated = "rated { $name } { $stars }",
                            name = name(),
                            stars = stars(r)
                        ),
                        words!(
                            notes_rated_already = "{ $name } was already rated { $stars }",
                            name = name(),
                            stars = stars(r)
                        ),
                    ),
                    keys::RATING,
                ),
                None => (
                    said(
                        words!(
                            notes_unrate = "remove the rating of { $name }",
                            name = name(),
                            note = "A step of a plan. Begins in lower case."
                        ),
                        words!(
                            notes_unrated = "removed the rating of { $name }",
                            name = name()
                        ),
                        words!(
                            notes_unrated_already = "{ $name } already had no rating",
                            name = name()
                        ),
                    ),
                    keys::RATING,
                ),
            };
        }
        match self.comment_to() {
            Field::Set(Some(_)) | Field::Left => (
                said(
                    words!(
                        notes_set_comment = "set the comment of { $name }",
                        name = name(),
                        note = "A step of a plan, to do: give a file a comment (its words are not said). Begins in lower case."
                    ),
                    words!(
                        notes_commented = "set the comment of { $name }",
                        name = name(),
                        note = "A step of a plan, done: a file was given a comment (the past of “set”, as notes_uncommented is of notes_uncomment). Begins in lower case."
                    ),
                    words!(
                        notes_commented_already = "{ $name } already had that comment",
                        name = name()
                    ),
                ),
                keys::COMMENT,
            ),
            Field::Set(None) => (
                said(
                    words!(
                        notes_uncomment = "remove the comment of { $name }",
                        name = name(),
                        note = "A step of a plan. Begins in lower case."
                    ),
                    words!(
                        notes_uncommented = "removed the comment of { $name }",
                        name = name()
                    ),
                    words!(
                        notes_uncommented_already = "{ $name } already had no comment",
                        name = name()
                    ),
                ),
                keys::COMMENT,
            ),
        }
    }
}

impl SetNotes {
    /// What it is registered and serialized under.
    pub const KIND: &'static str = "set_notes";
}

impl Operation for SetNotes {
    /// The file, the names of its folder (its sidecars, a name holding
    /// tags renamed), and its record in the notes' stores (ADR-079).
    fn footprint(
        &self,
        _: &crate::op::footprint::Volumes,
    ) -> Option<crate::op::footprint::Footprint> {
        Some(
            crate::op::footprint::Footprint::default()
                .made(&self.entry.path)
                .record_in(crate::op::footprint::NOTES),
        )
    }
    fn kind(&self) -> &'static str {
        Self::KIND
    }
    fn clone_box(&self) -> Box<dyn Operation> {
        Box::new(self.clone())
    }
    fn args(&self) -> serde_json::Value {
        serde_json::to_value(self).expect("serializable")
    }
    fn file(&self) -> Option<crate::entry::FileId> {
        Some(self.entry.id)
    }
    fn describe(&self) -> Change {
        let (words, field) = self.words();
        Change::Metadata {
            path: self.entry.path.clone(),
            field: field.into(),
            words: Some(words),
        }
    }
    /// Where the policy updates a store in names and the file's name holds
    /// tags there (read so), this edit of the other stores, then the
    /// rename of the file to hold what its name can of the notes the edit
    /// leaves (`NotesStore::renamed`): a rename of its own, which Undo,
    /// the review and whoever follows paths see as one. Nothing is read
    /// for an edit no name is set to follow, nor for one making the stores
    /// agree (a name is never said to differ).
    fn unfolds(&self, _ctx: &StepContext) -> Option<Vec<Box<dyn Operation>>> {
        let stores = self.stores().ok()?;
        let names: Vec<_> = stores
            .stores()
            .into_iter()
            .filter(|s| s.kept() == Kept::Name && self.policy.write_of(s.id()) != Write::Off)
            .collect();
        if names.is_empty() || self.sync {
            return None;
        }
        let path = self.entry.resolve().ok()?;
        let name = path.file_name()?;
        let read = stores.read_one(&path, &self.policy);
        // The edit will be left out: so is the name.
        if self.moved_since(&read.notes) {
            return None;
        }
        let target = self.applied_to(&read.notes);
        let new_name = names
            .iter()
            .filter(|s| read.each.iter().any(|(id, _)| *id == s.id()))
            .find_map(|s| s.renamed(name, &target))?;
        // The name is the rename's: the edit leaves it, and is never
        // unfolded again.
        let mut edit = self.clone();
        for s in &names {
            edit.policy.write.retain(|(id, _)| id != s.id());
            edit.policy.write.push((s.id().to_owned(), Write::Off));
        }
        let rename = Rename {
            entry: EntryRef::new(self.entry.id, path).with_only_name(self.entry.only_name),
            new_name,
        };
        Some(vec![Box::new(edit), Box::new(rename)])
    }
    fn check(&self, ctx: &StepContext) -> StepStatus {
        let refused = |reason: Words| {
            if self.over.is_some() {
                StepStatus::LeftOut { reason }
            } else {
                StepStatus::Conflict { reason }
            }
        };
        if self.rating.is_some_and(|r| r > super::RATING_MAX) {
            return refused(rating_range());
        }
        let Ok(stores) = self.stores() else {
            return refused(no_stores());
        };
        match self.entry.resolve() {
            Ok(p) => {
                let read = stores.read_one(&p, &self.policy);
                // Asked to make the stores agree, it is done when they do.
                let agreed = !self.sync || read.differ.is_empty();
                if self.holds_in(&read.notes) && agreed {
                    StepStatus::AlreadyDone
                } else if self.moved_since(&read.notes) {
                    refused(changed_since(name_of(&self.entry.path)))
                } else {
                    // Applied next: what was read here is what it edits.
                    ctx.keep_checked(Checked { path: p, read });
                    StepStatus::Pending { reversible: true }
                }
            }
            Err(ResolveError::Gone(p)) => refused(gone(&p)),
            Err(e) => refused(e.words()),
        }
    }
    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        self.set(ctx).map_err(|error| {
            if self.over.is_some() {
                crate::op::seen::ChangedSince(Words::of_error(error)).into()
            } else {
                error
            }
        })
    }
}

impl SetNotes {
    /// Write the notes, whole or not at all.
    fn set(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        anyhow::ensure!(
            self.rating.is_none_or(|r| r <= super::RATING_MAX),
            rating_range()
        );
        let stores = Arc::clone(self.stores()?);
        let path = self.entry.resolve()?;
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            anyhow::bail!(words!(
                notes_no_folder = "{ $path } has no folder",
                path = path.display().to_string(),
                note = "A file's notes cannot be written: its path names no folder it is in."
            ));
        };
        // What the check read just before, else read now.
        let read = ctx
            .take_checked::<Checked>()
            .filter(|checked| checked.path == path)
            .map_or_else(
                || stores.read_one(&path, &self.policy),
                |checked| checked.read,
            );
        let target = self.applied_to(&read.notes);
        let attributes = super::attribute_names(&path);
        let probe = Probe {
            path: &path,
            name,
            attributes: &attributes,
            folder: path.is_dir(),
        };
        // The stores written: the file's own first, then those that start
        // keeping notes only where those could not (a volume without
        // attributes), the one its folder already uses first.
        let mut first = Vec::new();
        let mut fallback = Vec::new();
        for store in stores.stores() {
            let mode = self.policy.write_of(store.id());
            if mode == Write::Off || !store.applies(dir) {
                continue;
            }
            if mode == Write::Fallback {
                fallback.push(store);
            } else {
                first.push((store, mode == Write::Create));
            }
        }
        fallback.sort_by_key(|s| !s.in_use(dir));
        let mut keys: Vec<RawKey> = Vec::new();
        for (store, create) in &first {
            keys.extend(store.keys(&probe, *create));
        }
        for (i, store) in fallback.iter().enumerate() {
            keys.extend(store.keys(&probe, i == 0));
        }
        let before = raw::snapshot(&path, &keys)?;
        let failed = |error: std::io::Error| {
            // Nothing is left half written.
            let _ = raw::restore(&path, &before);
            anyhow::Error::new(error).context(words!(
                notes_write_failed = "write the notes of { $path }",
                path = path.display().to_string(),
                note = "What could not be done, the reason after it: write the notes of /a/b.txt: permission denied."
            ))
        };
        let mut held = false;
        // The stores that wrote: what the others say is what was read.
        let mut written: Vec<&'static str> = Vec::new();
        // Why the stores that refused did: what is said if none held.
        let mut refused: Vec<Words> = Vec::new();
        for (store, create) in &first {
            match store.write(&probe, &target, *create) {
                Ok(Wrote::Written) => {
                    held = true;
                    written.push(store.id());
                }
                Ok(Wrote::Unchanged) => held = true,
                Ok(Wrote::NotHere) => {}
                Ok(Wrote::Refused(why)) => refused.push(why),
                Err(e) => return Err(failed(e)),
            }
        }
        for (i, store) in fallback.iter().enumerate() {
            let create = !held && i == 0;
            match store.write(&probe, &target, create) {
                Ok(Wrote::Written) => {
                    held = true;
                    written.push(store.id());
                }
                Ok(Wrote::Unchanged) => held = true,
                Ok(Wrote::NotHere) => {}
                Ok(Wrote::Refused(why)) => refused.push(why),
                Err(e) => return Err(failed(e)),
            }
        }
        if !held {
            let _ = raw::restore(&path, &before);
            if refused.is_empty() {
                anyhow::bail!(words!(
                    notes_kept_nowhere = "{ $path }: its volume keeps no notes, and no store is set to keep them beside it",
                    path = path.display().to_string()
                ));
            }
            anyhow::bail!(words!(
                notes_refused = "{ $path }: { $why }",
                path = path.display().to_string(),
                why = words::List::and(refused),
                note = "A file whose notes no store would keep: its path, then each store's reason, as a list (another file's there that it does not rewrite)."
            ));
        }
        let after = raw::snapshot(&path, &keys)?;
        // What each store says now, as skwir left it: the next read tells
        // another application's edit from this one by it. A store that did
        // not write says what it was read saying; one that wrote is read
        // again, as it keeps what it can of the notes.
        let attributes = super::attribute_names(&path);
        let probe = Probe {
            path: &path,
            name,
            attributes: &attributes,
            folder: probe.folder,
        };
        let each = stores
            .stores()
            .into_iter()
            .filter(|s| self.policy.reads(s.id()) && s.applies(dir))
            .filter_map(|s| {
                if !written.contains(&s.id()) {
                    let (_, found) = read.each.iter().find(|(id, _)| *id == s.id())?;
                    return Some((s.id().to_owned(), found.clone()));
                }
                let mut found = s.read(dir, std::slice::from_ref(&probe), None).pop()??;
                found.clean_tags();
                Some((s.id().to_owned(), found))
            })
            .collect();
        if !self.elsewhere {
            for observer in stores.observers() {
                observer(&super::Edited {
                    path: &path,
                    before: &read.notes,
                    after: &target,
                });
            }
        }
        // The name the notes were written under, which may be another
        // than the one referenced (renamed since).
        stores.remember(
            self.entry.id,
            &path,
            &super::Snapshot {
                written: target,
                each,
            },
        );
        let (_, field) = self.words();
        Ok(Some(Box::new(RestoreNotes {
            entry: EntryRef::new(self.entry.id, path).with_only_name(self.entry.only_name),
            field: field.to_owned(),
            before,
            after,
            elsewhere: self.elsewhere,
            stores: Some(stores),
        })))
    }
}

/// What [`SetNotes`]'s check read, for its apply: the file, and its
/// notes as each store said them.
struct Checked {
    path: std::path::PathBuf,
    read: super::Read,
}

/// Put back what a file's stores kept before an edit, byte for byte: the
/// inverse of [`SetNotes`], and of itself.
#[derive(Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct RestoreNotes {
    pub entry: EntryRef,
    /// The field the edit changed, for whoever follows changes.
    pub field: String,
    /// What to put back.
    pub before: Vec<Raw>,
    /// What the edit left: if the stores hold something else now, another
    /// application changed them, and that is not overwritten.
    pub after: Vec<Raw>,
    /// As the edit it puts back ([`SetNotes::elsewhere`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub elsewhere: bool,
    /// Whose snapshot of what skwir wrote is forgotten once the bytes are
    /// back.
    #[serde(skip)]
    #[schemars(skip)]
    stores: Option<Arc<NoteStores>>,
}

impl std::fmt::Debug for RestoreNotes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RestoreNotes")
            .field("entry", &self.entry)
            .field("field", &self.field)
            .finish_non_exhaustive()
    }
}

impl PartialEq for RestoreNotes {
    fn eq(&self, other: &Self) -> bool {
        self.entry == other.entry
            && self.field == other.field
            && self.before == other.before
            && self.after == other.after
    }
}

impl RestoreNotes {
    /// The registry it forgets snapshots in, given once read from data.
    #[must_use]
    pub fn with_stores(mut self, stores: Arc<NoteStores>) -> Self {
        self.stores = Some(stores);
        self
    }

    fn keys(&self) -> Vec<RawKey> {
        self.before.iter().map(|r| r.key.clone()).collect()
    }
}

impl RestoreNotes {
    /// What it is registered and serialized under.
    pub const KIND: &'static str = "restore_notes";
}

impl Operation for RestoreNotes {
    /// The file, the names of its folder (its sidecars, a name holding
    /// tags renamed), and its record in the notes' stores (ADR-079).
    fn footprint(
        &self,
        _: &crate::op::footprint::Volumes,
    ) -> Option<crate::op::footprint::Footprint> {
        Some(
            crate::op::footprint::Footprint::default()
                .made(&self.entry.path)
                .record_in(crate::op::footprint::NOTES),
        )
    }
    fn kind(&self) -> &'static str {
        Self::KIND
    }
    fn held(&self) -> usize {
        self.before
            .iter()
            .chain(&self.after)
            .filter_map(|raw| raw.value.as_ref())
            .map(Vec::len)
            .sum()
    }
    fn clone_box(&self) -> Box<dyn Operation> {
        Box::new(self.clone())
    }
    fn args(&self) -> serde_json::Value {
        serde_json::to_value(self).expect("serializable")
    }
    fn file(&self) -> Option<crate::entry::FileId> {
        Some(self.entry.id)
    }
    fn describe(&self) -> Change {
        let name = || Name::of(&self.entry.path);
        Change::Metadata {
            path: self.entry.path.clone(),
            field: self.field.clone(),
            words: Some(Tenses {
                will: words!(
                    notes_put_back = "put back the notes of { $name }",
                    name = name(),
                    note = "A step of a plan that undoes an edit of a file's notes. Begins in lower case."
                ),
                did: words!(
                    notes_put_back_done = "put back the notes of { $name }",
                    name = name(),
                    note = "The same step, done: the past of “put back”. Begins in lower case."
                ),
                already: Some(words!(
                    notes_put_back_already = "the notes of { $name } were already back",
                    name = name()
                )),
            }),
        }
    }
    fn check(&self, _ctx: &StepContext) -> StepStatus {
        let path = match self.entry.resolve() {
            Ok(p) => p,
            Err(ResolveError::Gone(p)) => {
                return StepStatus::Conflict { reason: gone(&p) };
            }
            Err(e) => {
                return StepStatus::Conflict { reason: e.words() };
            }
        };
        match raw::snapshot(&path, &self.keys()) {
            Ok(now) if now == self.before => StepStatus::AlreadyDone,
            Ok(now) if now == self.after => StepStatus::Pending { reversible: true },
            Ok(_) => StepStatus::Conflict {
                reason: changed_since(name_of(&self.entry.path)),
            },
            Err(e) => StepStatus::Conflict {
                reason: Words::of_error(e.into()),
            },
        }
    }
    fn apply(&self, _ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        let path = self.entry.resolve()?;
        let now = raw::snapshot(&path, &self.keys())?;
        anyhow::ensure!(
            now == self.after || now == self.before,
            changed_since(path.display().to_string())
        );
        let observers = match &self.stores {
            Some(stores) if !self.elsewhere => stores.observers(),
            _ => Vec::new(),
        };
        let notes = || {
            let stores = self.stores.as_ref().filter(|_| !observers.is_empty());
            stores.map(|stores| stores.read_path(&path, &stores.policy()))
        };
        let had = notes();
        raw::restore(&path, &self.before).map_err(|e| {
            anyhow::Error::new(e).context(words!(
                notes_put_back_failed = "put back the notes of { $path }",
                path = path.display().to_string(),
                note = "What could not be done, the reason after it: put back the notes of /a/b.txt: permission denied."
            ))
        })?;
        if let Some(stores) = &self.stores {
            stores.forget(self.entry.id, &path);
        }
        if let (Some(before), Some(after)) = (had, notes()) {
            for observer in &observers {
                observer(&super::Edited {
                    path: &path,
                    before: &before,
                    after: &after,
                });
            }
        }
        Ok(Some(Box::new(RestoreNotes {
            entry: EntryRef::new(self.entry.id, path).with_only_name(self.entry.only_name),
            field: self.field.clone(),
            before: now,
            after: self.before.clone(),
            elsewhere: self.elsewhere,
            stores: self.stores.clone(),
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::{Holds, Kept, NotesStore};

    /// A change of tags is said in the past as it was said to come, part by
    /// part, whatever words the file's name and the tags hold.
    #[test]
    fn a_tag_change_is_said_as_done_part_by_part() {
        let entry = EntryRef::new(
            crate::entry::FileId::new(1, 1),
            "/files/take rename tag “x”.txt",
        );
        let change = TagChange {
            add: vec!["new".into()],
            remove: vec!["old".into()],
            rename: vec![
                TagRename {
                    from: "a".into(),
                    to: Some("b".into()),
                },
                TagRename {
                    from: "c".into(),
                    to: Some("d".into()),
                },
            ],
            ..TagChange::default()
        };
        let edit = SetNotes::new(Arc::new(NoteStores::default()), entry, Policy::default())
            .change_tags(change);
        let (words, _) = edit.words();
        let name = "take rename tag “x”.txt";
        assert_eq!(
            words.will.english(),
            format!(
                "rename the tag “a” to “b” on “{name}” and rename the tag “c” to “d” on “{name}” and tag “{name}” “new” and take the tag “old” off “{name}”"
            )
        );
        assert_eq!(
            words.did.english(),
            format!(
                "renamed the tag “a” to “b” on “{name}” and renamed the tag “c” to “d” on “{name}” and tagged “{name}” “new” and took the tag “old” off “{name}”"
            )
        );
        assert_eq!(
            words.already.as_ref().map(crate::words::Words::english),
            Some(format!(
                "the tag “a” was already “b” on “{name}” and the tag “c” was already “d” on “{name}” and “{name}” was already tagged “new” and the tag “old” was already off “{name}”"
            ))
        );
    }

    fn home_tempdir() -> tempfile::TempDir {
        let base = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        tempfile::Builder::new()
            .prefix("notes-edit-")
            .tempdir_in(base)
            .unwrap()
    }

    /// A file's own attributes on a volume that refuses them.
    struct Refused;

    impl NotesStore for Refused {
        fn id(&self) -> &'static str {
            "refused"
        }
        fn title(&self) -> skwir_core::words::Words {
            Words::as_written("Refused")
        }
        fn kept(&self) -> Kept {
            Kept::Attributes
        }
        fn holds(&self) -> Holds {
            Holds::default()
        }
        fn default_write(&self) -> Write {
            Write::Create
        }
        fn read(
            &self,
            _: &Path,
            files: &[Probe<'_>],
            _: Option<&crate::metadata::Listed<'_>>,
        ) -> Vec<Option<Notes>> {
            files.iter().map(|_| None).collect()
        }
        fn keys(&self, _: &Probe<'_>, _: bool) -> Vec<RawKey> {
            Vec::new()
        }
        fn write(&self, _: &Probe<'_>, _: &Notes, _: bool) -> std::io::Result<Wrote> {
            Ok(Wrote::NotHere)
        }
    }

    /// A store beside files that writes none of them, saying why: a `._`
    /// file there it does not rewrite.
    struct Declines(&'static str);

    impl NotesStore for Declines {
        fn id(&self) -> &'static str {
            "declines"
        }
        fn title(&self) -> skwir_core::words::Words {
            Words::as_written("Declines")
        }
        fn kept(&self) -> Kept {
            Kept::Beside
        }
        fn holds(&self) -> Holds {
            Holds {
                tags: true,
                ..Holds::default()
            }
        }
        fn default_write(&self) -> Write {
            Write::Fallback
        }
        fn read(
            &self,
            _: &Path,
            files: &[Probe<'_>],
            _: Option<&crate::metadata::Listed<'_>>,
        ) -> Vec<Option<Notes>> {
            files.iter().map(|_| None).collect()
        }
        fn keys(&self, _: &Probe<'_>, _: bool) -> Vec<RawKey> {
            Vec::new()
        }
        fn write(&self, _: &Probe<'_>, _: &Notes, _: bool) -> std::io::Result<Wrote> {
            Ok(Wrote::Refused(Words::as_written(self.0)))
        }
    }

    /// Notes as JSON in `<name>.notes` beside the file.
    struct Beside(&'static str, Write);

    impl Beside {
        fn at(&self, path: &Path) -> std::path::PathBuf {
            let mut name = path.file_name().unwrap().to_os_string();
            name.push(format!(".{}", self.0));
            path.with_file_name(name)
        }
    }

    impl NotesStore for Beside {
        fn id(&self) -> &'static str {
            self.0
        }
        fn title(&self) -> crate::words::Words {
            crate::words::Words::as_written(self.0)
        }
        fn kept(&self) -> Kept {
            Kept::Beside
        }
        fn holds(&self) -> Holds {
            Holds {
                tags: true,
                rating: true,
                comment: true,
                ..Holds::default()
            }
        }
        fn default_write(&self) -> Write {
            self.1
        }
        fn in_use(&self, dir: &Path) -> bool {
            std::fs::read_dir(dir).unwrap().any(|e| {
                e.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(&format!(".{}", self.0))
            })
        }
        fn read(
            &self,
            _: &Path,
            files: &[Probe<'_>],
            _: Option<&crate::metadata::Listed<'_>>,
        ) -> Vec<Option<Notes>> {
            files
                .iter()
                .map(|f| serde_json::from_slice(&std::fs::read(self.at(f.path)).ok()?).ok())
                .collect()
        }
        fn keys(&self, f: &Probe<'_>, _: bool) -> Vec<RawKey> {
            vec![RawKey::Beside {
                path: self.at(f.path).file_name().unwrap().into(),
            }]
        }
        fn write(&self, f: &Probe<'_>, notes: &Notes, create: bool) -> std::io::Result<Wrote> {
            let at = self.at(f.path);
            if !at.exists() && !create {
                return Ok(Wrote::NotHere);
            }
            std::fs::write(at, serde_json::to_vec(notes).unwrap())?;
            Ok(Wrote::Written)
        }
    }

    fn stores(list: Vec<Arc<dyn NotesStore>>) -> Arc<NoteStores> {
        let stores = Arc::new(NoteStores::default());
        for s in list {
            stores.register("test", s);
        }
        stores
    }

    #[test]
    fn where_attributes_are_refused_the_folders_own_store_is_started_and_undone_exactly() {
        let tmp = home_tempdir();
        let file = tmp.path().join("it's a.txt");
        std::fs::write(&file, b"x").unwrap();
        let (a, b) = (Beside("a", Write::Fallback), Beside("b", Write::Fallback));
        let b_at = b.at(&file);
        // The folder already uses `b`: that one is started, not `a`.
        std::fs::write(tmp.path().join("other.txt.b"), b"{}").unwrap();
        let stores = stores(vec![Arc::new(Refused), Arc::new(a), Arc::new(b)]);
        let ctx = StepContext::detached();
        let entry = EntryRef::from_path(&file).unwrap();
        let edit = stores.edit(entry.clone()).tags(vec!["work".into()]);
        assert_eq!(edit.check(&ctx), StepStatus::Pending { reversible: true });
        let undo = edit.apply(&ctx).unwrap().unwrap();
        assert!(b_at.exists() && !tmp.path().join("it's a.txt.a").exists());
        assert_eq!(
            stores.read_path(&file, &stores.policy()).tag_names(),
            ["work"]
        );
        assert_eq!(edit.check(&ctx), StepStatus::AlreadyDone);

        // Undone: nothing was there, nothing is.
        let redo = undo.apply(&ctx).unwrap().unwrap();
        assert!(!b_at.exists());
        redo.apply(&ctx).unwrap();
        assert!(b_at.exists());

        // Changed elsewhere since: undo says so rather than overwrite it.
        let undo = stores
            .edit(entry.clone())
            .rating(Some(8))
            .apply(&ctx)
            .unwrap()
            .unwrap();
        std::fs::write(&b_at, br#"{"tags":[{"name":"theirs"}]}"#).unwrap();
        assert!(matches!(undo.check(&ctx), StepStatus::Conflict { .. }));
        assert!(undo.apply(&ctx).is_err());
        assert_eq!(
            std::fs::read(&b_at).unwrap(),
            br#"{"tags":[{"name":"theirs"}]}"#
        );
    }

    /// What skwir wrote is found however its file is named: by the listing
    /// of its folder, of a link to the folder, or by its path (a tag's,
    /// the shelf's entries). Another application's later edit of one store
    /// then wins over the others alike (notes.md).
    #[cfg(unix)]
    #[test]
    fn what_skwir_wrote_is_found_however_its_file_is_named() {
        use crate::EntryId;
        let tmp = home_tempdir();
        let cache = crate::cache::Cache::new(tmp.path().join("cache"));
        let dir = tmp.path().join("l'été");
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("it's a.jpg");
        std::fs::write(&file, b"x").unwrap();
        let (a, b) = (Beside("a", Write::Create), Beside("b", Write::Create));
        let b_at = b.at(&file);
        let stores = stores(vec![Arc::new(a), Arc::new(b)]);
        stores.keep_snapshots(cache.namespace("notes"));
        let entry = EntryRef::from_path(&file).unwrap();
        stores
            .edit(entry.clone())
            .tags(vec!["x".into()])
            .apply(&StepContext::detached())
            .unwrap();
        // Another application takes "x" off what it keeps.
        std::fs::write(&b_at, br#"{"tags":[]}"#).unwrap();
        let link = tmp.path().join("linked");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        let folder = crate::fs::stat::id_of(&dir).unwrap();
        let name = file.file_name().unwrap();
        let listed = EntryId::in_folder(entry.id, folder, name);
        let policy = stores.policy();
        for (dir, id) in [
            (&dir, listed),
            (&link, listed),
            (&dir, EntryId::at_path(entry.id, &file)),
            (&link, EntryId::at_path(entry.id, &link.join(name))),
        ] {
            let read = stores.read(dir, &[(name, Some(id), false)], &policy, None);
            assert!(
                read[0].notes.tag_names().is_empty(),
                "{} {id:?}: {:?}",
                dir.display(),
                read[0].notes
            );
        }
    }

    #[test]
    fn with_no_store_to_keep_them_an_edit_says_so_and_writes_nothing() {
        let tmp = home_tempdir();
        let file = tmp.path().join("a.txt");
        std::fs::write(&file, b"x").unwrap();
        let stores = stores(vec![
            Arc::new(Refused),
            Arc::new(Beside("a", Write::Update)),
        ]);
        let entry = EntryRef::from_path(&file).unwrap();
        let err = stores
            .edit(entry)
            .tags(vec!["x".into()])
            .apply(&StepContext::detached())
            .unwrap_err();
        assert!(err.to_string().contains("keeps no notes"), "{err}");
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
    }

    /// A store that will not write the file says why, where no other
    /// keeps its notes; where one does, the edit is done.
    #[test]
    fn a_store_that_refuses_a_file_says_why_when_no_store_keeps_its_notes() {
        let tmp = home_tempdir();
        let file = tmp.path().join("it's a.txt");
        std::fs::write(&file, b"x").unwrap();
        let why = "“._it's a.txt” beside it is laid out otherwise than a Mac writes one";
        let entry = EntryRef::from_path(&file).unwrap();
        let err = stores(vec![Arc::new(Refused), Arc::new(Declines(why))])
            .edit(entry.clone())
            .tags(vec!["x".into()])
            .apply(&StepContext::detached())
            .unwrap_err()
            .to_string();
        assert_eq!(err, format!("{}: {why}", file.display()));
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
        let stores = stores(vec![
            Arc::new(Declines(why)),
            Arc::new(Beside("a", Write::Create)),
        ]);
        stores
            .edit(entry)
            .tags(vec!["x".into()])
            .apply(&StepContext::detached())
            .unwrap();
        assert_eq!(stores.read_path(&file, &stores.policy()).tag_names(), ["x"]);
    }

    /// The user's edits are told as they are made, and as they are undone;
    /// what is brought from elsewhere, and its undo, never.
    #[test]
    fn an_edit_of_the_user_s_is_told_and_one_from_elsewhere_is_not() {
        type Told = (Vec<String>, Vec<String>);
        let tmp = home_tempdir();
        let file = tmp.path().join("it's a.txt");
        std::fs::write(&file, b"x").unwrap();
        let stores = stores(vec![Arc::new(Beside("a", Write::Create))]);
        let told: Arc<parking_lot::Mutex<Vec<Told>>> = Arc::default();
        let heard = Arc::clone(&told);
        stores.observe_edits(
            "listens",
            Arc::new(move |edited| {
                let names = |notes: &Notes| -> Vec<String> {
                    notes.tag_names().iter().map(ToString::to_string).collect()
                };
                heard
                    .lock()
                    .push((names(edited.before), names(edited.after)));
            }),
        );
        let ctx = StepContext::detached();
        let entry = EntryRef::from_path(&file).unwrap();
        let tag = |name: &str| stores.edit(entry.clone()).tags(vec![name.into()]);
        let undo = tag("mine").apply(&ctx).unwrap().unwrap();
        undo.apply(&ctx).unwrap();
        let names = || vec!["mine".to_owned()];
        let mine = [(vec![], names()), (names(), vec![])];
        assert_eq!(*told.lock(), mine);

        let undo = tag("theirs").elsewhere().apply(&ctx).unwrap().unwrap();
        undo.apply(&ctx).unwrap();
        assert_eq!(*told.lock(), mine);

        stores.unregister_owner("listens");
        tag("after").apply(&ctx).unwrap();
        assert_eq!(*told.lock(), mine);
    }

    #[test]
    fn an_edit_is_data_that_comes_back_with_its_stores() {
        let stores = stores(vec![Arc::new(Beside("a", Write::Create))]);
        let edit = stores
            .edit(EntryRef::new(crate::entry::FileId::new(1, 2), "/x/a.txt"))
            .tags(vec!["work".into()])
            .comment(None);
        let data = edit.args();
        assert_eq!(
            data["policy"]["write"][0],
            serde_json::json!(["a", "create"])
        );
        let back: SetNotes = serde_json::from_value(data).unwrap();
        assert_eq!(back.with_stores(stores), edit);
    }
}
