//! What a plan proposed for review saw of the files its steps act on
//! (ADR-095, amended 2026-12-04: the user's choice, every reviewed plan).
//! A plan proposed is applied later, once someone looked it over: a copy
//! edited meanwhile, a download resumed, the copy a duplicate was kept
//! against deleted, and the step would do what nobody reviewed. So each
//! step of such a plan keeps what was seen of each file it acts on, and of
//! each it relies on (the copy a duplicate's trash keeps), as a stat gives
//! it ([`Look`]: its file, size and time modified). As its run begins,
//! before anything of it is unfolded, settled or checked, each of those is
//! looked at once more ([`hold`]): a step any of whose files changed since
//! is left out, nothing of it done and nothing of it to undo, and the run
//! says so beside what it did. Being left out is no failure: the rest
//! applies. Its review shows it left out already where it is so then
//! (`StepStatus::LeftOut`, `Plan::reviewed`).
//!
//! The maker of a plan that read its files (a cleaner's walk) records what
//! it saw then ([`AsSeen`]); any other plan proposed for review is seen as
//! it is proposed ([`see`], `App::propose`, never on the window's thread).
//! A user's single action, applied as it is asked, is not concerned.
//!
//! A folder deleted for good is its own entry, whose time moves only as
//! its own names come and go: what is deeper in it is seen apart, by one
//! walk as the plan is seen (`below::Below`), and held to as its step
//! applies, by the walk that lists what its deletion removes ([`AsSeen`],
//! `builtin::Delete::apply_as_seen`): changed, the step is left out as it
//! applies ([`ChangedSince`]), nothing of it deleted.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::cancel::CancelToken;
use crate::entry::{Entry, FileId, Value, keys};
use crate::fs::Dir;
use crate::fs::stat::{Stated, stat_entry_as};
use crate::words::Words;

use super::below::Below;
use super::{Change, Made, MadeTree, Operation, Placing, Plan, StepContext, StepStatus, footprint};

/// What a stat saw of a file: what tells that it changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub file: FileId,
    pub size: u64,
    pub modified: Option<SystemTime>,
    /// A folder on disk (a package too; a link never): what a deletion
    /// for good of it is held to besides, below it ([`Seen::below`]).
    pub folder: bool,
}

impl Look {
    /// What `entry`, stat-ed (`fs::stat_entry`, a walk's), says: its file,
    /// and the size and time its stat filled in. A link is its own file
    /// alone: what a stat says of its size and time is what it leads to's
    /// (as a listing has them), which a step on the link never touches; a
    /// link made again or led elsewhere is another file. A folder is its
    /// own entry: its time moves as its own names come, go or are renamed,
    /// not as what is deeper changes. `None` before a stat.
    pub fn of(entry: &Entry) -> Option<Look> {
        let size = entry.metadata.value(keys::SIZE).and_then(Value::as_u64)?;
        if entry.kind == crate::entry::EntryKind::Symlink {
            return Some(Look {
                file: entry.file(),
                size: 0,
                modified: None,
                folder: false,
            });
        }
        Some(Look {
            file: entry.file(),
            size,
            modified: entry
                .metadata
                .value(keys::MODIFIED)
                .and_then(Value::as_time),
            folder: entry.kind == crate::entry::EntryKind::Directory,
        })
    }

    /// Whether `now` is the file seen, as it was: the same file (where its
    /// number tells one from another: not a FUSE program's, which makes
    /// them up, `FileId::lasts`), of the same size and time.
    fn holds(&self, now: &Look) -> bool {
        let same_file = self.file == now.file || !self.file.lasts() || !now.file.lasts();
        same_file && self.size == now.size && self.modified == now.modified
    }
}

/// What is at a path now ([`Looks::now`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now {
    /// What a stat saw.
    Seen(Look),
    /// Nothing is there under its name.
    Gone,
    /// Something may be there that cannot be read (no right to its folder,
    /// a disk's error, a server that does not answer).
    Unread,
}

/// Stats paths one after another as a walk stats them (`fs::stat_entry`),
/// the last folder kept open: the files of one folder cost a stat each. A
/// folder that cannot be opened tells what is in it gone where it is not
/// there, unread otherwise.
#[derive(Default)]
pub struct Looks {
    folder: Option<(PathBuf, Result<Dir, std::io::ErrorKind>)>,
}

