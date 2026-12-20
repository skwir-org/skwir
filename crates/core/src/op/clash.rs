//! A name already taken where a copy, a move or a link goes (ADR-054), or
//! where a step makes something new (an archive extracted or made,
//! ADR-059): found by the dry run before anything is done, answered once,
//! and the answers made the plan ([`settle`]): a copy, a move, a link or
//! what is made under a new name, a Trash step before what replaces, the
//! steps of a merge, an `Rmdir` for each folder a move-merge emptied, a
//! step that makes a folder merged into the one there (`merge_made`). What
//! is never asked is settled the same way: a copy or a link into its own
//! folder, two items of one name, an item already there whole, a link
//! already made, what is made there already.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::{
    Change, Copy, Delete, EntryRef, Link, Made, MadeItem, MadeTree, Move, Operation, Placing,
    Rmdir, StepContext, StepStatus, Trash, Uncopy, builtin,
};

/// What is replaced at `there` goes: to the trash, or for good where its
/// volume keeps none (a network folder a program mounts, reached through
/// a link or not), as the question said ([`replaces_for_good`]), by Move
/// to Trash's rule (`StepContext::keeps_no_trash_for`: a link inside a
/// remote that leads back here is this machine's).
fn put_aside(there: EntryRef, ctx: &StepContext) -> Box<dyn Operation> {
    if ctx.keeps_no_trash_for(&there) {
        Box::new(Delete { entry: there })
    } else {
        Box::new(Trash { entry: there })
    }
}

/// Whether what is at `there` would go for good, replaced: what
/// [`put_aside`] does with it, by the same rule, its identity a stat of
/// it (gone: by its path).
fn goes_for_good(there: &Path, ctx: &StepContext) -> bool {
    EntryRef::from_path(there).map_or_else(
        || ctx.keeps_no_trash(there),
        |there| ctx.keeps_no_trash_for(&there),
    )
}

/// Whether what `clash` replaces would go for good: where it is keeps no
/// trash. The question says so before anyone chooses Replace: told as the
/// clash was met ([`Clash::for_good`]), nothing read while it is drawn.
pub fn replaces_for_good(clash: &Clash) -> bool {
    clash.for_good
}

/// What becomes of an item whose name a file takes, or of a file whose
/// name a folder takes.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FileChoice {
    /// Both: what comes is named `name (copy).ext`, a link `name
    /// (link).ext` ([`copy_name`]).
    #[default]
    KeepBoth,
    /// What was there goes to the Trash, its companions with it.
    Replace,
    /// Replaced when what comes changed later than what is there, else
    /// skipped.
    ReplaceIfNewer,
    /// It stays where it is.
    Skip,
}

/// What becomes of a folder whose name a folder takes.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FolderChoice {
    /// Into the folder there: what is not there goes whole, a folder that
    /// is there is merged in turn, a file that is there follows the files'
    /// choice.
    #[default]
    Merge,
    KeepBoth,
    Skip,
}

/// What becomes of one item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Choice {
    KeepBoth,
    Replace,
    ReplaceIfNewer,
    Skip,
    Merge,
}

impl From<FileChoice> for Choice {
    fn from(choice: FileChoice) -> Self {
        match choice {
            FileChoice::KeepBoth => Choice::KeepBoth,
            FileChoice::Replace => Choice::Replace,
            FileChoice::ReplaceIfNewer => Choice::ReplaceIfNewer,
            FileChoice::Skip => Choice::Skip,
        }
    }
}

impl From<FolderChoice> for Choice {
    fn from(choice: FolderChoice) -> Self {
        match choice {
            FolderChoice::Merge => Choice::Merge,
            FolderChoice::KeepBoth => Choice::KeepBoth,
            FolderChoice::Skip => Choice::Skip,
        }
    }
}

/// What a plan does with every name taken: said beforehand by an agent or
/// a script (`on_conflict`), or the user's choice for all of a kind.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
pub struct Policy {
    /// For a file, and for a file and a folder of one name.
    #[serde(default)]
    pub files: FileChoice,
    /// For a folder onto a folder.
    #[serde(default)]
    pub folders: FolderChoice,
}

/// The answer to a plan's clashes: for all of a kind, and for some one by
/// one, by their key ([`Clash::key`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub policy: Policy,
    pub each: HashMap<(usize, PathBuf), Choice>,
    /// The names typed for what is kept beside what is there, by their
    /// clash's key: taken where Keep Both is chosen, the name a person can
    /// use (`valid_file_name`) and free there as the plan is settled
    /// (what an earlier step makes too, in any case where the folder tells
    /// none apart). The dialog looked for each where it goes; one taken
    /// since (another program's file, another row's choice changed) is
    /// kept under the first name free as the plan is settled, worked out
    /// again then ([`Clash::kept_as`]'s rule).
    pub names: HashMap<(usize, PathBuf), OsString>,
}

impl Answer {
    /// The same choice for all of a kind.
    pub fn all(policy: Policy) -> Self {
        Answer {
            policy,
            each: HashMap::new(),
            names: HashMap::new(),
        }
    }

    /// The name typed for `key`'s clash, where it is one a person can use
    /// and `free` says no other has it.
    fn typed(&self, key: &(usize, PathBuf), free: impl Fn(&OsStr) -> bool) -> Option<OsString> {
        self.names
            .get(key)
            .filter(|name| super::valid_file_name(name).is_ok() && free(name))
            .cloned()
    }

    /// What becomes of `clash`: its own choice, else its kind's.
    pub fn choice(&self, clash: &Clash) -> Choice {
        self.each.get(&clash.key()).copied().unwrap_or_else(|| {
            if clash.folders() {
                self.policy.folders.into()
            } else {
                self.policy.files.into()
            }
        })
    }
}

/// One side of a clash: what comes, or what is there. A link is what it
/// is, not what it leads to: a link to a folder is never merged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Side {
    pub path: PathBuf,
    pub folder: bool,
    /// A file's size; a folder's is not counted, and what a step makes
    /// has one only where the step knows it beforehand (`Made::size`).
    pub size: Option<u64>,
    pub modified: Option<SystemTime>,
}

impl Side {
    fn of(path: &Path) -> Self {
        let meta = std::fs::symlink_metadata(path).ok();
        let folder = meta.as_ref().is_some_and(std::fs::Metadata::is_dir);
        Side {
            path: path.to_path_buf(),
            folder,
            size: meta
                .as_ref()
                .filter(|_| !folder)
                .map(std::fs::Metadata::len),
            modified: meta.and_then(|m| m.modified().ok()),
        }
    }
}

