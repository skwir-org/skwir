//! What the user's own edits in Skwir made of the files' notes and no
//! machine was told yet (ADR-181, 4), by the files' paths in their synced
//! folder: a note removed so is told from one lost, whatever became of the
//! file since. Noted in memory as each edit is made, and kept in the cache
//! as its plan ends.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use skwir_core::app::App;
use skwir_core::notes::Edited;

use crate::base::Bases;
use crate::file::folded;
use crate::walk;

/// What the edits last made of each note they changed, and when, by this
/// machine's clock.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Edits {
    /// By the tag as tags are compared: whether it was given, or taken off.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tags: BTreeMap<String, (bool, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<(Option<u64>, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<(Option<String>, u64)>,
}

impl Edits {
    fn of(edit: &Edited<'_>, at: u64) -> Self {
        let (before, after) = (walk::values_of(edit.before), walk::values_of(edit.after));
        let mut edits = Edits::default();
        for (from, to, has) in [(&before, &after, false), (&after, &before, true)] {
            let changed = from.tags.iter().map(|tag| folded(tag));
            let changed = changed.filter(|tag| !to.has(tag));
            edits.tags.extend(changed.map(|tag| (tag, (has, at))));
        }
        if before.rating != after.rating {
            edits.rating = Some((after.rating, at));
        }
        if before.comment != after.comment {
            edits.comment = Some((after.comment, at));
        }
        edits
    }

    /// Take the later of each note.
    pub(crate) fn take(&mut self, other: Edits) {
        for (tag, edit) in other.tags {
            let known = self.tags.entry(tag).or_insert(edit);
            if known.1 < edit.1 {
                *known = edit;
            }
        }
        let later = |known: Option<u64>, at: u64| known.is_none_or(|known| known < at);
        if let Some(edit) = other.rating
            && later(self.rating.map(|(_, at)| at), edit.1)
        {
            self.rating = Some(edit);
        }
        if let Some(edit) = other.comment
            && later(self.comment.as_ref().map(|(_, at)| *at), edit.1)
        {
            self.comment = Some(edit);
        }
    }

    /// Those made until `until` are told.
    fn told(&mut self, until: u64) {
        self.tags.retain(|_, (_, at)| *at > until);
        self.rating = self.rating.filter(|(_, at)| *at > until);
        self.comment = self.comment.take().filter(|(_, at)| *at > until);
    }

    fn is_empty(&self) -> bool {
        self.tags.is_empty() && self.rating.is_none() && self.comment.is_none()
    }
}

/// A folder's, by its files' paths as a notes file names them.
pub(crate) type Untold = BTreeMap<String, Edits>;

/// Forget what `told` says was told, each file's until a time.
pub(crate) fn forget(untold: &mut Untold, told: &BTreeMap<String, u64>) {
    for (key, until) in told {
        if let Some(edits) = untold.get_mut(key) {
            edits.told(*until);
            if edits.is_empty() {
                untold.remove(key);
            }
        }
    }
}

/// The edits of the plans under way.
#[derive(Clone, Default)]
pub(crate) struct Made(Arc<Mutex<HashMap<PathBuf, Edits>>>);

impl Made {
    pub(crate) fn note(&self, edit: &Edited<'_>) {
        let edits = Edits::of(edit, walk::now());
        if !edits.is_empty() {
            let mut made = self.0.lock();
            made.entry(edit.path.to_owned()).or_default().take(edits);
        }
    }

    /// A plan ended: keep those of the folders synced, forget the others.
    pub(crate) fn keep(&self, app: &App, bases: &Bases) {
        let made = std::mem::take(&mut *self.0.lock());
        if made.is_empty() {
            return;
        }
        let mut leads: HashMap<PathBuf, Option<PathBuf>> = HashMap::new();
        for synced in crate::listed(app) {
            let folder = std::fs::canonicalize(&synced.folder).ok();
            let mut lead = |path: &Path| {
                // Named through a link: where its folder is.
                let (parent, name) = (path.parent()?, path.file_name()?);
                let at = leads.entry(parent.to_owned());
                let at = at.or_insert_with(|| std::fs::canonicalize(parent).ok());
                walk::relative(folder.as_deref()?, &at.as_ref()?.join(name))
            };
            let within: Untold = (made.iter())
                .filter_map(|(path, edits)| {
                    let key = walk::relative(&synced.folder, path).or_else(|| lead(path))?;
                    Some((key, edits.clone()))
                })
                .collect();
            if !within.is_empty() {
                bases.edited(&synced.id, &synced.folder, |untold| {
                    for (key, edits) in within {
                        untold.entry(key).or_default().take(edits);
                    }
                });
            }
        }
    }
}