impl Looks {
    /// What is at `path` now.
    pub fn now(&mut self, path: &Path) -> Now {
        self.now_as(path).0
    }

    /// What is at `path` now, and what kind of entry it is (`Unknown`
    /// where it is not there or cannot be read).
    fn now_as(&mut self, path: &Path) -> (Now, crate::entry::EntryKind) {
        let unknown = crate::entry::EntryKind::Unknown;
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            // A drive's root, its own `.`.
            let entry = crate::fs::stat_path(path);
            return (
                entry
                    .as_ref()
                    .and_then(Look::of)
                    .map_or(Now::Gone, Now::Seen),
                entry.map_or(unknown, |entry| entry.kind),
            );
        };
        if self.folder.as_ref().is_none_or(|(open, _)| open != parent) {
            let dir = Dir::open(parent).map_err(|error| error.kind());
            self.folder = Some((parent.to_path_buf(), dir));
        }
        let Some((_, dir)) = &self.folder else {
            return (Now::Unread, unknown);
        };
        let dir = match dir {
            Ok(dir) => dir,
            Err(std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => {
                return (Now::Gone, unknown);
            }
            Err(_) => return (Now::Unread, unknown),
        };
        let mut entry = Entry::new(crate::entry::EntryId::UNKNOWN, name, unknown);
        match stat_entry_as(dir, &mut entry) {
            Stated::Found => (Look::of(&entry).map_or(Now::Unread, Now::Seen), entry.kind),
            Stated::Gone => (Now::Gone, unknown),
            Stated::Unread => (Now::Unread, unknown),
        }
    }

    /// What is below the folder `path` now ([`Below`]), one walk of it,
    /// asked right after [`Looks::now`] found it a folder: opened from the
    /// folder holding it, never through a link. Not walked where a drive
    /// or a remote is mounted at it or below it ([`Below::UNWALKED`]: its
    /// deletion is refused while it is). `None` once `cancel` is, or where
    /// the folder holding it is not open.
    fn below(&self, path: &Path, cancel: &CancelToken) -> Option<Below> {
        if super::below::mounts_within(path).is_some() {
            return Some(Below::UNWALKED);
        }
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return None;
        };
        match &self.folder {
            Some((open, Ok(dir))) if open == parent => {
                Below::of(dir, path, name, &|| cancel.is_cancelled())
            }
            _ => None,
        }
    }
}

/// What a step relies on, as it was seen when its plan was made: each
/// file it acts on, and each it keeps (`Look`s by their paths); and, of a
/// folder it deletes for good, what is below it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    files: Vec<(PathBuf, Look)>,
    below: Option<Below>,
}

impl Seen {
    /// Nothing seen yet.
    pub fn new() -> Self {
        Seen::default()
    }