/// What a plan does with an item whose name is taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Copy,
    Move,
    Link,
    /// Makes something new there ([`Made`]): what the question says of it
    /// (the verb on its button, what nothing is until it is answered), and
    /// whether a folder it makes is merged into a folder there, as the
    /// step says what it makes item by item (`Operation::made_tree`).
    Make {
        words: std::sync::Arc<super::MakeWords>,
        merges: bool,
    },
}

/// A name taken where an item goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    /// The plan's step it is in: a merge's are in its folder's.
    pub step: usize,
    /// The clash of the folder it is in, merged: its index in the list.
    pub inside: Option<usize>,
    /// Copied, moved or linked.
    pub act: Act,
    /// What comes: for a link, what it leads to.
    pub source: Side,
    pub there: Side,
    /// What is there would go for good if replaced: its volume keeps no
    /// trash (`StepContext::keeps_no_trash`), as the plan found it where
    /// the clash was met.
    pub for_good: bool,
    /// The name what comes is kept under beside what is there, chosen
    /// Keep Both and given no name of its own ([`Answer::names`]): the
    /// first free (`name (copy).ext`, `name (2).ext`), as the clash was
    /// met.
    pub kept_as: OsString,
}

impl Clash {
    /// What an answer knows it by: its step and the path taken.
    pub fn key(&self) -> (usize, PathBuf) {
        (self.step, self.there.path.clone())
    }

    /// A folder onto a folder: merged, both kept, or skipped. Any other
    /// takes a file's choices, and so do a link to a folder (a link is
    /// what it is, never merged) and a folder a step makes that cannot say
    /// what it holds (an archive whose listing is cut short).
    pub fn folders(&self) -> bool {
        let merges = match self.act {
            Act::Copy | Act::Move => true,
            Act::Make { merges, .. } => merges,
            Act::Link => false,
        };
        merges && self.source.folder && self.there.folder
    }

    /// What it says where no one is asked: the dry run's words.
    pub fn said(&self) -> crate::words::Words {
        crate::words!(
            clash_taken = "{ $name } is already there",
            name = crate::words::Name(
                self.there
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            ),
            note = "Why a copy, a move or a link does not go on, where no one is asked: its name is taken in the folder it goes to."
        )
    }
}

/// A plan's steps with its clashes settled.
pub struct Settled {
    pub steps: Vec<Box<dyn Operation>>,
    /// The names taken that were met, in plan order, a merged folder's
    /// after it.
    pub clashes: Vec<Clash>,
    /// Whether the steps differ from the plan's.
    pub changed: bool,
    /// The plan's items that do something (not skipped), the first one by
    /// its own step where it has one (under its new name): `None` for none.
    pub items: Option<super::Items>,
    /// For each of `steps`, the step of the plan it comes from, by its
    /// index there: what a review says of the step asked (its mark, its
    /// checkbox) it says of each step that step became.
    pub origins: Vec<usize>,
}

/// `steps` with every name taken settled as `answer` says, and what is
/// never asked as ADR-054 says; and the clashes met on the way. With
/// [`Answer::default`], the clashes a dialog lists: what the defaults
/// meet (a folder merged, its own clashes after it). Reads the disk: on
/// the plan's thread.
pub fn settle(steps: &[Box<dyn Operation>], answer: &Answer, ctx: &StepContext) -> Settled {
    // Nothing changes on the disk as names are settled: what a merge
    // reads of a folder, it does not read again for its items.
    ctx.keeping_states(|| settle_names(steps, answer, ctx))
}

/// [`settle`], each folder's state read kept for the whole of it.
fn settle_names(steps: &[Box<dyn Operation>], answer: &Answer, ctx: &StepContext) -> Settled {
    let mut walk = Walk {
        ctx,
        answer,
        out: Vec::with_capacity(steps.len()),
        clashes: Vec::new(),
        changed: false,
    };
    let (mut count, mut first, mut placed, mut each) = (0, None, Vec::new(), Vec::new());
    let mut origins = Vec::with_capacity(steps.len());
    for (i, step) in steps.iter().enumerate() {
        let asked = step.describe();
        let before = walk.out.len();
        match (Transfer::of(step.as_ref()), step.makes(ctx)) {
            (Some(transfer), _) => walk.place(i, transfer, None),
            (None, Some(made)) => walk.make(i, step.as_ref(), &made),
            (None, None) => walk.push(step.clone_box()),
        }
        origins.resize(walk.out.len(), i);
        let done = &walk.out[before..];
        if done.is_empty() {
            continue;
        }
        count += 1;
        // The item as done: by its own step where it has one (under its
        // new name), else as asked (a folder merged into, which its steps
        // fill).
        let from = match &asked {
            Change::Copy { from, .. } | Change::Move { from, .. } | Change::Link { from, .. } => {
                Some(from.clone())
            }
            _ => None,
        };
        let made = matches!(asked, Change::Create { .. });
        let own = done
            .iter()
            .map(|s| s.describe())
            .enumerate()
            .find(|(_, c)| {
                matches!(c, Change::Copy { from: f, .. } | Change::Move { from: f, .. }
                    | Change::Link { from: f, .. } if Some(f) == from.as_ref())
                    || made && matches!(c, Change::Create { .. })
            });
        let (said, item) = match own {
            Some((at, own)) => (super::ItemSaid::Step(before + at), own),
            None => (super::ItemSaid::Asked(asked.clone()), asked),
        };
        each.push(super::ItemSteps {
            start: before,
            said,
        });
        placed.extend(item.placed().map(Path::to_path_buf));
        first.get_or_insert(item);
    }
    Settled {
        steps: walk.out,
        clashes: walk.clashes,
        changed: walk.changed,
        origins,
        items: first.map(|first| super::Items {
            first,
            count,
            placed,
            steps: each,
        }),
    }
}

/// Whether a step of `steps` copies, moves, links or makes something
/// under a name: a plan with none has no name to settle. May read what a
/// step makes of (`Operation::makes`): on the plan's thread.
pub fn takes_names(steps: &[Box<dyn Operation>], ctx: &StepContext) -> bool {
    steps
        .iter()
        .any(|step| Transfer::of(step.as_ref()).is_some() || step.makes(ctx).is_some())
}

/// A copy, a move or a link, as the walk takes it.
#[derive(Clone)]
enum Transfer {
    Copy(Copy),
    Move(Move),
    Link(Link),
}

impl Transfer {
    fn of(step: &dyn Operation) -> Option<Self> {
        let any = step.as_any()?;
        any.downcast_ref::<Copy>()
            .cloned()
            .map(Transfer::Copy)
            .or_else(|| any.downcast_ref::<Move>().cloned().map(Transfer::Move))
            .or_else(|| any.downcast_ref::<Link>().cloned().map(Transfer::Link))
    }

    fn entry(&self) -> &EntryRef {
        match self {
            Transfer::Copy(c) => &c.entry,
            Transfer::Move(m) => &m.entry,
            Transfer::Link(l) => &l.entry,
        }
    }

    fn act(&self) -> Act {
        match self {
            Transfer::Copy(_) => Act::Copy,
            Transfer::Move(_) => Act::Move,
            Transfer::Link(_) => Act::Link,
        }
    }

    fn moving(&self) -> bool {
        matches!(self, Transfer::Move(_))
    }

    fn preserve_attributes(&self) -> bool {
        match self {
            Transfer::Copy(copy) => copy.preserve_attributes,
            Transfer::Move(_) | Transfer::Link(_) => true,
        }
    }

    fn target(&self, src: &Path) -> PathBuf {
        match self {
            Transfer::Copy(c) => c.target(src),
            Transfer::Move(m) => m.target(src),
            Transfer::Link(l) => l.target(src),
        }
    }

    /// The same, under `name`.
    fn named(self, name: OsString) -> Self {
        match self {
            Transfer::Copy(c) => Transfer::Copy(Copy {
                new_name: Some(name),
                ..c
            }),
            Transfer::Move(m) => Transfer::Move(Move {
                new_name: Some(name),
                ..m
            }),
            Transfer::Link(l) => Transfer::Link(Link {
                new_name: Some(name),
                ..l
            }),
        }
    }

    /// The same done to `entry`, into `dest_dir` under its name: an item of
    /// a folder merged.
    fn child(&self, entry: EntryRef, dest_dir: PathBuf) -> Self {
        match self {
            Transfer::Copy(c) => Transfer::Copy(Copy {
                entry,
                dest_dir,
                new_name: None,
                preserve_attributes: c.preserve_attributes,
            }),
            Transfer::Move(_) => Transfer::Move(Move::new(entry, dest_dir)),
            Transfer::Link(_) => Transfer::Link(Link::new(entry, dest_dir)),
        }
    }

    fn boxed(self) -> Box<dyn Operation> {
        match self {
            Transfer::Copy(c) => Box::new(c),
            Transfer::Move(m) => Box::new(m),
            Transfer::Link(l) => Box::new(l),
        }
    }
}

struct Walk<'a> {
    ctx: &'a StepContext,
    answer: &'a Answer,
    out: Vec<Box<dyn Operation>>,
    clashes: Vec<Clash>,
    changed: bool,
}