    /// What it relied on, and `path` as `look` saw it.
    #[must_use]
    pub fn with(mut self, path: impl Into<PathBuf>, look: Look) -> Self {
        self.files.push((path.into(), look));
        self
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Each file seen, by its path.
    pub fn files(&self) -> impl Iterator<Item = (&Path, &Look)> {
        self.files.iter().map(|(path, look)| (path.as_path(), look))
    }

    /// What was below the folder its step deletes for good, as it was
    /// seen ([`see`]): held to by the walk that lists what it removes, as
    /// its step applies. Not looked at by [`Seen::changed`].
    pub(crate) fn below(&self) -> Option<&Below> {
        self.below.as_ref()
    }

    /// Why it holds no more, in words naming the first of its files that
    /// changed: gone, unread (what cannot be read now is not vouched for),
    /// another file under its name, or changed. `None` while each is as
    /// seen. A stat a file.
    pub fn changed(&self, looks: &mut Looks) -> Option<Words> {
        self.files.iter().find_map(|(path, seen)| match looks.now(path) {
            Now::Gone => Some(gone(path)),
            Now::Unread => Some(crate::words!(
                op_seen_unread = "{ $name } could not be read",
                name = name_of(path),
                note = "Why a step of a plan reviewed before it applied was left out: the file it acts on (or the copy it keeps) could not be read to tell whether it changed since the plan was made (no right to its folder, a disk's error, a server not answering). name: that file's name."
            )),
            Now::Seen(now)
                if now.file != seen.file && seen.file.lasts() && now.file.lasts() =>
            {
                Some(super::ResolveError::Replaced {
                    path: path.clone(),
                    expected: seen.file,
                    found: now.file,
                }
                .words())
            }
            Now::Seen(now) if !seen.holds(&now) => Some(changed(path)),
            Now::Seen(_) => None,
        })
    }
}

/// The words of a file seen that changed since: why its step is left out.
pub(super) fn changed(path: &Path) -> Words {
    crate::words!(
        op_seen_changed = "{ $name } changed since the plan was made",
        name = name_of(path),
        note = "Why a step of a plan reviewed before it applied was left out: the file it acts on (or the copy it keeps) was modified since the plan was made. name: that file's name."
    )
}

/// What a step of a plan reviewed before it applied returns when it finds,
/// as it applies, that what it acts on changed since the plan was seen (a
/// folder deleted for good, what is below it: [`Seen::below`]), having
/// changed nothing: the executor leaves it out as [`hold`] leaves out a
/// step as the run begins, said with them (`LeftOut`), no failure.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ChangedSince(pub Words);

/// The words of a file seen that is not there any more.
fn gone(path: &Path) -> Words {
    super::ResolveError::Gone(path.to_path_buf()).words()
}

/// A file's own name, for a message.
fn name_of(path: &Path) -> crate::words::Name {
    crate::words::Name(path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    ))
}

/// A step as its plan's maker saw what it relies on ([`Seen`]): the step
/// itself in every other way (its kind, its data, its checks, what it
/// does and its inverse), so that what reads a step by its type (a copy
/// settled, a batch) reads the step it holds. What was seen is looked at
/// once as the plan's run begins ([`hold`]), before the step is unfolded
/// or settled: what those make of it is the step's own.
#[derive(Clone, Debug)]
pub struct AsSeen {
    step: Box<dyn Operation>,
    seen: Seen,
}

impl AsSeen {
    /// `step`, relying on what `seen` saw.
    pub fn new(step: impl Operation + 'static, seen: Seen) -> Self {
        AsSeen::boxed(Box::new(step), seen)
    }

    /// [`AsSeen::new`] for a step boxed already.
    pub fn boxed(step: Box<dyn Operation>, seen: Seen) -> Self {
        AsSeen { step, seen }
    }

    /// The step it holds.
    pub fn step(&self) -> &dyn Operation {
        self.step.as_ref()
    }

    /// The same, marked `mark` (ADR-095, 3): how sure its maker is of it,
    /// and why.
    pub fn marked(self, mark: super::StepMark) -> super::Marked {
        super::Marked::boxed(Box::new(self), mark)
    }
}