impl Walk<'_> {
    /// A step of the settled plan: the steps after it find what it does.
    fn push(&mut self, step: Box<dyn Operation>) {
        self.ctx.foresee(&step.describe());
        self.out.push(step);
    }

    /// A step the plan had, kept as it was or changed.
    fn keep(&mut self, transfer: Transfer, changed: bool) {
        self.changed |= changed;
        self.push(transfer.boxed());
    }

    fn place(&mut self, step: usize, transfer: Transfer, inside: Option<usize>) {
        let child = inside.is_some();
        // What cannot be resolved, or leaves the trash (a restore, with
        // rules of its own), is the dry run's to judge.
        let Ok(src) = transfer.entry().resolve() else {
            return self.keep(transfer, child);
        };
        if transfer.moving() && builtin::in_trash(&src).is_some() {
            return self.keep(transfer, child);
        }
        let target = transfer.target(&src);
        let linking = transfer.act() == Act::Link;
        let Ok(relation) = builtin::transfer_target(&src, &target) else {
            // The step's check will explain what cannot be resolved.
            return self.keep(transfer, child);
        };
        if relation == builtin::TransferTarget::SameEntry {
            // Moving an entry to itself is already done, even through an
            // alias. Copying or linking beside itself makes another entry.
            if transfer.moving() {
                self.keep(transfer, child);
            } else {
                self.keep_both(transfer, &src, &target);
            }
            return;
        }
        if !linking && relation == builtin::TransferTarget::InsideSource {
            return self.keep(transfer, child);
        }
        // Onto what an earlier step puts there (two items of one name).
        if self.ctx.made(&target) {
            return self.keep_both(transfer, &src, &target);
        }
        if !self.ctx.exists(&target) {
            return self.keep(transfer, child);
        }
        // There already: the link made, or the item verified whole, its
        // kept metadata and companions, and its bytes where they must be
        // proven (a move's always). A copy or a link has nothing to do,
        // and a move leaves what was moved in the trash.
        let there = if linking {
            std::fs::read_link(&target).is_ok_and(|says| says == src)
        } else {
            builtin::same_tree(
                &src,
                &target,
                transfer.preserve_attributes(),
                transfer.moving(),
                self.ctx,
            )
            .unwrap_or(false)
        };
        if there {
            if transfer.moving() {
                self.changed = true;
                // Where it keeps no trash, the original goes for good, as a
                // move's does once copied: Undo copies it back.
                let entry = transfer.entry();
                if self
                    .ctx
                    .keeps_no_trash_for(&EntryRef::new(entry.id, src.clone()))
                    && let Some(copy) = EntryRef::from_path(&target)
                {
                    // Its companions are there whole too (`same_tree`):
                    // they go with it.
                    let beside = self
                        .ctx
                        .companions()
                        .existing_as(&src, &|at| self.ctx.exists(at))
                        .into_iter()
                        .map(|found| found.path);
                    return self.push(Box::new(Uncopy {
                        made_as: builtin::made_state(&src),
                        beside: builtin::MadeBeside::now(beside),
                        entry: EntryRef::new(entry.id, src).with_only_name(entry.only_name),
                        source: copy,
                        preserve_attributes: true,
                    }));
                }
                return self.push(Box::new(Trash {
                    entry: transfer.entry().clone(),
                }));
            }
            return self.keep(transfer, child);
        }
        // What comes is read once: its kind names what is kept beside.
        let source = Side::of(&src);
        let kept_as = self.kept_as(&transfer, source.folder, &target);
        let clash = Clash {
            step,
            inside,
            act: transfer.act(),
            source,
            there: Side::of(&target),
            for_good: goes_for_good(&target, self.ctx),
            kept_as,
        };
        let choice = self.answer.choice(&clash);
        let index = self.clashes.len();
        let newer = matches!((clash.source.modified, clash.there.modified),
            (Some(source), Some(there)) if source > there);
        let folders = clash.folders();
        let dir = target.parent().unwrap_or(Path::new("/"));
        let kept_as = self
            .answer
            .typed(&clash.key(), |n| !self.ctx.exists(&dir.join(n)))
            .unwrap_or_else(|| clash.kept_as.clone());
        self.clashes.push(clash);
        self.changed = true;
        match choice {
            Choice::Skip => {}
            Choice::ReplaceIfNewer if !newer => {}
            Choice::Replace | Choice::ReplaceIfNewer => self.replace(transfer, &src, &target),
            Choice::Merge if folders => self.merge(step, &transfer, &src, &target, index),
            Choice::Merge | Choice::KeepBoth => self.keep(transfer.named(kept_as), true),
        }
    }

    fn keep_both(&mut self, transfer: Transfer, src: &Path, target: &Path) {
        let folder = std::fs::symlink_metadata(src).is_ok_and(|m| m.is_dir());
        let name = self.kept_as(&transfer, folder, target);
        self.keep(transfer.named(name), true);
    }

    /// The first name free beside `target` for what `transfer` brings, a
    /// `folder` or not: `name (copy).ext`, a link's `name (link).ext`.
    fn kept_as(&self, transfer: &Transfer, folder: bool, target: &Path) -> OsString {
        let dir = target.parent().unwrap_or(Path::new("/"));
        let word = if transfer.act() == Act::Link {
            "link"
        } else {
            "copy"
        };
        kept_name(target.file_name().unwrap_or_default(), word, folder, |n| {
            self.ctx.exists(&dir.join(n))
        })
    }

    /// What `op` makes ([`Made`]), its name settled: fixed in the step
    /// where the step found it (an archive's one member), made beside
    /// what an earlier step makes there (two archives of one name
    /// extracted into one folder), or as the answer says where something
    /// is there: a folder's choices for a folder onto a folder where the
    /// step says what it makes item by item, else a file's. Made there
    /// already, it is done. What is there is never put in the trash when
    /// it is, or holds, what the step reads (`Made::inputs`): the step's
    /// check says so instead.
    fn make(&mut self, step: usize, op: &dyn Operation, made: &Made) {
        let target = &made.target;
        let named = target
            .file_name()
            .and_then(|name| op.made_as(name.to_owned()))
            .filter(|named| named.args() != op.args());
        self.changed |= named.is_some();
        let op = named.as_deref().unwrap_or(op);
        let earlier = self.ctx.made(target);
        let status = (earlier || self.ctx.exists(target)).then(|| op.check(self.ctx));
        if earlier {
            return self.make_beside(op, made);
        }
        if status.is_none_or(|status| status == StepStatus::AlreadyDone) {
            return self.push(op.clone_box());
        }
        let words = std::sync::Arc::new(made.words.clone());
        let there = Side::of(target);
        // A folder onto a folder is merged where the step says all it
        // makes.
        let tree = (made.folder && there.folder)
            .then(|| op.made_tree(self.ctx))
            .flatten();
        // What comes is what the step makes, not what it reads (the
        // archive extracted, the first file compressed): a folder or a
        // file, of the size the step foresees if it does, as new as the
        // latest change among what it reads, a file deep in a folder as
        // well as the folder.
        let clash = Clash {
            step,
            inside: None,
            act: Act::Make {
                words,
                merges: tree.is_some(),
            },
            source: Side {
                path: made.from.clone(),
                folder: made.folder,
                size: made.size,
                modified: newest(&made.inputs, self.ctx),
            },
            for_good: goes_for_good(&there.path, self.ctx),
            there,
            kept_as: self.beside_name(made),
        };
        let choice = self.answer.choice(&clash);
        let newer = matches!((clash.source.modified, clash.there.modified),
            (Some(source), Some(there)) if source > there);
        let folders = clash.folders();
        let index = self.clashes.len();
        let dir = target.parent().unwrap_or(Path::new("/"));
        let kept_as = self
            .answer
            .typed(&clash.key(), |n| !self.ctx.exists(&dir.join(n)))
            .unwrap_or_else(|| clash.kept_as.clone());
        self.clashes.push(clash);
        self.changed = true;
        match choice {
            Choice::Skip => {}
            Choice::ReplaceIfNewer if !newer => {}
            Choice::Replace | Choice::ReplaceIfNewer => {
                let holds_input = made.inputs.iter().any(|input| input.starts_with(target));
                if !holds_input && let Some(there) = EntryRef::from_path(target) {
                    self.push(put_aside(there, self.ctx));
                }
                self.push(op.clone_box());
            }
            // A folder's choices are a folder's that says what it holds.
            Choice::Merge if folders => match &tree {
                Some(tree) => self.merge_made(step, op, made, tree, index),
                None => self.make_named(op, kept_as),
            },
            Choice::Merge | Choice::KeepBoth => self.make_named(op, kept_as),
        }
    }

    /// What `op` makes merged into the folder there under its name, as a
    /// copy's folder is (`merge`): what is not there placed whole, what is
    /// there the same left as it is ([`MadeTree::sames`], one walk), a
    /// folder there merged in turn, and anything else there asked about
    /// with its kind's choices, a folder's onto a folder, a file's
    /// otherwise. What is replaced goes first (never what the step reads,
    /// or what holds it: the step's check says its name is taken); then
    /// the step, placing what it places ([`Placing`]), kept beside under
    /// the first name free (`photo (2).jpg`, as what a step makes is):
    /// free of what is there, of what any other item goes to, and of every
    /// name the step brings into that folder, placed or not.
    fn merge_made(
        &mut self,
        step: usize,
        op: &dyn Operation,
        made: &Made,
        tree: &MadeTree,
        index: usize,
    ) {
        let target = &made.target;
        let words = std::sync::Arc::new(made.words.clone());
        let same = tree.sames(target, self.ctx.cancel_token());
        let children = tree.children();
        let none: &[&Path] = &[];
        let items = |folder: &Path| -> Vec<&Path> {
            let mut items = children.get(folder).map_or(none, Vec::as_slice).to_vec();
            // Taken from the end: the first name first.
            items.reverse();
            items
        };
        let mut placing: Vec<Placing> = Vec::new();
        let mut aside = Vec::new();
        // Where each item placed goes, below the folder: what a name kept
        // beside is not.
        let mut taken: HashSet<PathBuf> = HashSet::new();
        // Depth first, in their names' order: a folder's clashes right
        // after it, as the dialog lists them.
        let mut walk = vec![(index, items(Path::new("")))];
        while let Some(top) = walk.last_mut() {
            let inside = top.0;
            let Some(path) = top.1.pop() else {
                walk.pop();
                continue;
            };
            if same.contains(path) {
                continue;
            }
            let there = target.join(path);
            if !self.ctx.exists(&there) {
                taken.insert(path.to_path_buf());
                placing.push(Placing::same(path));
                continue;
            }
            let item = tree.get(path);
            let folder = item == Some(&MadeItem::Folder);
            let (size, modified) = match item {
                Some(MadeItem::File { size, modified }) => (*size, *modified),
                _ => (None, None),
            };
            // Never a name the archive brings there (`a (2).jpg` beside
            // `a.jpg`): placed now or later, or skipped.
            let free = |n: &OsStr| {
                let beside = path.with_file_name(n);
                !(taken.contains(&beside)
                    || tree.get(&beside).is_some()
                    || self.ctx.exists(&target.join(&beside)))
            };
            let kept_as = kept_name(path.file_name().unwrap_or_default(), "", folder, |n| {
                !free(n)
            });
            let clash = Clash {
                step,
                inside: Some(inside),
                act: Act::Make {
                    words: std::sync::Arc::clone(&words),
                    merges: true,
                },
                source: Side {
                    path: made.from.join(path),
                    folder,
                    size,
                    modified,
                },
                there: Side::of(&there),
                for_good: goes_for_good(&there, self.ctx),
                kept_as,
            };
            let choice = self.answer.choice(&clash);
            let name = self
                .answer
                .typed(&clash.key(), free)
                .unwrap_or_else(|| clash.kept_as.clone());
            let newer = matches!((clash.source.modified, clash.there.modified),
                (Some(source), Some(there)) if source > there);
            let folders = clash.folders();
            let at = self.clashes.len();
            self.clashes.push(clash);
            match choice {
                Choice::Skip => {}
                Choice::ReplaceIfNewer if !newer => {}
                Choice::Replace | Choice::ReplaceIfNewer => {
                    let holds_input = made.inputs.iter().any(|input| input.starts_with(&there));
                    if !holds_input && let Some(entry) = EntryRef::from_path(&there) {
                        aside.push(put_aside(entry, self.ctx));
                    }
                    taken.insert(path.to_path_buf());
                    placing.push(Placing::same(path));
                }
                Choice::Merge if folders => walk.push((at, items(path))),
                Choice::Merge | Choice::KeepBoth => {
                    let to = path.with_file_name(name);
                    taken.insert(to.clone());
                    placing.push(Placing {
                        from: path.to_path_buf(),
                        to,
                    });
                }
            }
        }
        for step in aside {
            self.push(step);
        }
        match op.merged(placing) {
            Some(merged) => self.push(merged),
            None => self.make_beside(op, made),
        }
    }

    /// What `op` makes, under the first name free beside its own:
    /// `photos (2).zip`.
    fn make_beside(&mut self, op: &dyn Operation, made: &Made) {
        let name = self.beside_name(made);
        self.make_named(op, name);
    }

    /// The first name free beside what `made` names: `photos (2).zip`.
    fn beside_name(&self, made: &Made) -> OsString {
        let dir = made.target.parent().unwrap_or(Path::new("/"));
        kept_name(
            made.target.file_name().unwrap_or_default(),
            "",
            made.folder,
            |n| self.ctx.exists(&dir.join(n)),
        )
    }

    /// What `op` makes, under `name`.
    fn make_named(&mut self, op: &dyn Operation, name: OsString) {
        self.changed = true;
        self.push(op.made_as(name).unwrap_or_else(|| op.clone_box()));
    }

    /// What is there to the Trash, then the item in its place. Not a
    /// folder holding what comes: the dry run says its name is taken.
    fn replace(&mut self, transfer: Transfer, src: &Path, target: &Path) {
        if !src.starts_with(target)
            && let Some(there) = EntryRef::from_path(target)
        {
            self.push(put_aside(there, self.ctx));
        }
        self.keep(transfer, true);
    }

    /// Each item of the folder `src` into the folder `target`, as the
    /// answer says of each; then, for a move that took everything out of
    /// `src`, `src` removed. A companion goes with its file.
    fn merge(&mut self, step: usize, transfer: &Transfer, src: &Path, target: &Path, index: usize) {
        let Ok(read) = std::fs::read_dir(src) else {
            return self.keep(transfer.clone(), true);
        };
        let mut names: Vec<OsString> = read.flatten().map(|e| e.file_name()).collect();
        names.sort_unstable();
        // As a folder copied whole leaves it.
        if !transfer.moving() {
            names.retain(|name| name != crate::sealed::KEY_FILE);
        }
        let rules = self.ctx.companions();
        for name in names {
            let owned = rules
                .owner(&name)
                .is_some_and(|owner| std::fs::symlink_metadata(src.join(owner)).is_ok());
            if owned {
                continue;
            }
            let Some(entry) = EntryRef::from_path(src.join(&name)) else {
                continue;
            };
            self.place(
                step,
                transfer.child(entry, target.to_path_buf()),
                Some(index),
            );
        }
        if transfer.moving() && self.ctx.empty_after(src).unwrap_or(false) {
            self.push(Box::new(Rmdir {
                path: src.to_path_buf(),
            }));
        }
    }
}