impl Operation for AsSeen {
    fn kind(&self) -> &'static str {
        self.step.kind()
    }
    fn args(&self) -> serde_json::Value {
        self.step.args()
    }
    fn describe(&self) -> Change {
        self.step.describe()
    }
    fn notes(&self) -> Vec<Words> {
        self.step.notes()
    }
    fn check(&self, ctx: &StepContext) -> StepStatus {
        self.step.check(ctx)
    }
    fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        // A folder deleted for good is held to what is below it too, by
        // the walk that lists what its deletion removes.
        if let Some(below) = self.seen.below()
            && let Some(delete) = self
                .step
                .as_any()
                .and_then(|any| any.downcast_ref::<super::Delete>())
        {
            return delete.apply_as_seen(ctx, below);
        }
        self.step.apply(ctx)
    }
    fn clone_box(&self) -> Box<dyn Operation> {
        Box::new(self.clone())
    }
    fn file(&self) -> Option<FileId> {
        self.step.file()
    }
    fn undoable(&self) -> bool {
        self.step.undoable()
    }
    fn held(&self) -> usize {
        self.step.held()
    }
    fn writes(&self, ctx: &StepContext) -> Option<(PathBuf, u64)> {
        self.step.writes(ctx)
    }
    fn work(&self, ctx: &StepContext, writes: Option<u64>) -> u64 {
        self.step.work(ctx, writes)
    }
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        self.step.as_any()
    }
    fn footprint(&self, volumes: &footprint::Volumes) -> Option<footprint::Footprint> {
        self.step.footprint(volumes)
    }
    fn makes(&self, ctx: &StepContext) -> Option<Made> {
        self.step.makes(ctx)
    }
    fn brings_from(&self) -> Option<PathBuf> {
        self.step.brings_from()
    }
    fn asked_of(&self) -> Option<&Path> {
        self.step.asked_of()
    }
    fn made_as(&self, name: std::ffi::OsString) -> Option<Box<dyn Operation>> {
        self.step.made_as(name)
    }
    fn made_tree(&self, ctx: &StepContext) -> Option<MadeTree> {
        self.step.made_tree(ctx)
    }
    fn merged(&self, placing: Vec<Placing>) -> Option<Box<dyn Operation>> {
        self.step.merged(placing)
    }
    /// The steps it unfolds into, each that acts on a file seen keeping
    /// what was seen of it (a notes edit's rename: held on a retry as the
    /// step it came from was on its first run, ADR-080, 9 amended).
    fn unfolds(&self, ctx: &StepContext) -> Option<Vec<Box<dyn Operation>>> {
        let steps = self.step.unfolds(ctx)?;
        Some(
            steps
                .into_iter()
                .map(|step| {
                    // A step's own files: one or two, against its few seen.
                    let seen = acts_on(step.as_ref())
                        .iter()
                        .filter_map(|path| self.seen.files.iter().find(|(seen, _)| seen == path))
                        .fold(Seen::new(), |seen, (path, look)| {
                            seen.with(path.clone(), *look)
                        });
                    if seen.is_empty() {
                        step
                    } else {
                        Box::new(AsSeen::boxed(step, seen)) as Box<dyn Operation>
                    }
                })
                .collect(),
        )
    }
    fn seen(&self) -> Option<&Seen> {
        Some(&self.seen)
    }
    fn mark(&self) -> Option<&super::StepMark> {
        self.step.mark()
    }
}

/// The files a step acts on, whose state it relies on where nothing else
/// says: what it copies, moves, links, renames, swaps, trashes, deletes,
/// removes or writes a field of, and the item a restore brings back. What
/// it makes, or a copy's destination, is not there yet: its own check
/// finds a name taken.
fn acts_on(step: &dyn Operation) -> Vec<PathBuf> {
    match step.describe() {
        Change::Copy { from, .. }
        | Change::Move { from, .. }
        | Change::Link { from, .. }
        | Change::Rename { from, .. } => vec![from],
        Change::Swap { a, b } => vec![a, b],
        Change::Trash { path }
        | Change::Delete { path }
        | Change::Remove { path }
        | Change::Metadata { path, .. } => vec![path],
        Change::Restore { .. } => step.brings_from().into_iter().collect(),
        Change::Create { .. } => Vec::new(),
    }
}

/// Whether a step of `plan` has not been seen yet ([`see`] has work): a
/// deletion for good of a folder its maker saw counts (its look says a
/// folder), as what is below it is seen as the plan is proposed. Reads
/// nothing.
pub fn unseen(plan: &Plan) -> bool {
    plan.steps.iter().any(|step| match step.seen() {
        None => true,
        Some(seen) => {
            seen.below.is_none()
                && seen.files().any(|(_, look)| look.folder)
                && matches!(step.describe(), Change::Delete { .. })
        }
    })
}

/// What is below the folder `step` deletes for good now
/// ([`Looks::below`]): `None` where it deletes no folder (a file, a link,
/// nothing there); stopped once `cancel` is.
fn below_deleted(
    looks: &mut Looks,
    step: &dyn Operation,
    cancel: &CancelToken,
) -> Result<Option<Below>, super::below::Stopped> {
    let Change::Delete { path } = step.describe() else {
        return Ok(None);
    };
    match looks.now_as(&path) {
        (Now::Seen(_), crate::entry::EntryKind::Directory) => looks
            .below(&path, cancel)
            .map(Some)
            .ok_or(super::below::Stopped::Asked),
        _ => Ok(None),
    }
}