/// When anything among `paths`, or held in them, last changed: a link's
/// own time, never followed. What Replace if newer compares a step's
/// inputs with (`Made::inputs`). Reads them all: on the plan's thread.
fn newest(paths: &[PathBuf], ctx: &StepContext) -> Option<SystemTime> {
    let mut newest = None;
    let mut left = paths.to_vec();
    while let Some(path) = left.pop() {
        if ctx.cancel_token().is_cancelled() {
            break;
        }
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        newest = newest.max(meta.modified().ok());
        if meta.is_dir()
            && let Ok(read) = std::fs::read_dir(&path)
        {
            left.extend(read.flatten().map(|entry| entry.path()));
        }
    }
    newest
}

/// The longest name a folder takes, in bytes.
const NAME_MAX: usize = 255;

/// The name GNOME gives a copy kept beside `name`: `name (copy).ext`, then
/// `name (copy 2).ext`, `(copy 3)`… the first that `taken` does not hold.
/// A name that already ends so counts on (`a (copy).txt` gives
/// `a (copy 2).txt`). The extension is the last one (`.tar.gz`, `.json.gz`
/// whole), short and without a space; a folder's name and a dotfile's have
/// none. Too long for a folder, the name before the extension is cut. The
/// words are not translated: a file's name does not change with the
/// window's language.
pub fn copy_name(name: &OsStr, folder: bool, taken: impl Fn(&OsStr) -> bool) -> OsString {
    kept_name(name, "copy", folder, taken)
}