/// `plan` with each of its steps not seen yet keeping what is seen now of
/// the files it acts on ([`AsSeen`]): what a plan proposed for review is
/// held to when it is applied. A deletion for good its maker saw keeps
/// what its maker saw, and what is below the folder it deletes besides. A stat a file, one folder kept open at a
/// time ([`Looks`]): linear in its steps. A folder deleted for good (a
/// package too, deleted with what it holds; never a link, its own entry)
/// is walked once besides, what is below it folded ([`Below`]): linear in
/// what it holds. A step that acts on nothing there (a folder made) stays
/// as it is. Reads: never on the window's thread, in the lane of what the
/// plan acts on. Stopped by `cancel`, the rest stays unseen.
pub fn see(mut plan: Plan, cancel: &CancelToken) -> Plan {
    let mut looks = Looks::default();
    plan.steps = std::mem::take(&mut plan.steps)
        .into_iter()
        .map(|step| {
            if cancel.is_cancelled() {
                return step;
            }
            let deletes = matches!(step.describe(), Change::Delete { .. });
            match step.seen() {
                // Seen by its maker as it read the files, a folder it
                // deletes for good: what is below it is seen now, beside.
                Some(seen)
                    if deletes
                        && seen.below.is_none()
                        && seen.files().any(|(_, look)| look.folder) =>
                {
                    let made = seen.clone();
                    return match below_deleted(&mut looks, step.as_ref(), cancel) {
                        Ok(Some(below)) => Box::new(AsSeen::boxed(
                            step,
                            Seen {
                                below: Some(below),
                                ..made
                            },
                        )) as Box<dyn Operation>,
                        _ => step,
                    };
                }
                Some(_) => return step,
                None => {}
            }
            let mut seen = Seen::new();
            for path in acts_on(step.as_ref()) {
                let (Now::Seen(look), kind) = looks.now_as(&path) else {
                    continue;
                };
                if deletes && kind == crate::entry::EntryKind::Directory {
                    // Stopped before its end, the step stays unseen.
                    let Some(below) = looks.below(&path, cancel) else {
                        return step;
                    };
                    seen.below = Some(below);
                }
                seen = seen.with(path, look);
            }
            if seen.is_empty() {
                step
            } else {
                Box::new(AsSeen::boxed(step, seen)) as Box<dyn Operation>
            }
        })
        .collect();
    plan
}

/// What [`hold`] left out of a plan, and what its run left out as its
/// steps applied ([`ChangedSince`]).
#[derive(Clone, Debug, Default)]
pub(crate) struct LeftOut {
    pub count: usize,
    /// Why the first was left out.
    pub first: Option<Words>,
}

impl LeftOut {
    /// One more left out, `why`.
    pub fn note(&mut self, why: &Words) {
        self.count += 1;
        self.first.get_or_insert_with(|| why.clone());
    }

    /// What its run says of them, after what it did: the one's reason, or
    /// how many. `None` for none.
    pub fn said(&self) -> Option<Words> {
        let first = self.first.clone()?;
        Some(crate::words!(
            op_left_out = "{ $count ->
                [1] Left out: { $reason }
               *[other] { $count } steps left out: what they act on changed since the plan was made
            }",
            count = self.count,
            reason = first,
            note = "Said after what a plan reviewed before it applied did (Moved 3 items to the trash.): the steps it did not apply, as the files they act on changed since the plan was made. reason: why the one was left out (“a.txt” changed since the plan was made)."
        ))
    }
}

/// Why each of `steps` is left out (`None` for one that holds): its files
/// looked at once more ([`Seen::changed`]). A stat a file seen; nothing
/// for a step not seen.
pub(crate) fn changes(steps: &[Box<dyn Operation>], cancel: &CancelToken) -> Vec<Option<Words>> {
    changes_but(steps, cancel, &|_, _| false)
}