/// [`copy_name`] with another word: `name (link).ext` for a link kept
/// beside `name`. With none, a number from 2: `name (2).ext` for what a
/// step makes beside `name` (an archive, what one holds).
pub fn kept_name(
    name: &OsStr,
    word: &str,
    folder: bool,
    taken: impl Fn(&OsStr) -> bool,
) -> OsString {
    let bytes = name.as_encoded_bytes();
    let split = if folder {
        bytes.len()
    } else {
        extension_at(bytes)
    };
    let (stem, extension) = bytes.split_at(split);
    let (base, mut n) = if word.is_empty() {
        let (base, n) = numbered(stem);
        (base, n.max(1))
    } else {
        counted(stem, word)
    };
    loop {
        n += 1;
        let suffix = if word.is_empty() {
            format!(" ({n})")
        } else if n == 1 {
            format!(" ({word})")
        } else {
            format!(" ({word} {n})")
        };
        let room = NAME_MAX.saturating_sub(suffix.len() + extension.len());
        let mut candidate = cut(base, room).to_vec();
        candidate.extend_from_slice(suffix.as_bytes());
        candidate.extend_from_slice(extension);
        let candidate = crate::os_path::from_bytes(candidate);
        if !taken(&candidate) {
            return candidate;
        }
    }
}

/// The extensions of what a compressor made of a file, whose own
/// extension goes with theirs (`.tar.gz`).
const SQUEEZED: [&[u8]; 9] = [
    b".gz", b".bz2", b".xz", b".zst", b".Z", b".lz", b".lzma", b".lz4", b".br",
];

/// How long a file's name is before its extension, in bytes: what a
/// rename chooses first, as Keep Both's name is.
pub fn stem_len(name: &OsStr) -> usize {
    extension_at(name.as_encoded_bytes())
}

/// Where the extension of a file's name begins: its length when it has
/// none.
fn extension_at(name: &[u8]) -> usize {
    let short = |ext: &[u8]| ext.len() <= 10 && !ext.contains(&b' ');
    let Some(dot) = name.iter().rposition(|&b| b == b'.').filter(|&d| d > 0) else {
        return name.len();
    };
    if !short(&name[dot..]) {
        return name.len();
    }
    if SQUEEZED.contains(&&name[dot..])
        && let Some(inner) = name[..dot]
            .iter()
            .rposition(|&b| b == b'.')
            .filter(|&d| d > 0 && short(&name[d..dot]))
    {
        return inner;
    }
    dot
}

/// `stem` without a copy's ending (with `word` "copy"), and the copy it
/// says it is: 0 for none, 1 for ` (copy)`, n for ` (copy n)`.
fn counted<'a>(stem: &'a [u8], word: &str) -> (&'a [u8], u32) {
    if let Some(base) = stem.strip_suffix(format!(" ({word})").as_bytes()) {
        return (base, 1);
    }
    let numbered = stem.strip_suffix(b")").and_then(|rest| {
        let at = rest.iter().rposition(|&b| b == b' ')?;
        let n: u32 = std::str::from_utf8(&rest[at + 1..]).ok()?.parse().ok()?;
        let base = rest[..at].strip_suffix(format!(" ({word}").as_bytes())?;
        (n >= 2 && !rest[at + 1..].starts_with(b"0")).then_some((base, n))
    });
    numbered.unwrap_or((stem, 0))
}

/// `stem` without a number kept beside a name (` (2)`), and that number:
/// 0 for none.
fn numbered(stem: &[u8]) -> (&[u8], u32) {
    let counted = stem.strip_suffix(b")").and_then(|rest| {
        let at = rest.iter().rposition(|&b| b == b'(')?;
        let base = rest[..at].strip_suffix(b" ")?;
        let digits = &rest[at + 1..];
        let n: u32 = std::str::from_utf8(digits).ok()?.parse().ok()?;
        (n >= 2 && !digits.starts_with(b"0") && digits.iter().all(u8::is_ascii_digit))
            .then_some((base, n))
    });
    counted.unwrap_or((stem, 0))
}

/// What every name kept beside `name` begins with, whichever step keeps
/// it ([`kept_name`]: a copy's or a move's `name (copy).ext`, a link's
/// `name (link).ext`, what a step makes, `name (2).ext`): for a file, the
/// shortest of their bases before its extension, then ` (`; for a folder,
/// which has none, the same of its whole name. Never more than
/// [`KEPT_PREFIX`] bytes, which `kept_name` never cuts into.
pub(crate) fn kept_prefixes(name: &OsStr) -> Vec<OsString> {
    let bytes = name.as_encoded_bytes();
    let mut prefixes: Vec<OsString> = Vec::new();
    for stem in [&bytes[..extension_at(bytes)], bytes] {
        let base = [
            counted(stem, "copy").0,
            counted(stem, "link").0,
            numbered(stem).0,
        ]
        .into_iter()
        .min_by_key(|base| base.len())
        .unwrap_or(stem);
        let mut prefix = base.to_vec();
        prefix.extend_from_slice(b" (");
        let prefix = crate::os_path::from_bytes(cut(&prefix, KEPT_PREFIX).to_vec());
        if !prefixes.contains(&prefix) {
            prefixes.push(prefix);
        }
    }
    prefixes
}

/// The longest of [`kept_prefixes`]: `kept_name` keeps more of a name's base,
/// its suffix and extension taking 30 bytes at most.
pub(crate) const KEPT_PREFIX: usize = 200;

/// The first `room` bytes of `base`, not cutting a character in two.
fn cut(base: &[u8], room: usize) -> &[u8] {
    if base.len() <= room {
        return base;
    }
    let mut end = room;
    // A UTF-8 continuation byte is no character's start.
    while end > 0 && base[end] & 0xC0 == 0x80 {
        end -= 1;
    }
    &base[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, folder: bool, taken: &[&str]) -> String {
        copy_name(OsStr::new(name), folder, |n| {
            taken.iter().any(|t| OsStr::new(t) == n)
        })
        .to_string_lossy()
        .into_owned()
    }

    /// Onto a folder that keeps no trash (a network folder a program
    /// mounts), Replace deletes what was there for good, as the question
    /// says before anyone chooses it; a move whose item is there whole
    /// leaves no trash either: its original goes, Undo copying it back.
    #[cfg(target_os = "linux")]
    #[test]
    fn where_no_trash_is_kept_replace_deletes_and_the_question_says_so() {
        let tmp = tempfile::tempdir().unwrap();
        let (src, dest) = (tmp.path().join("here"), tmp.path().join("there"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(src.join("a.txt"), "mine").unwrap();
        std::fs::write(dest.join("a.txt"), "theirs").unwrap();
        crate::fs::reach::pretend_remote(&dest);
        let copy: Box<dyn Operation> = Box::new(Copy {
            entry: EntryRef::from_path(src.join("a.txt")).unwrap(),
            dest_dir: dest.clone(),
            new_name: None,
            preserve_attributes: true,
        });
        let replace = Answer::all(Policy {
            files: FileChoice::Replace,
            folders: FolderChoice::Merge,
        });
        let settled = settle(&[copy], &replace, &StepContext::detached());
        assert!(replaces_for_good(&settled.clashes[0]));
        let kinds: Vec<&str> = settled.steps.iter().map(|s| s.kind()).collect();
        assert_eq!(kinds, ["delete", "copy"]);

        // There whole, from a folder keeping no trash: its original goes.
        crate::fs::reach::pretend_remote(&src);
        std::fs::write(dest.join("a.txt"), "mine").unwrap();
        let modified = std::fs::metadata(src.join("a.txt"))
            .unwrap()
            .modified()
            .unwrap();
        std::fs::File::options()
            .write(true)
            .open(dest.join("a.txt"))
            .unwrap()
            .set_modified(modified)
            .unwrap();
        let moved: Box<dyn Operation> = Box::new(Move::new(
            EntryRef::from_path(src.join("a.txt")).unwrap(),
            dest.clone(),
        ));
        let settled = settle(&[moved], &replace, &StepContext::detached());
        let kinds: Vec<&str> = settled.steps.iter().map(|s| s.kind()).collect();
        assert_eq!(kinds, ["uncopy"]);
    }

    /// A folder reached through a link into a network folder a program
    /// mounts keeps no trash either: Replace deletes there, as the
    /// question says, though no part of the path's text names the remote.
    #[cfg(target_os = "linux")]
    #[test]
    fn through_a_link_into_a_remote_replace_deletes_and_says_so() {
        let tmp = tempfile::tempdir().unwrap();
        let root = crate::os_path::canonical(tmp.path()).unwrap();
        let (src, served) = (root.join("here"), root.join("served"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(served.join("in")).unwrap();
        std::fs::write(src.join("a.txt"), "mine").unwrap();
        std::fs::write(served.join("in").join("a.txt"), "theirs").unwrap();
        crate::fs::reach::pretend_remote(&served);
        let link = root.join("tablet");
        std::os::unix::fs::symlink(&served, &link).unwrap();
        let copy: Box<dyn Operation> = Box::new(Copy {
            entry: EntryRef::from_path(src.join("a.txt")).unwrap(),
            dest_dir: link.join("in"),
            new_name: None,
            preserve_attributes: true,
        });
        let replace = Answer::all(Policy {
            files: FileChoice::Replace,
            folders: FolderChoice::Merge,
        });
        let ctx = StepContext::detached();
        let settled = settle(&[copy], &replace, &ctx);
        assert!(replaces_for_good(&settled.clashes[0]));
        let kinds: Vec<&str> = settled.steps.iter().map(|s| s.kind()).collect();
        assert_eq!(kinds, ["delete", "copy"]);
        assert!(
            !ctx.keeps_no_trash(&link),
            "the link itself is this machine's"
        );
        // What the folder holds is the remote's: a cleaner asked of it
        // is refused before it reads anything there.
        assert!(super::super::keeps_no_trash_in(&link));
        assert!(!super::super::keeps_no_trash_in(&src));
    }

    /// A link inside a remote's folder that leads back onto this machine
    /// (`~/Drive/home notes`) holds this machine's files: what a Replace
    /// puts aside there goes to the trash, its question saying nothing of
    /// a deletion, and a copy made there is put in the trash by Undo, by
    /// Move to Trash's rule (`StepContext::keeps_no_trash_for`), never by
    /// the path's text alone.
    #[cfg(target_os = "linux")]
    #[test]
    fn through_a_remotes_link_back_here_replace_trashes() {
        let tmp = tempfile::tempdir().unwrap();
        let root = crate::os_path::canonical(tmp.path()).unwrap();
        let (src, drive, here) = (root.join("src"), root.join("Drive"), root.join("here"));
        for folder in [&src, &drive, &here] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(src.join("it's a.txt"), "mine").unwrap();
        std::fs::write(src.join("b é.txt"), "b").unwrap();
        std::fs::write(here.join("it's a.txt"), "kept, and longer").unwrap();
        std::os::unix::fs::symlink(&here, drive.join("home notes")).unwrap();
        // The server's files on a device of its own, as a FUSE mount's.
        let on_drive = rustix::fs::makedev(0, 93);
        crate::fs::reach::pretend_mount(&drive, "fuse.rclone", Some(on_drive));
        let back_home = drive.join("home notes");
        let copy = |name: &str| -> Box<dyn Operation> {
            Box::new(Copy {
                entry: EntryRef::from_path(src.join(name)).unwrap(),
                dest_dir: back_home.clone(),
                new_name: None,
                preserve_attributes: true,
            })
        };
        let replace = Answer::all(Policy {
            files: FileChoice::Replace,
            folders: FolderChoice::Merge,
        });
        let ctx = StepContext::detached();
        let settled = settle(&[copy("it's a.txt")], &replace, &ctx);
        assert!(!replaces_for_good(&settled.clashes[0]));
        let kinds: Vec<&str> = settled.steps.iter().map(|s| s.kind()).collect();
        assert_eq!(kinds, ["trash", "copy"]);
        let undo = copy("b é.txt").apply(&ctx).unwrap().unwrap();
        assert_eq!(undo.kind(), "trash", "Undo trashes what it made here");
    }

    /// What a Replace settled when a copy's turn comes puts in the trash
    /// is within what the copy claimed before (ADR-079): an action that
    /// keeps the trash whole (a restore) meets the plan as it was asked,
    /// not only as it was settled.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_a_replace_puts_aside_is_claimed_before_its_turn() {
        use super::super::footprint::{Footprint, TRASH, Volumes};
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let (src, dest) = (tmp.path().join("here"), tmp.path().join("there"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(src.join("it's a.txt"), "mine").unwrap();
        std::fs::write(dest.join("it's a.txt"), "theirs").unwrap();
        let copy: Box<dyn Operation> = Box::new(Copy {
            entry: EntryRef::from_path(src.join("it's a.txt")).unwrap(),
            dest_dir: dest.clone(),
            new_name: None,
            preserve_attributes: true,
        });
        let replace = Answer::all(Policy {
            files: FileChoice::Replace,
            folders: FolderChoice::Merge,
        });
        let volumes = Volumes::now();
        let asked = Footprint::of_steps([copy.footprint(&volumes)]);
        let settled = settle(&[copy], &replace, &StepContext::detached());
        let kinds: Vec<&str> = settled.steps.iter().map(|s| s.kind()).collect();
        assert_eq!(kinds, ["trash", "copy"]);
        let done = Footprint::of_steps(settled.steps.iter().map(|s| s.footprint(&volumes)));
        let restore = Footprint::default()
            .made(&tmp.path().join("elsewhere/b.txt"))
            .store(TRASH);
        let beside = Footprint::default().made(&dest.join("other.txt"));
        let same = Footprint::default().made(&dest.join("it's a.txt"));
        for (probe, meets) in [(&restore, true), (&beside, false), (&same, true)] {
            assert_eq!(done.conflicts(probe), meets, "{probe:?}");
            assert_eq!(asked.conflicts(probe), meets, "claimed before: {probe:?}");
        }
        // Two such copies elsewhere still run at once: records never meet.
        let other = Footprint::default().settles_name(&tmp.path().join("far/b.txt"), true);
        assert!(!asked.conflicts(&other));
    }

    #[test]
    fn a_copy_is_named_as_gnome_names_it() {
        assert_eq!(named("notes.txt", false, &[]), "notes (copy).txt");
        assert_eq!(
            named("notes.txt", false, &["notes (copy).txt"]),
            "notes (copy 2).txt"
        );
        assert_eq!(
            named(
                "notes.txt",
                false,
                &["notes (copy).txt", "notes (copy 2).txt"]
            ),
            "notes (copy 3).txt"
        );
        assert_eq!(named("notes (copy).txt", false, &[]), "notes (copy 2).txt");
        assert_eq!(
            named("notes (copy 9).txt", false, &[]),
            "notes (copy 10).txt"
        );
        assert_eq!(
            named("it's (copy 07).txt", false, &[]),
            "it's (copy 07) (copy).txt",
            "not a count Skwir writes"
        );
        assert_eq!(named("backup.tar.gz", false, &[]), "backup (copy).tar.gz");
        assert_eq!(named("data.json.zst", false, &[]), "data (copy).json.zst");
        assert_eq!(named("archive.gz", false, &[]), "archive (copy).gz");
        assert_eq!(named(".bashrc", false, &[]), ".bashrc (copy)");
        assert_eq!(named(".config.json", false, &[]), ".config (copy).json");
        assert_eq!(named("v1.2 final", false, &[]), "v1.2 final (copy)");
        assert_eq!(named("Photos 2024.d", true, &[]), "Photos 2024.d (copy)");
        assert_eq!(
            named("été à Brest.jpg", false, &[]),
            "été à Brest (copy).jpg"
        );
        assert_eq!(named("README", false, &[]), "README (copy)");
    }

    #[test]
    fn a_link_kept_beside_is_named_so() {
        let link = |name: &str, folder: bool, taken: &[&str]| {
            kept_name(OsStr::new(name), "link", folder, |n| {
                taken.iter().any(|t| OsStr::new(t) == n)
            })
            .to_string_lossy()
            .into_owned()
        };
        assert_eq!(link("notes.txt", false, &[]), "notes (link).txt");
        assert_eq!(
            link("notes.txt", false, &["notes (link).txt"]),
            "notes (link 2).txt"
        );
        assert_eq!(link("notes (link).txt", false, &[]), "notes (link 2).txt");
        assert_eq!(
            link("notes (copy).txt", false, &[]),
            "notes (copy) (link).txt"
        );
        assert_eq!(link("Photos 2024.d", true, &[]), "Photos 2024.d (link)");
    }

    #[test]
    fn what_is_made_beside_a_name_is_numbered() {
        let made = |name: &str, folder: bool, taken: &[&str]| {
            kept_name(OsStr::new(name), "", folder, |n| {
                taken.iter().any(|t| OsStr::new(t) == n)
            })
            .to_string_lossy()
            .into_owned()
        };
        assert_eq!(made("photos.zip", false, &[]), "photos (2).zip");
        assert_eq!(
            made("photos.zip", false, &["photos (2).zip"]),
            "photos (3).zip"
        );
        assert_eq!(made("photos (2).zip", false, &[]), "photos (3).zip");
        assert_eq!(made("backup.tar.gz", false, &[]), "backup (2).tar.gz");
        assert_eq!(made("project-1.0", true, &[]), "project-1.0 (2)");
        assert_eq!(made("notes (copy).txt", false, &[]), "notes (copy) (2).txt");
        assert_eq!(made("v (02).txt", false, &[]), "v (02) (2).txt");
        assert_eq!(made("a(3).txt", false, &[]), "a(3) (2).txt");
    }

    #[test]
    fn a_copy_too_long_is_cut_before_its_extension_on_a_character() {
        // One byte, then two-byte characters: the cut falls inside one.
        let long = format!("a{}.txt", "é".repeat(124));
        assert_eq!(long.len(), 253);
        let copy = named(&long, false, &[]);
        assert!(copy.len() <= NAME_MAX, "{}", copy.len());
        assert!(copy.ends_with("é (copy).txt"), "{copy}");
    }

    #[test]
    fn a_name_not_utf8_keeps_its_bytes() {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let name = OsStr::from_bytes(b"caf\xe9.txt");
            let copy = copy_name(name, false, |_| false);
            assert_eq!(copy.as_bytes(), b"caf\xe9 (copy).txt");
        }
    }

    /// Every name kept beside one begins as its kept prefixes say, the
    /// file's or the folder's, whatever the word.
    #[test]
    fn a_kept_name_begins_as_its_prefix_says() {
        for name in [
            "notes.txt",
            "notes (copy).txt",
            "it's (copy 07).txt",
            "archive.tar.gz",
            "photos",
            "photos (2)",
            ".hidden",
            "a name with no end. and a dot",
            "été (link).jpg",
        ] {
            let prefixes = kept_prefixes(OsStr::new(name));
            for folder in [false, true] {
                let prefix = prefixes[usize::from(folder && prefixes.len() > 1)].as_encoded_bytes();
                for word in ["copy", "link", ""] {
                    // The first name kept, the second, the third.
                    for n in 0..3 {
                        let asked = std::cell::Cell::new(0);
                        let kept = kept_name(OsStr::new(name), word, folder, |_| {
                            asked.set(asked.get() + 1);
                            asked.get() <= n
                        });
                        assert!(
                            kept.as_encoded_bytes().starts_with(prefix),
                            "{kept:?} kept beside {name:?} begins {:?}",
                            String::from_utf8_lossy(prefix)
                        );
                    }
                }
            }
        }
        let long = "é".repeat(150);
        let prefixes = kept_prefixes(OsStr::new(&long));
        assert_eq!(prefixes.len(), 1, "no extension: one");
        let prefix = &prefixes[0];
        assert!(prefix.len() <= KEPT_PREFIX && prefix.to_str().is_some());
        let kept = copy_name(OsStr::new(&long), false, |_| false);
        assert!(
            kept.as_encoded_bytes()
                .starts_with(prefix.as_encoded_bytes())
        );
    }
}