/// [`changes`], but for the steps `but` lets go (by their index): none.
fn changes_but(
    steps: &[Box<dyn Operation>],
    cancel: &CancelToken,
    but: &dyn Fn(usize, &dyn Operation) -> bool,
) -> Vec<Option<Words>> {
    let mut looks = Looks::default();
    steps
        .iter()
        .enumerate()
        .map(|(at, step)| {
            step.seen()
                .filter(|_| !cancel.is_cancelled() && !but(at, step.as_ref()))
                .and_then(|seen| seen.changed(&mut looks))
        })
        .collect()
}

/// `plan` without the steps whose files changed since they were seen
/// ([`changes`]), each noted (`Plan::leaving_out`: its title said again
/// for what is left, its items let go of), and what was left out. A plan
/// none of whose steps was seen is not looked at. On the plan's thread, as
/// its run begins; stopped by `cancel`, what is not looked at stays (the
/// run, cancelled, applies nothing).
pub(crate) fn hold(plan: Plan, cancel: &CancelToken) -> (Plan, LeftOut) {
    hold_but(plan, cancel, &|_, _| false)
}

/// [`hold`], but for the steps `but` lets go (by their index): a retry's,
/// or what goes on by itself (ADR-080, 9 amended): the step it stopped at
/// ran, and what a step of the plan applied before changed was reviewed
/// with it; the steps that never ran are held to what was seen.
pub(crate) fn hold_but(
    plan: Plan,
    cancel: &CancelToken,
    but: &dyn Fn(usize, &dyn Operation) -> bool,
) -> (Plan, LeftOut) {
    if plan.steps.iter().all(|step| step.seen().is_none()) {
        return (plan, LeftOut::default());
    }
    let changed = changes_but(&plan.steps, cancel, but);
    let left = LeftOut {
        count: changed.iter().flatten().count(),
        first: changed.iter().flatten().next().cloned(),
    };
    if left.count == 0 {
        return (plan, left);
    }
    let plan = plan.leaving_out(|at| changed.get(at).cloned().flatten().map(|why| (why, false)));
    (plan, left)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{AsSeen, Look, Seen};
    use crate::entry::FileId;
    use crate::op::{Change, Operation, StepContext, StepStatus};

    /// A step that unfolds into one acting on `at` and one making a file.
    #[derive(Clone, Debug)]
    struct Unfolding {
        at: PathBuf,
    }

    impl Operation for Unfolding {
        fn kind(&self) -> &'static str {
            "test_unfolding"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::Value::Null
        }
        fn describe(&self) -> Change {
            Change::Remove {
                path: self.at.clone(),
            }
        }
        fn check(&self, _: &StepContext) -> StepStatus {
            StepStatus::Pending { reversible: true }
        }
        fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
            Ok(None)
        }
        fn clone_box(&self) -> Box<dyn Operation> {
            Box::new(self.clone())
        }
        fn unfolds(&self, _: &StepContext) -> Option<Vec<Box<dyn Operation>>> {
            Some(vec![
                Box::new(crate::op::Rename {
                    entry: crate::op::EntryRef::from_path(&self.at).unwrap(),
                    new_name: "renamed".into(),
                }),
                Box::new(crate::op::Mkdir {
                    path: self.at.with_file_name("made"),
                }),
            ])
        }
    }

    /// What a step unfolds into keeps what was seen of its files: the
    /// rename of the file seen is held to its look, a folder made holds
    /// nothing.
    #[test]
    fn unfolded_steps_keep_what_was_seen_of_their_files() {
        let tmp = tempfile::tempdir().unwrap();
        let at = tmp.path().join("it's seen.txt");
        std::fs::write(&at, b"x").unwrap();
        let look = Look {
            file: FileId::new(1, 2),
            size: 1,
            modified: None,
            folder: false,
        };
        let step = AsSeen::new(Unfolding { at: at.clone() }, Seen::new().with(&at, look));
        let unfolded = step.unfolds(&StepContext::detached()).expect("unfolds");
        let seen: Vec<Option<Vec<(PathBuf, Look)>>> = unfolded
            .iter()
            .map(|step| {
                step.seen().map(|seen| {
                    seen.files()
                        .map(|(path, look)| (path.to_path_buf(), *look))
                        .collect()
                })
            })
            .collect();
        assert_eq!(seen, [Some(vec![(at, look)]), None]);
    }
}
