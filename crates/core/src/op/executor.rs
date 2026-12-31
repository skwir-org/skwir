//! Runs plans in the background with progress, pause and cancellation, and
//! keeps the undo/redo journal of inverse plans.
//!
//! Plans, undos and redos are asked in an order, and run at once where
//! they touch nothing in common (ADR-079): each says what it touches (its
//! steps' `footprint`), and starts when nothing asked before it that has
//! not ended conflicts with it, when it is heavy no other heavy one on one
//! of its disks or servers runs or waits before it, and fewer than
//! [`AT_ONCE`] run. A step that cannot
//! say what it touches makes its plan run alone, after everything asked
//! before it and before everything asked after. So any two plans that
//! touch something in common run in the order asked, and the journal keeps
//! that order: undoing in its reverse puts back every state, whatever
//! order independent plans ended in. An undo takes the last entry asked
//! for, and waits for it while it runs; two quick undos take two entries.
//! A plan a step's error stopped keeps the steps it had left
//! ([`Executor::retry`]): retried, they run as a plan asked now, and what
//! they apply joins the stopped plan's entry, one action, unless a plan
//! asked since put an entry after it.
//! Each plan runs on a thread of its own, which ends with it, so an idle
//! app keeps no executor thread, and a copy that runs for minutes, or
//! waits paused for as long as the user likes, never holds a scheduler
//! worker: those draw what is on screen.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, SystemTime};

use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use parking_lot::{Condvar, Mutex};
use serde::Serialize;

use super::context::{Compared, Meter, Pause};
use super::footprint::{Footprint, Kept};
use super::{Cancelled, Change, Operation, Plan, PlanId, StepContext, StepStatus};
use crate::cancel::CancelToken;
use crate::registry::Contributions;
use crate::scheduler::{Lane as WorkLane, Priority, Scheduler};
use crate::words::Words;
use crate::workspace::PaneId;

/// Progress of one step.
#[derive(Clone, Debug, Serialize)]
pub struct Progress {
    pub plan: PlanId,
    pub step: usize,
    pub total: usize,
    pub change: Change,
    /// The name the user knows what the change acts on by, where its path
    /// says another: an item of a trash, by the name it had where it came
    /// from, not the trash's (`a.txt.2`, `$R…`). Read for the first step and
    /// for one that fails, what a toast names.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub named: Option<String>,
    pub status: StepStatus,
    pub error: Option<Words>,
    /// What stopped the step, said alone, where its error begins with the
    /// step's own words naming its file (`op::reason_after`): what words
    /// of their own for the failure say after them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Words>,
}

/// What `change` acts on, by the name the user knows it by where its path
/// says another (`Progress::named`). Reads its trash's record, before the
/// step takes it away; nothing for a file that is no item of a trash,
/// which its path alone says.
fn named(change: &Change) -> Option<String> {
    let name = super::builtin::trashed_name(change.subject()?)?;
    Some(name.to_string_lossy().into_owned())
}

/// What a step came to in a run, for its plan's [`Tally`](super::Tally).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Came {
    Applied,
    /// Its check found it done (`StepStatus::AlreadyDone`) before the run.
    Already,
    /// Its check found it done by a step of the run before it: what it
    /// acts on, or a folder above it, an applied step's.
    Ours,
    /// Anything else: it found it had nothing to make and said why
    /// (`Unneeded`), or it did not run.
    Other,
}

/// What a run's applied steps acted on: a step then found done at one of
/// them, or under one (a file in a folder it trashed, a file asked twice),
/// was done by the run, not before it (`Came::Ours`).
#[derive(Default)]
struct ActedOn {
    /// Where they placed, renamed, took away or made something: at one of
    /// these, or under one. What a copy or a link read is none of it.
    paths: HashSet<PathBuf>,
    /// What they touched, by this run and the plan's runs before it
    /// ([`Touched`]).
    touched: Touched,
    /// What they wrote of a file, by field: that file alone (a folder's
    /// tag says nothing of what is in it), under whichever of its names.
    written: HashSet<(Written, String)>,
}

/// A file written to: as it is known by its step (`Operation::file`), or
/// else by its path.
#[derive(PartialEq, Eq, Hash)]
enum Written {
    File(crate::entry::FileId),
    Path(PathBuf),
}

impl Written {
    fn of(step: &dyn Operation, path: &Path) -> Written {
        step.file()
            .map_or_else(|| Written::Path(path.to_path_buf()), Written::File)
    }
}

impl ActedOn {
    /// `step`, applied, acted on what it says.
    fn note(&mut self, step: &dyn Operation, change: &Change) {
        match change {
            Change::Metadata { path, field, .. } => {
                self.written
                    .insert((Written::of(step, path), field.clone()));
            }
            _ => self.paths.extend(change.acts_at().map(Path::to_path_buf)),
        }
        self.touched.note(change);
    }

    /// Whether a step of the plan applied before (this run's, or a run's
    /// it continues) touched what `change` acts on ([`Touched`]).
    fn touches(&self, change: &Change) -> bool {
        self.touched.touches(change)
    }

    /// Whether what `step` found done is what the run's steps did.
    fn holds(&self, step: &dyn Operation, change: &Change) -> bool {
        match change {
            Change::Metadata { path, field, .. } => self
                .written
                .contains(&(Written::of(step, path), field.clone())),
            _ => change
                .acts_at()
                .any(|at| at.ancestors().any(|above| self.paths.contains(above))),
        }
    }
}

/// What a plan's applied steps touched, its runs' alike, so a step held
/// to what its review saw is not held where they changed it
/// (`StepContext::seen_stands`): every folder strictly above where one
/// acted (a folder a move took a file out of, one holding a file whose
/// tags were written: not a folder whose own tag was), and where one put
/// something whole in place of what was there (a copy, a move or a link
/// to it, a folder made, a restore, a swap, a rename to it).
#[derive(Clone, Debug, Default)]
struct Touched {
    above: HashSet<PathBuf>,
    whole: HashSet<PathBuf>,
}

impl Touched {
    /// `change`, applied, touched what it acts at.
    fn note(&mut self, change: &Change) {
        for at in change.acts_at() {
            // Each folder above, up to the first noted already, whose own
            // are.
            for above in at.ancestors().skip(1) {
                if !self.above.insert(above.to_path_buf()) {
                    break;
                }
            }
        }
        let whole = match change {
            Change::Swap { a, b } => vec![a.as_path(), b.as_path()],
            Change::Rename { to, .. } => vec![to.as_path()],
            _ => change.placed().into_iter().collect(),
        };
        self.whole.extend(whole.into_iter().map(Path::to_path_buf));
    }

    /// Whether a step applied before touched what `step` acts on, or a
    /// file its review saw ([`Touched::touches`]): what it was seen as is
    /// not what it is held to on a retry. One look a path.
    fn holds_seen(&self, step: &dyn Operation) -> bool {
        self.touches(&step.describe())
            || step.seen().is_some_and(|seen| {
                seen.files()
                    .any(|(path, _)| self.above.contains(path) || self.whole.contains(path))
            })
    }

    /// Whether a step applied before acted strictly below what `change`
    /// acts at, or put something whole in its place. One look a path.
    fn touches(&self, change: &Change) -> bool {
        change
            .acts_at()
            .any(|at| self.above.contains(at) || self.whole.contains(at))
    }
}

/// What a run came to by its plan's items (`Plan::items`, else each step
/// an item), from what each step `came` to: an item done where one of its
/// steps applied or was done by the run, found done where each of them
/// was before it. Each side's first is
/// said by its item's change, its file named as the user knows it: for
/// the first step applied, as read before it applied (`first_applied`).
/// `None` where it is not known which steps are whose.
fn tally(
    plan: &Plan,
    came: &[Came],
    first_applied: Option<&(usize, Option<String>)>,
) -> Option<super::Tally> {
    use super::{Counted, ItemSaid};
    if came.len() != plan.steps.len() {
        return None;
    }
    let mut tally = super::Tally::default();
    let mut count = |steps: std::ops::Range<usize>, said: &ItemSaid| {
        let of = &came[steps];
        let side = if of.iter().any(|c| matches!(c, Came::Applied | Came::Ours)) {
            &mut tally.done
        } else if !of.is_empty() && of.iter().all(|c| *c == Came::Already) {
            &mut tally.already
        } else {
            return;
        };
        side.count += 1;
        if side.first.is_some() {
            return;
        }
        let (change, own) = match said {
            ItemSaid::Step(at) => (plan.steps.get(*at).map(|step| step.describe()), Some(*at)),
            ItemSaid::Asked(change) => (Some(change.clone()), None),
        };
        // Applied, its record may be gone: as read before it applied.
        let name = match (first_applied, own) {
            (Some((at, read)), Some(own)) if *at == own => read.clone(),
            _ => change.as_ref().and_then(self::named),
        };
        *side = Counted {
            count: side.count,
            first: change,
            named: name,
        };
    };
    match plan.items.as_deref() {
        Some(items) => {
            for (steps, said) in items.each(plan.steps.len())? {
                count(steps, said);
            }
        }
        None => {
            for at in 0..plan.steps.len() {
                count(at..at + 1, &ItemSaid::Step(at));
            }
        }
    }
    Some(tally)
}

/// Executor events, consumed by the UI (and tests) without blocking.
#[derive(Clone, Debug, Serialize)]
pub enum ExecEvent {
    Started {
        plan: PlanId,
        title: Words,
        total: usize,
        /// Whether this run applies a plan or takes one back (or again).
        run: RunKind,
        /// What the user asked for, where the steps are not its items
        /// (`Plan::items`).
        items: Option<super::Items>,
        /// For an undo, the title of the action it takes back
        /// (`Plan::undoes`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        undoes: Option<Words>,
        /// The trash of the server keeping what it deletes for good
        /// (`Plan::kept_in`): what its toast says they went to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kept_in: Option<Words>,
        /// Whether it counts as an action of its own while things run one
        /// after another ([`counts_as_action`]): as it counted waiting
        /// ([`Waiting::counts`]); one refused before it began does not.
        counts: bool,
        /// Whether Skwir applies it by itself (`Plan::by_itself`): done, it
        /// is said by the history alone.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        by_itself: bool,
        /// The pane whose window asked it (`app::asking_pane`, as it was
        /// queued): that window takes what it does and says (its answer,
        /// its notice) where no window said it ran it, a plan a window's
        /// worker applied (Print…'s Save as PDF, in a viewer's window too).
        /// Only the window reads it, so it is not said to agents.
        #[serde(skip)]
        asking: Option<PaneId>,
    },
    Step(Progress),
    /// The plan waits where it would answer Cancel, until resumed
    /// (`Executor::pause`).
    Paused {
        plan: PlanId,
    },
    Resumed {
        plan: PlanId,
    },
    /// The run ended. One that never began (an undo or a redo that found
    /// nothing to take back at its turn, one cancelled before it, one of a
    /// chain stopped first) is told this alone, without `Started`: every
    /// id handed out ([`Executor::undo`]) is told an end, and nothing is
    /// said of one that did nothing.
    Finished {
        plan: PlanId,
        applied: usize,
        skipped: usize,
        error: Option<Words>,
        cancelled: bool,
        undoable: bool,
        /// What the user asked for, as it was done, where the steps are
        /// not its items (`Plan::items`: unfolded, names taken settled):
        /// `Started` is told before the plan is checked, and says what
        /// was asked.
        items: Option<super::Items>,
        /// What its steps said beside what they did (`StepContext::say`,
        /// an `Unneeded`'s why), in order, each once: its answer says it
        /// after what was done.
        said: Vec<Words>,
        /// What its steps offer to do next (`StepContext::offer`), each
        /// command once: buttons of its toast.
        offers: Vec<crate::app::NotifyAction>,
        /// The bytes it moved, and how long its steps ran, its pauses left
        /// out: what its answer says of a long copy (ADR-113).
        moved: u64,
        ran: Duration,
        /// Its items done and found done already, for one that ran to its
        /// end from its start (not what a retry had left): what its answer
        /// says, never that it did what it found done.
        tally: Option<Box<super::Tally>>,
    },
    /// The server the plan `plan` stopped on does not answer: it goes on
    /// by itself once it does (ADR-080, 9).
    WaitsForServer {
        plan: PlanId,
    },
    /// The server the plan `plan` stopped on answers again: what it had
    /// left goes on by itself, as the run `next` (its `Started` follows).
    GoesOn {
        plan: PlanId,
        next: PlanId,
        title: Words,
    },
    /// What the plan `plan` had left when a step's error stopped it is
    /// retried, asked for (`Executor::retry`): the same action going on,
    /// as the run `next`, told as it is taken out to be queued, before it
    /// waits its turn (its `Started` follows once it starts).
    Retried {
        plan: PlanId,
        next: PlanId,
        title: Words,
    },
}

/// What became of a plan proposed for review (`App::propose_awaiting`):
/// applied when the user said so, with what its run did, or dismissed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "verdict")]
pub enum Verdict {
    Applied {
        /// Steps applied, and steps found already done.
        applied: usize,
        skipped: usize,
        /// What stopped it, or made it apply nothing (a conflict): English
        /// to whoever waits (an agent).
        error: Option<Words>,
        cancelled: bool,
        /// What its steps said beside what they did, each once: English
        /// to whoever waits.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        said: Vec<Words>,
        /// The steps left out before it ran (ADR-095): those the user
        /// unchecked in its review, and those whose files changed since it
        /// was made (`op::seen`), each by its file, why, and whether the
        /// user left it out.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        left_out: Vec<super::LeftStep>,
    },
    Dismissed,
}

/// What a run does with the journal, so a surface can word its result
/// ("Undid …", a Redo button) without reading it from the title.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    Apply,
    Undo,
    Redo,
}

impl From<Direction> for RunKind {
    fn from(direction: Direction) -> Self {
        match direction {
            Direction::Undo => RunKind::Undo,
            Direction::Redo => RunKind::Redo,
        }
    }
}

/// How far a running plan is, how fast it goes and how long it has left
/// (ADR-113). Its bytes are those its steps move (copies, cross-device
/// moves), `total` growing as each such step starts; `planned`, what it
/// will move in all, is known from its start where its steps were sized
/// before it began (a plan the user asked for, its retries, the heavy
/// steps of an undo).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Transfer {
    pub done: u64,
    pub total: u64,
    /// Steps ended (applied, found done, or failed).
    pub ended: usize,
    /// Its items done: the steps ended, and those whose copy a batch
    /// finished before their turn (ADR-078), which their steps place
    /// after it. What a card counts.
    pub finished: usize,
    /// The bytes of the step under way: moved, and announced.
    pub step_done: u64,
    pub step_total: u64,
    /// The files a mount that sends later still sends to its server before
    /// the plan ends (ADR-102), while it does, and their bytes where it
    /// says.
    pub sending: Option<usize>,
    pub sending_bytes: Option<u64>,
    /// Of `done`, what the server has, for a plan writing into a mount
    /// that sends to its server after (ADR-102, ADR-113 amended): what it
    /// wrote there is done once the server has it, as a bar draws it over
    /// what was written. `None` for any other plan.
    pub on_server: Option<u64>,
    /// What the plan will move in all, when known.
    pub planned: Option<u64>,
    /// Bytes a second, over the last seconds: what it writes, or, while a
    /// mount sends, what that mount sends. `None` before two seconds went
    /// by, while paused, when nothing moved of late, and for a plan that
    /// moves no byte.
    pub speed: Option<f64>,
    /// How long it has left: by its bytes, or by its steps for a plan that
    /// moves none. `None` while that cannot be told (not sized, nothing
    /// moved of late, writing into a mount that sends after). In seconds
    /// for a script.
    #[serde(rename = "left_seconds", serialize_with = "seconds")]
    pub left: Option<Duration>,
    /// It writes into a mount that sends to its server after, which its
    /// end waits for (ADR-102): why no time left is said meanwhile.
    pub then_sends: bool,
}

/// `left` in whole seconds, as a script reads it.
#[allow(clippy::ref_option)] // serde's `serialize_with` hands a reference.
fn seconds<S: serde::Serializer>(left: &Option<Duration>, to: S) -> Result<S::Ok, S::Error> {
    match left {
        Some(left) => to.serialize_some(&left.as_secs()),
        None => to.serialize_none(),
    }
}

/// A plan running, as the `running` command answers it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunningPlan {
    pub plan: PlanId,
    pub title: Words,
    pub paused: bool,
    #[serde(flatten)]
    pub transfer: Transfer,
}

/// Told, once per finished run of a plan (undo and redo runs included),
/// the changes that hold afterward: the steps applied and the steps found
/// already done, in plan order. A plugin that keeps paths of its own (the
/// shelf, a clipboard) follows moves, renames and removals with it instead
/// of stat-ing what it holds.
///
/// It runs on the plan's thread after the `Finished` event, before any plan
/// that touches what it did starts; plans that share nothing with it may
/// run, and tell their own, meanwhile (ADR-079): keep it brief (update a
/// map, wake), and never wait for the executor. The run is among those
/// running still ([`Executor::runs_where`]) as it is told, and left out
/// only after: what saw it running and then looks for what it said
/// finds it said.
pub type ChangeObserver = Arc<dyn Fn(&[Change]) + Send + Sync>;

/// A [`ChangeObserver`] told also which plan made the changes: the id of
/// the plan asked (`Plan::id`, as `apply`, a proposal and the toast keep
/// it), its retries' too, those of a plan going on by itself included,
/// which continue it; an undo's or a redo's run is no plan asked, and is
/// told by its own id, which names none (`ExecEvent::Started`). So a
/// plugin that dispatched a plan knows when that plan, and no other of
/// the same changes, applied.
pub type PlanObserver = Arc<dyn Fn(PlanId, &[Change]) + Send + Sync>;

/// Told as each run of a plan, an undo or a redo ends, whatever it applied
/// (nothing, cancelled, failed or refused before its first change, which
/// no [`ChangeObserver`] is told), once it runs no more
/// ([`Executor::runs_where`] leaves it out): what waits for the actions
/// under way to end asks again then. Runs on the plan's thread, no lock
/// held: keep it brief, and never wait for the executor.
pub type EndObserver = Arc<dyn Fn() + Send + Sync>;

/// What a run tells, of each of its steps, whoever follows the folders
/// plans move (the path provider alone, `fs::follow_plans_of`): what the
/// step is about to change (`Applying`: its check found it to do), just
/// before it applies, on the run's thread, which waits for what it is told
/// to end; what the step changed as it landed (`Landed`: applied, or found
/// done, as a [`ChangeObserver`] is told them all once the run ends), told
/// while the step is among those under way
/// ([`Executor::steps_under_way`]); then that it is no more (`Ended`),
/// whatever it did. So what holds a folder the step moves or removes lets
/// go of it first, which Windows refuses otherwise, and takes it up again
/// where the step put it, or where it was (ADR-149, amended 2026-12-15); a
/// folder a step moves is told so as the step lands, not once every other
/// item of its plan was moved (minutes, onto another drive), and what
/// waits for a step to say where it moved a folder sees it under way until
/// it said so, and looks again once it ended.
pub(crate) enum Stepped<'a> {
    Applying(&'a Change),
    Landed(&'a Change),
    Ended,
}

/// Made as each run begins ([`Executor::follow_steps`]), and told of its
/// steps ([`Stepped`]) on the run's thread: what it learns stays the
/// run's (what it asked the system, once a run). Keep it brief, and never
/// wait for the executor: told a step is applying, it may wait a moment
/// (2 s at most) for what holds a folder the step moves to let go of it.
pub(crate) type StepFollower = Arc<dyn Fn() -> Box<dyn Fn(Stepped<'_>)> + Send + Sync>;

/// A step of a run under way ([`Executor::steps_under_way`]) while it
/// lives: dropped, it is left out, then its run's follower told it ended.
struct Stepping<'a> {
    executor: &'a Executor,
    run: u64,
    follow: &'a dyn Fn(Stepped<'_>),
}

impl Drop for Stepping<'_> {
    fn drop(&mut self) {
        self.executor
            .stepping
            .lock()
            .retain(|(run, _)| *run != self.run);
        (self.follow)(Stepped::Ended);
    }
}

/// Whether what was asked in `asking`'s window is `only`'s, when a window is
/// named: another program's dialog's Undo, Redo and Retry take back what
/// that window did alone (ADR-144, 1).
fn asked_in(only: Option<PaneId>, asking: Option<PaneId>) -> bool {
    only.is_none_or(|pane| asking == Some(pane))
}

/// One journaled change and the plan that takes it back.
#[derive(Debug)]
pub struct JournalEntry {
    /// The title of the plan as the user knows it.
    pub title: Words,
    pub applied_at: SystemTime,
    /// On the undo stack, the inverse of what was applied; on the redo
    /// stack, the inverse of the undo. Built from what really happened, so
    /// its ids are current: a cross-device move gets a new inode each way.
    /// `None` when nothing applied had an inverse.
    pub plan: Option<Plan>,
    /// Inverses from an earlier attempt at `plan` that stopped partway.
    /// Retrying skips those steps as already done, so their inverses are
    /// kept here to become part of the entry on the other stack.
    partial: Vec<Box<dyn Operation>>,
    /// When the plan it holds was asked for, in the order asked: its place
    /// in the history.
    seq: u64,
    /// Its place on its stack: on the undo stack its own `seq`, on the
    /// redo stack when the undo that put it there was asked.
    stacked: u64,
    /// The runs that made it, as their events named them (a plan, its
    /// retries, a redo of it): a toast's Undo takes back the one it
    /// reports ([`Executor::undo_of`]).
    asked: Vec<PlanId>,
    /// What they touched, bounded (`Kept`): what a plan asked after it
    /// must not have touched for it to be taken back alone.
    touched: Arc<Kept>,
    /// The entries after it on its stack that touched what it did, by
    /// their `seq`: it is taken back alone once each of them is (ADR-079,
    /// 13). Worked out as each entry joins the stack (`Journal::put`),
    /// never as the history is read.
    blocked_by: BTreeSet<u64>,
    /// Being taken back (on the redo stack, applied again): it stays on
    /// its stack until that ends, so what it blocks stays blocked and the
    /// history lists it as going; it leaves its stack, or stays as it was
    /// with what that run did, once the run ends.
    going: bool,
    /// The pane whose window's action put it on its stack, as its run went
    /// (`app::asking_pane`): another program's dialog's Undo and Redo take
    /// back what that window did alone (`Executor::undo_in`, ADR-144, 1).
    asking: Option<PaneId>,
    /// Skwir applied it by itself (`Plan::by_itself`): Undo passes over it,
    /// and only the history takes it back, until the user undoes or redoes
    /// it there.
    by_itself: bool,
}

impl JournalEntry {
    /// What it holds, as the journal's bound counts it: its steps' bytes
    /// (`Operation::held`), and each step as a few hundred for its paths.
    fn weight(&self) -> usize {
        const STEP: usize = 256;
        self.plan
            .iter()
            .flat_map(|plan| &plan.steps)
            .chain(&self.partial)
            .map(|step| STEP + step.held())
            .sum()
    }
}

/// Result of applying a plan synchronously.
#[derive(Debug)]
pub struct ExecResult {
    pub applied: usize,
    pub skipped: usize,
    /// Steps of a plan reviewed before it applied left out, what they act
    /// on changed since the plan was made (`op::seen`): no failure.
    pub left_out: usize,
    pub error: Option<Words>,
    pub cancelled: bool,
    /// Whether an inverse was journaled.
    pub undoable: bool,
    /// False if some applied step had no inverse.
    pub complete: bool,
    /// An undo's or a redo's: the title of the entry of the history it
    /// took back or applied again, or would have; `None` for a plan.
    pub entry_title: Option<Words>,
}

/// The undo and redo stacks, each in its entries' `stacked` order.
#[derive(Default)]
struct Journal {
    undo: Vec<JournalEntry>,
    redo: Vec<JournalEntry>,
    /// When the latest plan was asked for: an undo asked before it puts
    /// nothing on the redo stack (ADR-079, 10).
    redo_floor: u64,
    /// Counts each change of either stack, which the history's readers
    /// compare (`Executor::history_version`).
    version: u64,
}

/// What a footprint meets on a stack, worked out before it joins, out of
/// the journal's lock (`Executor::meets_on`): each entry's `seq`, the
/// footprint it was compared with, and whether they meet.
#[derive(Default)]
struct Met {
    /// The footprint compared.
    with: Option<Arc<Kept>>,
    entries: HashMap<u64, (Arc<Kept>, bool)>,
}

impl Met {
    /// Whether `entry` and `touched` meet: as worked out, when both are
    /// still what was compared, else compared now.
    fn meets(&self, entry: &JournalEntry, touched: &Arc<Kept>) -> bool {
        let compared = self
            .with
            .as_ref()
            .is_some_and(|with| Arc::ptr_eq(with, touched));
        match self.entries.get(&entry.seq) {
            Some((kept, meets)) if compared && Arc::ptr_eq(kept, &entry.touched) => *meets,
            _ => entry.touched.conflicts(touched),
        }
    }
}

/// What the plans under way meet of an entry about to join the undo
/// stack, worked out out of every lock (`Executor::plans_meeting`): each
/// plan's `seq`, the footprint it was compared with, and whether they
/// meet.
#[derive(Default)]
struct PlansMet {
    /// The entry's footprint compared.
    with: Option<Arc<Kept>>,
    plans: HashMap<u64, (Arc<Kept>, bool)>,
}

/// The actions the undo journal keeps at most, the latest always: past it,
/// the oldest go first.
pub const JOURNAL_ENTRIES: usize = 200;
/// What the journal's entries may hold together (`JournalEntry::weight`):
/// tagging ten thousand photos with XMP sidecars kept every sidecar's text
/// twice, some 600 MB, for as long as skwir ran.
pub const JOURNAL_BYTES: usize = 64 << 20;

impl Journal {
    fn stack(&mut self, direction: Direction) -> &mut Vec<JournalEntry> {
        match direction {
            Direction::Undo => &mut self.undo,
            Direction::Redo => &mut self.redo,
        }
    }

    fn stack_of(&self, direction: Direction) -> &[JournalEntry] {
        match direction {
            Direction::Undo => &self.undo,
            Direction::Redo => &self.redo,
        }
    }

    /// Put `entry` on the stack `direction` takes from, in its place,
    /// noting which entries there it blocks and which block it, as `met`
    /// worked out (ADR-079, 13): by what its run touched whole, `exact`,
    /// against what the others keep, so that what an entry keeps widened
    /// only holds its own Undo more often. One that holds nothing to take
    /// back (deleted for good) blocks those before it too: it took for
    /// good what they did, until Undo, reaching it, lets go of it.
    fn put(&mut self, direction: Direction, mut entry: JournalEntry, met: &Met, exact: &Arc<Kept>) {
        self.version += 1;
        let stack = self.stack(direction);
        entry.blocked_by.clear();
        for other in stack.iter_mut() {
            if !met.meets(other, exact) {
                continue;
            }
            if other.stacked < entry.stacked {
                other.blocked_by.insert(entry.seq);
            } else {
                entry.blocked_by.insert(other.seq);
            }
        }
        let at = stack.partition_point(|e| e.stacked < entry.stacked);
        stack.insert(at, entry);
    }

    /// Take the entry at `stacked` off the stack `direction` takes from:
    /// it blocks none there any more.
    fn take(&mut self, direction: Direction, stacked: u64) -> Option<JournalEntry> {
        self.version += 1;
        let stack = self.stack(direction);
        let at = stack.iter().position(|e| e.stacked == stacked)?;
        let entry = stack.remove(at);
        for other in stack.iter_mut() {
            other.blocked_by.remove(&entry.seq);
        }
        Some(entry)
    }

    /// Let go of what Redo would apply again: a plan was asked.
    fn clear_redo(&mut self) {
        if !self.redo.is_empty() {
            self.version += 1;
            self.redo.clear();
        }
    }

    /// Let go of the oldest entries of each stack past `JOURNAL_ENTRIES`
    /// or `JOURNAL_BYTES`, keeping the latest whatever it holds, and an
    /// entry being taken back with all after it: one let go of after it
    /// would leave what it did for good, which it may not be taken back
    /// alone after (the stack is bound again once it ends).
    fn bound(&mut self) {
        for stack in [&mut self.undo, &mut self.redo] {
            let mut weight: usize = stack.iter().map(JournalEntry::weight).sum();
            let mut drop = 0;
            while stack.len() - drop > 1
                && !stack[drop].going
                && (stack.len() - drop > JOURNAL_ENTRIES || weight > JOURNAL_BYTES)
            {
                weight -= stack[drop].weight();
                drop += 1;
            }
            if drop == 0 {
                continue;
            }
            self.version += 1;
            // The oldest go: only those before them could name them, and
            // none is.
            let gone: Vec<u64> = stack.drain(..drop).map(|e| e.seq).collect();
            for entry in stack.iter_mut() {
                for seq in &gone {
                    entry.blocked_by.remove(seq);
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Undo,
    Redo,
}

impl Direction {
    fn other(self) -> Direction {
        match self {
            Direction::Undo => Direction::Redo,
            Direction::Redo => Direction::Undo,
        }
    }
}

enum Work {
    /// `whole`: dry-run every step first and apply nothing if one conflicts.
    Execute {
        plan: Arc<Plan>,
        whole: bool,
        /// A retry: what it continues.
        continues: Option<Box<Continues>>,
    },
    /// An undo or a redo: of the latest entry, or of the one named
    /// ([`Executor::undo_of`], [`Executor::undo_entry`]).
    Replay(Direction, Option<Of>),
}

/// The entry an undo or a redo names: by the plan that made it (a toast's
/// Undo), or by its place in the history (the History panel's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    Plan(PlanId),
    Entry(u64),
}

impl Of {
    /// Whether `entry` is the one named.
    fn names(self, entry: &JournalEntry) -> bool {
        match self {
            Of::Plan(plan) => entry.asked.contains(&plan),
            Of::Entry(seq) => entry.seq == seq,
        }
    }
}

/// What a retry continues (`Executor::retry`): the action that stopped,
/// by where its entry is in the history, and what it left of a large
/// file cut short, to go on from.
struct Continues {
    seq: u64,
    /// The plan asked, which it continues: what observers are told.
    origin: PlanId,
    partial: Option<super::staging::Partial>,
    done: Went,
    waits: Waits,
    /// It goes on by itself, its server answering again (ADR-080, 9):
    /// the action asked already, going on, not one asked now.
    by_itself: bool,
    /// The pane whose window asked the plan it continues
    /// (`Stopped::asking`): going on by itself, nothing asks it on the
    /// thread that queues it, and it is still that window's (its
    /// questions, its Retry, ADR-144, 1).
    asking: Option<PaneId>,
}

/// A plan a step's error stopped, what Retry runs of it.
struct Stopped {
    /// The run that stopped, as its events named it.
    plan: PlanId,
    /// Where its entry is, or would be, in the history.
    seq: u64,
    /// The plan asked, which a retry continues (`Continues::origin`).
    origin: PlanId,
    /// Its steps from the one that failed on, unfolded and settled.
    rest: Plan,
    /// What it left of a large file cut short, kept until it is retried
    /// or let go.
    partial: Option<super::staging::Partial>,
    /// What its runs did, which its retry is held to.
    done: Went,
    /// The server it waits for, to go on by itself (ADR-080, 9).
    waits: Waits,
    /// The pane whose window asked it, as its run went
    /// (`app::asking_pane`): another program's dialog's Retry takes what
    /// stopped there alone.
    asking: Option<PaneId>,
}

impl Stopped {
    /// Whether it waits for the server whose mount is at `point`.
    fn waits_for(&self, point: &Path) -> bool {
        self.waits.server.as_deref() == Some(point) && self.waits.tries < ON_ITS_OWN
    }

    /// Whether it waits for its server, seen not answering, to answer
    /// again and go on by itself.
    fn goes_on_by_itself(&self) -> bool {
        self.waits.down && self.waits.tries < ON_ITS_OWN
    }
}

/// A stopped plan taken out to be retried, counted as handed over until
/// it is let go of, once its work is queued (`Executor::busy_or_waiting`).
struct HandOver<'a>(&'a std::sync::atomic::AtomicUsize);

impl<'a> HandOver<'a> {
    fn new(handing: &'a std::sync::atomic::AtomicUsize) -> Self {
        handing.fetch_add(1, Ordering::SeqCst);
        HandOver(handing)
    }
}

impl Drop for HandOver<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// What a stopped plan waits for to go on by itself (ADR-080, 9): the
/// mount of the server its failing step reached, whether that server was
/// seen not answering since, and how often it went on so already.
#[derive(Clone, Debug, Default)]
struct Waits {
    server: Option<PathBuf>,
    down: bool,
    tries: u32,
}

/// A plan's run: when it was asked, the entry a retry joins (its
/// `seq`), and what it touches, as measured and as the history keeps it.
struct Run {
    seq: u64,
    first: Option<u64>,
    /// The plan asked, which a retry continues: what observers are told.
    origin: PlanId,
    touched: Arc<Footprint>,
    kept: Option<Arc<Kept>>,
    exact: Option<Arc<Kept>>,
}

/// Where a step's error stopped a plan (`Executor::apply_plan`): its index,
/// what a copy it cut short left, and the mount of the server the step
/// reached, if it reached one.
struct Stop {
    at: usize,
    partial: Option<super::staging::Partial>,
    server: Option<PathBuf>,
    done: Went,
}

/// What a plan's runs did that a retry of it, or what goes on by itself,
/// is held to (`op::seen`, ADR-080, 9 amended): what its applied steps
/// touched ([`Touched`]), and what the step it stopped at had begun to
/// remove (`StepContext::began_removing`: its first walk's entries): only
/// then is that step not held to what its review saw, and removes no
/// more than those.
#[derive(Clone, Debug, Default)]
struct Went {
    touched: Arc<Touched>,
    began: Option<Arc<HashSet<u64>>>,
}

/// What a run of a plan is besides its steps (`Executor::apply_plan`): the
/// plan asked, which a retry continues, what observers are told; what a
/// copy cut short left, which a retry goes on from; what was left out of
/// it as it began (`op::seen`), which it says as it ends.
struct Ran<'a> {
    origin: PlanId,
    partial: Option<super::staging::Partial>,
    left_out: &'a super::seen::LeftOut,
    /// What the plan's runs before it did ([`Went`]): none for its first.
    done: Went,
}

/// How often the server a stopped plan waits for is asked whether it
/// answers again ([`Executor::set_server_look`] for a test's).
const LOOK_EVERY: Duration = Duration::from_secs(15);

/// An answer slower than this says the server did not answer when asked:
/// it came once the server was reached again.
const PROMPT: Duration = Duration::from_secs(2);

/// How often a plan goes on by itself when its server answers again,
/// before it waits for Retry alone.
const ON_ITS_OWN: u32 = 3;

/// The stopped plans kept for Retry, the latest: older ones are let go.
const STOPPED_KEPT: usize = 8;

impl Work {
    /// The stack its end may put an entry on: an applied plan's or a
    /// redo's inverse on the undo stack, an undo's on the redo stack.
    fn adds(&self) -> Direction {
        match self {
            Work::Execute { .. } | Work::Replay(Direction::Redo, _) => Direction::Undo,
            Work::Replay(Direction::Undo, _) => Direction::Redo,
        }
    }
}

impl Lane {
    /// The undo or the redo queued at `i` takes the entry `named`: its
    /// steps, to measure it by; `None` where it waits, or is refused.
    fn name(
        &mut self,
        i: usize,
        direction: Direction,
        named: Named,
    ) -> Option<Vec<Box<dyn Operation>>> {
        match named {
            // What it names has not ended, or what may change whether it
            // can be has not: it waits.
            Named::Waits => None,
            Named::Refused(title, reason) => {
                let job = &mut self.queue[i];
                job.refused = Some((title, reason));
                job.footprint = Some(Arc::new(Footprint::default()));
                job.steps = Some(0);
                self.version += 1;
                None
            }
            Named::Entry(stacked, steps) => {
                self.targeted.push((direction, stacked));
                self.queue[i].target = Some(stacked);
                self.queue[i].steps = Some(steps.len());
                self.measuring = true;
                self.version += 1;
                Some(steps)
            }
        }
    }
}

impl Job {
    /// Whether it touches something at or below `tree`, by its footprint
    /// once worked out, else by what its plan's steps say they change: what
    /// letting go of a volume there would cut (`Executor::under_way_in`,
    /// `cancel_under`). An undo or a redo not measured yet touches nothing
    /// known.
    fn touches(&self, tree: &Path) -> bool {
        match (&self.footprint, &self.work) {
            (Some(footprint), _) => footprint.touches(tree),
            (None, Work::Execute { plan, .. }) => plan.steps.iter().any(|step| {
                let change = step.describe();
                change.paths().any(|path| path.starts_with(tree))
            }),
            (None, Work::Replay(..)) => false,
        }
    }
}

struct Job {
    /// When it was asked for, in the order asked.
    seq: u64,
    work: Work,
    cancel: CancelToken,
    reply: Option<Sender<Option<ExecResult>>>,
    /// What it touches, once worked out (`Executor::dispatch`).
    footprint: Option<Arc<Footprint>>,
    /// The same, as the history keeps it, worked out with it: what its
    /// entry keeps (`footprint::Kept::bound`).
    kept: Option<Arc<Kept>>,
    /// The same whole, with its folder: what it, and its entry as it
    /// joins, are compared with the entries before it by
    /// (`Executor::note_meets`, `Journal::put`).
    exact: Option<Arc<Kept>>,
    /// A plan's: the entries before it on the undo stack (their `seq`)
    /// that its footprint meets, worked out once it is measured, out of
    /// the journal's lock, and as each entry joins after (ADR-079, 13);
    /// `None` until then. What the history reads, never comparing.
    meets: Option<HashSet<u64>>,
    /// Its steps: a plan's as asked, an undo's or a redo's once its entry
    /// is known. Whether it counts as an action ([`counts_as_action`]).
    steps: Option<usize>,
    /// An undo's or a redo's entry (its `stacked`), once known.
    target: Option<u64>,
    /// Why an undo of a plan named cannot be, said by its run, with the
    /// title of the plan it names where known.
    refused: Option<(Option<Words>, Words)>,
    /// One undo of Undo with what came after ([`Executor::undo_with_after`]),
    /// and whether it is the last, the entry asked for.
    chain: Option<(Arc<Chain>, bool)>,
    /// The id its run goes by (`ExecEvent::Started`): a plan's own; an
    /// undo's or a redo's made as it is asked and handed to the asker
    /// (`Executor::undo`), so that the window follows its own runs alone.
    run: PlanId,
    /// The pane whose window asked it (`app::asking_pane`, as it was
    /// queued): what it asks the user as it runs (names taken, room, a
    /// password) is asked in that window.
    asking: Option<PaneId>,
}

/// Undo with what came after, as one action (ADR-079, 13): its undos run
/// one after another, newest first; the first that does not go stops
/// those still waiting, and the last, the entry asked for, says why.
struct Chain {
    /// Why it stopped: the undo that did not go, and how.
    stopped: Mutex<Option<Words>>,
}

/// A job started, until it ends.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own about the job"
)]
struct Begun {
    seq: u64,
    /// A plan's id, as its events name it.
    plan: Option<PlanId>,
    /// The entry a retry joins (`Continues::seq`).
    joins: Option<u64>,
    /// A plan's title, which Undo names while it runs.
    title: Option<Words>,
    /// Whether it is a plan's Skwir applies by itself (`Plan::by_itself`),
    /// which Undo never names, and the history does.
    by_itself: bool,
    /// What it is called, an undo's or a redo's too (`Executor::waiting`).
    named: Words,
    footprint: Arc<Footprint>,
    /// Whole, with its folder (`Job::exact`).
    exact: Option<Arc<Kept>>,
    /// A plan's entries met (`Job::meets`).
    meets: Option<HashSet<u64>>,
    /// Its end was journaled: the history reads its entry, not it.
    ended: bool,
    /// Whether it counts as an action (`Job::counts`, as admitted), and
    /// whether its `Started` was told: until then the strip counts it
    /// among what waits (`Executor::waiting_count`).
    counts: bool,
    told: bool,
    adds: Direction,
    /// Its entry, an undo's or a redo's: no other takes it.
    target: Option<(Direction, u64)>,
    cancel: CancelToken,
    /// The pane whose window asked it (`Job::asking`).
    asking: Option<PaneId>,
}

/// What waits and what runs (module documentation).
#[derive(Default)]
struct Lane {
    /// Asked and not started, in the order asked.
    queue: VecDeque<Job>,
    /// Started and not ended.
    started: Vec<Begun>,
    /// Wound down (`Executor::wind_down`): what is queued now is cancelled
    /// as it arrives.
    closed: bool,
    /// The number the last job asked took.
    next: u64,
    /// A footprint is being worked out: by one caller at a time.
    measuring: bool,
    /// The entries undos and redos waiting to start will take.
    targeted: Vec<(Direction, u64)>,
    /// Counts each change of what waits and runs, which the history's
    /// readers compare (`Executor::history_version`).
    version: u64,
}

impl Lane {
    /// Note on each plan under way asked after `entry`, its entries met
    /// known, whether its footprint, whole, meets what the entry keeps
    /// (`touched`), as `met` worked out, else compared now: the entry
    /// joined the undo stack, or changed there (ADR-079, 13).
    fn note_joined(&mut self, entry: u64, touched: &Arc<Kept>, met: &PlansMet) {
        let compared = met.with.as_ref().is_some_and(|w| Arc::ptr_eq(w, touched));
        let queued = self
            .queue
            .iter_mut()
            .map(|j| (j.seq, j.exact.as_ref(), j.meets.as_mut()));
        let started = self
            .started
            .iter_mut()
            .map(|b| (b.seq, b.exact.as_ref(), b.meets.as_mut()));
        for (seq, kept, meets) in queued.chain(started) {
            let (Some(kept), Some(meets)) = (kept, meets) else {
                continue;
            };
            if seq <= entry {
                continue;
            }
            let answer = match met.plans.get(&seq) {
                Some((with, answer)) if compared && Arc::ptr_eq(with, kept) => *answer,
                _ => kept.conflicts(touched),
            };
            if answer {
                meets.insert(entry);
            } else {
                meets.remove(&entry);
            }
        }
        self.version += 1;
    }

    /// [`Executor::waiting_count`].
    fn waiting_count(&self) -> usize {
        let queued = self
            .queue
            .iter()
            .filter(|job| !job.cancel.is_cancelled() && job.counts())
            .count();
        // Started and not told so yet: it waits for the window still, and
        // is counted once, as waiting, until its `Started` is told.
        let starting = self
            .started
            .iter()
            .filter(|b| !b.told && b.counts && !b.cancel.is_cancelled())
            .count();
        queued + starting
    }

    /// Its end journaled (`Begun::ended`): the history reads its entry.
    fn ended(&mut self, seq: u64) {
        if let Some(begun) = self.started.iter_mut().find(|b| b.seq == seq) {
            begun.ended = true;
            self.version += 1;
        }
    }
}

/// Plans run at once at most (ADR-079).
pub const AT_ONCE: usize = 4;

/// The history as the History panel lists it (ADR-079, 13), newest
/// first, and the version it was read at ([`Executor::history_version`]).
#[derive(Clone, Debug, Default, Serialize)]
pub struct History {
    pub version: u64,
    pub rows: Vec<HistoryRow>,
}

/// An action of the history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HistoryRow {
    /// Its place in the order asked: what an undo or a redo of an entry
    /// names ([`Executor::undo_entry`], [`Executor::redo_entry`]).
    pub entry: u64,
    pub title: Words,
    /// The runs that made it, as their events named them (a plan, its
    /// retries, a redo of it): what a toast's Undo names.
    pub plans: Vec<PlanId>,
    /// When it was applied, or undone; now, for what has not ended.
    #[serde(serialize_with = "unix_seconds")]
    pub at: SystemTime,
    pub state: Done,
    /// What its Undo, an undone one's Redo, can do now.
    pub can: Can,
    /// What Undo with what came after takes with it, newest first: the
    /// entries after it that touched what it did, followed through; empty
    /// when it is taken back alone, or one of those is under way.
    pub with: Vec<u64>,
}

/// How an action of the history stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Done {
    Running,
    Waiting,
    Done,
    Undone,
}

/// What an action's Undo (an undone one's Redo) can do now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "can")]
pub enum Can {
    /// Take it back (put it back) alone, at once.
    Now,
    /// Take it back once it ends: it runs or waits.
    OnceEnded,
    /// Not alone: the latest action that touched what it did since, by its
    /// entry and title, and how that one stands.
    After {
        entry: u64,
        title: Words,
        since: Since,
    },
    /// It is being undone or redone.
    Going,
    /// Nothing it did can be taken back (deleted for good).
    Never,
}

/// How the action that blocks another's Undo stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Since {
    /// Done, asked after it: undo that first.
    Done,
    Running,
    Waiting,
    /// Undone after it: redo that first.
    Undone,
    /// Done after it, and cannot be undone (deleted for good): it took
    /// what this did for good.
    ForGood,
}

/// A time as seconds since 1970, UTC, as the commands answer times.
// serde's `serialize_with` hands the field by reference; `SystemTime` is
// 8 bytes on Windows alone, where clippy would have it by value.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn unix_seconds<S: serde::Serializer>(at: &SystemTime, s: S) -> Result<S::Ok, S::Error> {
    let secs = at
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    s.serialize_u64(secs)
}

/// A plan asked that has not ended, as the history reads it.
struct Ahead {
    seq: u64,
    plan: Option<PlanId>,
    /// The entry it joins, a retry.
    joins: Option<u64>,
    title: Words,
    /// The entries before it its footprint meets (`Job::meets`); `None`
    /// until worked out: taken to meet them all.
    meets: Option<HashSet<u64>>,
    running: bool,
}

/// An entry, as the history reads it under the journal's lock.
struct Read {
    seq: u64,
    stacked: u64,
    title: Words,
    asked: Vec<PlanId>,
    at: SystemTime,
    undone: bool,
    /// It holds something to take back.
    holds: bool,
    blocked_by: BTreeSet<u64>,
}

impl Read {
    fn of(e: &JournalEntry, undone: bool) -> Read {
        Read {
            seq: e.seq,
            stacked: e.stacked,
            title: e.title.clone(),
            asked: e.asked.clone(),
            at: e.applied_at,
            undone,
            holds: e.plan.is_some(),
            blocked_by: e.blocked_by.clone(),
        }
    }
}

/// The history's rows from the entries read and what is `ahead` (asked
/// and not ended), newest first ([`Executor::history`]); `going`, the
/// entries undos and redos under way take (`true` for the redo stack), and
/// whether each runs. Sets are read, never footprints compared: in
/// `O(entries + what they block + what plans meet)`, the chains of Undo
/// with what came after included.
fn rows_of(rows: &[Read], ahead: &[Ahead], going: &HashMap<(bool, u64), bool>) -> Vec<HistoryRow> {
    // Each entry by its place, on its stack: its title, where it stands.
    let by_seq: HashMap<(bool, u64), &Read> = rows.iter().map(|r| ((r.undone, r.seq), r)).collect();
    // A plan whose entry is on the stack is read as that entry: its end is
    // journaled before it leaves those started.
    let ahead: Vec<&Ahead> = ahead
        .iter()
        .filter(|a| !by_seq.contains_key(&(false, a.seq)))
        .collect();
    // A retry under way is its entry's, which runs or waits.
    let retried: HashMap<u64, bool> = ahead
        .iter()
        .filter_map(|a| Some((a.joins?, a.running)))
        .collect();
    // What runs or waits after an entry and touched what it did, the
    // latest such, by the entries each one met; one whose are not known
    // yet, taken to meet all before it.
    let mut met: HashMap<u64, &Ahead> = HashMap::new();
    let mut unknown: Option<&Ahead> = None;
    for &a in &ahead {
        match &a.meets {
            Some(meets) => {
                for &entry in meets {
                    if a.joins == Some(entry) {
                        continue;
                    }
                    let latest = met.entry(entry).or_insert(a);
                    if a.seq > latest.seq {
                        *latest = a;
                    }
                }
            }
            None if unknown.is_none_or(|u| a.seq > u.seq) => unknown = Some(a),
            None => {}
        }
    }
    let under_way_after = |row: &Read| {
        let unknown = unknown.filter(|u| u.seq > row.seq && u.joins != Some(row.seq));
        met.get(&row.seq)
            .copied()
            .into_iter()
            .chain(unknown)
            .max_by_key(|a| a.seq)
    };
    // How an entry that blocks another stands: taken back now or soon, it
    // is named as that undo (redo), running or waiting.
    let held_by = |r: &Read, since: Since| match going.get(&(r.undone, r.stacked)) {
        Some(&running) => {
            let direction = if r.undone {
                Direction::Redo
            } else {
                Direction::Undo
            };
            Can::After {
                entry: r.seq,
                title: replay_title(direction, &r.title),
                since: if running {
                    Since::Running
                } else {
                    Since::Waiting
                },
            }
        }
        None => Can::After {
            entry: r.seq,
            title: r.title.clone(),
            since,
        },
    };
    let mut blocked_under_way: HashSet<u64> = HashSet::new();
    let mut out: Vec<HistoryRow> = Vec::with_capacity(rows.len() + ahead.len());
    for row in rows {
        let state = match (row.undone, retried.get(&row.seq)) {
            (true, _) => Done::Undone,
            (false, Some(true)) => Done::Running,
            (false, Some(false)) => Done::Waiting,
            (false, None) => Done::Done,
        };
        // One that cannot be undone first: undoing the others would not do.
        let latest = row
            .blocked_by
            .iter()
            .filter_map(|seq| by_seq.get(&(row.undone, *seq)))
            .max_by_key(|r| (!r.holds, r.stacked))
            .copied();
        let can = if !row.holds {
            Can::Never
        } else if going.contains_key(&(row.undone, row.stacked)) {
            Can::Going
        } else if matches!(state, Done::Running | Done::Waiting) {
            Can::OnceEnded
        } else if row.undone {
            latest.map_or(Can::Now, |r| held_by(r, Since::Undone))
        } else {
            match (under_way_after(row), latest) {
                (Some(a), _) => {
                    blocked_under_way.insert(row.seq);
                    Can::After {
                        entry: a.joins.unwrap_or(a.seq),
                        title: a.title.clone(),
                        since: if a.running {
                            Since::Running
                        } else {
                            Since::Waiting
                        },
                    }
                }
                (None, Some(r)) if !r.holds => Can::After {
                    entry: r.seq,
                    title: r.title.clone(),
                    since: Since::ForGood,
                },
                (None, Some(r)) => held_by(r, Since::Done),
                (None, None) => Can::Now,
            }
        };
        out.push(HistoryRow {
            entry: row.seq,
            title: row.title.clone(),
            plans: row.asked.clone(),
            at: row.at,
            state,
            can,
            with: Vec::new(),
        });
    }
    let chains = chains_of(rows, |r| {
        r.holds
            && !blocked_under_way.contains(&r.seq)
            && !retried.contains_key(&r.seq)
            && !going.contains_key(&(false, r.stacked))
    });
    for row in &mut out {
        if matches!(
            row.can,
            Can::After {
                since: Since::Done,
                ..
            }
        ) && let Some(with) = chains.get(&row.entry)
        {
            row.with.clone_from(with);
        }
    }
    // What has not ended and joins no entry, at its place.
    let entries: HashSet<u64> = out.iter().map(|r| r.entry).collect();
    for a in &ahead {
        if a.joins.is_some_and(|joins| entries.contains(&joins)) {
            continue;
        }
        out.push(HistoryRow {
            entry: a.joins.unwrap_or(a.seq),
            title: a.title.clone(),
            plans: a.plan.into_iter().collect(),
            at: SystemTime::now(),
            state: if a.running {
                Done::Running
            } else {
                Done::Waiting
            },
            can: Can::OnceEnded,
            with: Vec::new(),
        });
    }
    out.sort_by_key(|row| std::cmp::Reverse(row.entry));
    out
}

/// Undo with what came after, for each entry of the undo stack in `rows`
/// that some block: the entries that block it, followed through, newest
/// first; none for one when one of those may not be taken in it (`free`
/// says which may: one that cannot be undone, that runs or waits, runs
/// again or is being taken back may not). Worked out in one pass, newest
/// first, each entry's from those after it that block it, as sets of bits
/// of the stack: `O(entries + what they block × entries / 64)`.
fn chains_of(rows: &[Read], free: impl Fn(&Read) -> bool) -> HashMap<u64, Vec<u64>> {
    let mut stack: Vec<&Read> = rows.iter().filter(|r| !r.undone).collect();
    stack.sort_by_key(|r| std::cmp::Reverse(r.seq));
    let index: HashMap<u64, usize> = stack.iter().enumerate().map(|(i, r)| (r.seq, i)).collect();
    let words = stack.len().div_ceil(64);
    let mut bits = vec![0u64; stack.len() * words];
    let mut clear = vec![true; stack.len()];
    let own: Vec<bool> = stack.iter().map(|r| free(r)).collect();
    let mut out = HashMap::new();
    for i in 0..stack.len() {
        // Those that block it are after it: their chains are known.
        let (done, rest) = bits.split_at_mut(i * words);
        let mine = &mut rest[..words];
        let mut ok = true;
        for seq in &stack[i].blocked_by {
            let Some(&j) = index.get(seq) else {
                continue;
            };
            debug_assert!(j < i, "blocked by one after it");
            ok &= own[j] && clear[j];
            mine[j / 64] |= 1 << (j % 64);
            for (word, theirs) in mine.iter_mut().zip(&done[j * words..(j + 1) * words]) {
                *word |= theirs;
            }
        }
        clear[i] = ok;
        if ok && mine.iter().any(|w| *w != 0) {
            let with: Vec<u64> = (0..i)
                .filter(|j| mine[j / 64] & (1 << (j % 64)) != 0)
                .map(|j| stack[j].seq)
                .collect();
            out.insert(stack[i].seq, with);
        }
    }
    out
}

/// Why the entry `title` cannot be undone (`direction`'s verb) alone:
/// `other`, after it on its stack, touched what it did, and cannot be
/// undone itself (`for_good`) or is to be taken back first.
fn held_back(direction: Direction, title: &Words, other: &Words, for_good: bool) -> Words {
    use crate::words;
    let (title, other) = (title.clone(), other.clone());
    match (direction, for_good) {
        (Direction::Undo, true) => words!(
            exec_undo_held_for_good = "{ $title } cannot be undone: { $other }, asked after it, touched what it did and cannot be undone",
            title = crate::words::Named(title),
            other = crate::words::Named(other),
            note = "Why an action cannot be undone: another action, asked after it, changed the same files and cannot be undone itself. title, other: the two actions' titles."
        ),
        (Direction::Undo, false) => words!(
            exec_undo_held = "{ $title } cannot be undone alone: { $other }, asked after it, touched what it did; undo that first",
            title = crate::words::Named(title),
            other = crate::words::Named(other),
            note = "Why an action cannot be undone by itself: another action, asked after it, changed the same files. title, other: the two actions' titles."
        ),
        (Direction::Redo, true) => words!(
            exec_redo_held_for_good = "{ $title } cannot be redone: { $other }, undone after it, touched what it did and cannot be redone",
            title = crate::words::Named(title),
            other = crate::words::Named(other),
            note = "Why an undone action cannot be redone: another action, undone after it, changed the same files and cannot be redone itself. title, other: the two actions' titles."
        ),
        (Direction::Redo, false) => words!(
            exec_redo_held = "{ $title } cannot be redone alone: { $other }, undone after it, touched what it did; redo that first",
            title = crate::words::Named(title),
            other = crate::words::Named(other),
            note = "Why an undone action cannot be redone by itself: another action, undone after it, changed the same files. title, other: the two actions' titles."
        ),
    }
}

/// What an undo or a redo of the action titled `title` is called while it
/// waits or runs, and an undo's run ("undo copy 3 items to Docs"); a
/// redo's run goes by the action's own title.
fn replay_title(direction: Direction, title: &Words) -> Words {
    match direction {
        Direction::Undo => crate::words!(
            op_undo_title = "undo { $title }",
            title = title.clone(),
            note = "What an undo is called while it waits or runs, and in the History: undo, then \
                    the action it takes back (undo copy 3 items to Docs). Begins in lower case: \
                    said inside other words too."
        ),
        Direction::Redo => crate::words!(
            op_redo_title = "redo { $title }",
            title = title.clone(),
            note = "What a redo is called while it waits or runs: redo, then the action it \
                    applies again (redo copy 3 items to Docs). Begins in lower case: said \
                    inside other words too."
        ),
    }
}

/// What an undo or a redo is called before its action is known.
fn replay_unnamed(direction: Direction) -> Words {
    match direction {
        Direction::Undo => crate::words!(
            exec_undo = "undo",
            note = "What an undo is called while the action it takes back is not known yet. Begins in lower case: said inside other words too."
        ),
        Direction::Redo => crate::words!(
            exec_redo = "redo",
            note = "What a redo is called while the action it applies again is not known yet. Begins in lower case: said inside other words too."
        ),
    }
}

/// Whether an undo or a redo of `entry`, queued at `i`, waits for one of
/// its kind asked before it, waiting or running, that takes an entry
/// blocking it (`JournalEntry::blocked_by`): whether that one still
/// blocks it is known once that ended, its entry gone from the stack or
/// left there. One that blocks nothing of it may run beside it (ADR-079,
/// 9).
fn blocked_by_going(
    lane: &Lane,
    i: usize,
    direction: Direction,
    stack: &[JournalEntry],
    entry: &JournalEntry,
) -> bool {
    if entry.blocked_by.is_empty() {
        return false;
    }
    let blocking: HashSet<u64> = stack
        .iter()
        .filter(|e| entry.blocked_by.contains(&e.seq))
        .map(|e| e.stacked)
        .collect();
    lane.queue
        .iter()
        .take(i)
        .filter(|job| matches!(job.work, Work::Replay(d, _) if d == direction))
        .filter_map(|job| job.target)
        .chain(
            lane.started
                .iter()
                .filter_map(|b| b.target.filter(|(d, _)| *d == direction))
                .map(|(_, stacked)| stacked),
        )
        .any(|stacked| blocking.contains(&stacked))
}

/// An action waiting its turn, and what for (ADR-079, 12).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    /// Its place in the order asked: what [`Executor::cancel_waiting`]
    /// takes.
    pub asked: u64,
    /// Its title: a plan's, or "undo …" and "redo …".
    pub named: Words,
    /// A plan's id, as its `ExecEvent::Started` will name it: what tells
    /// the window an action waiting from the same action started (the
    /// strip announces each once, ADR-114); `None` for an undo or a redo.
    pub plan: Option<PlanId>,
    pub waits_for: WaitsFor,
    /// A plan's steps; `None` for an undo or a redo.
    pub steps: Option<usize>,
    /// It moves bytes or walks a tree, once what it touches is known.
    pub heavy: bool,
    /// Whether it counts as an action of its own while things run one
    /// after another ([`counts_as_action`], as `ExecEvent::Started` tells
    /// it once it starts): an undo or a redo by its entry's steps once
    /// that is known, counting until then.
    pub counts: bool,
}

impl Waiting {
    /// Whether it counts as an action of its own: [`Waiting::counts`].
    pub fn weighs(&self) -> bool {
        self.counts
    }
}

/// Whether an action counts as one of its own while things run one after
/// another (ADR-114, the strip's spell of work): one of several steps, or
/// one that moves bytes or walks a tree; never a single rename, which ends
/// as soon as it starts.
pub fn counts_as_action(steps: usize, heavy: bool) -> bool {
    heavy || steps > 1
}

impl Job {
    /// Whether it counts as an action ([`counts_as_action`]), as far as
    /// is known: an undo or a redo whose entry is not known yet does.
    fn counts(&self) -> bool {
        self.steps.is_none_or(|steps| {
            counts_as_action(
                steps,
                self.footprint.as_deref().is_some_and(Footprint::is_heavy),
            )
        })
    }
}

/// What an action waiting its turn waits for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WaitsFor {
    /// An action asked before it that touches what it does, by its title.
    Action(Words),
    /// A heavy action on one of its disks.
    Disk,
    /// A heavy action on its server.
    Server,
    /// One of the [`AT_ONCE`] running to end.
    Room,
    /// It cannot say what it touches: every action asked before it.
    Everything,
    /// Nothing more: what it touches is being worked out, or it starts.
    Starting,
}

/// How often steps' events may wake the window: as often as bytes do.
const STEP_WAKE: Duration = Duration::from_millis(100);

/// The executor. One per app.
pub struct Executor {
    /// Itself, for the threads it starts.
    me: std::sync::Weak<Executor>,
    scheduler: Scheduler,
    journal: Mutex<Journal>,
    lane: Mutex<Lane>,
    /// Told when the lane has drained.
    idle: Condvar,
    tx: Sender<ExecEvent>,
    rx: Receiver<ExecEvent>,
    waker: Mutex<Option<crate::location::Waker>>,
    /// When a step's event last woke the window (`emit_step`).
    step_woken: Mutex<Option<Instant>>,
    /// Plans being applied, so a surface can pause or cancel one by id and
    /// read its byte progress.
    running: Mutex<Vec<Active>>,
    observers: Contributions<PlanObserver>,
    ends: Contributions<EndObserver>,
    /// Who follows each run's steps ([`StepFollower`]).
    step_follower: Mutex<Option<StepFollower>>,
    /// The step each run followed applies now, by what it changes, by a
    /// number of the run's own ([`Executor::steps_under_way`]).
    stepping: Mutex<Vec<(u64, Change)>>,
    /// The number the next run's steps are kept by.
    runs_stepped: std::sync::atomic::AtomicU64,
    companions: Mutex<Arc<crate::companions::Companions>>,
    /// The transfers plugins contributed: a batch of copies to or from a
    /// remote is made by one that serves it (ADR-078).
    transfers: Mutex<Arc<super::transfer::Transfers>>,
    /// Where the folders copies are under way in are noted.
    under_way: Mutex<Option<super::staging::UnderWay>>,
    /// Plans someone waits for (`watch`): answered when their run
    /// finishes, or when they are dismissed, with the steps left out of
    /// them before they ran (`Plan::left_out`, noted as the run begins).
    watched: Mutex<std::collections::HashMap<PlanId, (Sender<Verdict>, Vec<super::LeftStep>)>>,
    /// What a volume has free (`fs::volume::free`; a test's own).
    free: Mutex<Free>,
    /// Asks the user whether a plan short of room goes on anyway
    /// (`set_room_asker`): its answer comes on the channel. None asks:
    /// such a plan is refused.
    room_asker: Mutex<Option<RoomAsker>>,
    /// Told the folders a plan's transfers changed beside the mounts
    /// showing them (`set_changed_beside`).
    changed_beside: Mutex<Option<ChangedBeside>>,
    /// Asks the user for a step's secret (`StepContext::ask_secret`).
    secret_asker: Mutex<Option<SecretAsker>>,
    /// Asks the user what becomes of the names a plan finds taken
    /// (`set_clash_asker`). None asks: such a plan is refused.
    clash_asker: Mutex<Option<ClashAsker>>,
    /// The plans a step's error stopped, oldest first, for Retry.
    stopped: Mutex<VecDeque<Stopped>>,
    /// Stopped plans taken out to be retried and not queued yet
    /// ([`HandOver`]): from one to the other, a plan is never out of both
    /// ([`Executor::busy_or_waiting`]).
    handing: std::sync::atomic::AtomicUsize,
    /// How many times every plan was stopped at once (`cancel_all`): a
    /// plan going on by itself, taken out before and queued after, is
    /// cancelled as it is queued (`answered`).
    stops: std::sync::atomic::AtomicU64,
    /// The mounts of the servers stopped plans wait for, each asked by a
    /// thread of its own whether it answers again (`look_for`).
    looking: Mutex<std::collections::HashSet<PathBuf>>,
    /// How often they are asked ([`LOOK_EVERY`]).
    look_every: Mutex<Duration>,
    /// What waits, as [`Executor::waiting`] last read it, and the lane's
    /// version then: read again only once the lane changed (or one of them
    /// was cancelled), not each time it is drawn.
    waiting_kept: Mutex<Option<WaitingKept>>,
    /// What each plan asked brings into folders, until its run ends
    /// (ADR-135, `arriving_in`).
    arriving: super::arriving::Index,
    /// How what an item brings is made from is read (`set_reader`): a
    /// stat alone where none is set.
    reader: Mutex<Option<Reader>>,
}

/// Reads what a plan's item is made from as a listing reads its entries
/// (`fs::hydrate_path`: stat-ed, then its notes), on a worker or a plan's
/// thread (ADR-135).
pub type Reader = Arc<dyn Fn(&Path) -> Option<crate::entry::Entry> + Send + Sync>;

/// What [`Executor::waiting`] read, at the lane's version, with the tokens
/// of the jobs it read: one cancelled since waits no more.
struct WaitingKept {
    version: u64,
    waiting: Vec<Waiting>,
    tokens: Vec<CancelToken>,
}

/// What a volume has free, by a folder on it.
pub type Free = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

/// Told the folders a plan's transfers wrote in or removed from beside the
/// mounts showing them (ADR-078): a tool's copies onto a server, an
/// original it removed there, which no watch of this machine's sees.
pub type ChangedBeside = Arc<dyn Fn(&[PathBuf]) + Send + Sync>;

/// Asks whether the plan titled so, short of room (`room::Short`), goes
/// on anyway; answers on the channel, true to go on.
pub type RoomAsker =
    Arc<dyn Fn(&Words, &super::room::Short) -> crossbeam_channel::Receiver<bool> + Send + Sync>;

/// Asks the user for what a step needs that only they know (an archive's
/// password), titled with the question and its button's verb, and waits
/// for the answer until the token given is cancelled.
pub type SecretAsker = Arc<
    dyn Fn(
            &Words,
            &Words,
            &crate::cancel::CancelToken,
        ) -> Result<crate::secrets::Phrase, super::Unanswered>
        + Send
        + Sync,
>;

/// Asks what becomes of the names the plan titled so finds taken
/// (ADR-054), all at once: the answer comes on the channel, `None` to
/// cancel. `None` when no one can be asked: the plan applies nothing.
pub type ClashAsker = Arc<
    dyn Fn(
            &Words,
            &[super::clash::Clash],
        ) -> Option<crossbeam_channel::Receiver<Option<super::clash::Answer>>>
        + Send
        + Sync,
>;

/// The entry an undo of a plan named takes (`Executor::entry_of`).
enum Named {
    /// That plan has not ended.
    Waits,
    /// It cannot be: the title of the plan named, where known, and why.
    Refused(Option<Words>, Words),
    /// Its place on the undo stack, and the steps that take it back.
    Entry(u64, Vec<Box<dyn Operation>>),
}

/// What becomes of a plan with names taken where it copies or moves
/// (`Executor::settle`).
enum Settling {
    /// It goes on, these steps in place of its own where they differ.
    Steps(Option<Box<super::clash::Settled>>),
    /// A name taken, and no one to ask: what it says.
    Refused(Words),
    /// The user cancelled.
    Cancelled,
}

/// A plan being applied: what stops it, what holds it, what it moved.
struct Active {
    plan: PlanId,
    title: Words,
    cancel: CancelToken,
    pause: Arc<Pause>,
    meter: Arc<Meter>,
}

/// Removes a plan from `running` however `apply_plan` leaves.
struct Running<'a>(&'a Executor, PlanId);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.running.lock().retain(|active| active.plan != self.1);
    }
}

/// A run told started and listed among those applied, so that Pause and
/// Cancel reach it from its first check on ([`Executor::show`]); let go
/// of before it is told finished.
struct Shown<'a> {
    pause: Arc<Pause>,
    meter: Arc<Meter>,
    /// What its checks and its steps found comparing trees, read once.
    compared: Arc<Compared>,
    /// The folders it meets, each named once for its dry runs, its
    /// question and its run alike (`StepContext::with_met`).
    met: Arc<crate::fs::reach::Met>,
    _listed: Running<'a>,
}

/// Ends a started job however it leaves, a panic included: what waited
/// for it may start.
struct Ended<'a>(&'a Executor, u64);

impl Drop for Ended<'_> {
    fn drop(&mut self) {
        let mut plan = None;
        let idle = {
            let mut lane = self.0.lane.lock();
            lane.version += 1;
            if let Some(at) = lane.started.iter().position(|b| b.seq == self.1) {
                let begun = lane.started.remove(at);
                plan = begun.plan;
                if let Some(target) = begun.target {
                    lane.targeted.retain(|t| *t != target);
                    // Its entry, still marked as being taken back (a run
                    // that ended without telling it), is so no more.
                    let (direction, stacked) = target;
                    let mut journal = self.0.journal.lock();
                    if let Some(entry) = journal
                        .stack(direction)
                        .iter_mut()
                        .find(|e| e.stacked == stacked && e.going)
                    {
                        entry.going = false;
                        journal.version += 1;
                    }
                }
            }
            let idle = lane.started.is_empty() && lane.queue.is_empty();
            if idle {
                self.0.idle.notify_all();
            }
            idle
        };
        // What it brought and did not land (it failed, it was cancelled)
        // is brought no more: the folders it was for are shown without it.
        if let Some(plan) = plan {
            self.0.arriving.forget(plan);
        }
        // Its end was told (`Finished`) while it was still among those
        // started: whoever waits for nothing to run (a program without a
        // window, ADR-115), or for this plan's end (`runs_plan`: a tag
        // pressed in a menu), hears it now, once, with no lock held.
        if idle || plan.is_some() {
            self.0.wake();
        }
        // It runs no more (`Executor::runs_where`), whatever it applied.
        for ended in self.0.ends.all() {
            ended();
        }
        self.0.dispatch();
    }
}

/// Run `job` in the lane of what `plan`'s first step reads, where what its
/// items are made from is read (ADR-077), a link on the way followed
/// (`~/tablet`, `Scheduler::spawn_reading`), handing it that lane. What
/// the job reads of other remotes it reads in theirs ([`by_lane`]).
fn spawn_reading(
    scheduler: &Scheduler,
    plan: &Plan,
    reads: CancelToken,
    job: impl FnOnce(WorkLane) + Send + 'static,
) {
    let subject = plan.steps.first().and_then(|step| {
        step.asked_of()
            .map(Path::to_path_buf)
            .or_else(|| step.describe().subject().map(Path::to_path_buf))
    });
    let subject = crate::fs::reach::Reads::first(subject);
    scheduler.spawn_reading(
        subject,
        Priority::Visible,
        "op.arriving",
        reads,
        move || {
            job(crate::scheduler::running_lane().unwrap_or(WorkLane::SHARED));
        },
    );
}

/// `sources` split by the lane each is read in: its remote's, a link on
/// its way followed (each folder named once in `met`), else this
/// machine's. Those of `here` (the lane the caller runs in) and this
/// machine's are read where the caller is; the others, each remote's in
/// its own lane ([`read_elsewhere`]): sources on two servers are never
/// read in one's lane, where the other stopping would hold it.
fn by_lane(
    sources: Vec<PathBuf>,
    here: WorkLane,
    met: &crate::fs::reach::Met,
) -> (Vec<PathBuf>, Vec<(WorkLane, Vec<PathBuf>)>) {
    let mut mine = Vec::new();
    let mut elsewhere: Vec<(WorkLane, Vec<PathBuf>)> = Vec::new();
    let mut at: HashMap<WorkLane, usize> = HashMap::new();
    for source in sources {
        let lane = met
            .remote_holding(&source)
            .map_or(WorkLane::SHARED, |remote| remote.lane());
        if lane == here || lane == WorkLane::SHARED {
            mine.push(source);
            continue;
        }
        let n = *at.entry(lane).or_insert_with(|| {
            elsewhere.push((lane, Vec::new()));
            elsewhere.len() - 1
        });
        elsewhere[n].1.push(source);
    }
    (mine, elsewhere)
}

/// Read `elsewhere`'s sources each in its lane ([`by_lane`]), until
/// `reads` is cancelled, each lane's handed to `got` as it is read.
fn read_elsewhere(
    scheduler: &Scheduler,
    elsewhere: Vec<(WorkLane, Vec<PathBuf>)>,
    read: &Reader,
    reads: &CancelToken,
    got: impl Fn(&HashMap<PathBuf, crate::entry::Entry>) + Clone + Send + 'static,
) {
    for (lane, sources) in elsewhere {
        let (read, reads_here, got) = (Arc::clone(read), reads.clone(), got.clone());
        scheduler.spawn_in(
            lane,
            Priority::Visible,
            "op.arriving",
            reads.clone(),
            move || {
                if let Some(read) = read_sources(&sources, &read, &reads_here) {
                    got(&read);
                }
            },
        );
    }
}

/// `sources`, each read by `read` (ADR-135), until `reads` is cancelled
/// (its plan's run ended): `None` then. What cannot be read is left out.
fn read_sources(
    sources: &[PathBuf],
    read: &Reader,
    reads: &CancelToken,
) -> Option<HashMap<PathBuf, crate::entry::Entry>> {
    let mut got = HashMap::with_capacity(sources.len());
    for from in sources {
        if reads.is_cancelled() {
            return None;
        }
        if let Some(entry) = read(from) {
            got.insert(from.clone(), entry);
        }
    }
    Some(got)
}

/// Lets go of what an undo's or a redo's run brought into folders
/// (ADR-135) however it leaves, the window woken: a plan's is let go of
/// with its job (`Ended`), which names no undo.
struct Brought<'a>(&'a Executor, PlanId);

impl Drop for Brought<'_> {
    fn drop(&mut self) {
        if self.0.arriving.forget(self.1) {
            self.0.wake();
        }
    }
}

impl Executor {
    pub fn new(scheduler: Scheduler) -> Arc<Self> {
        let (tx, rx) = unbounded();
        Arc::new_cyclic(|me| Executor {
            me: me.clone(),
            scheduler,
            journal: Mutex::new(Journal::default()),
            lane: Mutex::new(Lane::default()),
            idle: Condvar::new(),
            tx,
            rx,
            waker: Mutex::new(None),
            step_woken: Mutex::new(None),
            running: Mutex::new(Vec::new()),
            observers: Contributions::default(),
            ends: Contributions::default(),
            step_follower: Mutex::new(None),
            stepping: Mutex::new(Vec::new()),
            runs_stepped: std::sync::atomic::AtomicU64::new(0),
            companions: Mutex::new(Arc::default()),
            transfers: Mutex::new(Arc::default()),
            under_way: Mutex::new(None),
            watched: Mutex::new(std::collections::HashMap::new()),
            free: Mutex::new(Arc::new(crate::fs::volume::free)),
            room_asker: Mutex::new(None),
            changed_beside: Mutex::new(None),
            secret_asker: Mutex::new(None),
            clash_asker: Mutex::new(None),
            stopped: Mutex::default(),
            handing: std::sync::atomic::AtomicUsize::new(0),
            stops: std::sync::atomic::AtomicU64::new(0),
            looking: Mutex::default(),
            look_every: Mutex::new(LOOK_EVERY),
            waiting_kept: Mutex::new(None),
            arriving: super::arriving::Index::default(),
            reader: Mutex::new(None),
        })
    }

    /// Ask the server a stopped plan waits for whether it answers again
    /// every `every` ([`LOOK_EVERY`]): a test's, which cannot wait so long.
    pub fn set_server_look(&self, every: Duration) {
        *self.look_every.lock() = every;
    }

    /// Ask the user, through `asker`, whether a plan short of room where it
    /// writes goes on anyway (ADR-049): the window's question.
    pub fn set_room_asker(&self, asker: Option<RoomAsker>) {
        *self.room_asker.lock() = asker;
    }

    /// Tell `told` the folders a plan's transfers changed beside the mounts
    /// showing them, at its end: the window reads them again.
    pub fn set_changed_beside(&self, told: Option<ChangedBeside>) {
        *self.changed_beside.lock() = told;
    }

    /// Ask the user, through `asker`, for what a step needs that only they
    /// know (an archive's password): the window's prompt.
    pub fn set_secret_asker(&self, asker: Option<SecretAsker>) {
        *self.secret_asker.lock() = asker;
    }

    /// Ask the user, through `asker`, what becomes of the names a plan
    /// asked for as one action finds taken (ADR-054): the window's dialog.
    pub fn set_clash_asker(&self, asker: Option<ClashAsker>) {
        *self.clash_asker.lock() = asker;
    }

    /// What `plan`, asked for as one action, does with the names it finds
    /// taken (ADR-054): as it says beforehand, else as the user answers;
    /// what is never asked, as ADR-054 says. Waits for the answer, Cancel
    /// answering none.
    fn settle(
        &self,
        plan: &Plan,
        companions: &Arc<crate::companions::Companions>,
        cancel: &CancelToken,
        shown: &Shown<'_>,
    ) -> Settling {
        use super::clash::{Answer, settle};
        let ctx = || dry_context(&plan.steps, companions, cancel, shown);
        let said = plan.on_conflict.map(Answer::all);
        let first = settle(
            &plan.steps,
            said.as_ref().unwrap_or(&Answer::default()),
            &ctx(),
        );
        // Cancelled as it looked, what it found is not asked about.
        if cancel.is_cancelled() {
            return Settling::Cancelled;
        }
        let settled = if first.clashes.is_empty() || said.is_some() {
            first
        } else {
            let asker = self.clash_asker.lock().clone();
            let Some(answer) = asker.and_then(|asker| asker(&plan.title, &first.clashes)) else {
                return Settling::Refused(first.clashes[0].said());
            };
            let answer = loop {
                match answer.recv_timeout(Duration::from_millis(100)) {
                    Ok(Some(answer)) => break answer,
                    Ok(None) | Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                        return Settling::Cancelled;
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) if cancel.is_cancelled() => {
                        return Settling::Cancelled;
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                }
            };
            settle(&plan.steps, &answer, &ctx())
        };
        Settling::Steps(settled.changed.then(|| Box::new(settled)))
    }

    /// What a volume has free, as `free` says: for a test.
    pub fn set_free(&self, free: Free) {
        *self.free.lock() = free;
    }

    /// Why `plan`, asked for as one action, does not go on for want of
    /// room, or for a file larger than the volume it goes to keeps (no one
    /// asked: it cannot be written there): `None` when it has room, or the
    /// user said to go on. Waits for the answer, Cancel answering no.
    fn short_of_room(&self, plan: &Plan, cancel: &CancelToken, shown: &Shown<'_>) -> Option<Words> {
        let free = Arc::clone(&self.free.lock());
        let ctx = dry_context(&plan.steps, &Arc::default(), cancel, shown);
        let sized = super::room::sized(&plan.steps, &ctx, cancel, &|_| true)?;
        // What it will move, and what each copy copies, kept for its run:
        // its time left told from its start, no tree walked twice.
        shown.meter.set_ahead(sized.work.clone(), walked(&sized));
        // A file larger than its volume keeps (a FAT drive's 4 GiB) cannot
        // be copied there whatever the user answers: refused, not asked.
        if let Some(too_large) = sized.too_large(&|dest| ctx.largest_in(dest)) {
            return Some(too_large.said());
        }
        let short = sized.short(&*free)?;
        let asker = self.room_asker.lock().clone();
        let Some(asker) = asker else {
            return Some(short.said());
        };
        let answer = asker(&plan.title, &short);
        loop {
            match answer.recv_timeout(Duration::from_millis(100)) {
                Ok(true) => return None,
                Ok(false) | Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                    return Some(short.said());
                }
                Err(crossbeam_channel::RecvTimeoutError::Timeout) if cancel.is_cancelled() => {
                    return Some(short.said());
                }
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// Answer `reply` once the plan `id` has run: what it did. Its first
    /// run finished answers, whoever started it.
    pub fn watch(&self, id: PlanId, reply: Sender<Verdict>) {
        self.watched.lock().insert(id, (reply, Vec::new()));
    }

    /// Answer the one waiting for the plan `id`, if anyone is, that it was
    /// dismissed. Whether someone was.
    pub fn dismiss(&self, id: PlanId) -> bool {
        let reply = self.watched.lock().remove(&id);
        reply.is_some_and(|(reply, _)| reply.send(Verdict::Dismissed).is_ok())
    }

    /// The companion rules every step carries files beside a file by
    /// (ADR-028).
    /// Read what plans' items are made from with `reader` from now on
    /// (ADR-135): the App's reads their notes too, so what arrives sorts
    /// and is filtered by its tags and rating.
    pub fn set_reader(&self, reader: Option<Reader>) {
        *self.reader.lock() = reader;
    }

    /// What reads what an item is made from: the one set, else a stat.
    fn reader(&self) -> Reader {
        self.reader
            .lock()
            .clone()
            .unwrap_or_else(|| Arc::new(crate::fs::stat::stat_path))
    }

    pub fn set_companions(&self, companions: Arc<crate::companions::Companions>) {
        *self.companions.lock() = companions;
    }

    /// The transfers a batch of copies to or from a remote may be made by
    /// (ADR-078).
    pub fn set_transfers(&self, transfers: Arc<super::transfer::Transfers>) {
        *self.transfers.lock() = transfers;
    }

    /// Note the folders copies are under way in there, for the next run to
    /// sweep should this one end mid-copy (`staging::UnderWay`).
    pub fn set_under_way(&self, under_way: super::staging::UnderWay) {
        *self.under_way.lock() = Some(under_way);
    }

    /// Where the folders copies are under way in are noted, if anywhere.
    pub fn under_way(&self) -> Option<super::staging::UnderWay> {
        self.under_way.lock().clone()
    }

    /// Wake the UI after each event.
    pub fn set_waker(&self, waker: Option<crate::location::Waker>) {
        *self.waker.lock() = waker;
    }

    fn emit(&self, ev: ExecEvent) {
        if let ExecEvent::Finished {
            plan,
            applied,
            skipped,
            error,
            cancelled,
            said,
            ..
        } = &ev
            && let Some((reply, left_out)) = self.watched.lock().remove(plan)
        {
            let _ = reply.send(Verdict::Applied {
                applied: *applied,
                skipped: *skipped,
                error: error.clone(),
                cancelled: *cancelled,
                said: said.clone(),
                left_out,
            });
        }
        let _ = self.tx.send(ev);
        self.wake();
    }

    /// Called with no lock held: a waker may call the executor back (pause
    /// a plan), which wakes again.
    fn wake(&self) {
        let waker = self.waker.lock().clone();
        if let Some(w) = waker {
            w();
        }
    }

    /// A step's event, sent at once, the window woken for it at most
    /// every `STEP_WAKE`: a plan of many small steps (a hundred thousand
    /// files put in the trash) woke it, and it drew, for each one. The
    /// events not woken for are read at the next wake, the plan's end's
    /// at the latest.
    fn emit_step(&self, ev: ExecEvent) {
        let _ = self.tx.send(ev);
        let now = Instant::now();
        let mut last = self.step_woken.lock();
        if last.is_none_or(|t| now.duration_since(t) >= STEP_WAKE) {
            *last = Some(now);
            drop(last);
            self.wake();
        }
    }

    /// Stop a plan after its current file, or before it starts if it is
    /// still queued; a paused one stops where it waits. Steps already
    /// applied stay applied and are journaled, so the partial result can be
    /// undone.
    pub fn cancel(&self, plan: PlanId) -> bool {
        if let Some(active) = self.running.lock().iter().find(|a| a.plan == plan) {
            active.cancel.cancel();
            return true;
        }
        let queued = {
            let mut lane = self.lane.lock();
            let queued = lane
                .queue
                .iter()
                .find(|job| matches!(&job.work, Work::Execute { plan: p, .. } if p.id == plan))
                .map(|job| job.cancel.cancel())
                .is_some();
            if queued {
                lane.version += 1;
            }
            queued
        };
        if queued {
            self.dispatch_elsewhere();
        }
        queued
    }

    /// Cancel the plan, undo or redo that waits its turn as `asked`
    /// ([`Waiting::asked`]): it ends at once, having done nothing, without
    /// waiting for what it waited for. A plan says it was cancelled; an
    /// undo or a redo leaves its entry where it was. Whether it was
    /// waiting (one that started meanwhile is cancelled as a running one
    /// is: [`Executor::cancel`]).
    pub fn cancel_waiting(&self, asked: u64) -> bool {
        self.cancel_waiting_all(&[asked]) == 1
    }

    /// [`Executor::cancel_waiting`] for each of `asked` (Cancel all), at
    /// once: one look at what waits, one start of what may start. How many
    /// were waiting.
    pub fn cancel_waiting_all(&self, asked: &[u64]) -> usize {
        let asked: std::collections::HashSet<u64> = asked.iter().copied().collect();
        let cancelled = {
            let mut lane = self.lane.lock();
            let cancelled = lane
                .queue
                .iter()
                .filter(|job| asked.contains(&job.seq) && !job.cancel.is_cancelled())
                .map(|job| job.cancel.cancel())
                .count();
            if cancelled > 0 {
                lane.version += 1;
            }
            cancelled
        };
        if cancelled > 0 {
            self.wake();
            self.dispatch_elsewhere();
        }
        cancelled
    }

    /// Hold a running plan where it would next answer Cancel: between its
    /// steps, or inside one between files and chunks of a file, keeping
    /// what it has open, what it touches and its heavy slot (ADR-079): the
    /// plans that wait for it wait on. Whether the plan runs; `Paused` is
    /// told when it was running freely.
    pub fn pause(&self, plan: PlanId) -> bool {
        self.hold(plan, true)
    }

    /// Let a paused plan go on from where it waits. Whether the plan runs;
    /// `Resumed` is told when it was paused.
    pub fn resume(&self, plan: PlanId) -> bool {
        self.hold(plan, false)
    }

    fn hold(&self, plan: PlanId, paused: bool) -> bool {
        let (held, released) = {
            let running = self.running.lock();
            let Some(active) = running.iter().find(|a| a.plan == plan) else {
                return false;
            };
            if paused {
                let held = active.pause.pause();
                if held {
                    active.meter.hold(true);
                }
                (held, None)
            } else {
                let released = active.pause.resume();
                if released.is_some() {
                    active.meter.hold(false);
                }
                (false, released)
            }
        };
        if held {
            self.emit(ExecEvent::Paused { plan });
        }
        // Resumed is told before the plan goes on: its next step, told by
        // the plans' thread once the hold is dropped, comes after.
        if let Some(hold) = released {
            self.emit(ExecEvent::Resumed { plan });
            drop(hold);
        }
        true
    }

    /// Whether a running plan is paused.
    pub fn is_paused(&self, plan: PlanId) -> bool {
        self.running
            .lock()
            .iter()
            .any(|a| a.plan == plan && a.pause.is_paused())
    }

    /// Plans, undos and redos asked and not started: waiting for what they
    /// meet, or for a heavy one, to end (ADR-079). One cancelled is not:
    /// it ends at once.
    pub fn queued(&self) -> usize {
        let lane = self.lane.lock();
        lane.queue
            .iter()
            .filter(|job| !job.cancel.is_cancelled())
            .count()
    }

    /// Cancel every plan, undo and redo, whether it runs, waits paused or
    /// waits its turn, as [`Executor::wind_down`] does, without waiting and
    /// taking more after: Stop and quit while a viewer's window stays, the
    /// program going on until it closes (ADR-151, 4). Each takes back its
    /// own partial work as it stops. A plan stopped that waits for its
    /// server to go on by itself (ADR-080, 9) waits no more: Stop says it
    /// does not go on, and only Retry, asked, takes it on from there.
    pub fn cancel_all(&self) {
        {
            let mut stopped = self.stopped.lock();
            self.stops.fetch_add(1, Ordering::SeqCst);
            for one in stopped.iter_mut() {
                one.waits = Waits::default();
            }
        }
        {
            let mut lane = self.lane.lock();
            lane.version += 1;
            for token in lane
                .queue
                .iter()
                .map(|job| &job.cancel)
                .chain(lane.started.iter().map(|b| &b.cancel))
            {
                token.cancel();
            }
        }
        // Cancelled, what waited starts at once and ends.
        self.dispatch();
    }

    /// Cancel every plan, undo and redo, whether it runs, waits paused or
    /// waits its turn, and take no more; then wait up to `timeout` for all
    /// to end. A cancelled step takes back its own partial work as
    /// it stops (a copy removes its staging folder), so a process that
    /// ends after this leaves no half-made copy behind. Whether all
    /// drained in time. It blocks: call it off the window's thread.
    pub fn wind_down(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        {
            let mut lane = self.lane.lock();
            lane.closed = true;
            lane.version += 1;
            for token in lane
                .queue
                .iter()
                .map(|job| &job.cancel)
                .chain(lane.started.iter().map(|b| &b.cancel))
            {
                token.cancel();
            }
        }
        // Cancelled, what waited starts at once and ends.
        self.dispatch();
        let mut lane = self.lane.lock();
        while !lane.started.is_empty() || !lane.queue.is_empty() {
            if self.idle.wait_until(&mut lane, deadline).timed_out() {
                return lane.started.is_empty() && lane.queue.is_empty();
            }
        }
        true
    }

    /// How far a running plan is, in steps and bytes, for a progress bar
    /// finer than its steps. `None` once the plan finished.
    pub fn transfer(&self, plan: PlanId) -> Option<Transfer> {
        self.running
            .lock()
            .iter()
            .find(|a| a.plan == plan)
            .map(|a| {
                let read = a.meter.reading(a.pause.is_paused());
                Transfer {
                    done: read.done,
                    total: read.total,
                    ended: read.steps.ended,
                    finished: read.finished,
                    step_done: read.done.saturating_sub(read.steps.done),
                    step_total: read.total.saturating_sub(read.steps.total),
                    sending: read.sending,
                    sending_bytes: read.send_left,
                    on_server: read.on_server,
                    planned: read.planned,
                    speed: read.measured.speed,
                    left: read.measured.left,
                    then_sends: read.then_sends,
                }
            })
    }

    /// The plans, undos and redos running, in the order they started: what
    /// each is, how far it went, how fast it goes and how long it has left
    /// (the `running` command).
    pub fn running(&self) -> Vec<RunningPlan> {
        let running: Vec<(PlanId, Words, bool)> = self
            .running
            .lock()
            .iter()
            .map(|a| (a.plan, a.title.clone(), a.pause.is_paused()))
            .collect();
        running
            .into_iter()
            .filter_map(|(plan, title, paused)| {
                Some(RunningPlan {
                    plan,
                    title,
                    paused,
                    transfer: self.transfer(plan)?,
                })
            })
            .collect()
    }

    /// Tell `observer` what each finished plan changed, until `owner`'s
    /// observers are removed (`App::unregister_owner` does).
    pub fn observe(&self, owner: &str, observer: ChangeObserver) {
        self.observe_plans(owner, Arc::new(move |_, changes| observer(changes)));
    }

    /// Tell `observer` what each finished plan changed and which plan it
    /// was ([`PlanObserver`]), until `owner`'s observers are removed.
    pub fn observe_plans(&self, owner: &str, observer: PlanObserver) {
        self.observers.add(owner, observer);
    }

    /// Tell `observer` each run's end ([`EndObserver`]), until `owner`'s
    /// observers are removed.
    pub fn observe_ends(&self, owner: &str, observer: EndObserver) {
        self.ends.add(owner, observer);
    }

    /// Follow each run's steps ([`StepFollower`]): the path provider's,
    /// once, as the app starts.
    pub(crate) fn follow_steps(&self, follower: StepFollower) {
        *self.step_follower.lock() = Some(follower);
    }

    /// What the step each run applies now changes, of the runs followed
    /// ([`Executor::follow_steps`]): what a folder gone from where it was
    /// waits for, a step that may say where it moved it
    /// (`fs::path_provider`). A step is among them until it told what it
    /// changed ([`Stepped::Landed`]), and left out before it is told ended.
    pub(crate) fn steps_under_way(&self) -> Vec<Change> {
        self.stepping
            .lock()
            .iter()
            .map(|(_, change)| change.clone())
            .collect()
    }

    pub fn remove_observers(&self, owner: &str) {
        self.observers.remove_owner(owner);
        self.ends.remove_owner(owner);
    }

    /// Progress and completion events.
    pub fn events(&self) -> &Receiver<ExecEvent> {
        &self.rx
    }

    /// Queue `plan`; journal the inverse when it finishes.
    pub fn execute(self: &Arc<Self>, plan: Plan, cancel: CancelToken) {
        self.submit(
            Work::Execute {
                plan: Arc::new(plan),
                whole: false,
                continues: None,
            },
            cancel,
        );
    }

    /// Like [`Executor::execute`], but all or nothing: when its turn comes,
    /// every step is checked first and a conflict anywhere applies nothing
    /// and finishes with that conflict as the error. For a plan the user
    /// asked for as one action, so it never stops halfway on a conflict
    /// that was there from the start. The checks stat the filesystem, so
    /// they run on the plan's thread, never on the caller's.
    pub fn execute_whole(self: &Arc<Self>, plan: Plan, cancel: CancelToken) {
        self.submit(
            Work::Execute {
                plan: Arc::new(plan),
                whole: true,
                continues: None,
            },
            cancel,
        );
    }

    /// Apply `plan` when its turn comes, waiting for it, and journal it.
    /// Returns what happened. Never call it from inside an operation.
    pub fn execute_blocking(&self, plan: &Plan, cancel: &CancelToken) -> ExecResult {
        self.submit_blocking(
            Work::Execute {
                plan: Arc::new(plan.clone()),
                whole: false,
                continues: None,
            },
            cancel,
        )
        .expect("an executed plan has a result")
    }

    /// Whether the plan `plan`, which a step's error stopped, can be
    /// retried ([`Executor::retry`]).
    pub fn can_retry(&self, plan: PlanId) -> bool {
        self.stopped.lock().iter().any(|s| s.plan == plan)
    }

    /// The title of the plan `plan`, which a step's error stopped.
    pub fn stopped_title(&self, plan: PlanId) -> Option<Words> {
        let stopped = self.stopped.lock();
        let found = stopped.iter().find(|s| s.plan == plan)?;
        Some(found.rest.title.clone())
    }

    /// The plan a step's error stopped last, which Retry takes when told
    /// no other.
    pub fn last_stopped(&self) -> Option<PlanId> {
        self.last_stopped_of(None)
    }

    /// [`Executor::last_stopped`] of what `only`'s window asked, when one is
    /// named (another program's dialog's, ADR-144, 1).
    pub fn last_stopped_of(&self, only: Option<PaneId>) -> Option<PlanId> {
        self.stopped
            .lock()
            .iter()
            .rev()
            .find(|s| asked_in(only, s.asking))
            .map(|s| s.plan)
    }

    /// Run again what the plan `plan` had left when a step's error stopped
    /// it, as a plan asked now, checked whole: what it applies joins that
    /// plan's entry in the history (module documentation). False when
    /// there is no such plan (retried already, or let go).
    pub fn retry(self: &Arc<Self>, plan: PlanId, cancel: CancelToken) -> bool {
        let Some((work, handing)) = self.retrying(plan) else {
            return false;
        };
        self.tell_retried(plan, &work);
        self.submit(work, cancel);
        drop(handing);
        true
    }

    /// Retry when its turn comes, waiting for it. `None` when there is no
    /// such plan.
    pub fn retry_blocking(&self, plan: PlanId, cancel: &CancelToken) -> Option<ExecResult> {
        let (work, handing) = self.retrying(plan)?;
        self.tell_retried(plan, &work);
        let (tx, rx) = bounded(1);
        self.enqueue(work, cancel.clone(), Some(tx));
        drop(handing);
        self.dispatch();
        rx.recv().ok().flatten()
    }

    /// Tell that the stopped plan `plan` is retried as `work`, before it
    /// is queued: one action going on, never a second (ADR-080, 9).
    fn tell_retried(&self, plan: PlanId, work: &Work) {
        if let Work::Execute { plan: rest, .. } = work {
            self.emit(ExecEvent::Retried {
                plan,
                next: rest.id,
                title: rest.title.clone(),
            });
        }
    }

    /// The work that retries `plan`, taken out of the stopped plans: asked
    /// for, its server's count of going on by itself starts again.
    fn retrying(&self, plan: PlanId) -> Option<(Work, HandOver<'_>)> {
        self.taken_to_retry(plan, false, |waits| Waits {
            server: waits.server,
            ..Waits::default()
        })
    }

    /// The work that retries `plan`, taken out of the stopped plans, what it
    /// waits for made `waits`; going on `by_itself`, or asked. Held until it
    /// is queued: meanwhile it is busy (`busy_or_waiting`).
    fn taken_to_retry(
        &self,
        plan: PlanId,
        by_itself: bool,
        waits: impl FnOnce(Waits) -> Waits,
    ) -> Option<(Work, HandOver<'_>)> {
        let mut stopped = self.stopped.lock();
        let at = stopped.iter().position(|s| s.plan == plan)?;
        // Going on by itself, only while it still waits for its server:
        // Stop (`cancel_all`) may have said since that it does not go on.
        if by_itself && !stopped[at].goes_on_by_itself() {
            return None;
        }
        let Stopped {
            seq,
            origin,
            rest,
            partial,
            done,
            waits: was,
            asking,
            ..
        } = stopped.remove(at)?;
        // Counted before the lock is let go of: whoever looks finds it
        // stopped, handed over, or queued.
        let handing = HandOver::new(&self.handing);
        drop(stopped);
        let work = Work::Execute {
            plan: Arc::new(rest),
            whole: true,
            continues: Some(Box::new(Continues {
                seq,
                origin,
                partial,
                done,
                waits: waits(was),
                by_itself,
                asking,
            })),
        };
        Some((work, handing))
    }

    /// Whether the plan `plan`, which a step's error stopped, waits for its
    /// server to answer again, to go on by itself (ADR-080, 9).
    pub fn waits_for_server(&self, plan: PlanId) -> bool {
        self.stopped
            .lock()
            .iter()
            .find(|s| s.plan == plan)
            .is_some_and(Stopped::goes_on_by_itself)
    }

    /// While a plan its server stopped waits (`Stopped::waits`), ask that
    /// server whether it answers, in its lane, one question at a time: at
    /// once, then every [`LOOK_EVERY`] (`answered`). Ends once nothing
    /// waits for it, no more is taken, or the executor is gone.
    fn look_for(&self, point: &Path) {
        if !self.looking.lock().insert(point.to_path_buf()) {
            return;
        }
        let me = self.me.clone();
        let looked = point.to_path_buf();
        let started = std::thread::Builder::new()
            .name("skwir-plans-look".into())
            .spawn(move || {
                let point = looked;
                let mut first = true;
                loop {
                    let Some(this) = me.upgrade() else { return };
                    if !first {
                        let every = *this.look_every.lock();
                        drop(this);
                        std::thread::sleep(every);
                    }
                    first = false;
                    let Some(this) = me.upgrade() else { return };
                    let closed = this.lane.lock().closed;
                    {
                        // Under the lock a stopped plan is kept by: one kept
                        // after finds the looking ended, and starts it again.
                        let stopped = this.stopped.lock();
                        if closed || !stopped.iter().any(|s| s.waits_for(&point)) {
                            this.looking.lock().remove(&point);
                            return;
                        }
                    }
                    let (tx, rx) = bounded(1);
                    let asked = point.clone();
                    this.scheduler.spawn_in(
                        crate::fs::reach::Reads::path(&point)
                            .known()
                            .unwrap_or_default(),
                        Priority::Background,
                        "op.answers",
                        CancelToken::new(),
                        move || {
                            let began = Instant::now();
                            let answers = crate::fs::reach::answers(&asked);
                            let _ = tx.send((answers, began.elapsed()));
                        },
                    );
                    drop(this);
                    // Held by its server, the question waits: the only one.
                    let Ok((answers, took)) = rx.recv() else {
                        if let Some(this) = me.upgrade() {
                            this.looking.lock().remove(&point);
                        }
                        return;
                    };
                    let Some(this) = me.upgrade() else { return };
                    this.answered(&point, answers, took >= PROMPT);
                }
            });
        if started.is_err() {
            self.looking.lock().remove(point);
        }
    }

    /// What the server at `point` answered: nothing, or only `slow`ly, the
    /// plans that wait for it saw it gone; answering, those go on by
    /// themselves, and those that never saw it gone, answered at once,
    /// were stopped by something else: they wait for Retry alone.
    fn answered(&self, point: &Path, answers: bool, slow: bool) {
        let (mut down, mut going) = (Vec::new(), Vec::new());
        {
            let mut stopped = self.stopped.lock();
            for s in stopped.iter_mut().filter(|s| s.waits_for(point)) {
                if (!answers || slow) && !s.waits.down {
                    s.waits.down = true;
                    down.push(s.plan);
                }
                if answers {
                    if s.waits.down {
                        going.push((s.plan, s.rest.id, s.rest.title.clone()));
                    } else {
                        s.waits.server = None;
                    }
                }
            }
        }
        for plan in down {
            self.emit(ExecEvent::WaitsForServer { plan });
        }
        for (plan, next, title) in going {
            // Read before it is taken out: Stop since then leaves it
            // waiting no more (`taken_to_retry`), and Stop after cancels
            // it as it is queued, wherever it is by then.
            let stops = self.stops.load(Ordering::SeqCst);
            let Some((work, handing)) = self.taken_to_retry(plan, true, |waits| Waits {
                down: false,
                tries: waits.tries + 1,
                ..waits
            }) else {
                continue;
            };
            tracing::info!(title = %title.english(), "its server answers again: it goes on");
            self.emit(ExecEvent::GoesOn { plan, next, title });
            let cancel = CancelToken::new();
            self.submit(work, cancel.clone());
            if self.stops.load(Ordering::SeqCst) != stops {
                cancel.cancel();
                self.dispatch();
            }
            drop(handing);
        }
    }

    /// Undo the last plan asked (ADR-079): once it ends where it runs,
    /// beside what it shares nothing with. The id its run goes by
    /// (`ExecEvent::Started`, which an undo that finds nothing at its turn
    /// never sends); `None` if there is nothing to undo and nothing that
    /// could add to the journal is queued or running.
    pub fn undo(self: &Arc<Self>, cancel: CancelToken) -> Option<PlanId> {
        (self.is_busy() || self.can_undo())
            .then(|| self.submit(Work::Replay(Direction::Undo, None), cancel))
    }

    /// Undo when its turn comes (module documentation), waiting for it.
    /// Returns `None` if nothing to undo.
    pub fn undo_blocking(&self, cancel: &CancelToken) -> Option<ExecResult> {
        self.submit_blocking(Work::Replay(Direction::Undo, None), cancel)
    }

    /// Undo the plan `plan`, as its events named it (a toast's Undo, of
    /// the action it reports), rather than the last asked: when no plan
    /// asked after it, its entry still in the history or under way,
    /// touched what it did, since those share nothing and their inverses
    /// give the same result in either order (ADR-079, 8); otherwise it
    /// does nothing and says why, as an undo's error. A plan that has not
    /// ended is waited for, as Undo does. The id its run goes by.
    pub fn undo_of(self: &Arc<Self>, plan: PlanId, cancel: CancelToken) -> PlanId {
        self.submit(Work::Replay(Direction::Undo, Some(Of::Plan(plan))), cancel)
    }

    /// [`Executor::undo_of`] when its turn comes, waiting for it. `None`
    /// when cancelled before it began.
    pub fn undo_of_blocking(&self, plan: PlanId, cancel: &CancelToken) -> Option<ExecResult> {
        self.submit_blocking(Work::Replay(Direction::Undo, Some(Of::Plan(plan))), cancel)
    }

    /// Undo the entry at `entry` in the history (the History panel's, its
    /// place in the order asked, ADR-079, 13), as [`Executor::undo_of`]
    /// takes a plan's: alone when nothing asked after it touched what it
    /// did, else refused, saying what did; an action that has not ended
    /// waited for. The id its run goes by.
    pub fn undo_entry(self: &Arc<Self>, entry: u64, cancel: CancelToken) -> PlanId {
        self.submit(
            Work::Replay(Direction::Undo, Some(Of::Entry(entry))),
            cancel,
        )
    }

    /// [`Executor::undo_entry`] when its turn comes, waiting for it.
    pub fn undo_entry_blocking(&self, entry: u64, cancel: &CancelToken) -> Option<ExecResult> {
        self.submit_blocking(
            Work::Replay(Direction::Undo, Some(Of::Entry(entry))),
            cancel,
        )
    }

    /// Redo the undone entry at `entry` (ADR-079, 13): alone when nothing
    /// undone after it touched what it did, else refused, saying what did.
    /// The id its run goes by.
    pub fn redo_entry(self: &Arc<Self>, entry: u64, cancel: CancelToken) -> PlanId {
        self.submit(
            Work::Replay(Direction::Redo, Some(Of::Entry(entry))),
            cancel,
        )
    }

    /// [`Executor::redo_entry`] when its turn comes, waiting for it.
    pub fn redo_entry_blocking(&self, entry: u64, cancel: &CancelToken) -> Option<ExecResult> {
        self.submit_blocking(
            Work::Replay(Direction::Redo, Some(Of::Entry(entry))),
            cancel,
        )
    }

    /// The entries an undo of `entry` with what came after takes, newest
    /// first, `entry` last: it and the entries after it that touched what
    /// it did, followed through (`JournalEntry::blocked_by`), but for those
    /// being taken back already (the next waits for them); just `entry`
    /// when it is not in the history to undo, or one of those cannot be
    /// undone (deleted for good): its undo then says why.
    pub fn with_after(&self, entry: u64) -> Vec<u64> {
        let journal = self.journal.lock();
        let by_seq: HashMap<u64, &JournalEntry> = journal.undo.iter().map(|e| (e.seq, e)).collect();
        let mut taken: BTreeSet<u64> = BTreeSet::new();
        let mut next = vec![entry];
        while let Some(seq) = next.pop() {
            let Some(found) = by_seq.get(&seq) else {
                continue;
            };
            // Not through one that cannot be undone: its own undo says why.
            if found.plan.is_none() {
                return vec![entry];
            }
            if taken.insert(seq) {
                next.extend(found.blocked_by.iter().copied());
            }
        }
        if taken.is_empty() {
            return vec![entry];
        }
        // On the undo stack an entry's place is its `seq`: newest first.
        taken
            .into_iter()
            .rev()
            .filter(|seq| *seq == entry || !by_seq[seq].going)
            .collect()
    }

    /// Undo `entry` with the entries after it that touched what it did,
    /// followed through, newest first ([`Executor::with_after`]), each
    /// when the one before it ended (`entry_of`), as one action: the first
    /// that does not go (an error, a refusal, Cancel) stops those still
    /// waiting, which do nothing, and the undo of `entry` says why, once.
    /// The ids the runs asked go by, one for each.
    pub fn undo_with_after(self: &Arc<Self>, entry: u64, cancel: &CancelToken) -> Vec<PlanId> {
        let entries = self.with_after(entry);
        let chain = Arc::new(Chain {
            stopped: Mutex::new(None),
        });
        let runs = entries
            .iter()
            .map(|&seq| {
                let last = seq == entry;
                self.enqueue_in(
                    Work::Replay(Direction::Undo, Some(Of::Entry(seq))),
                    cancel.child(),
                    None,
                    (entries.len() > 1).then(|| (Arc::clone(&chain), last)),
                )
            })
            .collect();
        self.wake();
        self.dispatch_elsewhere();
        runs
    }

    /// The history as the History panel lists it (ADR-079, 13): every
    /// entry of either stack, and the plans asked that have not ended,
    /// newest first, each with what its Undo (an undone one's Redo) can
    /// do now. Read from what each entry keeps (`JournalEntry::blocked_by`)
    /// and each plan under way (its entries met, `Job::meets`), all worked
    /// out as each was asked or joined: no footprint is compared here, and
    /// a reader keeps it while [`Executor::history_version`] stays.
    pub fn history(&self) -> History {
        let (lane_version, ahead, going) = {
            let lane = self.lane.lock();
            // A plan whose end is journaled is read as its entry.
            let started = lane.started.iter().filter(|b| !b.ended).filter_map(|b| {
                Some(Ahead {
                    seq: b.seq,
                    plan: b.plan,
                    joins: b.joins,
                    title: b.title.clone()?,
                    meets: b.meets.clone(),
                    running: true,
                })
            });
            let queued = lane.queue.iter().filter_map(|job| match &job.work {
                Work::Execute {
                    plan, continues, ..
                } if !job.cancel.is_cancelled() => Some(Ahead {
                    seq: job.seq,
                    plan: Some(plan.id),
                    joins: continues.as_ref().map(|c| c.seq),
                    title: plan.title.clone(),
                    meets: job.meets.clone(),
                    running: false,
                }),
                _ => None,
            });
            let ahead: Vec<Ahead> = started.chain(queued).collect();
            // The entries undos and redos take, `true` for the redo stack:
            // those started run, the others wait.
            let mut going: HashMap<(bool, u64), bool> = lane
                .targeted
                .iter()
                .map(|&(d, stacked)| ((d == Direction::Redo, stacked), false))
                .collect();
            for (d, stacked) in lane.started.iter().filter_map(|b| b.target) {
                going.insert((d == Direction::Redo, stacked), true);
            }
            (lane.version, ahead, going)
        };
        let (journal_version, rows) = {
            let journal = self.journal.lock();
            let rows: Vec<Read> = journal
                .undo
                .iter()
                .map(|e| Read::of(e, false))
                .chain(journal.redo.iter().map(|e| Read::of(e, true)))
                .collect();
            (journal.version, rows)
        };
        let out = rows_of(&rows, &ahead, &going);
        History {
            version: lane_version + journal_version,
            rows: out,
        }
    }

    /// Moves whenever [`Executor::history`] may answer otherwise: an entry
    /// put, taken back or let go of, or a plan asked, started or ended.
    pub fn history_version(&self) -> u64 {
        let lane = self.lane.lock().version;
        lane + self.journal.lock().version
    }

    /// What `touched` (an entry's run, whole) meets of what each entry of
    /// `direction`'s stack keeps but the one at `skip`, compared out of the
    /// journal's lock: the entry then joins under it without comparing
    /// there what was compared here (`Met`).
    fn meets_on(&self, direction: Direction, touched: &Arc<Kept>, skip: Option<u64>) -> Met {
        let entries: Vec<(u64, Arc<Kept>)> = {
            let journal = self.journal.lock();
            journal
                .stack_of(direction)
                .iter()
                .filter(|e| Some(e.stacked) != skip)
                .map(|e| (e.seq, Arc::clone(&e.touched)))
                .collect()
        };
        let entries = entries
            .into_iter()
            .map(|(seq, kept)| {
                let meets = kept.conflicts(touched);
                (seq, (kept, meets))
            })
            .collect();
        Met {
            with: Some(Arc::clone(touched)),
            entries,
        }
    }

    /// Undo what `pane`'s window asked last (another program's dialog's,
    /// ADR-144, 1): its latest entry in the history, or its plan still
    /// waiting or running, once it ends, as [`Executor::undo_entry`] takes
    /// an entry. `None` when that window asked nothing Undo takes back.
    pub fn undo_in(self: &Arc<Self>, pane: PaneId, cancel: CancelToken) -> Option<PlanId> {
        let (seq, ..) = self.latest_asked_in(Some(pane))?;
        Some(self.undo_entry(seq, cancel))
    }

    /// Redo what `pane`'s window undid last (another program's dialog's,
    /// ADR-144, 1), as [`Executor::redo_entry`] takes an entry. `None` when
    /// it undid nothing Redo applies again.
    pub fn redo_in(self: &Arc<Self>, pane: PaneId, cancel: CancelToken) -> Option<PlanId> {
        let seq = self
            .journal
            .lock()
            .redo
            .iter()
            .rev()
            .find(|e| !e.going && asked_in(Some(pane), e.asking))
            .map(|e| e.seq)?;
        Some(self.redo_entry(seq, cancel))
    }

    /// What Undo takes back of what `only`'s window (any, with none) asked
    /// last: the latest by its place in the history of a plan waiting or
    /// running and an entry of the undo stack; its place, its title, and
    /// whether it has not ended (Undo waits for it then). A retry's place
    /// is the entry it joins as `run_execute` places it: the one it
    /// continues, unless an entry was put after that one since; its own
    /// otherwise.
    fn latest_asked_in(&self, only: Option<PaneId>) -> Option<(u64, Words, bool)> {
        let lane = self.lane.lock();
        let journal = self.journal.lock();
        let place = |seq: u64, joins: Option<u64>| match joins {
            Some(first)
                if !journal
                    .undo
                    .iter()
                    .any(|e| e.stacked > first && e.stacked < seq) =>
            {
                first
            }
            _ => seq,
        };
        let queued = lane.queue.iter().filter_map(|job| match &job.work {
            Work::Execute {
                plan, continues, ..
            } if asked_in(only, job.asking) && !plan.by_itself => Some((
                place(job.seq, continues.as_ref().map(|c| c.seq)),
                plan.title.clone(),
            )),
            _ => None,
        });
        let running = lane
            .started
            .iter()
            .filter(|b| !b.ended && !b.by_itself && asked_in(only, b.asking))
            .filter_map(|b| Some((place(b.seq, b.joins), b.title.clone()?)));
        let pending = queued.chain(running).max_by_key(|(at, _)| *at);
        let entry = journal
            .undo
            .iter()
            .rev()
            .find(|e| !e.going && !e.by_itself && asked_in(only, e.asking))
            .map(|e| (e.stacked, e.title.clone()));
        match (pending, entry) {
            // A retry joining the entry it continues is that entry's.
            (Some((at, title)), entry) if entry.as_ref().is_none_or(|(on, _)| at >= *on) => {
                Some((at, title, true))
            }
            (_, entry) => entry.map(|(on, title)| (on, title, false)),
        }
    }

    /// Redo the most recently undone plan when its turn comes (module
    /// documentation): the id its run goes by, as [`Executor::undo`]'s.
    pub fn redo(self: &Arc<Self>, cancel: CancelToken) -> Option<PlanId> {
        (self.is_busy() || self.can_redo())
            .then(|| self.submit(Work::Replay(Direction::Redo, None), cancel))
    }

    /// Redo when its turn comes, waiting for it.
    pub fn redo_blocking(&self, cancel: &CancelToken) -> Option<ExecResult> {
        self.submit_blocking(Work::Replay(Direction::Redo, None), cancel)
    }

    /// Whether an entry is there to undo: one being undone is not.
    pub fn can_undo(&self) -> bool {
        let journal = self.journal.lock();
        journal.undo.iter().any(|e| !e.going && !e.by_itself)
    }

    /// Whether an entry is there to redo: one being redone is not.
    pub fn can_redo(&self) -> bool {
        self.can_redo_of(None)
    }

    /// [`Executor::can_redo`] of what `only`'s window undid, when one is
    /// named (another program's dialog's, ADR-144, 1).
    pub fn can_redo_of(&self, only: Option<PaneId>) -> bool {
        self.journal
            .lock()
            .redo
            .iter()
            .any(|e| !e.going && asked_in(only, e.asking))
    }

    /// The title of what Undo would take back, without copying the stack.
    pub fn last_undo_title(&self) -> Option<Words> {
        let journal = self.journal.lock();
        journal
            .undo
            .iter()
            .rev()
            .find(|e| !e.going && !e.by_itself)
            .map(|e| e.title.clone())
    }

    /// The title of what Redo would apply again.
    pub fn last_redo_title(&self) -> Option<Words> {
        self.last_redo_title_of(None)
    }

    /// [`Executor::last_redo_title`] of what `only`'s window undid, when
    /// one is named (another program's dialog's, ADR-144, 1).
    pub fn last_redo_title_of(&self, only: Option<PaneId>) -> Option<Words> {
        let journal = self.journal.lock();
        journal
            .redo
            .iter()
            .rev()
            .find(|e| !e.going && asked_in(only, e.asking))
            .map(|e| e.title.clone())
    }

    /// What Undo takes now (ADR-079, 9): the latest plan asked that may be
    /// in the history, by its title, and whether it has not ended (Undo
    /// waits for it then); `None` with nothing to undo.
    pub fn undo_target(&self) -> Option<(Words, bool)> {
        self.undo_target_of(None)
    }

    /// [`Executor::undo_target`] of what `only`'s window asked, when one is
    /// named (another program's dialog's, ADR-144, 1: `undo_in`).
    pub fn undo_target_of(&self, only: Option<PaneId>) -> Option<(Words, bool)> {
        self.latest_asked_in(only)
            .map(|(_, title, pending)| (title, pending))
    }

    /// Titles of the undo stack, most recent last, but for one being
    /// undone: in English, as a test or a script reads them.
    pub fn undo_titles(&self) -> Vec<String> {
        self.journal
            .lock()
            .undo
            .iter()
            .filter(|e| !e.going)
            .map(|e| e.title.english())
            .collect()
    }

    /// The actions waiting their turn, in the order asked, each with what
    /// it waits for (ADR-079, 12), as `admit` would find it now: worked
    /// out again only once what waits or runs changed, so a window drawing
    /// it each frame compares nothing while the lane stays.
    pub fn waiting(&self) -> Vec<Waiting> {
        let lane = self.lane.lock();
        {
            let kept = self.waiting_kept.lock();
            if let Some(kept) = kept.as_ref()
                && kept.version == lane.version
                && !kept.tokens.iter().any(CancelToken::is_cancelled)
            {
                return kept.waiting.clone();
            }
        }
        let out = self.waiting_now(&lane);
        let tokens = lane
            .queue
            .iter()
            .filter(|job| !job.cancel.is_cancelled())
            .map(|job| job.cancel.clone())
            .collect();
        *self.waiting_kept.lock() = Some(WaitingKept {
            version: lane.version,
            waiting: out.clone(),
            tokens,
        });
        out
    }

    /// How many actions wait their turn that count as one
    /// ([`counts_as_action`]), and those started whose `Started` is not
    /// told yet: what the strip counts, without what each waits for (no
    /// footprint compared, no title made). One handed from waiting to
    /// running is never counted twice, nor left out but for the moment
    /// its `Started` is on its way.
    pub fn waiting_count(&self) -> usize {
        self.lane.lock().waiting_count()
    }

    /// The plans waiting their turn, those admitted and not yet told
    /// started too, each with whether it counts as an action
    /// ([`counts_as_action`]): what the window follows of what joined, to
    /// show and announce each once (ADR-114, amended 2026-11-03), without
    /// working out what each waits for ([`Executor::waiting`]).
    pub fn waiting_plans(&self) -> Vec<(PlanId, bool)> {
        let lane = self.lane.lock();
        let queued = lane
            .queue
            .iter()
            .filter(|job| !job.cancel.is_cancelled())
            .filter_map(|job| match &job.work {
                Work::Execute { plan, .. } => Some((plan.id, job.counts())),
                Work::Replay(..) => None,
            });
        let starting = lane
            .started
            .iter()
            .filter(|b| !b.told && !b.cancel.is_cancelled())
            .filter_map(|b| Some((b.plan?, b.counts)));
        queued.chain(starting).collect()
    }

    /// [`Executor::waiting`] worked out now, under the lane's lock.
    fn waiting_now(&self, lane: &Lane) -> Vec<Waiting> {
        let mut out = Vec::new();
        for (i, job) in lane.queue.iter().enumerate() {
            // Cancelled, it ends at once: it waits for nothing.
            if job.cancel.is_cancelled() {
                continue;
            }
            let waits_for = match job.footprint.as_deref() {
                None => match &job.work {
                    // An undo or a redo waits for the plan asked before it
                    // that may put its entry there.
                    Work::Replay(..) => lane
                        .queue
                        .iter()
                        .take(i)
                        .map(|j| (j.seq, self.named(j)))
                        .chain(lane.started.iter().map(|b| (b.seq, b.named.clone())))
                        .max_by_key(|(seq, _)| *seq)
                        .map_or(WaitsFor::Starting, |(_, named)| WaitsFor::Action(named)),
                    Work::Execute { .. } => WaitsFor::Starting,
                },
                Some(footprint) if footprint.is_every() => WaitsFor::Everything,
                Some(footprint) => {
                    // The earliest asked it meets, running or waiting.
                    let met = lane
                        .started
                        .iter()
                        .map(|b| (b.seq, Some(&*b.footprint), b.named.clone()))
                        .chain(
                            lane.queue
                                .iter()
                                .take(i)
                                .map(|j| (j.seq, j.footprint.as_deref(), self.named(j))),
                        )
                        .filter(|(_, other, _)| other.is_none_or(|o| o.conflicts(footprint)))
                        .min_by_key(|(seq, _, _)| *seq);
                    let heavy = footprint.is_heavy().then(|| {
                        lane.started
                            .iter()
                            .map(|b| &*b.footprint)
                            .chain(
                                lane.queue
                                    .iter()
                                    .take(i)
                                    .filter_map(|j| j.footprint.as_deref()),
                            )
                            .find(|o| o.is_heavy() && o.shares_channel(footprint))
                    });
                    match (met, heavy.flatten()) {
                        (Some((_, _, named)), _) => WaitsFor::Action(named),
                        (None, Some(other)) if other.shares_a_server(footprint) => WaitsFor::Server,
                        (None, Some(_)) => WaitsFor::Disk,
                        (None, None) if lane.started.len() >= AT_ONCE => WaitsFor::Room,
                        (None, None) => WaitsFor::Starting,
                    }
                }
            };
            out.push(Waiting {
                asked: job.seq,
                named: self.named(job),
                plan: match &job.work {
                    Work::Execute { plan, .. } => Some(plan.id),
                    Work::Replay(..) => None,
                },
                waits_for,
                steps: match &job.work {
                    Work::Execute { plan, .. } => Some(plan.steps.len()),
                    Work::Replay(..) => None,
                },
                heavy: job.footprint.as_deref().is_some_and(Footprint::is_heavy),
                counts: job.counts(),
            });
        }
        out
    }

    /// What `job` is called: its plan's title, or "undo …" and "redo …"
    /// with its entry's, once known.
    fn named(&self, job: &Job) -> Words {
        let direction = match &job.work {
            Work::Execute { plan, .. } => return plan.title.clone(),
            Work::Replay(direction, _) => *direction,
        };
        let entry = job.target.and_then(|stacked| {
            let mut journal = self.journal.lock();
            let stack = journal.stack(direction);
            let entry = stack.iter().find(|e| e.stacked == stacked)?;
            Some(replay_title(direction, &entry.title))
        });
        entry.unwrap_or_else(|| replay_unnamed(direction))
    }

    /// The actions under way that touch something at or below `tree`, by
    /// what they are called: what letting go of a mount there would cut
    /// (Eject). Those running, and those waiting their turn (for the
    /// server, the disk, a slot), their footprints worked out; a plan not
    /// measured yet by the paths its steps name. One cancelled is not: what
    /// it still waits for there, it gave up on.
    pub fn under_way_in(&self, tree: &Path) -> Vec<Words> {
        let lane = self.lane.lock();
        let running = lane
            .started
            .iter()
            .filter(|begun| !begun.cancel.is_cancelled() && begun.footprint.touches(tree))
            .map(|begun| begun.named.clone());
        let waiting = lane
            .queue
            .iter()
            .filter(|job| !job.cancel.is_cancelled() && job.touches(tree))
            .map(|job| self.named(job));
        running.chain(waiting).collect()
    }

    /// Whether an action that began runs still at or below `tree`,
    /// cancelled or not: one cancelled holds its files there until it stops
    /// (the file it was at, a partial one it takes away), which
    /// [`Executor::under_way_in`] no longer names. What waits its turn holds
    /// nothing there. What a forced unmount waits for (ADR-149, 10).
    pub fn runs_in(&self, tree: &Path) -> bool {
        self.lane
            .lock()
            .started
            .iter()
            .any(|begun| begun.footprint.touches(tree))
    }

    /// Whether an action that began runs still, cancelled or not, that
    /// touches everything or a tree `meets` takes: what it reads or
    /// changes, each named whole (`Footprint::canonical`). A run reports
    /// what it changed ([`ChangeObserver`]) before it is left out here,
    /// then is told ended ([`EndObserver`]): what saw it here and then
    /// looks at what it said finds it said. (A folder gone waits for a
    /// step, not a run: [`Executor::steps_under_way`].)
    pub fn runs_where(&self, meets: impl Fn(&Path) -> bool) -> bool {
        self.lane
            .lock()
            .started
            .iter()
            .any(|begun| begun.footprint.is_every() || begun.footprint.trees().any(&meets))
    }

    /// Whether `plan` runs still. A run told finished
    /// ([`ExecEvent::Finished`]) is among them until what follows plans was
    /// told what it changed ([`ChangeObserver`]): who saw it finished and
    /// then not here finds them told. The end wakes the window.
    pub fn runs_plan(&self, plan: PlanId) -> bool {
        let lane = self.lane.lock();
        lane.started.iter().any(|begun| begun.plan == Some(plan))
    }

    /// Refused while actions of Skwir's are under way at or below `tree`
    /// ([`Executor::under_way_in`]), named: letting go of the volume there
    /// (Eject, Disconnect) would cut them.
    pub fn refuse_under_way(&self, tree: &Path) -> anyhow::Result<()> {
        let named: Vec<Words> = self
            .under_way_in(tree)
            .into_iter()
            .map(|title| {
                crate::words!(
                    exec_under_way_title = "{ $title }",
                    title = crate::words::Named(title),
                    note = "An action's title (copy 3 items to Docs), quoted."
                )
            })
            .collect();
        match named.len() {
            0 => Ok(()),
            count => anyhow::bail!(crate::words!(
                exec_under_way = "{ $count ->
                    [1] { $actions } is under way there
                   *[other] { $actions } are under way there
                }",
                count = count,
                actions = crate::words::List::and(named),
                note = "Why a drive or a server is not let go of (unmounted, disconnected): actions: the titles of what Skwir does there."
            )),
        }
    }

    /// Cancel the actions under way that touch something at or below
    /// `tree` ([`Executor::under_way_in`]): those running stop after their
    /// current file, those waiting end at once, what they applied staying
    /// applied and journaled. How many were cancelled.
    pub fn cancel_under(&self, tree: &Path) -> usize {
        // Those running stop as Cancel stops them (`Executor::cancel`):
        // by the plan's own token.
        let running: Vec<PlanId> = {
            let lane = self.lane.lock();
            lane.started
                .iter()
                .filter(|begun| !begun.cancel.is_cancelled() && begun.footprint.touches(tree))
                .filter_map(|begun| begun.plan)
                .collect()
        };
        let mut cancelled = running
            .into_iter()
            .filter(|plan| self.cancel(*plan))
            .count();
        let waiting = {
            let mut lane = self.lane.lock();
            let waiting = lane
                .queue
                .iter()
                .filter(|job| !job.cancel.is_cancelled() && job.touches(tree))
                .map(|job| job.cancel.cancel())
                .count();
            if waiting > 0 {
                lane.version += 1;
            }
            waiting
        };
        cancelled += waiting;
        if waiting > 0 {
            self.dispatch_elsewhere();
        }
        if cancelled > 0 {
            self.wake();
        }
        cancelled
    }

    /// Whether a plan, an undo or a redo runs or waits its turn, a stopped
    /// one being handed over to be retried included.
    pub fn is_busy(&self) -> bool {
        let lane = self.lane.lock();
        !lane.started.is_empty()
            || !lane.queue.is_empty()
            || self.handing.load(Ordering::SeqCst) > 0
    }

    /// Whether a plan, an undo or a redo runs or waits its turn, or a plan
    /// a step's error stopped waits for its server to answer, to go on by
    /// itself (ADR-080, 9): what a program without a window waits for
    /// before it ends (ADR-115). Asked at once, under the lock the stopped
    /// plans are kept by: one going on by itself, taken out of them and
    /// queued, is found in one or the other, never in neither, as separate
    /// questions ([`Executor::is_busy`], [`Executor::waits_for_server`])
    /// may find it.
    pub fn busy_or_waiting(&self) -> bool {
        let stopped = self.stopped.lock();
        if stopped.iter().any(Stopped::goes_on_by_itself) {
            return true;
        }
        // Taken out under that lock and counted, it stays counted until
        // it is queued.
        let handing = self.handing.load(Ordering::SeqCst) > 0;
        let lane = self.lane.lock();
        handing || !lane.started.is_empty() || !lane.queue.is_empty()
    }

    /// Queue `work` and start what may start: the id its run goes by.
    fn submit(&self, work: Work, cancel: CancelToken) -> PlanId {
        let run = self.enqueue(work, cancel, None);
        // Behind what it waits for, whoever shows the plans says it waits.
        self.wake();
        self.dispatch_elsewhere();
        run
    }

    /// Work out what the queued jobs touch and start what may start, on a
    /// thread of its own: working out what a job touches may read (the
    /// mount table, whether what is deleted is a folder), never on the
    /// caller's thread, the window's.
    fn dispatch_elsewhere(&self) {
        let Some(this) = self.me.upgrade() else {
            return;
        };
        let dispatch = {
            let this = Arc::clone(&this);
            move || this.dispatch()
        };
        let thread = std::thread::Builder::new()
            .name("skwir-plans".into())
            .spawn(dispatch);
        if let Err(error) = thread {
            tracing::warn!("no thread to start plans ({error}); a worker does");
            self.scheduler.spawn(
                Priority::Normal,
                "op.dispatch",
                CancelToken::new(),
                move || {
                    this.dispatch();
                },
            );
        }
    }

    /// Queue the work and wait for its result, working out what it
    /// touches on the caller's thread (never the window's).
    fn submit_blocking(&self, work: Work, cancel: &CancelToken) -> Option<ExecResult> {
        let (tx, rx) = bounded(1);
        self.enqueue(work, cancel.clone(), Some(tx));
        self.dispatch();
        rx.recv().ok().flatten()
    }

    fn enqueue(
        &self,
        work: Work,
        cancel: CancelToken,
        reply: Option<Sender<Option<ExecResult>>>,
    ) -> PlanId {
        self.enqueue_in(work, cancel, reply, None)
    }

    /// [`Executor::enqueue`], one undo of a `chain`.
    fn enqueue_in(
        &self,
        work: Work,
        cancel: CancelToken,
        reply: Option<Sender<Option<ExecResult>>>,
        chain: Option<(Arc<Chain>, bool)>,
    ) -> PlanId {
        // What it brings is noted before it may start (ADR-135): a run
        // started by another thread's dispatch as soon as it is queued
        // finds what it was asked as, and its end lets it go.
        if let Work::Execute { plan, .. } = &work {
            self.arriving.asked(plan.id, &cancel);
        }
        let mut lane = self.lane.lock();
        if lane.closed {
            cancel.cancel();
        }
        lane.next += 1;
        let seq = lane.next;
        if let Work::Execute {
            plan, continues, ..
        } = &work
            && !continues.as_ref().is_some_and(|c| c.by_itself)
            && !plan.by_itself
        {
            // A plan asked after an undo drops that undo's redo, even one
            // that ends after it (ADR-079, 10); one going on by itself was
            // asked before, and drops nothing (ADR-080, 9), nor does one
            // nobody asked.
            let mut journal = self.journal.lock();
            journal.redo_floor = seq;
            journal.clear_redo();
        }
        lane.version += 1;
        let steps = match &work {
            Work::Execute { plan, .. } => Some(plan.steps.len()),
            Work::Replay(..) => None,
        };
        let brings = match &work {
            Work::Execute { plan, .. } => Some((Arc::clone(plan), cancel.clone())),
            Work::Replay(..) => None,
        };
        let run = match &work {
            Work::Execute { plan, .. } => plan.id,
            Work::Replay(..) => PlanId::fresh(),
        };
        // Going on by itself, it is asked where the plan was; asked now,
        // where it is asked from.
        let asking = match &work {
            Work::Execute {
                continues: Some(continues),
                ..
            } if continues.by_itself => continues.asking,
            _ => crate::app::asking_pane(),
        };
        lane.queue.push_back(Job {
            seq,
            work,
            cancel,
            reply,
            footprint: None,
            kept: None,
            exact: None,
            meets: None,
            steps,
            target: None,
            refused: None,
            chain,
            run,
            asking,
        });
        drop(lane);
        if let Some((plan, _)) = brings {
            self.read_arrivals(plan);
        }
        run
    }

    /// What `plan`, just asked (and noted, `enqueue_in`), brings into
    /// folders (ADR-135): read on a worker, in the lane of what its first
    /// step reads, each item's source read once, then told to whoever
    /// shows those folders; where its run began meanwhile, what it read is
    /// told to the run's items.
    fn read_arrivals(&self, plan: Arc<Plan>) {
        let Some(this) = self.me.upgrade() else {
            return;
        };
        let Some((asked, _)) = self.arriving.known(plan.id) else {
            return;
        };
        let read = self.reader();
        let Some((_, reads)) = self.arriving.claim(plan.id, Vec::new()) else {
            return;
        };
        let reading = Arc::clone(&plan);
        spawn_reading(&self.scheduler, &reading, reads.clone(), move |lane| {
            // The folders it meets, each named once here, on a worker.
            let met = crate::fs::reach::Met::default();
            let arrivals = super::arriving::arrivals_of(&plan, false, asked, &HashMap::new(), &met);
            if arrivals.is_empty() {
                return;
            }
            let Some((sources, _)) = this
                .arriving
                .claim(plan.id, super::arriving::unread(&arrivals))
            else {
                return;
            };
            let (here, elsewhere) = by_lane(sources, lane, &met);
            let Some(got) = read_sources(&here, &read, &reads) else {
                return;
            };
            let at = super::arriving::asked_at(asked);
            let arrivals = super::arriving::with_read(arrivals, &got, at);
            // Its run began meanwhile: what was read is its items'.
            if this.arriving.fill(plan.id, arrivals, false) || this.arriving.read(plan.id, &got) {
                this.wake();
            }
            // What other remotes hold, read in their lanes once its items
            // are kept, each told to them as it comes.
            let (id, told) = (plan.id, Arc::clone(&this));
            read_elsewhere(&this.scheduler, elsewhere, &read, &reads, move |got| {
                if told.arriving.read(id, got) {
                    told.wake();
                }
            });
        });
    }

    /// What `plan` brings as it runs, its steps unfolded and its names
    /// settled (ADR-135): each item by its own steps, what was read as it
    /// was asked kept, shared; what was not, its name alone until read on
    /// a worker, never here: the plan's thread goes on to its steps.
    fn arrivals_run(&self, plan: &Plan, met: &Arc<crate::fs::reach::Met>) {
        let Some((asked, known)) = self.arriving.known(plan.id) else {
            return;
        };
        let arrivals = super::arriving::arrivals_of(plan, true, asked, &known, met);
        let unread = super::arriving::unread(&arrivals);
        let at = super::arriving::asked_at(asked);
        let arrivals = super::arriving::with_read(arrivals, &HashMap::new(), at);
        if self.arriving.fill(plan.id, arrivals, true) {
            self.wake();
        }
        let Some((sources, reads)) = self.arriving.claim(plan.id, unread) else {
            return;
        };
        if sources.is_empty() {
            return;
        }
        let Some(this) = self.me.upgrade() else {
            return;
        };
        let (read, id, met) = (self.reader(), plan.id, Arc::clone(met));
        spawn_reading(&self.scheduler, plan, reads.clone(), move |lane| {
            // Other remotes' first, in their lanes: its items are kept.
            let (here, elsewhere) = by_lane(sources, lane, &met);
            let told = Arc::clone(&this);
            read_elsewhere(&this.scheduler, elsewhere, &read, &reads, move |got| {
                if told.arriving.read(id, got) {
                    told.wake();
                }
            });
            if let Some(got) = read_sources(&here, &read, &reads)
                && this.arriving.read(id, &got)
            {
                this.wake();
            }
        });
    }

    /// The folders `plan`, waiting or running, brings something into
    /// (ADR-135): where its action is said to go when pointed at, its title
    /// naming them by their names alone (`op::folder_said`).
    pub fn brings_into(&self, plan: PlanId) -> Arc<[PathBuf]> {
        self.arriving.folders_of(plan)
    }

    /// What the plans waiting and running bring into `folder` (ADR-135),
    /// not landed yet, in the order asked, each with how far it has come:
    /// what the window shows there before it lands. Read from memory, each
    /// plan's meter once; nothing is read from the disk.
    pub fn arriving_in(&self, folder: &Path) -> Vec<super::arriving::Arriving> {
        let plans = self.arriving.in_folder(folder);
        if plans.is_empty() {
            return Vec::new();
        }
        // The plans running, few: each plan's items are told how far they
        // are under its meter's locks, once for all of them.
        let running: Vec<(PlanId, Arc<Meter>, bool)> = self
            .running
            .lock()
            .iter()
            .map(|active| {
                (
                    active.plan,
                    Arc::clone(&active.meter),
                    active.pause.is_paused(),
                )
            })
            .collect();
        let mut out = Vec::with_capacity(plans.iter().map(|those| those.len()).sum());
        for those in plans {
            let Some(plan) = those.first().map(|a| a.plan) else {
                continue;
            };
            let mut tell = |read: Option<&super::arriving::StepsRead<'_>>, paused: bool| {
                out.extend(those.iter().filter_map(|arrival| {
                    let state = super::arriving::state_of(arrival, read)?;
                    Some(super::arriving::Arriving {
                        arrival: Arc::clone(arrival),
                        state,
                        paused,
                    })
                }));
            };
            match running.iter().find(|(p, ..)| *p == plan) {
                Some((_, meter, paused)) => meter.steps_read(|read| tell(Some(read), *paused)),
                None => tell(None, false),
            }
        }
        out
    }

    /// Work out what the queued jobs touch, in the order asked, and start
    /// each that may start (module documentation): whenever a job is asked
    /// or ends. One caller at a time works out footprints, which may read
    /// (a move's volumes, whether what is deleted is a folder), never
    /// under the lock; the others start what may start meanwhile.
    fn dispatch(&self) {
        loop {
            let mut measured = false;
            let mut plans = Vec::new();
            while let Some((seq, steps, plan)) = self.next_to_measure() {
                // A step that panics saying what it touches cannot say: its
                // plan runs alone, and the next is measured.
                let companions = Arc::clone(&self.companions.lock());
                let footprint = super::guarded(|| {
                    let volumes = super::footprint::Volumes::now().with_companions(companions);
                    Ok(
                        Footprint::of_steps(steps.iter().map(|s| s.footprint(&volumes)))
                            .canonical(&volumes)
                            .with_channels(&volumes),
                    )
                })
                .unwrap_or_else(|_| Footprint::every());
                // What it is compared with the history by, whole, and what
                // its entry keeps, worked out once.
                let footprint = Arc::new(footprint);
                let exact = Arc::new(Kept::exact(&footprint));
                let kept = Kept::bound(&exact);
                let mut lane = self.lane.lock();
                lane.measuring = false;
                lane.version += 1;
                if let Some(job) = lane.queue.iter_mut().find(|j| j.seq == seq) {
                    job.kept = Some(kept);
                    job.exact = Some(Arc::clone(&exact));
                    job.steps.get_or_insert(steps.len());
                    job.footprint = Some(footprint);
                }
                measured = true;
                if plan {
                    plans.push((seq, exact));
                }
            }
            // What may start starts first: the history's comparisons below
            // hold no start back.
            for job in self.admit() {
                self.start(job);
            }
            for (seq, exact) in &plans {
                self.note_meets(*seq, exact);
            }
            if measured {
                // What waits, and the history, read again.
                self.wake();
            }
            // An undo by entry waiting for those plans' entries met is
            // looked at again.
            if plans.is_empty() {
                break;
            }
        }
    }

    /// Note which entries before the plan asked as `seq` its footprint,
    /// whole (`exact`), meets of what they keep (`Job::meets`), compared out
    /// of every lock with the undo stack as it stands; one that joined or
    /// changed since is compared under the locks, as one joining after it
    /// is (`Lane::note_joined`), so that each entry is compared with each
    /// plan under way once.
    fn note_meets(&self, seq: u64, exact: &Arc<Kept>) {
        let entries: Vec<(u64, Arc<Kept>)> = {
            let journal = self.journal.lock();
            journal
                .undo
                .iter()
                .filter(|e| e.seq < seq)
                .map(|e| (e.seq, Arc::clone(&e.touched)))
                .collect()
        };
        let compared: HashMap<u64, (Arc<Kept>, bool)> = entries
            .into_iter()
            .map(|(entry, touched)| {
                let meets = touched.conflicts(exact);
                (entry, (touched, meets))
            })
            .collect();
        let mut lane = self.lane.lock();
        let meets: HashSet<u64> = {
            let journal = self.journal.lock();
            journal
                .undo
                .iter()
                .filter(|e| e.seq < seq)
                .filter(|e| match compared.get(&e.seq) {
                    Some((touched, meets)) if Arc::ptr_eq(touched, &e.touched) => *meets,
                    _ => e.touched.conflicts(exact),
                })
                .map(|e| e.seq)
                .collect()
        };
        let lane = &mut *lane;
        let slot = match lane.queue.iter_mut().find(|j| j.seq == seq) {
            Some(job) => Some((job.exact.as_ref(), &mut job.meets)),
            None => lane
                .started
                .iter_mut()
                .find(|b| b.seq == seq)
                .map(|b| (b.exact.as_ref(), &mut b.meets)),
        };
        if let Some((Some(held), slot)) = slot
            && Arc::ptr_eq(held, exact)
        {
            *slot = Some(meets);
            lane.version += 1;
        }
    }

    /// What the plans under way asked after `entry`, their entries met
    /// known, meet of what it keeps (`touched`), each by its footprint
    /// whole, compared out of every lock before the entry joins the undo
    /// stack (`Lane::note_joined`).
    fn plans_meeting(&self, entry: u64, touched: &Arc<Kept>) -> PlansMet {
        let plans: Vec<(u64, Arc<Kept>)> = {
            let lane = self.lane.lock();
            let queued = lane
                .queue
                .iter()
                .filter(|j| j.meets.is_some())
                .map(|j| (j.seq, j.exact.as_ref()));
            let started = lane
                .started
                .iter()
                .filter(|b| b.meets.is_some())
                .map(|b| (b.seq, b.exact.as_ref()));
            queued
                .chain(started)
                .filter(|(seq, _)| *seq > entry)
                .filter_map(|(seq, kept)| Some((seq, Arc::clone(kept?))))
                .collect()
        };
        PlansMet {
            with: Some(Arc::clone(touched)),
            plans: plans
                .into_iter()
                .map(|(seq, kept)| {
                    let meets = kept.conflicts(touched);
                    (seq, (kept, meets))
                })
                .collect(),
        }
    }

    /// The first queued job whose footprint is not known, and the steps it
    /// is worked out from, unless another caller works one out. An undo or
    /// a redo first finds its entry: the latest on its stack asked before
    /// it, unless a plan asked before it, which may put a later one there,
    /// has not ended (it waits for it); no entry and none to come, it
    /// touches nothing. An undo of a plan named takes that plan's entry
    /// ([`Executor::undo_of`]).
    fn next_to_measure(&self) -> Option<(u64, Vec<Box<dyn Operation>>, bool)> {
        let mut lane = self.lane.lock();
        if lane.measuring {
            return None;
        }
        let lane = &mut *lane;
        for i in 0..lane.queue.len() {
            if lane.queue[i].footprint.is_some() {
                continue;
            }
            let seq = lane.queue[i].seq;
            let direction = match &lane.queue[i].work {
                Work::Execute { plan, .. } => {
                    lane.measuring = true;
                    return Some((seq, plan.steps.clone(), true));
                }
                Work::Replay(direction, Some(of)) => {
                    let (direction, of) = (*direction, *of);
                    let named = self.entry_of(lane, i, direction, of);
                    if let Some(steps) = lane.name(i, direction, named) {
                        return Some((seq, steps, false));
                    }
                    continue;
                }
                Work::Replay(direction, _) => *direction,
            };
            let coming = lane
                .queue
                .iter()
                .take(i)
                .map(|j| (j.seq, j.work.adds()))
                .chain(lane.started.iter().map(|b| (b.seq, b.adds)))
                .filter(|&(asked, adds)| asked < seq && adds == direction)
                .map(|(asked, _)| asked)
                .max();
            let journal = self.journal.lock();
            let stack = match direction {
                Direction::Undo => &journal.undo,
                Direction::Redo => &journal.redo,
            };
            let entry = stack
                .iter()
                .rev()
                .filter(|e| direction == Direction::Redo || !e.by_itself)
                .find(|e| e.stacked < seq && !lane.targeted.contains(&(direction, e.stacked)));
            match (entry, coming) {
                // A plan asked before it may put a later entry there.
                (entry, Some(coming)) if entry.is_none_or(|e| e.stacked < coming) => {}
                // One of its kind before it takes back an entry that blocks
                // this one: whether it still does is known once that ends
                // (a cancelled undo leaves it there, the latest again).
                (Some(entry), _) if blocked_by_going(lane, i, direction, stack, entry) => {}
                // What Skwir did by itself since, passed over, may have
                // touched what it did: then it is taken back as one named
                // is, or says why not.
                (Some(entry), _)
                    if stack
                        .iter()
                        .any(|e| e.by_itself && entry.blocked_by.contains(&e.seq)) =>
                {
                    let of = Of::Entry(entry.seq);
                    drop(journal);
                    let named = self.entry_of(lane, i, direction, of);
                    if let Some(steps) = lane.name(i, direction, named) {
                        return Some((seq, steps, false));
                    }
                }
                (Some(entry), _) => {
                    let steps = entry
                        .plan
                        .as_ref()
                        .map(|p| p.steps.clone())
                        .unwrap_or_default();
                    let stacked = entry.stacked;
                    drop(journal);
                    lane.targeted.push((direction, stacked));
                    lane.queue[i].target = Some(stacked);
                    lane.queue[i].steps = Some(steps.len());
                    lane.measuring = true;
                    lane.version += 1;
                    return Some((seq, steps, false));
                }
                (None, _) => {
                    drop(journal);
                    lane.queue[i].footprint = Some(Arc::new(Footprint::default()));
                    lane.queue[i].steps = Some(0);
                    lane.version += 1;
                }
            }
        }
        None
    }

    /// The entry the undo or the redo queued at `i` takes, as `of` names
    /// it, and its steps (ADR-079, 9 and 13). It waits while what may
    /// change the answer has not ended: for an undo, the plan that makes
    /// its entry (as Undo waits, ADR-079, 9) and a redo asked before it,
    /// which may put back an entry asked after this one; for a redo, an
    /// undo asked before it, which may put one undone after it; for
    /// either, one of its kind asked before it and not yet measured, or
    /// one taking an entry after it on its stack that touched what it did
    /// (Undo with what came after, newest first: whether that one still
    /// blocks this is decided once it ended, [`blocked_by_going`]); for an
    /// undo, a plan asked after it whose entries met are not worked out
    /// yet. Then it takes its entry unless an entry after it on its stack
    /// touched what it did (`JournalEntry::blocked_by`), or, for an undo,
    /// a plan asked after it, running or waiting, did (its entries met,
    /// `Job::meets`, never compared here): those taken back first, in the
    /// order asked, put back each state; this one alone may not. Then, or
    /// with no such entry, what it says. The last undo of Undo with what
    /// came after that stopped says why, once.
    fn entry_of(&self, lane: &Lane, i: usize, direction: Direction, of: Of) -> Named {
        let journal = self.journal.lock();
        let (stack, other) = match direction {
            Direction::Undo => (&journal.undo, &journal.redo),
            Direction::Redo => (&journal.redo, &journal.undo),
        };
        let entry = stack.iter().find(|e| of.names(e));
        if let Some((chain, true)) = &lane.queue[i].chain
            && let Some(why) = chain.stopped.lock().clone()
        {
            let title = entry.map(|e| e.title.clone());
            let reason = match &title {
                Some(title) => crate::words!(
                    exec_not_undone = "{ $title } was not undone: { $why }",
                    title = crate::words::Named(title.clone()),
                    why = why,
                    note = "Why an action of a chain of undos was left: an undo before it stopped. title: the action's title; why: what stopped."
                ),
                None => crate::words!(
                    exec_that_not_undone = "that action was not undone: { $why }",
                    why = why,
                    note = "Why an action of a chain of undos was left (its title is not known any more): an undo before it stopped. why: what stopped. Begins in lower case."
                ),
            };
            return Named::Refused(title, reason);
        }
        let at = entry.map(|e| e.stacked);
        let before = || lane.queue.iter().take(i);
        let waits = match direction {
            Direction::Undo => {
                // The plan that makes its entry, a retry joining it too.
                let unended = |plan: Option<PlanId>, seq: u64, joins: Option<u64>| match of {
                    Of::Plan(of) => {
                        plan == Some(of) || joins.is_some_and(|joins| Some(joins) == at)
                    }
                    Of::Entry(entry) => (plan.is_some() && seq == entry) || joins == Some(entry),
                };
                let queued = before().any(|job| match &job.work {
                    Work::Execute {
                        plan, continues, ..
                    } => unended(Some(plan.id), job.seq, continues.as_ref().map(|c| c.seq)),
                    Work::Replay(..) => false,
                });
                // A redo asked before it may put back an entry asked after
                // this one, which then must not have touched what it did:
                // decided once the redo ended.
                let redoing = before()
                    .any(|job| matches!(job.work, Work::Replay(Direction::Redo, _)))
                    || lane
                        .started
                        .iter()
                        .any(|b| b.plan.is_none() && b.adds == Direction::Undo);
                queued
                    || redoing
                    || lane
                        .started
                        .iter()
                        .any(|b| !b.ended && unended(b.plan, b.seq, b.joins))
            }
            // An undo asked before it may put on the redo stack an entry
            // undone after this one.
            Direction::Redo => {
                before().any(|job| matches!(job.work, Work::Replay(Direction::Undo, _)))
                    || lane
                        .started
                        .iter()
                        .any(|b| b.plan.is_none() && b.adds == Direction::Redo)
            }
        };
        let alike = |work: &Work| matches!(work, Work::Replay(d, _) if *d == direction);
        let unmeasured = before().any(|job| alike(&job.work) && job.footprint.is_none());
        let going = entry.is_some_and(|e| blocked_by_going(lane, i, direction, stack, e));
        if waits || unmeasured || going {
            return Named::Waits;
        }
        let Some(entry) = entry else {
            return match other.iter().find(|e| of.names(e)) {
                Some(found) => {
                    let title = found.title.clone();
                    let reason = match direction {
                        Direction::Undo => crate::words!(
                            exec_undone_already = "{ $title } is undone already",
                            title = crate::words::Named(title),
                            note = "Why an undo asked of an action does nothing: it was undone before. title: the action's title."
                        ),
                        Direction::Redo => crate::words!(
                            exec_not_undone_nothing = "{ $title } is not undone: nothing to redo",
                            title = crate::words::Named(title),
                            note = "Why a redo asked of an action does nothing: it is not undone. title: the action's title."
                        ),
                    };
                    Named::Refused(Some(found.title.clone()), reason)
                }
                None => Named::Refused(
                    None,
                    match direction {
                        Direction::Undo => crate::words!(
                            exec_gone_from_history_undo =
                                "that action is no longer in the history: nothing to undo",
                            note = "Why an undo asked of an action does nothing: the history keeps it no more. Begins in lower case."
                        ),
                        Direction::Redo => crate::words!(
                            exec_gone_from_history_redo =
                                "that action is no longer in the history: nothing to redo",
                            note = "Why a redo asked of an action does nothing: the history keeps it no more. Begins in lower case."
                        ),
                    },
                ),
            };
        };
        let refused = |reason: Words| Named::Refused(Some(entry.title.clone()), reason);
        if lane.targeted.contains(&(direction, entry.stacked)) {
            return refused(match direction {
                Direction::Undo => crate::words!(
                    exec_being_undone = "{ $title } is being undone already",
                    title = crate::words::Named(entry.title.clone()),
                    note = "Why an undo asked of an action waits for nothing: an undo of it already runs or waits. title: the action's title."
                ),
                Direction::Redo => crate::words!(
                    exec_being_redone = "{ $title } is being redone already",
                    title = crate::words::Named(entry.title.clone()),
                    note = "Why a redo asked of an action waits for nothing: a redo of it already runs or waits. title: the action's title."
                ),
            });
        }
        // One that cannot be undone says it first: undoing the others
        // would not do.
        if let Some(later) = stack
            .iter()
            .filter(|e| entry.blocked_by.contains(&e.seq))
            .max_by_key(|e| (e.plan.is_none(), e.stacked))
        {
            return refused(held_back(
                direction,
                &entry.title,
                &later.title,
                later.plan.is_none(),
            ));
        }
        if direction == Direction::Undo {
            // What runs or waits asked after it, as its entries met say
            // (`Job::meets`, as the history reads them): one whose are not
            // known yet is waited for, never compared here.
            let mut unknown = false;
            let mut met = |meets: Option<&HashSet<u64>>| {
                if let Some(meets) = meets {
                    meets.contains(&entry.seq)
                } else {
                    unknown = true;
                    false
                }
            };
            let under_way = lane
                .started
                .iter()
                .filter(|b| !b.ended && b.seq > entry.seq && b.title.is_some())
                .find(|b| met(b.meets.as_ref()))
                .map(|b| (&b.named, true))
                .or_else(|| {
                    before().find_map(|job| match &job.work {
                        Work::Execute { plan, .. }
                            if job.seq > entry.seq && met(job.meets.as_ref()) =>
                        {
                            Some((&plan.title, false))
                        }
                        _ => None,
                    })
                });
            if let Some((other, running)) = under_way {
                return refused(if running {
                    crate::words!(
                        exec_undo_held_running = "{ $title } cannot be undone alone: { $other }, asked after it and running now, is changing what it did; undo that first",
                        title = crate::words::Named(entry.title.clone()),
                        other = crate::words::Named(other.clone()),
                        note = "Why an action cannot be undone by itself: another action, asked after it and running now, changed the same files. title, other: the two actions' titles."
                    )
                } else {
                    crate::words!(
                        exec_undo_held_waiting = "{ $title } cannot be undone alone: { $other }, asked after it and waiting to run, will change what it did; undo that first",
                        title = crate::words::Named(entry.title.clone()),
                        other = crate::words::Named(other.clone()),
                        note = "Why an action cannot be undone by itself: another action, asked after it and waiting to run, will change the same files. title, other: the two actions' titles."
                    )
                });
            }
            if unknown {
                return Named::Waits;
            }
        }
        let steps = entry
            .plan
            .as_ref()
            .map(|p| p.steps.clone())
            .unwrap_or_default();
        Named::Entry(entry.stacked, steps)
    }

    /// Take out of the queue each job that may start now (module
    /// documentation), in the order asked; a cancelled one at once, which
    /// does nothing.
    fn admit(&self) -> Vec<Job> {
        let mut lane = self.lane.lock();
        let lane = &mut *lane;
        let mut begun = Vec::new();
        let mut i = 0;
        while i < lane.queue.len() {
            let job = &lane.queue[i];
            let may = if job.cancel.is_cancelled() {
                true
            } else if let Some(footprint) = job.footprint.as_deref()
                && lane.started.len() < AT_ONCE
            {
                let before = || lane.queue.iter().take(i).map(|j| j.footprint.as_deref());
                let conflicts = before().any(|f| f.is_none_or(|f| f.conflicts(footprint)))
                    || lane
                        .started
                        .iter()
                        .any(|b| b.footprint.conflicts(footprint));
                // One heavy one at a time on each disk or server, in the
                // order asked there.
                let shares =
                    |other: &Footprint| other.is_heavy() && other.shares_channel(footprint);
                let heavy = footprint.is_heavy()
                    && (lane.started.iter().any(|b| shares(&b.footprint))
                        || before().any(|f| f.is_none_or(shares)));
                !conflicts && !heavy
            } else {
                false
            };
            if !may {
                i += 1;
                continue;
            }
            let mut job = lane.queue.remove(i).expect("in the queue");
            let (direction, plan, joins) = match &job.work {
                Work::Replay(direction, _) => (Some(*direction), None, None),
                Work::Execute {
                    plan, continues, ..
                } => (None, Some(plan), continues.as_ref().map(|c| c.seq)),
            };
            let named = self.named(&job);
            lane.version += 1;
            lane.started.push(Begun {
                seq: job.seq,
                plan: plan.map(|p| p.id),
                joins,
                title: plan.map(|p| p.title.clone()),
                by_itself: plan.is_some_and(|p| p.by_itself),
                named,
                footprint: job.footprint.clone().unwrap_or_default(),
                exact: job.exact.clone(),
                meets: job.meets.take(),
                ended: false,
                counts: job.counts(),
                told: false,
                adds: job.work.adds(),
                target: direction.zip(job.target),
                cancel: job.cancel.clone(),
                asking: job.asking,
            });
            begun.push(job);
        }
        begun
    }

    /// Run `job` on a thread of its own, a worker's where none is had.
    fn start(&self, job: Job) {
        let Some(this) = self.me.upgrade() else {
            return;
        };
        let job = Arc::new(Mutex::new(Some(job)));
        let run = {
            let (this, job) = (Arc::clone(&this), Arc::clone(&job));
            move || {
                if let Some(job) = job.lock().take() {
                    this.run_job(job);
                }
            }
        };
        let thread = std::thread::Builder::new()
            .name("skwir-plan".into())
            .spawn(run);
        if let Err(error) = thread {
            tracing::warn!("no thread for a plan ({error}); a worker applies it");
            self.scheduler
                .spawn(Priority::Normal, "op.plan", CancelToken::new(), move || {
                    if let Some(job) = job.lock().take() {
                        this.run_job(job);
                    }
                });
        }
    }

    fn run_job(&self, job: Job) {
        let ended = Ended(self, job.seq);
        let _asking = crate::app::asking_in(job.asking);
        // What it touches, which its entry keeps, bounded as when measured.
        let touched = job.footprint.clone().unwrap_or_default();
        let (kept, exact) = (job.kept.clone(), job.exact.clone());
        // An undo of a chain before its last: how it went stops the rest.
        let chain = match &job.chain {
            Some((chain, false)) => Some((Arc::clone(chain), self.named(&job))),
            _ => None,
        };
        // A cancelled plan is not checked whole: it stops at once.
        let result = match job.work {
            Work::Execute {
                plan,
                whole,
                continues,
            } => {
                let plan = Arc::try_unwrap(plan).unwrap_or_else(|plan| (*plan).clone());
                let run = Run {
                    seq: job.seq,
                    first: None,
                    origin: plan.id,
                    touched,
                    kept,
                    exact,
                };
                Some(self.execute_now(plan, whole, continues, &job.cancel, run))
            }
            Work::Replay(direction, _) => self.replay(
                direction,
                job.target,
                job.refused,
                (job.seq, job.run),
                (&touched, kept, exact),
                &job.cancel,
            ),
        };
        if let Some((chain, named)) = chain {
            let why = match &result {
                None => Some(crate::words!(
                    exec_chain_did_not_run = "{ $title } did not run",
                    title = crate::words::Named(named),
                    note = "Why Undo with what came after it stopped: one of its undos did not run. title: what that undo is called (undo, then the action)."
                )),
                Some(r) if r.cancelled => Some(crate::words!(
                    exec_chain_cancelled = "{ $title } was cancelled",
                    title = crate::words::Named(named),
                    note = "Why Undo with what came after it stopped: one of its undos was cancelled. title: what that undo is called (undo, then the action)."
                )),
                Some(r) => r.error.as_ref().map(|error| {
                    crate::words!(
                        exec_chain_stopped = "{ $title } stopped: { $error }",
                        title = crate::words::Named(named),
                        error = error.clone(),
                        note = "Why Undo with what came after it stopped: one of its undos stopped. title: what that undo is called (undo, then the action); error: why it stopped."
                    )
                }),
            };
            if let Some(why) = why {
                self.stop_chain(&chain, why);
            }
        }
        // Ended before it is answered: one who waited for its result and
        // then asks what is under way (Disconnect, Eject) finds it gone.
        drop(ended);
        if let Some(reply) = job.reply {
            let _ = reply.send(result);
        }
    }

    /// Stop Undo with what came after once one of its undos did not go
    /// (`why`): those still waiting are cancelled, doing nothing, and its
    /// last says why, once (ADR-079, 13).
    fn stop_chain(&self, chain: &Arc<Chain>, why: Words) {
        {
            let mut stopped = chain.stopped.lock();
            if stopped.is_some() {
                return;
            }
            *stopped = Some(why);
        }
        let mut lane = self.lane.lock();
        for job in &lane.queue {
            if let Some((of, false)) = &job.chain
                && Arc::ptr_eq(of, chain)
            {
                job.cancel.cancel();
            }
        }
        lane.version += 1;
    }

    /// Apply `plan`, asked as `seq`, which `touched` what it says:
    /// unfolded, its names taken settled, and `whole`, checked first; a
    /// retry, joining what it `continues`.
    fn execute_now(
        &self,
        plan: Plan,
        whole: bool,
        continues: Option<Box<Continues>>,
        cancel: &CancelToken,
        run: Run,
    ) -> ExecResult {
        let whole = whole && !cancel.is_cancelled();
        let (first, origin, partial, done, waits) = continues.map_or(
            (None, plan.id, None, Went::default(), Waits::default()),
            |c| (Some(c.seq), c.origin, c.partial, c.done, c.waits),
        );
        let run = Run {
            first,
            origin,
            ..run
        };
        let companions = Arc::clone(&self.companions.lock());
        // Shown from here, as asked, Pause and Cancel reaching it: its
        // checks may read whole trees (a paste onto what is there whole).
        let shown = self.show(
            run.seq,
            &plan,
            cancel,
            RunKind::Apply,
            run.touched.is_heavy(),
        );
        let checking =
            || StepContext::new(cancel.clone(), Arc::clone(&shown.pause), Arc::default());
        // A plan reviewed before it applies is held to what was seen of its
        // files when it was made: a step whose files changed since is left
        // out, before anything of it is unfolded, settled or checked, and
        // said so as the run ends (`op::seen`). A retry, or what goes on
        // by itself (ADR-080, 9 amended), continues the action the user
        // applied: the step it stopped at ran, and what the plan's steps
        // applied before touched was reviewed with them; the steps that
        // never ran are held all the same.
        let (plan, left_out) = if first.is_none() {
            super::seen::hold(plan, cancel)
        } else {
            // The step it stopped at goes unheld where it began removing,
            // or is no removal (it may have done part of its work); a
            // removal that began nothing (a file's: one at once) is held.
            let (touched, began) = (Arc::clone(&done.touched), done.began.is_some());
            super::seen::hold_but(plan, cancel, &|at, step: &dyn Operation| {
                (at == 0 && (began || !super::transfer::is_removal(step)))
                    || touched.holds_seen(step)
            })
        };
        // Whoever waits for it hears what was left out of it, by the user
        // in its review or as it began.
        if !plan.left_out.is_empty()
            && let Some((_, noted)) = self.watched.lock().get_mut(&plan.id)
        {
            noted.clone_from(&plan.left_out);
        }
        // Each step as it will be done, before anything is settled or
        // checked.
        let plan = if cancel.is_cancelled() {
            plan
        } else {
            plan.unfold(&checking().with_companions(Arc::clone(&companions)))
        };
        // Names taken are settled first: what the dry run checks is what
        // will be done. A step that panics as it is asked what it makes
        // refuses its plan, as a conflict does: before anything applies.
        let settled = super::guarded(|| {
            Ok(
                if whole && super::clash::takes_names(&plan.steps, &checking()) {
                    self.settle(&plan, &companions, cancel, &shown)
                } else {
                    Settling::Steps(None)
                },
            )
        })
        .unwrap_or_else(|e| Settling::Refused(Words::of_error(e)));
        // A retry that applies nothing (its server not answering yet, the
        // question of a name taken cancelled) stays to be retried, under
        // the id it is told by now, with what it would go on from.
        let kept = |plan: &Plan, partial| {
            if let Some(first) = first {
                let (done, waits) = (done.clone(), waits.clone());
                self.stash(plan.id, first, origin, plan.clone(), (partial, done), waits);
            }
        };
        match settled {
            Settling::Refused(reason) => {
                kept(&plan, partial);
                self.refuse(&plan, RunKind::Apply, reason, Some(shown))
            }
            Settling::Cancelled => {
                kept(&plan, partial);
                self.cancelled(&plan, shown)
            }
            Settling::Steps(settled) => {
                let plan = match settled {
                    Some(settled) => Plan {
                        steps: settled.steps,
                        items: settled.items.map(Box::new),
                        ..plan
                    },
                    None => plan,
                };
                // A conflict anywhere, or too little room where it writes
                // and the user not going on, applies nothing.
                let refused = whole
                    .then(|| {
                        super::guarded(|| {
                            Ok(first_conflict(&plan, &companions, cancel, &shown)
                                .or_else(|| self.short_of_room(&plan, cancel, &shown)))
                        })
                        .unwrap_or_else(|e| Some(Words::of_error(e)))
                    })
                    .flatten();
                // Cancelled in its checks, it applies nothing, and says so.
                if whole && cancel.is_cancelled() {
                    kept(&plan, partial);
                    return self.cancelled(&plan, shown);
                }
                if let Some(reason) = refused {
                    kept(&plan, partial);
                    return self.refuse(&plan, RunKind::Apply, reason, Some(shown));
                }
                let ran = Ran {
                    origin: run.origin,
                    partial,
                    left_out: &left_out,
                    done,
                };
                self.run_execute(&plan, cancel, &run, ran, &waits, shown)
            }
        }
    }

    /// A plan that will not be applied at all, or taken back: say so with
    /// the usual events, told started unless it was `shown` already.
    fn refuse(
        &self,
        plan: &Plan,
        run: RunKind,
        error: Words,
        shown: Option<Shown<'_>>,
    ) -> ExecResult {
        if shown.is_none() {
            self.emit(ExecEvent::Started {
                plan: plan.id,
                title: plan.title.clone(),
                total: plan.steps.len(),
                run,
                items: None,
                undoes: plan.undoes.clone(),
                kept_in: plan.kept_in.as_deref().cloned(),
                counts: false,
                by_itself: plan.by_itself,
                asking: crate::app::asking_pane(),
            });
        }
        drop(shown);
        self.emit(ExecEvent::Finished {
            plan: plan.id,
            applied: 0,
            skipped: 0,
            error: Some(error.clone()),
            cancelled: false,
            undoable: false,
            items: plan.items.as_deref().cloned(),
            said: Vec::new(),
            offers: Vec::new(),
            moved: 0,
            ran: Duration::ZERO,
            tally: None,
        });
        ExecResult {
            applied: 0,
            skipped: 0,
            left_out: 0,
            error: Some(error),
            cancelled: false,
            undoable: false,
            complete: false,
            entry_title: None,
        }
    }

    /// A plan the user cancelled before it applied anything (the names it
    /// found taken, unanswered): told finished, cancelled.
    fn cancelled(&self, plan: &Plan, shown: Shown<'_>) -> ExecResult {
        drop(shown);
        self.emit(ExecEvent::Finished {
            plan: plan.id,
            applied: 0,
            skipped: 0,
            error: None,
            cancelled: true,
            undoable: false,
            items: None,
            said: Vec::new(),
            offers: Vec::new(),
            moved: 0,
            ran: Duration::ZERO,
            tally: None,
        });
        ExecResult {
            applied: 0,
            skipped: 0,
            left_out: 0,
            error: None,
            cancelled: true,
            undoable: false,
            complete: false,
            entry_title: None,
        }
    }

    /// Apply `plan` and journal it, as `run` says; a retry going on from
    /// what `ran` says it left, what was left out of it said as it ends.
    fn run_execute(
        &self,
        plan: &Plan,
        cancel: &CancelToken,
        run: &Run,
        ran: Ran<'_>,
        waits: &Waits,
        shown: Shown<'_>,
    ) -> ExecResult {
        // What it brings, as it will be done, its folders named once for
        // it and its steps alike.
        self.arrivals_run(plan, &shown.met);
        let Run {
            seq,
            first,
            origin,
            ref touched,
            kept: ref measured_kept,
            exact: ref measured,
        } = *run;
        // In its place in the order asked: plans that ran beside it
        // touched nothing it did (ADR-079). A retry in the place of what it
        // continues, one action, unless a plan asked since put an entry
        // after it, which may have touched what it then did: undoing that
        // first, in the order asked, puts back each state.
        let place_in = |j: &Journal| match first {
            Some(first) if !j.undo.iter().any(|e| e.stacked > first && e.stacked < seq) => first,
            _ => seq,
        };
        // What the entry keeps then, bounded, and what it is compared with
        // the others by, whole: this run's footprint, as measured, with what
        // the entry it joins keeps.
        let joined = |earlier: Option<&Arc<Kept>>| match (earlier, measured_kept, measured) {
            (Some(earlier), ..) => {
                let mut both = earlier.footprint().clone();
                both.merge((**touched).clone());
                let exact = Arc::new(Kept::exact(&Arc::new(both)));
                (Kept::bound(&exact), exact)
            }
            (None, Some(kept), Some(exact)) => (Arc::clone(kept), Arc::clone(exact)),
            (None, ..) => {
                let exact = Arc::new(Kept::exact(touched));
                (Kept::bound(&exact), exact)
            }
        };
        self.apply_plan(plan, cancel, shown, ran, |r, inverse, stop, title| {
            let place = if r.applied > 0 {
                // What it meets in the history, and what the plans under
                // way meet of it, worked out before the journal is locked,
                // and looked at again under it.
                let (place, earlier) = {
                    let j = self.journal.lock();
                    let place = place_in(&j);
                    let earlier = j.undo.iter().find(|e| e.stacked == place);
                    (place, earlier.map(|e| Arc::clone(&e.touched)))
                };
                let (whole, exact) = joined(earlier.as_ref());
                let met = self.meets_on(Direction::Undo, &exact, Some(place));
                let plans = self.plans_meeting(place, &whole);
                let mut lane = self.lane.lock();
                lane.ended(seq);
                let mut j = self.journal.lock();
                let place = place_in(&j);
                // A retry joins the entry it continues: what the retry
                // applied is taken back first, it came after.
                let touched = if let Some(mut entry) = j.take(Direction::Undo, place) {
                    if let Some(mut inverse) = inverse {
                        if let Some(earlier) = entry.plan.take() {
                            inverse.title = earlier.title;
                            inverse.steps.extend(earlier.steps);
                        }
                        entry.plan = Some(inverse);
                    }
                    entry.applied_at = SystemTime::now();
                    entry.asked.push(plan.id);
                    let (kept, exact) = match &earlier {
                        Some(earlier) if Arc::ptr_eq(earlier, &entry.touched) => (whole, exact),
                        _ => joined(Some(&entry.touched)),
                    };
                    entry.touched = Arc::clone(&kept);
                    j.put(Direction::Undo, entry, &met, &exact);
                    kept
                } else {
                    let (kept, exact) = if earlier.is_none() {
                        (whole, exact)
                    } else {
                        joined(None)
                    };
                    j.put(
                        Direction::Undo,
                        JournalEntry {
                            title: title.clone(),
                            applied_at: SystemTime::now(),
                            plan: inverse,
                            partial: Vec::new(),
                            seq: place,
                            stacked: place,
                            asked: vec![plan.id],
                            touched: Arc::clone(&kept),
                            blocked_by: BTreeSet::new(),
                            going: false,
                            asking: crate::app::asking_pane(),
                            by_itself: plan.by_itself,
                        },
                        &met,
                        &exact,
                    );
                    kept
                };
                lane.note_joined(place, &touched, &plans);
                j.bound();
                place
            } else {
                self.lane.lock().ended(seq);
                place_in(&self.journal.lock())
            };
            // Stopped by a step's error, what it had left waits for Retry;
            // what stopped it otherwise (Cancel, a write-out) is not.
            if let Some(Stop {
                at,
                partial,
                server,
                done,
            }) = stop
            {
                let mut rest = Plan::with_steps(plan.title.clone(), plan.steps[at..].to_vec());
                rest.on_conflict = plan.on_conflict;
                rest.items.clone_from(&plan.items);
                // Its items say the whole action; its steps are only what
                // is left of theirs.
                if let Some(items) = &mut rest.items {
                    items.steps.clear();
                }
                // Stopped on the same server again, it counts on.
                let tries = if server.is_some() && server == waits.server {
                    waits.tries
                } else {
                    0
                };
                let waits = Waits {
                    server,
                    down: false,
                    tries,
                };
                self.stash(plan.id, place, origin, rest, (partial, done), waits);
            }
        })
    }

    /// Keep `rest`, what the plan `plan` had left when it stopped, for
    /// Retry, its entry at `seq`, continuing the plan asked `origin`, with
    /// what it left of a file cut short;
    /// the oldest let go past [`STOPPED_KEPT`] (what it left removed).
    /// Waiting for its server (`waits`), it is asked whether it answers
    /// again (`look_for`). What its runs left (a partial file) and did
    /// (`left`) is kept for its retry.
    fn stash(
        &self,
        plan: PlanId,
        seq: u64,
        origin: PlanId,
        rest: Plan,
        left: (Option<super::staging::Partial>, Went),
        waits: Waits,
    ) {
        let (partial, done) = left;
        let server = waits.server.clone().filter(|_| waits.tries < ON_ITS_OWN);
        let let_go = {
            let mut stopped = self.stopped.lock();
            stopped.push_back(Stopped {
                plan,
                seq,
                origin,
                rest,
                partial,
                done,
                waits,
                asking: crate::app::asking_pane(),
            });
            let over = stopped.len().saturating_sub(STOPPED_KEPT);
            stopped.drain(..over).collect::<Vec<_>>()
        };
        // Removed out of the lock: on a remote, a removal may wait.
        drop(let_go);
        if let Some(server) = server {
            self.look_for(&server);
        }
    }

    /// Let go of what the plans a step's error stopped keep open under
    /// `tree` of a large file cut short (`staging::Partial`, ADR-080), as
    /// its volume is let go of (`App::release`): its staging folder's lock
    /// is held open there, and the kernel refuses to unmount a volume
    /// anything holds ("target is busy"). Only the lock is let go of
    /// (`Staging::let_go`): what was kept stays on the volume, for the
    /// unmount may yet be refused (another program uses the volume, its
    /// write-out fails), and then Retry takes the lock again and goes on
    /// from it, its last part read back, as it always does; unmounted, a
    /// Retry finds nothing and starts that file again. On the volume by the
    /// path its plan named or by where its folder was found (a link on the
    /// way, `Partial::is_under`). The locks are closed on a thread of their
    /// own: closing a file on FAT waits a tenth of a second (udisks mounts
    /// it `flush`), never on the caller's thread (a window's command); an
    /// unmount meanwhile is refused as busy, which it tries again. A
    /// remote's stays held: its server may not answer, and what it went
    /// on from is worth more there.
    pub fn let_go_under(&self, tree: &Path) {
        let locks: Vec<super::staging::Released> = {
            let mut stopped = self.stopped.lock();
            stopped
                .iter_mut()
                .filter_map(|s| s.partial.as_mut())
                .filter(|p| p.is_under(tree) && !p.on_remote())
                .filter_map(|p| p.staging.let_go())
                .collect()
        };
        if locks.is_empty() {
            return;
        }
        // Closed out of the lock, and off the caller's thread.
        let closing = std::thread::Builder::new()
            .name("skwir-let-go".into())
            .spawn(move || drop(locks));
        if let Err(error) = closing {
            tracing::warn!("a copy cut short let go of on the caller's thread: {error}");
        }
    }

    /// What the plan whose entry is at `seq` had left when a step's error
    /// stopped it goes, the action being undone: it never goes on by
    /// itself once its server answers, nor is retried (what it left of a
    /// file cut short removed, out of the lock).
    fn let_go_of_stopped(&self, seq: u64) {
        let gone: VecDeque<Stopped> = {
            let mut stopped = self.stopped.lock();
            let (gone, kept) = std::mem::take(&mut *stopped)
                .into_iter()
                .partition(|s| s.seq == seq);
            *stopped = kept;
            gone
        };
        drop(gone);
    }

    /// Take back the entry `target` of one stack and journal what takes
    /// that back on the other, the run `touched` what it says (as
    /// measured, and as the history keeps it). The entry stays on its
    /// stack while it is taken back (`JournalEntry::going`): what it
    /// blocks stays blocked until it ends. A run that stops partway leaves
    /// it there to be taken back again, with what it did; its steps are
    /// idempotent. An undo of a plan named that cannot be says why it is
    /// `refused`; so does one of an entry that one after it on its stack
    /// touched what it did (ADR-079, 9, 10 and 13), never taken back alone
    /// whatever chose it.
    fn replay(
        &self,
        direction: Direction,
        target: Option<u64>,
        refused: Option<(Option<Words>, Words)>,
        (seq, id): (u64, PlanId),
        (touched, kept, exact): (&Arc<Footprint>, Option<Arc<Kept>>, Option<Arc<Kept>>),
        cancel: &CancelToken,
    ) -> Option<ExecResult> {
        /// Its entry as found: held by one after it (its title, the
        /// other's, whether that one cannot be undone), holding nothing to
        /// take back, or taken back from its steps.
        enum Found {
            Held(Words, Words, bool),
            Never(JournalEntry),
            Goes(Plan, Words, u64),
        }
        // A run that never begins (cancelled before its turn, one of a
        // chain stopped before it; nothing to take back at its turn) is
        // told ended all the same, and unsaid: `Finished` alone, no
        // `Started`, so whoever was handed its id (the window, which
        // follows it) lets it go.
        let unbegun = |cancelled: bool| {
            self.told(seq);
            let nothing = || match direction {
                Direction::Undo => crate::words!(
                    exec_nothing_to_undo = "nothing to undo",
                    note = "Why an undo did nothing: when its turn came, nothing was left to take back. Begins in lower case."
                ),
                Direction::Redo => crate::words!(
                    exec_nothing_to_redo = "nothing to redo",
                    note = "Why a redo did nothing: when its turn came, nothing was left to apply again. Begins in lower case."
                ),
            };
            self.emit(ExecEvent::Finished {
                plan: id,
                applied: 0,
                skipped: 0,
                error: (!cancelled).then(nothing),
                cancelled,
                undoable: false,
                items: None,
                said: Vec::new(),
                offers: Vec::new(),
                moved: 0,
                ran: Duration::ZERO,
                tally: None,
            });
            None
        };
        if cancel.is_cancelled() {
            return unbegun(true);
        }
        let refuse = |title: Option<Words>, reason: Words| {
            let (named, run) = match direction {
                Direction::Undo => (
                    title
                        .as_ref()
                        .map_or_else(|| replay_unnamed(direction), |t| replay_title(direction, t)),
                    RunKind::Undo,
                ),
                Direction::Redo => (
                    title.clone().unwrap_or_else(|| replay_unnamed(direction)),
                    RunKind::Redo,
                ),
            };
            self.told(seq);
            // Its run goes by the id its asker was handed.
            let mut plan = Plan::new(named);
            plan.id = id;
            if direction == Direction::Undo {
                plan.undoes.clone_from(&title);
            }
            let mut r = self.refuse(&plan, run, reason, None);
            r.entry_title = title;
            r
        };
        if let Some((title, reason)) = refused {
            return Some(refuse(title, reason));
        }
        let Some(target) = target else {
            return unbegun(false);
        };
        let found = {
            let mut j = self.journal.lock();
            let stack = j.stack(direction);
            let Some(at) = stack.iter().position(|e| e.stacked == target) else {
                drop(j);
                return unbegun(false);
            };
            let entry = &stack[at];
            // One that cannot be undone says it first.
            let held = stack
                .iter()
                .filter(|e| entry.blocked_by.contains(&e.seq))
                .max_by_key(|e| (e.plan.is_none(), e.stacked))
                .map(|e| (e.title.clone(), e.plan.is_none()));
            match (held, entry.plan.clone()) {
                (Some((other, for_good)), _) => Found::Held(entry.title.clone(), other, for_good),
                (None, None) => Found::Never(j.take(direction, target).expect("on its stack")),
                (None, Some(plan)) => {
                    let found = Found::Goes(plan, entry.title.clone(), entry.seq);
                    stack[at].going = true;
                    j.version += 1;
                    found
                }
            }
        };
        let (plan, entry_title, entry_seq) = match found {
            Found::Held(title, other, for_good) => {
                let reason = held_back(direction, &title, &other, for_good);
                return Some(refuse(Some(title), reason));
            }
            Found::Never(entry) => {
                if direction == Direction::Undo {
                    self.let_go_of_stopped(entry.seq);
                }
                // Nothing applied had an inverse (a permanent delete). Say
                // so in the usual way and drop the entry, so the next undo
                // reaches what came before it.
                let title = match direction {
                    Direction::Undo => replay_title(direction, &entry.title),
                    Direction::Redo => entry.title.clone(),
                };
                let error = crate::words!(
                    exec_cannot_be_undone = "{ $title } cannot be undone",
                    title = crate::words::Named(entry.title.clone()),
                    note = "Why an undo did nothing: nothing the action did can be taken back (a file deleted for good). title: the action's title."
                );
                self.told(seq);
                self.emit(ExecEvent::Started {
                    plan: id,
                    title,
                    total: 0,
                    run: direction.into(),
                    items: None,
                    undoes: (direction == Direction::Undo).then(|| entry.title.clone()),
                    kept_in: None,
                    counts: false,
                    by_itself: false,
                    asking: crate::app::asking_pane(),
                });
                self.emit(ExecEvent::Finished {
                    plan: id,
                    applied: 0,
                    skipped: 0,
                    error: Some(error.clone()),
                    cancelled: false,
                    undoable: false,
                    items: None,
                    said: Vec::new(),
                    offers: Vec::new(),
                    moved: 0,
                    ran: Duration::ZERO,
                    tally: None,
                });
                return Some(ExecResult {
                    applied: 0,
                    skipped: 0,
                    left_out: 0,
                    error: Some(error),
                    cancelled: false,
                    undoable: false,
                    complete: false,
                    entry_title: Some(entry.title),
                });
            }
            Found::Goes(plan, title, entry) => (plan, title, entry),
        };
        if direction == Direction::Undo {
            self.let_go_of_stopped(entry_seq);
        }
        let mut run = plan;
        run.title = match direction {
            Direction::Undo => replay_title(direction, &entry_title),
            Direction::Redo => entry_title.clone(),
        };
        run.undoes = (direction == Direction::Undo).then(|| entry_title.clone());
        // Its run goes by the id its asker was handed: what follows it (the
        // entry's `asked`, a toast's Redo) names that one.
        run.id = id;
        // What it brings back into folders (an undo of a move, of a move to
        // the Trash), as its run's (ADR-135), let go of as it ends.
        self.arriving.asked(id, cancel);
        let shown = self.show(seq, &run, cancel, direction.into(), touched.is_heavy());
        self.arrivals_run(&run, &shown.met);
        let _brought = Brought(self, id);
        let ran = Ran {
            origin: id,
            partial: None,
            left_out: &super::seen::LeftOut::default(),
            done: Went::default(),
        };
        let mut r = self.apply_plan(&run, cancel, shown, ran, |r, back, _, _| {
            let back = back.map(|p| p.steps).unwrap_or_default();
            let went = r.error.is_none() && !r.cancelled;
            if !went {
                // It stays where it is, with what this run took back
                // first: taken back again from there.
                let mut j = self.journal.lock();
                if let Some(entry) = j.stack(direction).iter_mut().find(|e| e.stacked == target) {
                    let mut steps = back;
                    steps.append(&mut entry.partial);
                    entry.partial = steps;
                    entry.going = false;
                }
                j.version += 1;
                j.bound();
                return;
            }
            // What the entry it leaves on the other stack meets there, and
            // what the plans under way meet of it back on the undo stack,
            // worked out before the journal is locked.
            let exact = exact
                .clone()
                .unwrap_or_else(|| Arc::new(Kept::exact(touched)));
            let left = kept.clone().unwrap_or_else(|| Kept::bound(&exact));
            let other = direction.other();
            let met = self.meets_on(other, &exact, None);
            let plans = (other == Direction::Undo).then(|| self.plans_meeting(entry_seq, &left));
            let mut lane = plans.as_ref().map(|_| self.lane.lock());
            let mut j = self.journal.lock();
            if let Some(entry) = j.take(direction, target) {
                // Undone, it is redone from the redo stack, unless a plan
                // was asked after this undo; redone, it takes its place in
                // the history again. This run's inverses come first: its
                // steps were applied after the ones an earlier, interrupted
                // attempt already took back.
                let mut steps = back;
                let JournalEntry {
                    title,
                    seq: entry_seq,
                    mut partial,
                    mut asked,
                    ..
                } = entry;
                steps.append(&mut partial);
                let stacked = match direction {
                    Direction::Undo => seq,
                    Direction::Redo => entry_seq,
                };
                let kept = direction == Direction::Redo || seq > j.redo_floor;
                if !steps.is_empty() && kept {
                    asked.push(id);
                    let other_entry = JournalEntry {
                        plan: Some(Plan::with_steps(title.clone(), steps)),
                        title,
                        applied_at: SystemTime::now(),
                        partial: Vec::new(),
                        seq: entry_seq,
                        stacked,
                        asked,
                        touched: Arc::clone(&left),
                        blocked_by: BTreeSet::new(),
                        going: false,
                        asking: crate::app::asking_pane(),
                        // The user took it back, or put it back.
                        by_itself: false,
                    };
                    j.put(other, other_entry, &met, &exact);
                    if let (Some(lane), Some(plans)) = (lane.as_mut(), plans.as_ref()) {
                        lane.note_joined(entry_seq, &left, plans);
                    }
                }
            }
            j.bound();
        });
        r.entry_title = Some(entry_title);
        Some(r)
    }

    /// The job started as `seq` is told started from now: counted no more
    /// among what waits (`Executor::waiting_count`).
    fn told(&self, seq: u64) {
        let mut lane = self.lane.lock();
        if let Some(begun) = lane.started.iter_mut().find(|b| b.seq == seq) {
            begun.told = true;
            lane.version += 1;
        }
    }

    /// Tell `plan` started, as it stands (`run`), whether it counts as an
    /// action (its steps, and whether it is `heavy`), and list it among the
    /// plans applied, so Pause and Cancel reach it from its first check:
    /// until the returned [`Shown`] is let go of.
    fn show(
        &self,
        seq: u64,
        plan: &Plan,
        cancel: &CancelToken,
        run: RunKind,
        heavy: bool,
    ) -> Shown<'_> {
        let meter = Arc::new(Meter::new(self.waker.lock().clone()));
        let pause = Arc::new(Pause::default());
        self.running.lock().push(Active {
            plan: plan.id,
            title: plan.title.clone(),
            cancel: cancel.clone(),
            pause: Arc::clone(&pause),
            meter: Arc::clone(&meter),
        });
        self.told(seq);
        self.emit(ExecEvent::Started {
            plan: plan.id,
            title: plan.title.clone(),
            total: plan.steps.len(),
            run,
            items: plan.items.as_deref().cloned(),
            undoes: plan.undoes.clone(),
            kept_in: plan.kept_in.as_deref().cloned(),
            // Cancelled before it began, it ends at once: no card.
            counts: !cancel.is_cancelled() && counts_as_action(plan.steps.len(), heavy),
            by_itself: plan.by_itself,
            asking: crate::app::asking_pane(),
        });
        Shown {
            pause,
            meter,
            compared: Arc::default(),
            met: Arc::default(),
            _listed: Running(self, plan.id),
        }
    }

    /// The core loop: check, skip if done, apply, collect inverses in reverse order.
    /// `record` journals what was applied, and its inverse, before the plan
    /// says it finished: whoever hears `Finished` (the toast's Undo, Redo
    /// and Retry) finds the journal as the plan left it. It is told where
    /// a step's error stopped the plan, if one did. A retry's copies go on
    /// from `partial`, what the run it retries left of a file. Observers
    /// hear what held as the plan `origin`'s ([`PlanObserver`]). What was
    /// left out of it as its run began (`op::seen`), and what its steps
    /// left out as they applied (`seen::ChangedSince`), it says after what
    /// its steps said; `record` is told its title for what it applied
    /// (`Plan::titled_by`).
    fn apply_plan(
        &self,
        plan: &Plan,
        cancel: &CancelToken,
        shown: Shown<'_>,
        ran: Ran<'_>,
        record: impl FnOnce(&ExecResult, Option<Plan>, Option<Stop>, &Words),
    ) -> ExecResult {
        let Ran {
            origin,
            partial,
            left_out,
            done,
        } = ran;
        let total = plan.steps.len();
        // Sized before it begins where the room check did not size it (an
        // undo, a redo, a plan not asked as one action): its heavy steps
        // alone, and those that cannot say what they touch. A light one (a
        // rename) moves no byte, and is not read for it (ADR-113).
        // A step that panics as it is asked leaves the plan unsized: its
        // own check says what it does.
        if !shown.meter.is_sized() && !cancel.is_cancelled() {
            let companions = Arc::clone(&self.companions.lock());
            let sized = super::guarded(|| {
                let volumes = super::footprint::Volumes::now();
                let heavy =
                    |step: &dyn Operation| step.footprint(&volumes).is_none_or(|f| f.is_heavy());
                let dry = dry_context(&plan.steps, &companions, cancel, &shown);
                Ok(super::room::sized(&plan.steps, &dry, cancel, &heavy))
            });
            if let Ok(Some(sized)) = sized {
                shown.meter.set_ahead(sized.work.clone(), walked(&sized));
            }
        }
        let Shown {
            pause,
            meter,
            compared,
            met,
            _listed: listed,
        } = shown;
        let ctx = StepContext::new(cancel.clone(), pause, Arc::clone(&meter))
            .with_compared(compared)
            .with_met(met)
            .with_companions(Arc::clone(&self.companions.lock()))
            .with_transfers(Arc::clone(&self.transfers.lock()))
            .with_under_way(self.under_way.lock().clone())
            .with_secret_asker(self.secret_asker.lock().clone())
            .with_partial(partial);
        let mut inverses: Vec<Box<dyn Operation>> = Vec::new();
        let mut held = Vec::new();
        let mut applied = 0;
        let mut skipped = 0;
        let mut complete = true;
        let mut error = None;
        let mut failed = None;
        // The step's error a Retry meets again (`builtin::fails_again`): no
        // Retry is offered, and nothing kept for one.
        let mut for_good = false;
        let mut cancelled = false;
        // What the steps said, each once (several booklets fold alike).
        let (mut said, mut heard) = (Vec::new(), std::collections::HashSet::new());
        let mut offers: Vec<crate::app::NotifyAction> = Vec::new();
        // What each step came to, for what the run says of its items, and
        // the name the user knows the first applied one's file by, read
        // before it takes the record.
        let mut came = Vec::with_capacity(plan.steps.len());
        let mut first_applied = None;
        // What the plan's runs before this one touched, held to as this
        // one's steps are (a retry's, or what goes on by itself).
        let mut acted_on = ActedOn {
            touched: Touched::clone(&done.touched),
            ..ActedOn::default()
        };
        // What was left out as it began, and what is as its steps apply
        // (`late`): what they act on changed since the plan was reviewed.
        let mut left = left_out.clone();
        let mut late = 0;
        // What this process keeps open that the steps take away (what
        // plays) is closed first (ADR-136), and the plan tells its
        // observers, even of nothing changed, so the holder takes it up
        // again or goes on without it.
        let taking = let_go_of_kept(&plan.steps, origin);
        // Whoever follows its steps, told of each as it lands and ends.
        let follow = self.step_follower.lock().clone().map(|follower| follower());
        let run = self.runs_stepped.fetch_add(1, Ordering::Relaxed);
        let let_go = taking
            .as_ref()
            .map_or(0, crate::fs::kept_open::Taking::count);
        // Its speed is measured from here, its sizing and checks done.
        meter.begin(total);
        for (i, step) in plan.steps.iter().enumerate() {
            // Paused, the next step waits here.
            if ctx.check_cancelled().is_err() {
                cancelled = true;
                break;
            }
            // The copies from here into one folder, made at once where one
            // end is a remote (ADR-078): each step then places its own.
            if super::transfer::batch_ahead(&plan.steps, i, &ctx).is_err() {
                cancelled = true;
                break;
            }
            // The removals from here in a remote's folder, made at once.
            if super::transfer::remove_ahead(&plan.steps, i, &ctx).is_err() {
                cancelled = true;
                break;
            }
            let change = step.describe();
            let _stepping = follow.as_deref().map(|follow| {
                self.stepping.lock().push((run, change.clone()));
                Stepping {
                    executor: self,
                    run,
                    follow,
                }
            });
            // What a toast names: read before the step takes the record.
            let mut named = if i == 0 { self::named(&change) } else { None };
            ctx.step_begins(i);
            // A step that panics fails, as one that errs: the plan ends
            // and says so, and what was applied before it stays undoable.
            // Unwound, it would take the plans' thread with it.
            let status =
                super::guarded(|| Ok(step.check(&ctx))).unwrap_or_else(|e| StepStatus::Conflict {
                    reason: Words::of_error(e),
                });
            let mut err = None;
            let mut reason = None;
            let mut holds = false;
            let mut step_came = Came::Other;
            let mut left_now = None;
            if matches!(status, StepStatus::Pending { .. }) && first_applied.is_none() {
                let own = if i == 0 {
                    named.clone()
                } else {
                    self::named(&change)
                };
                first_applied = Some((i, own));
            }
            match &status {
                StepStatus::AlreadyDone => {
                    skipped += 1;
                    holds = true;
                    step_came = if acted_on.holds(step.as_ref(), &change) {
                        Came::Ours
                    } else {
                        Came::Already
                    };
                }
                StepStatus::Conflict { reason } => err = Some(reason.clone()),
                // Left out as the run began, it is never met here: this one
                // says so of itself, only now.
                StepStatus::LeftOut { reason } => left_now = Some(reason.clone()),
                StepStatus::Pending { .. } => match super::guarded(|| {
                    // What holds what it moves or removes lets go of it
                    // first (Windows), and takes it up again as it lands or
                    // ends.
                    if let Some(follow) = &follow {
                        follow(Stepped::Applying(&change));
                    }
                    // What its review saw stands unless this step began
                    // its removal in the run this one continues, or a step
                    // of the plan applied before touched what it acts on.
                    if step.seen().is_some() {
                        let began = done.began.as_ref().filter(|_| i == 0);
                        ctx.set_seen_stands(began.is_none() && !acted_on.touches(&change));
                        ctx.set_listed_before(began.cloned());
                    }
                    step.apply(&ctx)
                }) {
                    Ok(Some(inv)) => {
                        applied += 1;
                        holds = true;
                        step_came = Came::Applied;
                        journal_inverse(&mut inverses, inv);
                    }
                    Ok(None) => {
                        applied += 1;
                        holds = true;
                        step_came = Came::Applied;
                        complete = false;
                    }
                    // The step stopped midway and undid its own partial work:
                    // the plan is cancelled, not failed.
                    Err(e) if e.is::<Cancelled>() => {
                        cancelled = true;
                        break;
                    }
                    // It found it had nothing to make, and changed nothing:
                    // done already, as a step whose check found it so.
                    Err(e) if e.is::<super::Unneeded>() => {
                        skipped += 1;
                        if let Some(super::Unneeded(why)) = e.downcast_ref() {
                            ctx.say(why.clone());
                        }
                    }
                    // It found, as it applied, that what it acts on changed
                    // since the plan was reviewed, and changed nothing:
                    // left out, as the run's start leaves a step out.
                    Err(e) if e.is::<super::seen::ChangedSince>() => {
                        if let Some(super::seen::ChangedSince(why)) = e.downcast_ref() {
                            left_now = Some(why.clone());
                        }
                    }
                    Err(e) => match e.downcast::<super::Partly>() {
                        // It failed partway: what it did is journaled as an
                        // applied step's, its undo the one it gave.
                        Ok(super::Partly { inverse, error }) => {
                            tracing::warn!(plan = %plan.title.english(), "a step failed partway: {error:#}");
                            applied += 1;
                            holds = true;
                            step_came = Came::Applied;
                            journal_inverse(&mut inverses, inverse);
                            for_good = super::builtin::fails_again(&error);
                            let error = Arc::new(error);
                            err = Some(Words::of_error_from(&error, 0));
                            reason = super::reason_after(&error, &change);
                        }
                        Err(e) => {
                            tracing::warn!(plan = %plan.title.english(), "a step failed: {e:#}");
                            for_good = super::builtin::fails_again(&e);
                            let e = Arc::new(e);
                            err = Some(Words::of_error_from(&e, 0));
                            reason = super::reason_after(&e, &change);
                        }
                    },
                },
            }
            // Left out as it applied: said with those left out as the run
            // began, told whoever waits, no first applied, and no step of
            // the run told, as none is of what the run's start left out (a
            // window takes a step told without error for one applied).
            let left_here = left_now.is_some();
            if let Some(reason) = left_now {
                left.note(&reason);
                late += 1;
                if first_applied.as_ref().is_some_and(|(at, _)| *at == i) {
                    first_applied = None;
                }
                if let Some((_, noted)) = self.watched.lock().get_mut(&plan.id) {
                    noted.push(super::LeftStep::of(step.as_ref(), reason, false));
                }
            }
            if step_came == Came::Applied {
                acted_on.note(step.as_ref(), &change);
            }
            came.push(step_came);
            if holds {
                if let Some(follow) = &follow {
                    follow(Stepped::Landed(&change));
                }
                held.push(change.clone());
            }
            // Failed, its record is still there: the toast names it too.
            if err.is_some() && named.is_none() {
                named = self::named(&change);
            }
            for note in ctx.take_said() {
                if heard.insert(note.clone()) {
                    said.push(note);
                }
            }
            for offer in ctx.take_offered() {
                if !offers.iter().any(|o| o.command.name == offer.command.name) {
                    offers.push(offer);
                }
            }
            meter.step_ended();
            if !left_here {
                self.emit_step(ExecEvent::Step(Progress {
                    plan: plan.id,
                    step: i,
                    total,
                    change,
                    named,
                    status,
                    error: err.clone(),
                    reason,
                }));
            }
            if let Some(e) = err {
                error = Some(e);
                failed = Some(i);
                break;
            }
        }
        // Cut short, the removals a removal ahead made for steps that never
        // ran are done all the same: said, and taken back by Undo as theirs.
        // None unclaimed (every plan but one cut short in a remote's
        // folder), no step is looked at again.
        let unclaimed = if ctx.any_removed_ahead() {
            plan.steps.as_slice()
        } else {
            &[]
        };
        for step in unclaimed {
            if !super::transfer::removed_unclaimed(step.as_ref(), &ctx) {
                continue;
            }
            match super::guarded(|| step.apply(&ctx)) {
                Ok(inverse) => {
                    applied += 1;
                    held.push(step.describe());
                    match inverse {
                        Some(inverse) => journal_inverse(&mut inverses, inverse),
                        None => complete = false,
                    }
                }
                Err(e) => {
                    tracing::warn!(plan = %plan.title.english(), "a step removed ahead: {e:#}");
                }
            }
        }
        // Cut short, what a batch placed for steps that never ran goes:
        // no Undo holds it (ADR-078).
        super::transfer::take_back_unclaimed(&ctx);
        // The originals of moves a batch copied from a remote, together;
        // cancelled too: their steps are done.
        if let Err(e) = super::transfer::remove_deferred(&ctx) {
            tracing::warn!(plan = %plan.title.english(), "{e:#}");
            error.get_or_insert_with(|| Words::of_error(e));
        }
        // What the plan wrote through to a drive is on it, names and all,
        // before it says it ended: cut short too, for what it did.
        if let Err(e) = ctx.write_out() {
            tracing::warn!(plan = %plan.title.english(), "{e:#}");
            error.get_or_insert_with(|| Words::of_error(e));
        }
        // What transfers changed beside a mount, no watch saw: read again
        // where it is shown.
        let beside = ctx.take_changed_beside();
        if !beside.is_empty() {
            // Shown anew by the mount just before it is read: a look at
            // it during the plan may have kept what it held then.
            let transfers = ctx.transfers().map(super::transfer::Transfers::all);
            for folder in &beside {
                let handed = ctx.as_listed(folder);
                for transfer in transfers.iter().flatten() {
                    if transfer.show(&handed) {
                        break;
                    }
                }
            }
            if let Some(told) = self.changed_beside.lock().clone() {
                told(&beside);
            }
        }
        inverses.reverse();
        // Titled by its count, titled again for what applied.
        let title = match &plan.title_of {
            Some(title_of) if late > 0 => title_of.of(plan.steps.len().saturating_sub(late)),
            _ => plan.title.clone(),
        };
        let inverse = if inverses.is_empty() {
            None
        } else {
            Some(Plan::with_steps(
                replay_title(Direction::Undo, &title),
                inverses,
            ))
        };
        // What was left out is said after what its steps said.
        if let Some(note) = left.said() {
            said.push(note);
        }
        let result = ExecResult {
            applied,
            skipped,
            left_out: left.count,
            error,
            cancelled,
            undoable: inverse.is_some(),
            complete,
            entry_title: None,
        };
        // Stopped by a step's error, what it had left waits for Retry,
        // with what a copy cut short left; what stopped it otherwise
        // (Cancel, a write-out), or an error a Retry meets again (a file
        // larger than its volume keeps), is not retried: what it staged
        // goes with its context.
        // Cancelled while its step was held by a server that stopped
        // answering (a write waiting on sshfs), it failed of that, not of
        // Cancel: it stops for Retry, but never waits for its server to go
        // on by itself, which Stop said it would not (ADR-151, 4).
        let stop = match (failed, &result.error, cancelled || for_good) {
            (Some(at), Some(_), false) => Some(Stop {
                at,
                // What it touched, its runs before it's too; whether the
                // step it stops at began its removal (this run's first
                // step, a retry's, again where it had).
                done: Went {
                    touched: Arc::new(acted_on.touched.clone()),
                    began: ctx
                        .began_removing()
                        .or_else(|| done.began.clone().filter(|_| at == 0)),
                },
                partial: ctx.take_partial(),
                server: if cancel.is_cancelled() {
                    None
                } else {
                    super::guarded(|| Ok(server_of(plan.steps[at].as_ref(), &ctx)))
                        .ok()
                        .flatten()
                },
            }),
            _ => None,
        };
        record(&result, inverse, stop, &title);
        // What it staged goes before it is told finished (its staging
        // folders, removed with its context): on a server, a round trip a
        // name, while its card still says it stops. A card gone, the plan
        // let go of what it held.
        drop(ctx);
        // Told finished, it runs no more: Pause, Resume and Cancel asked
        // as its end is read find nothing.
        drop(listed);
        // Counted for a run of the user's action from its start, to its
        // end: a retry's steps already done may be its own first run's.
        let tally = (origin == plan.id && result.error.is_none() && !cancelled)
            .then(|| tally(plan, &came, first_applied.as_ref()))
            .flatten()
            .map(Box::new);
        // What its items said counts a step left out as it applied: said
        // again for what applied, as `Plan::leaving_out` has them said
        // before a run, else a window would count what it was told began.
        let items = match plan.items.as_deref() {
            Some(items) if late > 0 => tally.as_deref().and_then(|tally| {
                Some(super::Items {
                    first: tally.done.first.clone()?,
                    count: tally.done.count,
                    placed: items.placed.clone(),
                    steps: Vec::new(),
                })
            }),
            items => items.cloned(),
        };
        self.emit(ExecEvent::Finished {
            plan: plan.id,
            applied,
            skipped,
            error: result.error.clone(),
            cancelled,
            undoable: result.undoable,
            items,
            said,
            offers,
            moved: meter.done.load(Ordering::Relaxed),
            ran: meter.ran(),
            tally,
        });
        if !held.is_empty() || let_go > 0 {
            for observer in self.observers.all() {
                observer(origin, &held);
            }
        }
        // What it took may be opened again by what kept it: it is gone,
        // moved or left by now.
        drop(taking);
        result
    }
}

/// How long a plan waits for what this process keeps open to be closed
/// before it takes it (`fs::kept_open`): a player's helper ends within
/// milliseconds; one slower is left to it, its step failing as it would.
/// A staging folder's lock let go of with its volume is waited for as
/// long before it is taken again (`staging::Released`), and, on Windows,
/// what holds a folder a step moves or removes (`fs::path_provider`'s
/// follower of the steps, ADR-149 amended 2026-12-15).
pub(crate) const LET_GO_WITHIN: Duration = Duration::from_secs(2);

/// Let go of the files this process keeps open that `steps` take away
/// (ADR-136), telling their holders `plan`: taken until the plan drops
/// what this returns. Looked at only while something is kept open: what
/// plays, a document, an archive or a map shown, a picture being read.
fn let_go_of_kept(
    steps: &[Box<dyn Operation>],
    plan: PlanId,
) -> Option<crate::fs::kept_open::Taking> {
    if !crate::fs::kept_open::any() {
        return None;
    }
    let changes: Vec<Change> = steps.iter().map(|step| step.describe()).collect();
    let taken = TakenAway::of(&changes, crate::os_path::as_compared);
    if taken.is_empty() {
        return None;
    }
    Some(crate::fs::kept_open::let_go_of(
        plan,
        |path| taken.takes(path),
        LET_GO_WITHIN,
    ))
}

/// What changes take from under whoever keeps a file open: what they
/// remove, and what a move to another volume removes once copied (a file
/// removed while open stays on an sshfs server, hidden, and its folder
/// cannot be removed meanwhile); on Windows also what they move, rename,
/// swap or put another file in the place of, which the system refuses
/// for a file open without the sharing that allows it: the C runtime's
/// `open`, through which the media helper's reader opens its file.
/// Elsewhere a file moved on its volume, or replaced, stays open where it
/// went. Each path as its system compares names (`key`,
/// `os_path::as_compared`): a file kept open as `C:\Music\x.ogg` is taken
/// by a plan that names `c:\music`, on Windows and a Mac.
struct TakenAway<'a, K> {
    /// Taken with all below them, by `key`.
    trees: HashSet<PathBuf>,
    /// Where another file is put (on Windows), by `key`, and where it
    /// comes from: a folder copied there takes only what it replaces below
    /// it, the files its own tree has a counterpart of (a merge leaves the
    /// others).
    placed: std::collections::HashMap<PathBuf, Option<&'a Path>>,
    key: K,
}

impl<'a, K: Fn(&Path) -> std::borrow::Cow<'_, Path>> TakenAway<'a, K> {
    fn of(changes: &'a [Change], key: K) -> Self {
        let mut taken = TakenAway {
            trees: HashSet::new(),
            placed: std::collections::HashMap::new(),
            key,
        };
        // Which volume a folder is on, from the mount table in memory, once
        // a folder: never asked of the disk, which may not answer.
        #[cfg(not(windows))]
        let mut volumes: std::collections::HashMap<&Path, Option<PathBuf>> =
            std::collections::HashMap::new();
        #[cfg(not(windows))]
        let mut across = |from: &'a Path, to: &'a Path| {
            let [here, there] = [from, to].map(|path| {
                let folder = path.parent().unwrap_or(path);
                volumes
                    .entry(folder)
                    .or_insert_with(|| crate::fs::reach::volume_of(folder))
                    .clone()
            });
            here.is_some() && there.is_some() && here != there
        };
        for change in changes {
            match change {
                Change::Trash { path } | Change::Delete { path } | Change::Remove { path } => {
                    taken.tree(path);
                }
                #[cfg(windows)]
                Change::Move { from, to } => {
                    taken.tree(from);
                    taken.tree(to);
                }
                // Copied, then removed where it was.
                #[cfg(not(windows))]
                Change::Move { from, to } if across(from, to) => {
                    taken.tree(from);
                }
                #[cfg(windows)]
                Change::Rename { from, to } => {
                    taken.tree(from);
                    taken.tree(to);
                }
                #[cfg(windows)]
                Change::Swap { a, b } => {
                    taken.tree(a);
                    taken.tree(b);
                }
                #[cfg(windows)]
                Change::Copy { from, to } => {
                    let to = (taken.key)(to).into_owned();
                    taken.placed.insert(to, Some(from));
                }
                #[cfg(windows)]
                Change::Link { to, .. } => {
                    let to = (taken.key)(to).into_owned();
                    taken.placed.entry(to).or_insert(None);
                }
                _ => {}
            }
        }
        taken
    }

    /// `path` taken with all below it.
    fn tree(&mut self, path: &Path) {
        let path = (self.key)(path).into_owned();
        self.trees.insert(path);
    }

    fn is_empty(&self) -> bool {
        self.trees.is_empty() && self.placed.is_empty()
    }

    /// Whether `kept`, a file kept open, is taken: at or below a tree
    /// taken, or where another is put, compared as its system compares
    /// names. Below a folder copied there, only where its own has a
    /// counterpart (one look at the source, for a file kept open there, on
    /// the plan's thread): what is below the folder, as `kept` spells it.
    fn takes(&self, kept: &Path) -> bool {
        let compared = (self.key)(kept);
        let depth = compared.components().count();
        compared.ancestors().any(|above| {
            self.trees.contains(above)
                || self.placed.get(above).is_some_and(|from| {
                    above == compared.as_ref()
                        || from.is_some_and(|from| {
                            let skip = above.components().count();
                            let below: PathBuf = kept.components().skip(skip).collect();
                            skip < depth && from.join(below).symlink_metadata().is_ok()
                        })
                })
        })
    }
}

/// The mount of the server `step` reaches, if it reaches one: the first
/// path it touches on a remote, told from the mount table in memory, a
/// link on the way followed (`StepContext::remote_holding`): a plan
/// stopped there waits for that server to answer again (ADR-080, 9).
fn server_of(step: &dyn Operation, ctx: &StepContext) -> Option<PathBuf> {
    let footprint = step.footprint(&super::footprint::Volumes::now())?;
    footprint
        .trees()
        .find_map(|tree| ctx.remote_holding(tree))
        .or_else(|| {
            footprint
                .named_in()
                .find_map(|folder| ctx.remote_of(folder))
        })
        .map(|remote| remote.point.clone())
}

/// The reason the first conflicting step gives, after a dry run of every
/// step with one shared context, which stops when the plan is cancelled
/// (a check walking a tree says then what it has seen).
fn first_conflict(
    plan: &Plan,
    companions: &Arc<crate::companions::Companions>,
    cancel: &CancelToken,
    shown: &Shown<'_>,
) -> Option<Words> {
    let ctx = dry_context(&plan.steps, companions, cancel, shown);
    super::dry_run_in(&plan.steps, ctx).find_map(|(_, status)| match status {
        StepStatus::Conflict { reason } => Some(reason),
        _ => None,
    })
}

/// `inverse` among a run's inverses, which are taken back the last first:
/// one that is several steps (`op::Steps`, what an archive merged into a
/// folder placed) as each of them, in its order, so that Undo checks and
/// takes back each with its own inverse, as it does a merge's copies.
fn journal_inverse(inverses: &mut Vec<Box<dyn Operation>>, inverse: Box<dyn Operation>) {
    inverses.extend(super::each_step(inverse).into_iter().rev());
}

/// A context for a dry run of `steps` before a plan the user asked for as
/// one action runs, held by its Pause and comparing trees as its run will
/// (`shown`): where a step names a remote, its folders' names are read
/// once and its sources found ahead, at once (ADR-078), where a look at
/// each would be a round trip to the server.
/// What each step of `sized` copies, as its copy counts it, for it to take
/// instead of walking its tree again (`StepContext::take_walked`).
fn walked(sized: &super::room::Sized) -> Vec<Option<u64>> {
    sized
        .writes
        .iter()
        .map(|writes| writes.as_ref().map(|(_, bytes)| *bytes))
        .collect()
}

fn dry_context(
    steps: &[Box<dyn Operation>],
    companions: &Arc<crate::companions::Companions>,
    cancel: &CancelToken,
    shown: &Shown<'_>,
) -> StepContext {
    let ctx = StepContext::new(cancel.clone(), Arc::clone(&shown.pause), Arc::default())
        .with_companions(Arc::clone(companions))
        .with_compared(Arc::clone(&shown.compared))
        .with_met(Arc::clone(&shown.met))
        .listing_remotes();
    super::transfer::resolve_ahead(steps, &ctx);
    ctx
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A step that counts its applications and conflicts when told to.
    #[derive(Debug, Clone)]
    struct Probe {
        applied: Arc<AtomicUsize>,
        conflict: bool,
    }

    impl Operation for Probe {
        fn kind(&self) -> &'static str {
            "probe"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        fn describe(&self) -> Change {
            Change::Trash {
                path: "/example/probe".into(),
            }
        }
        fn check(&self, _: &StepContext) -> StepStatus {
            if self.conflict {
                StepStatus::Conflict {
                    reason: Words::as_written("in the way"),
                }
            } else {
                StepStatus::Pending { reversible: false }
            }
        }
        fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
            self.applied.fetch_add(1, Ordering::SeqCst);
            Ok(None)
        }
        fn clone_box(&self) -> Box<dyn Operation> {
            Box::new(self.clone())
        }
    }

    /// A step that makes `path` (heavy where said), waits for its gate to
    /// open, and says so in `log`; its inverse, never held, says it undid.
    #[derive(Debug, Clone)]
    struct Gate {
        path: PathBuf,
        heavy: bool,
        /// Its name settled when its turn comes, as a copy's.
        settles: bool,
        undoing: bool,
        open: Arc<(parking_lot::Mutex<bool>, parking_lot::Condvar)>,
        /// What its undo waits on, where it waits (else it goes at once).
        undo_open: Option<Arc<(parking_lot::Mutex<bool>, parking_lot::Condvar)>>,
        log: Arc<parking_lot::Mutex<Vec<String>>>,
    }

    impl Gate {
        fn new(
            path: &str,
            heavy: bool,
            open: bool,
            log: &Arc<parking_lot::Mutex<Vec<String>>>,
        ) -> Self {
            Gate {
                path: PathBuf::from(path),
                heavy,
                settles: false,
                undoing: false,
                open: Arc::new((parking_lot::Mutex::new(open), parking_lot::Condvar::new())),
                undo_open: None,
                log: Arc::clone(log),
            }
        }

        /// The same, its undo waiting until `held` is opened.
        fn undo_held(
            mut self,
            held: &Arc<(parking_lot::Mutex<bool>, parking_lot::Condvar)>,
        ) -> Self {
            self.undo_open = Some(Arc::clone(held));
            self
        }

        fn opened(&self) {
            *self.open.0.lock() = true;
            self.open.1.notify_all();
        }

        /// The same, its name settled when its turn comes, as a copy's.
        fn settling(mut self) -> Self {
            self.settles = true;
            self
        }

        fn plan(&self) -> Plan {
            Plan::with_steps(
                Words::as_written(self.path.display().to_string()),
                vec![Box::new(self.clone())],
            )
        }
    }

    impl Operation for Gate {
        fn kind(&self) -> &'static str {
            "gate"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        fn describe(&self) -> Change {
            Change::Create {
                path: self.path.clone(),
                directory: false,
                words: None,
            }
        }
        fn check(&self, _: &StepContext) -> StepStatus {
            StepStatus::Pending { reversible: true }
        }
        fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
            let verb = if self.undoing { "undid" } else { "began" };
            self.log
                .lock()
                .push(format!("{verb} {}", self.path.display()));
            let mut open = self.open.0.lock();
            while !*open {
                self.open.1.wait(&mut open);
            }
            drop(open);
            if !self.undoing {
                self.log
                    .lock()
                    .push(format!("ended {}", self.path.display()));
            }
            Ok(Some(Box::new(Gate {
                undoing: true,
                open: self.undo_open.clone().unwrap_or_else(|| {
                    Arc::new((parking_lot::Mutex::new(true), parking_lot::Condvar::new()))
                }),
                undo_open: None,
                ..self.clone()
            })))
        }
        fn clone_box(&self) -> Box<dyn Operation> {
            Box::new(self.clone())
        }
        fn footprint(&self, _: &super::super::footprint::Volumes) -> Option<Footprint> {
            let made = if self.settles {
                Footprint::default().settles_name(&self.path, true)
            } else {
                Footprint::default().made(&self.path)
            };
            Some(made.heavy_if(self.heavy))
        }
    }

    /// A step that makes `path`, failing while its server is `down`, and
    /// conflicting while it is `blocked`; it and its inverse say so in
    /// `log`.
    #[derive(Debug, Clone)]
    struct Flaky {
        path: PathBuf,
        undoing: bool,
        down: Arc<std::sync::atomic::AtomicBool>,
        blocked: Arc<std::sync::atomic::AtomicBool>,
        log: Arc<parking_lot::Mutex<Vec<String>>>,
    }

    impl Operation for Flaky {
        fn kind(&self) -> &'static str {
            "flaky"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        fn describe(&self) -> Change {
            Change::Create {
                path: self.path.clone(),
                directory: false,
                words: None,
            }
        }
        fn check(&self, _: &StepContext) -> StepStatus {
            if self.blocked.load(Ordering::SeqCst) {
                StepStatus::Conflict {
                    reason: Words::as_written("not answering"),
                }
            } else {
                StepStatus::Pending { reversible: true }
            }
        }
        fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
            anyhow::ensure!(!self.down.load(Ordering::SeqCst), "the server went away");
            let verb = if self.undoing { "unmade" } else { "made" };
            self.log
                .lock()
                .push(format!("{verb} {}", self.path.display()));
            Ok(Some(Box::new(Flaky {
                undoing: !self.undoing,
                ..self.clone()
            })))
        }
        fn clone_box(&self) -> Box<dyn Operation> {
            Box::new(self.clone())
        }
        fn footprint(&self, _: &super::super::footprint::Volumes) -> Option<Footprint> {
            Some(Footprint::default().made(&self.path))
        }
    }

    /// Steps making `paths`, the one named `fails` failing while `down`.
    struct Server {
        down: Arc<std::sync::atomic::AtomicBool>,
        blocked: Arc<std::sync::atomic::AtomicBool>,
        log: Arc<parking_lot::Mutex<Vec<String>>>,
    }

    impl Server {
        fn new() -> Self {
            Server {
                down: Arc::default(),
                blocked: Arc::default(),
                log: Arc::default(),
            }
        }

        fn plan(&self, title: &str, paths: &[&str], fails: &str) -> Plan {
            let steps = paths
                .iter()
                .map(|path| {
                    let fine = Arc::new(std::sync::atomic::AtomicBool::new(false));
                    Box::new(Flaky {
                        path: PathBuf::from(path),
                        undoing: false,
                        down: if *path == fails {
                            Arc::clone(&self.down)
                        } else {
                            Arc::clone(&fine)
                        },
                        blocked: if *path == fails {
                            Arc::clone(&self.blocked)
                        } else {
                            fine
                        },
                        log: Arc::clone(&self.log),
                    }) as Box<dyn Operation>
                })
                .collect();
            Plan::with_steps(Words::as_written(title.to_owned()), steps)
        }

        fn said(&self) -> Vec<String> {
            std::mem::take(&mut *self.log.lock())
        }
    }

    /// A plan an error stopped is retried from the step that failed, and
    /// what the retry applies is undone with it, one action; a retry
    /// refused before it applies anything stays to be retried.
    #[test]
    fn a_stopped_plan_is_retried_from_where_it_stopped_and_undone_whole() {
        let executor = Executor::new(Scheduler::new(2));
        let server = Server::new();
        server.down.store(true, Ordering::SeqCst);
        let plan = server.plan("upload", &["/srv/a", "/srv/b", "/srv/c"], "/srv/b");
        let id = plan.id;
        let r = executor.execute_blocking(&plan, &CancelToken::new());
        assert_eq!(
            (r.applied, r.error.as_ref().map(Words::english).as_deref()),
            (1, Some("the server went away"))
        );
        assert!(executor.can_retry(id) && executor.last_stopped() == Some(id));
        assert_eq!(server.said(), ["made /srv/a"]);

        // Still not answering: the whole retry is checked first, refused,
        // and kept under the id its run was told by.
        server.blocked.store(true, Ordering::SeqCst);
        let r = executor.retry_blocking(id, &CancelToken::new()).unwrap();
        assert_eq!(
            (r.applied, r.error.as_ref().map(Words::english).as_deref()),
            (0, Some("not answering"))
        );
        assert!(!executor.can_retry(id));
        let again = executor.last_stopped().expect("still to retry");

        server.blocked.store(false, Ordering::SeqCst);
        server.down.store(false, Ordering::SeqCst);
        let r = executor.retry_blocking(again, &CancelToken::new()).unwrap();
        assert_eq!((r.applied, r.error), (2, None));
        assert_eq!(server.said(), ["made /srv/b", "made /srv/c"]);
        assert_eq!(executor.last_stopped(), None);
        assert_eq!(executor.undo_titles(), ["upload"], "one action");

        executor.undo_blocking(&CancelToken::new()).unwrap();
        assert_eq!(
            server.said(),
            ["unmade /srv/c", "unmade /srv/b", "unmade /srv/a"]
        );
        assert!(!executor.can_undo());
    }

    /// A run reports what it changed while it is among those running
    /// (`runs_where`), and is told ended once it is no more: what waits for
    /// a run touching it, then looks at what the run said (a folder shown
    /// gone, `fs::path_provider`), never misses its report.
    #[test]
    fn a_run_reports_what_it_changed_before_it_runs_no_more() {
        let tmp = tempfile::tempdir().unwrap();
        let from = tmp.path().join("it's renamed, été");
        std::fs::create_dir(&from).unwrap();
        let executor = Arc::new(Executor::new(Scheduler::new(2)));
        let heard = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let (runs, sink) = (Arc::downgrade(&executor), Arc::clone(&heard));
        executor.observe(
            "test",
            Arc::new(move |_| {
                let runs = runs.upgrade().is_some_and(|e| e.runs_where(|_| true));
                sink.lock().push(("reported", runs));
            }),
        );
        let (runs, sink) = (Arc::downgrade(&executor), Arc::clone(&heard));
        executor.observe_ends(
            "test",
            Arc::new(move || {
                let runs = runs.upgrade().is_some_and(|e| e.runs_where(|_| true));
                sink.lock().push(("ended", runs));
            }),
        );
        let mut plan = Plan::new(Words::as_written("rename"));
        plan.push(super::super::Rename {
            entry: super::super::EntryRef::from_path(from).unwrap(),
            new_name: "renamed".into(),
        });
        let r = executor.execute_blocking(&plan, &CancelToken::new());
        assert_eq!((r.applied, r.error), (1, None));
        let deadline = Instant::now() + Duration::from_secs(5);
        while heard.lock().len() < 2 {
            assert!(Instant::now() < deadline, "{:?}", heard.lock());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(*heard.lock(), [("reported", true), ("ended", false)]);
        executor.remove_observers("test");
    }

    /// An observer of plans hears what held as the plan asked's, its
    /// retries' too (the second continuing the first), and an undo and a
    /// redo, which make the very same changes, by ids that name no plan
    /// asked; withdrawn with its owner.
    #[test]
    fn observers_of_plans_hear_the_plan_asked_and_its_retries_by_its_id() {
        let executor = Executor::new(Scheduler::new(2));
        let heard = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let sink = Arc::clone(&heard);
        executor.observe_plans(
            "test",
            Arc::new(move |plan, changes| sink.lock().push((plan, changes.len()))),
        );
        let server = Server::new();
        server.down.store(true, Ordering::SeqCst);
        let plan = server.plan("upload", &["/srv/a", "/srv/b", "/srv/c"], "/srv/b");
        let r = executor.execute_blocking(&plan, &CancelToken::new());
        assert_eq!(r.applied, 1);
        server.blocked.store(true, Ordering::SeqCst);
        executor.retry_blocking(plan.id, &CancelToken::new());
        let again = executor.last_stopped().expect("still to retry");
        assert_ne!(again, plan.id, "its run told by an id of its own");
        server.blocked.store(false, Ordering::SeqCst);
        server.down.store(false, Ordering::SeqCst);
        let r = executor.retry_blocking(again, &CancelToken::new()).unwrap();
        assert_eq!((r.applied, r.error), (2, None));
        assert_eq!(*heard.lock(), [(plan.id, 1), (plan.id, 2)]);
        heard.lock().clear();

        executor.undo_blocking(&CancelToken::new()).unwrap();
        executor.redo_blocking(&CancelToken::new()).unwrap();
        let replays = std::mem::take(&mut *heard.lock());
        assert_eq!(replays.len(), 2, "{replays:?}");
        assert!(
            replays
                .iter()
                .all(|&(id, changes)| id != plan.id && id != again && changes == 3),
            "{replays:?}"
        );
        executor.remove_observers("test");
        executor.undo_blocking(&CancelToken::new()).unwrap();
        assert!(heard.lock().is_empty(), "withdrawn with its owner");
    }

    /// A plan asked after a stopped one put an entry after it: the retry's
    /// own entry is then the latest, undone first.
    #[test]
    fn a_retry_after_another_action_is_an_action_of_its_own() {
        let executor = Executor::new(Scheduler::new(2));
        let server = Server::new();
        server.down.store(true, Ordering::SeqCst);
        let plan = server.plan("upload", &["/srv/a", "/srv/b"], "/srv/b");
        executor.execute_blocking(&plan, &CancelToken::new());
        let other = server.plan("rename", &["/srv/z"], "");
        executor.execute_blocking(&other, &CancelToken::new());
        server.down.store(false, Ordering::SeqCst);
        let _ = executor.events().try_iter().count();
        let r = executor
            .retry_blocking(plan.id, &CancelToken::new())
            .unwrap();
        assert_eq!(r.applied, 1);
        assert_eq!(executor.undo_titles(), ["upload", "rename", "upload"]);
        // Told retried as it was taken out, before its run started.
        let seen: Vec<ExecEvent> = executor.events().try_iter().collect();
        let (told, next) = seen
            .iter()
            .enumerate()
            .find_map(|(at, e)| match e {
                ExecEvent::Retried { plan: p, next, .. } if *p == plan.id => Some((at, *next)),
                _ => None,
            })
            .expect("told retried");
        let started = seen
            .iter()
            .position(|e| matches!(e, ExecEvent::Started { plan: p, .. } if *p == next))
            .expect("its run started");
        assert!(told < started, "{seen:?}");
        server.said();
        executor.undo_blocking(&CancelToken::new()).unwrap();
        assert_eq!(server.said(), ["unmade /srv/b"]);
    }

    /// Another program's dialog's Undo asked while its Retry runs takes
    /// back the whole action once the retry ends, as the user's Undo
    /// does: the retry stands at the entry it joins, not at its own place
    /// (ADR-144, 1).
    #[test]
    fn a_dialog_s_undo_while_its_retry_runs_takes_the_action_back_whole() {
        let executor = Executor::new(Scheduler::new(2));
        let dialog = PaneId(7);
        let server = Server::new();
        server.down.store(true, Ordering::SeqCst);
        let mut plan = server.plan("paste", &["/srv/a", "/srv/b"], "/srv/b");
        let held = Gate::new("/srv/c", false, false, &server.log);
        plan.steps.push(Box::new(held.clone()));
        let r = {
            let _asking = crate::app::asking_in(Some(dialog));
            executor.execute_blocking(&plan, &CancelToken::new())
        };
        assert_eq!(r.applied, 1, "{r:?}");
        assert_eq!(executor.last_stopped_of(Some(dialog)), Some(plan.id));
        server.down.store(false, Ordering::SeqCst);
        {
            let _asking = crate::app::asking_in(Some(dialog));
            assert!(executor.retry(plan.id, CancelToken::new()));
        }
        assert!(logged(&server.log, "began /srv/c"), "the retry runs");
        let target = executor.undo_target_of(Some(dialog));
        assert_eq!(
            target.map(|(title, pending)| (title.english(), pending)),
            Some(("paste".to_owned(), true))
        );
        let undo = executor
            .undo_in(dialog, CancelToken::new())
            .expect("the dialog's action");
        held.opened();
        let seen = events_until(
            &executor,
            |e| matches!(e, ExecEvent::Finished { plan, .. } if *plan == undo),
        );
        assert!(
            matches!(
                seen.last(),
                Some(ExecEvent::Finished {
                    applied: 3,
                    error: None,
                    ..
                })
            ),
            "{seen:?}"
        );
        assert!(logged(&server.log, "unmade /srv/a"), "{:?}", server.said());
        assert!(!executor.can_undo(), "{:?}", executor.undo_titles());
    }

    /// Wait until `log` says `line`, at most five seconds.
    fn logged(log: &Arc<parking_lot::Mutex<Vec<String>>>, line: &str) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if log.lock().iter().any(|l| l == line) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    /// A plan the user asked for is sized before it begins (ADR-113): what
    /// it will copy is known from its start, before its first copy; the
    /// `running` listing says it, its pause too; its end says what it
    /// moved.
    #[test]
    fn a_plan_asked_knows_what_it_will_copy_from_its_start() {
        let tmp = tempfile::tempdir().unwrap();
        let (src, dest) = (tmp.path().join("src"), tmp.path().join("dest"));
        std::fs::create_dir_all(src.join("a folder")).unwrap();
        std::fs::create_dir(&dest).unwrap();
        std::fs::write(src.join("it's a.bin"), [0u8; 300]).unwrap();
        std::fs::write(src.join("a folder/b.bin"), [0u8; 500]).unwrap();
        let copy = |from: &Path| -> Box<dyn Operation> {
            Box::new(super::super::Copy {
                entry: super::super::EntryRef::from_path(from).unwrap(),
                dest_dir: dest.clone(),
                new_name: None,
                preserve_attributes: true,
            })
        };
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let gate = Gate::new(
            &tmp.path().join("gate").display().to_string(),
            true,
            false,
            &log,
        );
        let plan = Plan::with_steps(
            Words::as_written("copy 2 items to dest"),
            vec![
                Box::new(gate.clone()),
                copy(&src.join("it's a.bin")),
                copy(&src.join("a folder")),
            ],
        );
        let id = plan.id;
        let executor = Arc::new(Executor::new(Scheduler::new(1)));
        executor.execute_whole(plan, CancelToken::new());
        assert!(logged(&log, &format!("began {}", gate.path.display())));
        let transfer = executor.transfer(id).expect("running");
        assert_eq!((transfer.done, transfer.planned), (0, Some(800)));
        let running = executor.running();
        assert_eq!(running.len(), 1);
        assert_eq!(running[0].title.english(), "copy 2 items to dest");
        assert!(!running[0].paused);
        assert_eq!(running[0].transfer.planned, Some(800));
        assert!(executor.pause(id));
        let paused = &executor.running()[0];
        assert!(paused.paused);
        assert_eq!((paused.transfer.speed, paused.transfer.left), (None, None));
        let json = serde_json::to_value(executor.running()).unwrap();
        assert_eq!(json[0]["planned"], 800);
        assert!(json[0]["left_seconds"].is_null());
        assert!(executor.resume(id));
        gate.opened();
        let ended = events_until(&executor, |e| matches!(e, ExecEvent::Finished { .. }));
        match ended.last() {
            Some(ExecEvent::Finished {
                error: None, moved, ..
            }) => assert_eq!(*moved, 800),
            other => panic!("{other:?}"),
        }
        assert!(dest.join("a folder/b.bin").is_file());
        assert!(executor.running().is_empty());
    }

    /// A light plan runs beside a heavy one it shares nothing with; one
    /// within the heavy one's tree, and another heavy one, wait for it
    /// (ADR-079).
    #[test]
    fn a_light_plan_runs_beside_a_heavy_one_and_what_meets_it_waits() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let copy = Gate::new("/stick/photos", true, false, &log);
        executor.execute(copy.plan(), CancelToken::new());
        assert!(logged(&log, "began /stick/photos"));
        let rename = Gate::new("/disk/notes/a.txt", false, true, &log);
        let r = executor.execute_blocking(&rename.plan(), &CancelToken::new());
        assert_eq!(r.applied, 1, "beside the copy");
        let inside = Gate::new("/stick/photos/2026", false, true, &log);
        executor.execute(inside.plan(), CancelToken::new());
        let other = Gate::new("/card/music", true, true, &log);
        executor.execute(other.plan(), CancelToken::new());
        std::thread::sleep(Duration::from_millis(100));
        assert!(
            !log.lock()
                .iter()
                .any(|l| l.contains("/stick/photos/2026") || l.contains("/card"))
        );
        assert_eq!(executor.queued(), 2);
        copy.opened();
        assert!(logged(&log, "ended /stick/photos/2026") && logged(&log, "ended /card/music"));
        let order: Vec<String> = log.lock().clone();
        let at = |line: &str| order.iter().position(|l| l == line).unwrap();
        assert!(at("ended /stick/photos") < at("began /stick/photos/2026"));
        assert!(at("ended /stick/photos") < at("began /card/music"));
    }

    /// A new folder beside what a copy makes, in the folder it copies
    /// into, starts at once, whether the copy runs or waits its turn; one
    /// of the same name, its case aside, or of a name the copy may be kept
    /// as beside one taken, waits for it (ADR-079, 1).
    #[test]
    fn a_name_made_beside_a_copy_starts_at_once_and_the_same_name_waits() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let copy = Gate::new("/stick/dest/photos", true, false, &log).settling();
        executor.execute(copy.plan(), CancelToken::new());
        assert!(logged(&log, "began /stick/dest/photos"));
        let beside = Gate::new("/stick/dest/it's new", false, true, &log);
        let r = executor.execute_blocking(&beside.plan(), &CancelToken::new());
        assert_eq!(r.applied, 1, "beside the copy");
        let same = Gate::new("/stick/dest/Photos", false, true, &log);
        executor.execute(same.plan(), CancelToken::new());
        let kept = Gate::new("/stick/dest/photos (copy)", false, true, &log);
        executor.execute(kept.plan(), CancelToken::new());
        let deadline = Instant::now() + Duration::from_secs(5);
        let waiting = loop {
            let waiting = executor.waiting();
            if waiting.len() == 2 && waiting.iter().all(|w| w.waits_for != WaitsFor::Starting)
                || Instant::now() > deadline
            {
                break waiting;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let named: Vec<String> = waiting.iter().map(|w| w.named.english()).collect();
        let said: Vec<(&str, &WaitsFor)> = waiting
            .iter()
            .zip(&named)
            .map(|(w, named)| (named.as_str(), &w.waits_for))
            .collect();
        let copying = WaitsFor::Action(Words::as_written("/stick/dest/photos"));
        assert_eq!(
            said,
            [
                ("/stick/dest/Photos", &copying),
                ("/stick/dest/photos (copy)", &copying),
            ]
        );
        copy.opened();
        assert!(logged(&log, "ended /stick/dest/Photos"));
        assert!(logged(&log, "ended /stick/dest/photos (copy)"));

        // Behind a copy into the folder that waits its turn (for the
        // disk), a new folder beside it starts at once all the same.
        let first = Gate::new("/stick/a/one", true, false, &log);
        executor.execute(first.plan(), CancelToken::new());
        assert!(logged(&log, "began /stick/a/one"));
        let second = Gate::new("/stick/dest/videos", true, false, &log).settling();
        executor.execute(second.plan(), CancelToken::new());
        let new = Gate::new("/stick/dest/new", false, true, &log);
        let r = executor.execute_blocking(&new.plan(), &CancelToken::new());
        assert_eq!(r.applied, 1, "beside the copy waiting");
        assert!(!log.lock().iter().any(|l| l.contains("/stick/dest/videos")));
        first.opened();
        assert!(logged(&log, "began /stick/dest/videos"));
        second.opened();
        assert!(logged(&log, "ended /stick/dest/videos"));
    }

    /// What plans bring into a folder (ADR-135): a heavy one running, two
    /// waiting their turn behind it, each by its name there, in the order
    /// asked; nothing said of the folder above. One cancelled while it
    /// waits brings nothing from then on, and what a plan brought goes as
    /// its run ends.
    #[test]
    fn what_plans_bring_into_a_folder_waits_runs_and_goes() {
        use super::super::arriving::Arrives;
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let first = Gate::new("/stick/dest/it's one", true, false, &log);
        executor.execute(first.plan(), CancelToken::new());
        assert!(logged(&log, "began /stick/dest/it's one"));
        let second = Gate::new("/stick/dest/two", true, false, &log);
        executor.execute(second.plan(), CancelToken::new());
        let third = Gate::new("/stick/dest/three", true, true, &log);
        let cancel = CancelToken::new();
        executor.execute(third.plan(), cancel.clone());
        let dest = Path::new("/stick/dest");
        // What arrives there once it is as `wanted` says, names and states,
        // within a deadline: a run that ends starts the next on another
        // thread, so its names can be told before its state.
        let brought = |wanted: &[(&str, Arrives)]| {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let arriving = executor.arriving_in(dest);
                let now: Vec<(String, Arrives)> = arriving
                    .iter()
                    .map(|a| (a.arrival.name.to_string_lossy().into_owned(), a.state))
                    .collect();
                let met = now.len() == wanted.len()
                    && now
                        .iter()
                        .zip(wanted)
                        .all(|((name, state), (want, wants))| name == want && state == wants);
                if met || Instant::now() > deadline {
                    break arriving;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let arriving = brought(&[
            ("it's one", Arrives::Starting),
            ("two", Arrives::Waiting),
            ("three", Arrives::Waiting),
        ]);
        let states: Vec<Arrives> = arriving.iter().map(|a| a.state).collect();
        assert_eq!(
            states,
            [Arrives::Starting, Arrives::Waiting, Arrives::Waiting],
            "the first running, the others waiting"
        );
        let made = &arriving[0].arrival.like;
        assert_eq!(made.name, "it's one");
        assert!(!made.is_dir(), "a file made, as its step says");
        assert!(executor.arriving_in(Path::new("/stick")).is_empty());
        cancel.cancel();
        assert_eq!(executor.arriving_in(dest).len(), 2, "cancelled, at once");
        first.opened();
        let arriving = brought(&[("two", Arrives::Starting)]);
        assert_eq!(arriving.len(), 1);
        assert_eq!(arriving[0].state, Arrives::Starting, "the next one runs");
        second.opened();
        assert!(brought(&[]).is_empty(), "every run ended");
    }

    /// A copy that waits for a gate, as one under way.
    #[derive(Debug, Clone)]
    struct Copying {
        from: PathBuf,
        to: PathBuf,
        open: Arc<(parking_lot::Mutex<bool>, parking_lot::Condvar)>,
        log: Arc<parking_lot::Mutex<Vec<String>>>,
    }

    impl Operation for Copying {
        fn kind(&self) -> &'static str {
            "copying"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        fn describe(&self) -> Change {
            Change::Copy {
                from: self.from.clone(),
                to: self.to.clone(),
            }
        }
        fn check(&self, _: &StepContext) -> StepStatus {
            StepStatus::Pending { reversible: true }
        }
        fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
            self.log.lock().push(format!("began {}", self.to.display()));
            let mut open = self.open.0.lock();
            while !*open {
                self.open.1.wait(&mut open);
            }
            Ok(None)
        }
        fn clone_box(&self) -> Box<dyn Operation> {
            Box::new(self.clone())
        }
    }

    /// What a plan's item is made from is read on a worker, once, never
    /// on the plan's thread (ADR-135): a run begins its steps while the
    /// reading waits, its item its name alone until read, then as read.
    #[test]
    fn a_run_begins_while_what_it_brings_is_read_elsewhere() {
        use crate::entry::{Entry, EntryId, EntryKind, FileId, Provenance, Value, keys};
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let reading = Arc::new((parking_lot::Mutex::new(false), parking_lot::Condvar::new()));
        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let reader: Reader = {
            let (reading, reads) = (Arc::clone(&reading), Arc::clone(&reads));
            Arc::new(move |path: &Path| {
                reads.fetch_add(1, Ordering::SeqCst);
                let mut open = reading.0.lock();
                while !*open {
                    reading.1.wait(&mut open);
                }
                let mut e = Entry::new(
                    EntryId::at_path(FileId::new(1, 7), path),
                    path.file_name()?,
                    EntryKind::File,
                );
                e.metadata
                    .set(keys::SIZE, Value::UInt(3000), Provenance::Filesystem);
                Some(e)
            })
        };
        executor.set_reader(Some(reader));
        let gate = Arc::new((parking_lot::Mutex::new(false), parking_lot::Condvar::new()));
        let copy = Copying {
            from: PathBuf::from("/stick/from/it's big"),
            to: PathBuf::from("/stick/dest/it's big"),
            open: Arc::clone(&gate),
            log: Arc::clone(&log),
        };
        executor.execute(
            Plan::with_steps(Words::as_written("copy"), vec![Box::new(copy)]),
            CancelToken::new(),
        );
        assert!(
            logged(&log, "began /stick/dest/it's big"),
            "begun while its source is read"
        );
        let dest = Path::new("/stick/dest");
        let size = |executor: &Executor| {
            executor
                .arriving_in(dest)
                .first()
                .map(|a| a.arrival.like.metadata.value(keys::SIZE).cloned())
        };
        assert_eq!(size(&executor), Some(None), "its name alone until read");
        *reading.0.lock() = true;
        reading.1.notify_all();
        let deadline = Instant::now() + Duration::from_secs(5);
        while size(&executor) != Some(Some(Value::UInt(3000))) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            size(&executor),
            Some(Some(Value::UInt(3000))),
            "then as read"
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1, "read once");
        *gate.0.lock() = true;
        gate.1.notify_all();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !executor.arriving_in(dest).is_empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(executor.arriving_in(dest).is_empty(), "its run ended");
    }

    /// What a plan reaching a remote through a link (`~/tablet`) brings is
    /// read in that server's lane (ADR-077, ADR-135), the link named on a
    /// worker: a server that stopped answering holds its own lane, never
    /// the workers every folder shares.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_a_plan_brings_through_a_link_is_read_in_its_server_s_lane() {
        use crate::entry::{Entry, EntryId, EntryKind, FileId};
        let tmp = tempfile::tempdir().unwrap();
        let root = crate::os_path::canonical(tmp.path()).unwrap();
        let served = root.join("served");
        std::fs::create_dir(&served).unwrap();
        crate::fs::reach::pretend_remote(&served);
        let link = root.join("tablet");
        std::os::unix::fs::symlink(&served, &link).unwrap();
        let scheduler = Scheduler::new(2);
        let executor = Executor::new(scheduler.clone());
        let gate = || Arc::new((parking_lot::Mutex::new(false), parking_lot::Condvar::new()));
        let open = |gate: &Arc<(parking_lot::Mutex<bool>, parking_lot::Condvar)>| {
            *gate.0.lock() = true;
            gate.1.notify_all();
        };
        // The server's lane held, as by a read it waits on: begun before
        // the plan is asked, as of two jobs waiting the newest runs first.
        let held = gate();
        let (began, has_begun) = crossbeam_channel::bounded(1);
        scheduler.spawn_in(
            crate::fs::reach::of(&served).unwrap().lane(),
            Priority::Visible,
            "test.held",
            CancelToken::new(),
            {
                let held = Arc::clone(&held);
                move || {
                    began.send(()).ok();
                    let mut open = held.0.lock();
                    while !*open {
                        held.1.wait(&mut open);
                    }
                }
            },
        );
        has_begun.recv_timeout(Duration::from_secs(5)).unwrap();
        let reads = Arc::new(AtomicUsize::new(0));
        let reader: Reader = {
            let reads = Arc::clone(&reads);
            Arc::new(move |path: &Path| {
                reads.fetch_add(1, Ordering::SeqCst);
                Some(Entry::new(
                    EntryId::at_path(FileId::new(1, 7), path),
                    path.file_name()?,
                    EntryKind::File,
                ))
            })
        };
        executor.set_reader(Some(reader));
        let running = gate();
        let dest = root.join("here");
        let copy = Copying {
            from: link.join("it's a.txt"),
            to: dest.join("it's a.txt"),
            open: Arc::clone(&running),
            log: Arc::new(parking_lot::Mutex::new(Vec::new())),
        };
        executor.execute(
            Plan::with_steps(Words::as_written("copy"), vec![Box::new(copy)]),
            CancelToken::new(),
        );
        // What the shared workers were asked before this, done.
        let (done, after) = crossbeam_channel::bounded(1);
        scheduler.spawn_in(
            crate::scheduler::Lane::SHARED,
            Priority::Background,
            "test.after",
            CancelToken::new(),
            move || {
                done.send(()).ok();
            },
        );
        after.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            reads.load(Ordering::SeqCst),
            0,
            "waits in its server's lane"
        );
        open(&held);
        let deadline = Instant::now() + Duration::from_secs(5);
        while reads.load(Ordering::SeqCst) == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(reads.load(Ordering::SeqCst), 1, "then read, once");
        open(&running);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !executor.arriving_in(&dest).is_empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(executor.arriving_in(&dest).is_empty(), "its run ended");
    }

    /// What an undo brings back into a folder arrives as a plan's does
    /// (ADR-135), and goes as its run ends.
    #[test]
    fn what_an_undo_brings_back_arrives_and_goes() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let held = Arc::new((parking_lot::Mutex::new(false), parking_lot::Condvar::new()));
        let made = Gate::new("/stick/back/it's here", true, true, &log).undo_held(&held);
        let r = executor.execute_blocking(&made.plan(), &CancelToken::new());
        assert_eq!(r.applied, 1);
        assert!(executor.undo(CancelToken::new()).is_some());
        assert!(logged(&log, "undid /stick/back/it's here"));
        let dest = Path::new("/stick/back");
        let names: Vec<String> = executor
            .arriving_in(dest)
            .iter()
            .map(|a| a.arrival.name.to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["it's here"]);
        *held.0.lock() = true;
        held.1.notify_all();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !executor.arriving_in(dest).is_empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(executor.arriving_in(dest).is_empty(), "its run ended");
    }

    /// Heavy plans on two servers run at once; on one, they take turns
    /// (ADR-079: one heavy action a channel).
    #[cfg(target_os = "linux")]
    #[test]
    fn heavy_plans_on_two_channels_run_at_once_and_on_one_take_turns() {
        crate::fs::reach::pretend_remote(Path::new("/servers/one"));
        crate::fs::reach::pretend_remote(Path::new("/servers/two"));
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let up = Gate::new("/servers/one/photos", true, false, &log);
        executor.execute(up.plan(), CancelToken::new());
        assert!(logged(&log, "began /servers/one/photos"));
        let other = Gate::new("/servers/two/music", true, true, &log);
        let r = executor.execute_blocking(&other.plan(), &CancelToken::new());
        assert_eq!(r.applied, 1, "beside, on another server");
        let same = Gate::new("/servers/one/videos", true, true, &log);
        executor.execute(same.plan(), CancelToken::new());
        std::thread::sleep(Duration::from_millis(100));
        assert!(!log.lock().iter().any(|l| l == "began /servers/one/videos"));
        up.opened();
        assert!(logged(&log, "ended /servers/one/videos"));
    }

    /// What waits says what for: one that meets a running plan names it;
    /// a heavy one on the same server says the server (ADR-079, 12).
    #[cfg(target_os = "linux")]
    #[test]
    fn what_waits_says_what_it_waits_for() {
        crate::fs::reach::pretend_remote(Path::new("/servers/one"));
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let up = Gate::new("/servers/one/a/photos", true, false, &log);
        executor.execute(up.plan(), CancelToken::new());
        assert!(logged(&log, "began /servers/one/a/photos"));
        let inside = Gate::new("/servers/one/a/photos/it's 1.jpg", false, true, &log);
        executor.execute(inside.plan(), CancelToken::new());
        let other = Gate::new("/servers/one/b/videos", true, true, &log);
        executor.execute(other.plan(), CancelToken::new());
        let deadline = Instant::now() + Duration::from_secs(5);
        let waiting = loop {
            let waiting = executor.waiting();
            if waiting.iter().all(|w| w.waits_for != WaitsFor::Starting)
                || Instant::now() > deadline
            {
                break waiting;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let named: Vec<String> = waiting.iter().map(|w| w.named.english()).collect();
        let said: Vec<(&str, &WaitsFor)> = waiting
            .iter()
            .zip(&named)
            .map(|(w, named)| (named.as_str(), &w.waits_for))
            .collect();
        assert_eq!(
            said,
            [
                (
                    "/servers/one/a/photos/it's 1.jpg",
                    &WaitsFor::Action(Words::as_written("/servers/one/a/photos")),
                ),
                ("/servers/one/b/videos", &WaitsFor::Server),
            ]
        );
        assert!(waiting[0].asked < waiting[1].asked, "in the order asked");
        up.opened();
        assert!(logged(&log, "ended /servers/one/b/videos"));
    }

    /// An action waiting its turn, cancelled, ends at once without waiting
    /// for what it waited for: a plan says it was cancelled, having done
    /// nothing; an undo leaves its entry, which a later Undo takes. What
    /// else waits goes on waiting, then runs.
    #[test]
    fn an_action_waiting_its_turn_is_cancelled_at_once() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let copy = Gate::new("/stick/photos", true, false, &log);
        executor.execute(copy.plan(), CancelToken::new());
        assert!(logged(&log, "began /stick/photos"));
        let first = Gate::new("/stick/photos/it's 2026", false, true, &log);
        let first = first.plan();
        let first_id = first.id;
        executor.execute(first, CancelToken::new());
        let second = Gate::new("/stick/photos/2027", false, true, &log);
        executor.execute(second.plan(), CancelToken::new());
        assert!(
            executor.undo(CancelToken::new()).is_some(),
            "an undo waits for the copy"
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        let waiting = loop {
            let waiting = executor.waiting();
            if waiting.len() == 3 && waiting.iter().all(|w| w.waits_for != WaitsFor::Starting)
                || Instant::now() > deadline
            {
                break waiting;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let named: Vec<String> = waiting.iter().map(|w| w.named.english()).collect();
        assert_eq!(
            named,
            ["/stick/photos/it's 2026", "/stick/photos/2027", "undo"]
        );
        executor.events().try_iter().for_each(drop);

        // The first: it says it was cancelled, while the copy still runs.
        assert!(executor.cancel_waiting(waiting[0].asked));
        assert!(!executor.cancel_waiting(waiting[0].asked), "once");
        let seen = events_until(
            &executor,
            |e| matches!(e, ExecEvent::Finished { plan, .. } if *plan == first_id),
        );
        assert!(seen.iter().any(|e| matches!(
            e,
            ExecEvent::Finished { plan, applied: 0, cancelled: true, .. } if *plan == first_id
        )));
        // The undo: it ends without a word.
        assert!(executor.cancel_waiting(waiting[2].asked));
        let deadline = Instant::now() + Duration::from_secs(5);
        while executor.queued() != 1 || executor.waiting().len() != 1 {
            assert!(Instant::now() < deadline, "{:?}", executor.waiting());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(executor.waiting()[0].named.english(), "/stick/photos/2027");
        assert!(!log.lock().iter().any(|l| l.contains("2026")));

        copy.opened();
        assert!(logged(&log, "ended /stick/photos/2027"));
        assert!(!log.lock().iter().any(|l| l.contains("2026")), "never ran");
        assert!(
            !log.lock().iter().any(|l| l.starts_with("undid")),
            "never ran"
        );
        // The copy's entry is still there for Undo, under the latest.
        let undone = executor.undo_blocking(&CancelToken::new()).unwrap();
        assert_eq!(undone.applied, 1);
        let undone = executor.undo_blocking(&CancelToken::new()).unwrap();
        assert_eq!(undone.applied, 1);
        assert!(logged(&log, "undid /stick/photos"));
    }

    /// Once the last plan running is let go of, whoever waits for nothing
    /// to run is woken, and finds nothing running: its end, told while it
    /// was still among those started, is never the last word (ADR-115).
    #[test]
    fn the_executor_wakes_once_nothing_runs() {
        let executor = Executor::new(Scheduler::new(1));
        let seen: Arc<parking_lot::Mutex<Vec<bool>>> = Arc::default();
        let me = Arc::downgrade(&executor);
        let heard = Arc::clone(&seen);
        executor.set_waker(Some(Arc::new(move || {
            if let Some(executor) = me.upgrade() {
                heard.lock().push(executor.busy_or_waiting());
            }
        })));
        let applied = Arc::new(AtomicUsize::new(0));
        let probe = Probe {
            applied: Arc::clone(&applied),
            conflict: false,
        };
        executor.execute(
            Plan::with_steps(Words::as_written("probe"), vec![Box::new(probe)]),
            CancelToken::new(),
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while seen.lock().last() != Some(&false) {
            assert!(Instant::now() < deadline, "{:?}", seen.lock());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(applied.load(Ordering::SeqCst), 1);
        assert!(!executor.busy_or_waiting());
    }

    /// Cancel all cancels at once what waits its turn when asked, each
    /// once, nothing that runs, and says how many it cancelled.
    #[test]
    fn what_waits_is_cancelled_all_at_once() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let copy = Gate::new("/stick/photos", true, false, &log);
        let plan = copy.plan();
        let copy_id = plan.id;
        executor.execute(plan, CancelToken::new());
        assert!(logged(&log, "began /stick/photos"));
        let waiting: Vec<Gate> = (0..3)
            .map(|i| Gate::new(&format!("/stick/photos/it's {i}"), false, true, &log))
            .collect();
        for gate in &waiting {
            executor.execute(gate.plan(), CancelToken::new());
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while executor.waiting().len() < 3 {
            assert!(Instant::now() < deadline, "{:?}", executor.waiting());
            std::thread::sleep(Duration::from_millis(5));
        }
        let asked: Vec<u64> = executor.waiting().iter().map(|w| w.asked).collect();
        assert_eq!(executor.cancel_waiting_all(&asked), 3);
        assert_eq!(executor.cancel_waiting_all(&asked), 0, "once");
        while executor.queued() > 0 || !executor.waiting().is_empty() {
            assert!(Instant::now() < deadline, "{:?}", executor.waiting());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(executor.transfer(copy_id).is_some(), "what runs runs on");
        copy.opened();
        assert!(logged(&log, "ended /stick/photos"));
        assert!(!log.lock().iter().any(|l| l.contains("it's")), "never ran");
    }

    /// A stopped plan that goes on by itself is under way throughout: while
    /// it waits for its server, taken out to be retried, and queued, never
    /// out of all three, as `is_busy` and `waits_for_server` asked apart
    /// may find it (ADR-115).
    #[test]
    fn a_plan_going_on_by_itself_is_under_way_as_it_is_handed_over() {
        let executor = Executor::new(Scheduler::new(1));
        assert!(!executor.busy_or_waiting());
        let rest = Plan::new(Words::as_written("copy “it's a.bin” to the server"));
        let plan = rest.id;
        let waits = Waits {
            server: None,
            down: true,
            tries: 0,
        };
        executor.stash(plan, 1, plan, rest, (None, Went::default()), waits);
        assert!(executor.waits_for_server(plan) && executor.busy_or_waiting());
        let (work, handing) = executor
            .taken_to_retry(plan, true, |waits| Waits {
                down: false,
                ..waits
            })
            .unwrap();
        assert!(!executor.waits_for_server(plan));
        assert!(
            executor.busy_or_waiting() && executor.is_busy(),
            "handed over"
        );
        let cancel = CancelToken::new();
        executor.enqueue(work, cancel.clone(), None);
        drop(handing);
        assert!(executor.busy_or_waiting(), "queued");
        cancel.cancel();
        executor.dispatch();
        let deadline = Instant::now() + Duration::from_secs(5);
        while executor.busy_or_waiting() {
            assert!(Instant::now() < deadline, "it ends");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A plan run to its end blocking is answered once it no longer runs:
    /// what is asked next (Disconnect, Eject) finds it gone, however busy
    /// the machine (a test disconnecting a mount right after a move there
    /// was refused under the release's load, 2026-11-27).
    #[test]
    fn a_blocking_run_is_answered_once_it_runs_no_more() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        for n in 0..50 {
            let path = format!("/disk/notes/{n}.txt");
            let rename = Gate::new(&path, false, true, &log);
            executor.execute_blocking(&rename.plan(), &CancelToken::new());
            assert!(
                executor.under_way_in(Path::new("/disk")).is_empty(),
                "run {n}"
            );
            assert!(!executor.runs_in(Path::new("/disk")), "run {n}");
        }
    }

    /// What a mount's Eject would cut: the actions under way there, by
    /// what they are called; not one elsewhere, nor one cancelled that
    /// still waits there.
    #[test]
    fn the_actions_under_way_in_a_tree_are_named() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let up = Gate::new("/servers/one/photos", false, false, &log);
        let cancel = CancelToken::new();
        executor.execute(up.plan(), cancel.clone());
        assert!(logged(&log, "began /servers/one/photos"));
        let one = Path::new("/servers/one");
        assert_eq!(
            executor
                .under_way_in(one)
                .iter()
                .map(Words::english)
                .collect::<Vec<_>>(),
            ["/servers/one/photos"]
        );
        assert_eq!(
            executor
                .under_way_in(Path::new("/servers/one/photos"))
                .len(),
            1
        );
        assert!(executor.under_way_in(Path::new("/servers/two")).is_empty());
        assert!(executor.under_way_in(Path::new("/servers/on")).is_empty());
        cancel.cancel();
        assert!(executor.under_way_in(one).is_empty(), "given up on");
        up.opened();
        assert!(logged(&log, "ended /servers/one/photos"));
    }

    /// Undo takes the last plan asked: one ended, beside a heavy plan it
    /// shares nothing with; then the heavy one, once it ends.
    #[test]
    fn undo_takes_the_last_asked_and_waits_for_it_while_it_runs() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let copy = Gate::new("/stick/photos", true, false, &log);
        executor.execute(copy.plan(), CancelToken::new());
        assert!(logged(&log, "began /stick/photos"));
        let rename = Gate::new("/disk/notes/a.txt", false, true, &log);
        executor.execute_blocking(&rename.plan(), &CancelToken::new());
        assert_eq!(
            executor.undo_target(),
            Some((Words::as_written("/disk/notes/a.txt"), false)),
            "the last asked, ended"
        );
        let undone = executor.undo_blocking(&CancelToken::new()).unwrap();
        assert_eq!(undone.applied, 1);
        assert!(logged(&log, "undid /disk/notes/a.txt"));
        assert!(
            !log.lock().iter().any(|l| l == "ended /stick/photos"),
            "beside the copy"
        );
        // The copy is the latest now: Undo waits for it.
        assert_eq!(
            executor.undo_target(),
            Some((Words::as_written("/stick/photos"), true))
        );
        assert!(executor.undo(CancelToken::new()).is_some());
        std::thread::sleep(Duration::from_millis(100));
        assert!(!log.lock().iter().any(|l| l == "undid /stick/photos"));
        copy.opened();
        assert!(logged(&log, "undid /stick/photos"));
    }

    /// Undo of a plan named (a toast's) takes back that plan, not the last
    /// asked, when nothing asked after it touched what it did, and waits
    /// for it while it runs; else it takes nothing back and says what did,
    /// asked after it in the history or running.
    #[test]
    fn undo_of_a_plan_named_takes_it_back_alone_or_says_why_not() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let copy = Gate::new("/stick/photos", true, true, &log).plan();
        executor.execute_blocking(&copy, &CancelToken::new());
        let rename = Gate::new("/disk/notes/it’s a.txt", false, true, &log).plan();
        executor.execute_blocking(&rename, &CancelToken::new());
        let r = executor
            .undo_of_blocking(copy.id, &CancelToken::new())
            .unwrap();
        assert_eq!((r.applied, r.error), (1, None));
        assert!(logged(&log, "undid /stick/photos"));
        assert_eq!(executor.undo_titles(), ["/disk/notes/it’s a.txt"]);
        let r = executor
            .undo_of_blocking(copy.id, &CancelToken::new())
            .unwrap();
        let error = r.error.map(|e| e.english()).unwrap_or_default();
        assert!(error.contains("undone already"), "{error}");

        // The folder it renamed in, made again after it.
        let folder = Gate::new("/disk/notes", false, true, &log).plan();
        executor.execute_blocking(&folder, &CancelToken::new());
        let r = executor
            .undo_of_blocking(rename.id, &CancelToken::new())
            .unwrap();
        let error = r.error.map(|e| e.english()).unwrap_or_default();
        assert_eq!(r.applied, 0);
        assert!(
            error.contains("“/disk/notes”, asked after it, touched what it did"),
            "{error}"
        );
        // Running after it, in what it made.
        let inside = Gate::new("/disk/notes/later", true, false, &log);
        let later = inside.plan();
        let later_id = later.id;
        executor.execute(later, CancelToken::new());
        assert!(logged(&log, "began /disk/notes/later"));
        let r = executor
            .undo_of_blocking(folder.id, &CancelToken::new())
            .unwrap();
        let error = r.error.map(|e| e.english()).unwrap_or_default();
        assert!(error.contains("asked after it and running now"), "{error}");
        assert!(!log.lock().iter().any(|l| l.starts_with("undid /disk")));
        // Itself running: taken back once it ends.
        executor.undo_of(later_id, CancelToken::new());
        std::thread::sleep(Duration::from_millis(100));
        assert!(!log.lock().iter().any(|l| l == "undid /disk/notes/later"));
        inside.opened();
        assert!(logged(&log, "undid /disk/notes/later"));
    }

    /// An undo or a redo asked hands its asker the id its run goes by,
    /// taken back or refused alike: the window follows its own runs by it,
    /// never another's.
    #[test]
    fn an_undo_asked_is_told_by_the_id_it_was_handed() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let rename = Gate::new("/disk/notes/l'été.txt", false, true, &log).plan();
        executor.execute_blocking(&rename, &CancelToken::new());
        executor.events().try_iter().for_each(drop);
        let ended = |id: PlanId| move |e: &ExecEvent| matches!(e, ExecEvent::Finished { plan, .. } if *plan == id);
        let started = |seen: &[ExecEvent], id: PlanId, kind: RunKind| {
            seen.iter().any(|e| {
                matches!(e, ExecEvent::Started { plan, run, .. } if *plan == id && *run == kind)
            })
        };
        let undo = executor
            .undo(CancelToken::new())
            .expect("something to undo");
        let seen = events_until(&executor, ended(undo));
        assert!(started(&seen, undo, RunKind::Undo));
        assert!(logged(&log, "undid /disk/notes/l'été.txt"));
        // Undone already: refused, by the id it was handed.
        let refused = executor.undo_of(rename.id, CancelToken::new());
        let seen = events_until(&executor, ended(refused));
        assert!(started(&seen, refused, RunKind::Undo));
        assert!(seen.iter().any(|e| matches!(
            e,
            ExecEvent::Finished { plan, error: Some(_), .. } if *plan == refused
        )));
        let redo = executor
            .redo(CancelToken::new())
            .expect("something to redo");
        let seen = events_until(&executor, ended(redo));
        assert!(started(&seen, redo, RunKind::Redo));
        assert!(
            [undo, refused, redo].iter().all(|id| *id != rename.id),
            "each run its own"
        );
    }

    /// A run that never begins is told an end all the same, unsaid: a
    /// redo asked while a plan runs, finding nothing to redo at its turn,
    /// and an undo cancelled before its turn, each `Finished` alone, so
    /// that what holds its id lets it go.
    #[test]
    fn a_run_that_never_begins_is_told_its_end() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let ended = |id: PlanId| move |e: &ExecEvent| matches!(e, ExecEvent::Finished { plan, .. } if *plan == id);
        let began = |seen: &[ExecEvent], id: PlanId| {
            seen.iter()
                .any(|e| matches!(e, ExecEvent::Started { plan, .. } if *plan == id))
        };
        let running = Gate::new("/disk/notes/später", true, false, &log);
        executor.execute(running.plan(), CancelToken::new());
        assert!(logged(&log, "began /disk/notes/später"));
        let redo = executor
            .redo(CancelToken::new())
            .expect("asked while a plan runs");
        let seen = events_until(&executor, ended(redo));
        assert!(!began(&seen, redo), "nothing began, nothing is said");
        assert!(matches!(
            seen.last(),
            Some(ExecEvent::Finished {
                error: Some(_),
                cancelled: false,
                ..
            })
        ));
        running.opened();

        let rename = Gate::new("/disk/notes/l'été.txt", false, true, &log).plan();
        executor.execute_blocking(&rename, &CancelToken::new());
        let cancel = CancelToken::new();
        cancel.cancel();
        let undo = executor.undo(cancel).expect("something to undo");
        let seen = events_until(&executor, ended(undo));
        assert!(!began(&seen, undo));
        assert!(matches!(
            seen.last(),
            Some(ExecEvent::Finished {
                cancelled: true,
                ..
            })
        ));
        assert!(
            !log.lock()
                .iter()
                .any(|l| l == "undid /disk/notes/l'été.txt")
        );
    }

    /// The history says what each Undo can do (ADR-079, 13): alone, or
    /// after the action that touched what it did, which it names; Undo
    /// with what came after takes that one first, then it; an undone
    /// one's Redo waits for the one undone after it that touched the
    /// same; what runs after an entry and touches what it did holds its
    /// Undo, and its chain.
    #[test]
    fn the_history_says_what_each_undo_can_do_and_takes_what_came_after() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let run = |path: &str| {
            let plan = Gate::new(path, false, true, &log).plan();
            let r = executor.execute_blocking(&plan, &CancelToken::new());
            assert_eq!((r.applied, r.error), (1, None), "{path}");
        };
        run("/stick/photos");
        run("/disk/notes/it’s a.txt");
        // The folder the rename was in, made again after it.
        run("/disk/notes");
        let rows = |executor: &Executor| executor.history().rows;
        let h = rows(&executor);
        let titles: Vec<String> = h.iter().map(|r| r.title.english()).collect();
        assert_eq!(
            titles,
            ["/disk/notes", "/disk/notes/it’s a.txt", "/stick/photos"]
        );
        let (folder, rename, copy) = (h[0].entry, h[1].entry, h[2].entry);
        assert_eq!((h[0].state, &h[0].can), (Done::Done, &Can::Now));
        assert_eq!(
            h[1].can,
            Can::After {
                entry: folder,
                title: Words::as_written("/disk/notes"),
                since: Since::Done
            }
        );
        assert_eq!(h[1].with, [folder]);
        assert_eq!((&h[2].can, h[2].with.is_empty()), (&Can::Now, true));
        let r = executor
            .undo_entry_blocking(rename, &CancelToken::new())
            .unwrap();
        let error = r.error.map(|e| e.english()).unwrap_or_default();
        assert!(
            error.contains("cannot be undone alone: “/disk/notes”, asked after it"),
            "{error}"
        );

        // With what came after: the folder first, then the rename.
        let version = executor.history_version();
        assert_eq!(executor.with_after(rename), [folder, rename]);
        assert_eq!(
            executor.undo_with_after(rename, &CancelToken::new()).len(),
            2
        );
        assert!(logged(&log, "undid /disk/notes/it’s a.txt"));
        let undid: Vec<String> = log
            .lock()
            .iter()
            .filter(|l| l.starts_with("undid"))
            .cloned()
            .collect();
        assert_eq!(undid, ["undid /disk/notes", "undid /disk/notes/it’s a.txt"]);
        let deadline = Instant::now() + Duration::from_secs(5);
        while executor.is_busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_ne!(executor.history_version(), version);
        let h = rows(&executor);
        assert_eq!(
            h.iter().map(|r| r.state).collect::<Vec<_>>(),
            [Done::Undone, Done::Undone, Done::Done]
        );
        // Undone first, the folder is put back once the rename is.
        assert_eq!(
            h[0].can,
            Can::After {
                entry: rename,
                title: Words::as_written("/disk/notes/it’s a.txt"),
                since: Since::Undone
            }
        );
        assert_eq!(h[1].can, Can::Now);
        let r = executor
            .redo_entry_blocking(folder, &CancelToken::new())
            .unwrap();
        let error = r.error.map(|e| e.english()).unwrap_or_default();
        assert!(error.contains("cannot be redone alone"), "{error}");
        for entry in [rename, folder] {
            let r = executor
                .redo_entry_blocking(entry, &CancelToken::new())
                .unwrap();
            assert_eq!(r.error, None);
        }
        let h = rows(&executor);
        assert_eq!(
            h.iter().map(|r| r.entry).collect::<Vec<_>>(),
            [folder, rename, copy]
        );
        assert!(h.iter().all(|r| r.state == Done::Done));
        assert_eq!(h[1].with, [folder]);

        // Running after the folder, in it: its Undo waits, and the
        // rename's chain with it.
        let inside = Gate::new("/disk/notes/later", false, false, &log);
        executor.execute(inside.plan(), CancelToken::new());
        assert!(logged(&log, "began /disk/notes/later"));
        let h = rows(&executor);
        assert_eq!(h[0].title.english(), "/disk/notes/later");
        assert_eq!((h[0].state, &h[0].can), (Done::Running, &Can::OnceEnded));
        assert!(matches!(
            &h[1].can,
            Can::After { since: Since::Running, title, .. } if title.english() == "/disk/notes/later"
        ));
        assert!(h[2].with.is_empty(), "a chain through what runs waits");
        assert_eq!(h[3].can, Can::Now, "the copy shares nothing with it");
        inside.opened();
        assert!(logged(&log, "ended /disk/notes/later"));
    }

    /// What waits is listed as plan ids alone, each with whether it
    /// counts (ADR-114): one waiting behind another that writes where it
    /// writes is listed, a single heavy step counting once what it touches
    /// is worked out, a single rename never; neither once it started.
    #[test]
    fn what_waits_is_listed_by_its_plans() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let first = Gate::new("/disk/a", true, false, &log);
        executor.execute(first.plan(), CancelToken::new());
        assert!(logged(&log, "began /disk/a"));
        let heavy = Gate::new("/disk/a/it’s b", true, true, &log).plan();
        let light = Gate::new("/disk/a/c", false, true, &log).plan();
        let (heavy_id, light_id) = (heavy.id, light.id);
        executor.execute(heavy, CancelToken::new());
        executor.execute(light, CancelToken::new());
        let deadline = Instant::now() + Duration::from_secs(5);
        // A single heavy step counts once what it touches is worked out.
        let mut plans = executor.waiting_plans();
        while !plans.contains(&(heavy_id, true)) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            plans = executor.waiting_plans();
        }
        assert!(plans.contains(&(heavy_id, true)), "{plans:?}");
        assert!(plans.contains(&(light_id, false)), "{plans:?}");
        first.opened();
        // Each is told started before its step begins: the light one may
        // end while the heavy one waits for a worker, listed still.
        assert!(logged(&log, "ended /disk/a/c"));
        assert!(logged(&log, "ended /disk/a/it’s b"));
        assert!(executor.waiting_plans().is_empty());
    }

    /// An entry joins the history having been compared with each other
    /// once, and leaves it named by none: undone alone, the entries
    /// before it that it blocked are free.
    #[test]
    fn an_entry_undone_no_longer_blocks_the_ones_before_it() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        for path in ["/disk/a/it’s 1", "/disk/a", "/disk/b"] {
            let plan = Gate::new(path, false, true, &log).plan();
            executor.execute_blocking(&plan, &CancelToken::new());
        }
        let h = executor.history().rows;
        let (b, a, one) = (h[0].entry, h[1].entry, h[2].entry);
        assert_eq!(h[0].can, Can::Now);
        assert_eq!(h[1].can, Can::Now);
        assert!(matches!(h[2].can, Can::After { entry, .. } if entry == a));
        let r = executor
            .undo_entry_blocking(a, &CancelToken::new())
            .unwrap();
        assert_eq!(r.error, None);
        let h = executor.history().rows;
        let can = |entry: u64| h.iter().find(|r| r.entry == entry).map(|r| r.can.clone());
        assert_eq!(can(one), Some(Can::Now));
        assert_eq!(can(b), Some(Can::Now));
        let r = executor
            .undo_entry_blocking(one, &CancelToken::new())
            .unwrap();
        assert_eq!(r.error, None);
        assert_eq!(executor.undo_titles(), ["/disk/b"]);
    }

    /// What started and is not told so yet still counts as waiting, once:
    /// the strip never shows nothing between an action admitted and its
    /// `Started`, nor counts it twice.
    #[test]
    fn what_started_counts_as_waiting_until_it_is_told() {
        let begun = |seq: u64, counts: bool, told: bool| Begun {
            seq,
            plan: None,
            joins: None,
            title: None,
            by_itself: false,
            named: Words::as_written(""),
            footprint: Arc::default(),
            exact: None,
            meets: None,
            ended: false,
            counts,
            told,
            adds: Direction::Undo,
            target: None,
            cancel: CancelToken::new(),
            asking: None,
        };
        let lane = Lane {
            started: vec![
                begun(1, true, false),
                begun(2, true, true),
                begun(3, false, false),
            ],
            ..Lane::default()
        };
        assert_eq!(lane.waiting_count(), 1);
        lane.started[0].cancel.cancel();
        assert_eq!(lane.waiting_count(), 0);
    }

    /// Nothing takes an entry back alone while one after it that touched
    /// what it did stays (ADR-079, 9 and 13), and Undo with what came after
    /// stops once one of its undos does not go: the newest of the chain is
    /// listed as being undone, holding those before it; a plain Undo asked
    /// meanwhile waits for it, and, that undo cancelled, takes it again,
    /// never the one before it; the rest of the chain does nothing, its
    /// last saying why, once.
    #[test]
    fn an_entry_is_never_undone_alone_while_what_blocks_it_stays() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let run = |plan: &Plan| {
            let r = executor.execute_blocking(plan, &CancelToken::new());
            assert_eq!(
                (
                    r.applied > 0,
                    r.error.as_ref().map(Words::english).as_deref()
                ),
                (true, None),
                "{}",
                plan.title.english()
            );
        };
        run(&Gate::new("/disk/notes/x/it’s a.txt", false, true, &log).plan());
        run(&Gate::new("/disk/notes/x", false, true, &log).plan());
        // Two steps, the undo of its second (taken back first) waiting.
        let held = Arc::new((parking_lot::Mutex::new(false), parking_lot::Condvar::new()));
        run(&Plan::with_steps(
            Words::as_written("/disk/notes"),
            vec![
                Box::new(Gate::new("/disk/notes", false, true, &log)) as Box<dyn Operation>,
                Box::new(Gate::new("/disk/notes/y", false, true, &log).undo_held(&held)),
            ],
        ));
        let h = executor.history().rows;
        let (c, b, a) = (h[0].entry, h[1].entry, h[2].entry);
        assert_eq!(h[2].with, [c, b]);
        assert_eq!(executor.with_after(a), [c, b, a]);
        let _ = executor.events().try_iter().count();
        assert_eq!(executor.undo_with_after(a, &CancelToken::new()).len(), 3);
        assert!(logged(&log, "undid /disk/notes/y"));
        // Being undone, it stays listed, and holds the others by its undo.
        let h = executor.history().rows;
        assert_eq!(h[0].can, Can::Going);
        assert!(matches!(
            &h[1].can,
            Can::After { entry, since: Since::Running, title } if *entry == c && title.english() == "undo /disk/notes"
        ));
        assert!(
            h[2].with.is_empty(),
            "a chain through one being undone waits"
        );
        // A plain Undo meanwhile, then the chain's first undo cancelled.
        assert!(executor.undo(CancelToken::new()).is_some());
        let undoing = executor
            .running()
            .into_iter()
            .find(|r| r.title.english() == "undo /disk/notes")
            .expect("its undo runs");
        assert!(executor.cancel(undoing.plan));
        *held.0.lock() = true;
        held.1.notify_all();
        let deadline = Instant::now() + Duration::from_secs(5);
        while executor.is_busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!executor.is_busy());
        // The plain Undo took the newest again; the others stay.
        let undid: Vec<String> = log
            .lock()
            .iter()
            .filter(|l| l.starts_with("undid"))
            .cloned()
            .collect();
        assert_eq!(
            undid,
            [
                "undid /disk/notes/y",
                "undid /disk/notes/y",
                "undid /disk/notes"
            ]
        );
        assert_eq!(
            executor.undo_titles(),
            ["/disk/notes/x/it’s a.txt", "/disk/notes/x"]
        );
        // The chain said once why the rest did not go.
        let refused: Vec<String> = executor
            .events()
            .try_iter()
            .filter_map(|e| match e {
                ExecEvent::Finished {
                    error: Some(error), ..
                } => Some(error.english()),
                _ => None,
            })
            .filter(|error| error.contains("was not undone"))
            .collect();
        assert_eq!(
            refused,
            ["“/disk/notes/x/it’s a.txt” was not undone: “undo /disk/notes” was cancelled"]
        );
    }

    /// What the history keeps of a large action, widened, holds only that
    /// action's own Undo more often, never an earlier one's (ADR-079, 13):
    /// a file renamed in a folder and a folder made there are taken back
    /// alone after 250 files copied into it, the copy compared whole as
    /// it runs and as it joins, though what its entry keeps meets them.
    #[test]
    fn a_large_action_widened_never_holds_an_earlier_one() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        // Names a Mac compares too: one not ASCII may be any name of its
        // folder there, which the copy's meet (`footprint`'s names test).
        let rename = Plan::with_steps(
            Words::as_written("rename"),
            vec![
                Box::new(Gate::new("/disk/photos/it's a.jpg", false, true, &log))
                    as Box<dyn Operation>,
                Box::new(Gate::new("/disk/photos/b.jpg", false, true, &log)),
            ],
        );
        executor.execute_blocking(&rename, &CancelToken::new());
        let folder = Gate::new("/disk/photos/new folder", false, true, &log).plan();
        executor.execute_blocking(&folder, &CancelToken::new());
        let first = Gate::new("/disk/photos/copied 0.jpg", false, false, &log).settling();
        let mut steps: Vec<Box<dyn Operation>> = vec![Box::new(first.clone())];
        steps.extend((1..250).map(|n| {
            Box::new(
                Gate::new(&format!("/disk/photos/copied {n}.jpg"), false, true, &log).settling(),
            ) as Box<dyn Operation>
        }));
        executor.execute(
            Plan::with_steps(Words::as_written("copy"), steps),
            CancelToken::new(),
        );
        assert!(logged(&log, "began /disk/photos/copied 0.jpg"));
        let free = |executor: &Executor| {
            let h = executor.history().rows;
            ["rename", "/disk/photos/new folder"].map(|title| {
                h.iter()
                    .find(|r| r.title.english() == title)
                    .map(|r| r.can.clone())
            })
        };
        // Running, compared whole: it holds neither (once worked out).
        let deadline = Instant::now() + Duration::from_secs(5);
        while free(&executor) != [Some(Can::Now), Some(Can::Now)] {
            assert!(Instant::now() < deadline, "{:?}", executor.history().rows);
            std::thread::sleep(Duration::from_millis(5));
        }
        first.opened();
        let deadline = Instant::now() + Duration::from_secs(5);
        while executor.is_busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(free(&executor), [Some(Can::Now), Some(Can::Now)]);
        // What its entry keeps is widened: it meets them.
        {
            let journal = executor.journal.lock();
            let kept = |title: &str| {
                let entry = journal
                    .undo
                    .iter()
                    .find(|e| e.title.english() == title)
                    .unwrap();
                Arc::clone(&entry.touched)
            };
            assert!(kept("copy").conflicts(&kept("rename")));
            assert!(kept("copy").conflicts(&kept("/disk/photos/new folder")));
        }
        for title in ["rename", "/disk/photos/new folder"] {
            let entry = executor
                .history()
                .rows
                .iter()
                .find(|r| r.title.english() == title)
                .unwrap()
                .entry;
            let r = executor
                .undo_entry_blocking(entry, &CancelToken::new())
                .unwrap();
            assert_eq!(r.error, None, "{title}");
        }
        assert_eq!(executor.undo_titles(), ["copy"]);
    }

    /// What runs or waits holds the Undo of the entries before it that its
    /// footprint meets, worked out as it is measured, and as an entry
    /// joins after it (ADR-079, 13): the history compares nothing.
    #[test]
    fn what_runs_or_waits_holds_what_it_touched_as_worked_out_ahead() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let done = Gate::new("/disk/a/it’s 1", false, true, &log).plan();
        executor.execute_blocking(&done, &CancelToken::new());
        // Running when the next is asked, which touches it: that one waits,
        // its entries met worked out before this one's entry joins.
        let first = Gate::new("/disk/c", false, false, &log);
        executor.execute(first.plan(), CancelToken::new());
        assert!(logged(&log, "began /disk/c"));
        let next = Gate::new("/disk/c", false, false, &log);
        executor.execute(next.plan(), CancelToken::new());
        // Until the one waiting is measured, it is taken to touch it all.
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let h = executor.history().rows;
            if h.len() == 3 && h[2].can == Can::Now {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "nothing under way touches it: {h:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        first.opened();
        assert!(logged(&log, "began /disk/c") && logged(&log, "ended /disk/c"));
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let h = executor.history().rows;
            let joined = h
                .iter()
                .find(|r| r.title.english() == "/disk/c" && r.state == Done::Done);
            if let Some(row) = joined {
                // The entry joined after the one waiting was measured:
                // noted on it as it joined.
                assert!(
                    matches!(&row.can, Can::After { title, .. } if title.english() == "/disk/c"),
                    "{row:?}"
                );
                break;
            }
            assert!(Instant::now() < deadline, "{h:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
        next.opened();
        let deadline = Instant::now() + Duration::from_secs(5);
        while executor.is_busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        let h = executor.history().rows;
        let entries: HashSet<u64> = h.iter().map(|r| r.entry).collect();
        assert_eq!(entries.len(), h.len(), "each entry once: {h:?}");
        assert_eq!(h[0].can, Can::Now);
    }

    /// The history's rows from what is read: a plan whose entry is
    /// journaled is read as that entry, not as running after the others;
    /// chains of Undo with what came after followed through, newest
    /// first; one being undone named as its undo and holding the chain.
    #[test]
    fn the_history_reads_sets_and_follows_chains_through() {
        let read = |seq: u64, blocked_by: &[u64]| Read {
            seq,
            stacked: seq,
            title: Words::as_written(format!("entry {seq}")),
            asked: Vec::new(),
            at: SystemTime::UNIX_EPOCH,
            undone: false,
            holds: true,
            blocked_by: blocked_by.iter().copied().collect(),
        };
        let rows = [read(1, &[2, 3]), read(2, &[3]), read(3, &[])];
        // Plan 3 ended, its entry journaled, still among those started.
        let ended = Ahead {
            seq: 3,
            plan: None,
            joins: None,
            title: Words::as_written("entry 3"),
            meets: Some([1, 2].into_iter().collect()),
            running: true,
        };
        let out = rows_of(&rows, &[ended], &HashMap::new());
        assert_eq!(out.len(), 3, "{out:?}");
        assert_eq!(out[0].can, Can::Now);
        assert_eq!(out[2].with, [3, 2]);
        assert_eq!(out[1].with, [3]);
        // A plan under way after them that met the first.
        let after = Ahead {
            seq: 4,
            plan: None,
            joins: None,
            title: Words::as_written("later"),
            meets: Some([1].into_iter().collect()),
            running: false,
        };
        let out = rows_of(&rows, &[after], &HashMap::new());
        assert!(matches!(
            &out[3].can,
            Can::After {
                since: Since::Waiting,
                ..
            }
        ));
        assert!(out[3].with.is_empty() && out[2].with == [3]);
        // The newest being undone: the others held by its undo.
        let going: HashMap<(bool, u64), bool> = [((false, 3), true)].into_iter().collect();
        let out = rows_of(&rows, &[], &going);
        assert_eq!(out[0].can, Can::Going);
        let Can::After {
            entry: 3,
            title,
            since: Since::Running,
        } = &out[1].can
        else {
            panic!("{:?}", out[1].can)
        };
        assert_eq!(title.english(), "undo entry 3");
        assert!(out[1].with.is_empty() && out[2].with.is_empty());
    }

    /// What waits is read again only once the lane changed, and counted
    /// without being read (`waiting_count`): one of several steps counts,
    /// a single light step does not.
    #[test]
    fn what_waits_is_kept_until_the_lane_changes_and_counted_alone() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let first = Gate::new("/disk/c", false, false, &log);
        executor.execute(first.plan(), CancelToken::new());
        assert!(logged(&log, "began /disk/c"));
        let one = Gate::new("/disk/c/one", false, true, &log).plan();
        let two = Plan::with_steps(
            Words::as_written("two"),
            vec![
                Box::new(Gate::new("/disk/c/a", false, true, &log)) as Box<dyn Operation>,
                Box::new(Gate::new("/disk/c/b", false, true, &log)),
            ],
        );
        executor.execute(one, CancelToken::new());
        let token = CancelToken::new();
        executor.execute(two, token.clone());
        let deadline = Instant::now() + Duration::from_secs(5);
        while executor.waiting().len() < 2 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        let read = executor.waiting();
        assert_eq!(read.len(), 2);
        assert_eq!(
            read.iter().map(|w| w.counts).collect::<Vec<_>>(),
            [false, true]
        );
        assert!(
            executor
                .waiting_kept
                .lock()
                .as_ref()
                .is_some_and(|kept| kept.waiting.len() == 2),
            "kept for the lane's version"
        );
        assert_eq!(
            executor.waiting_count(),
            1,
            "the single step does not count"
        );
        // Cancelled by its token alone, it waits no more.
        token.cancel();
        assert_eq!(executor.waiting().len(), 1);
        assert_eq!(executor.waiting_count(), 0);
        first.opened();
        let deadline = Instant::now() + Duration::from_secs(5);
        while executor.is_busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(executor.waiting().is_empty());
        // Started, each counts as it counted waiting; the one cancelled
        // before it began, told cancelled at once, does not.
        let mut started: Vec<(String, bool)> = executor
            .events()
            .try_iter()
            .filter_map(|e| match e {
                ExecEvent::Started { title, counts, .. } => Some((title.english(), counts)),
                _ => None,
            })
            .collect();
        started.sort();
        assert_eq!(
            started,
            [
                ("/disk/c".to_owned(), false),
                ("/disk/c/one".to_owned(), false),
                ("two".to_owned(), false)
            ]
        );
    }

    /// A step that panics when asked what it touches, or what it makes.
    #[derive(Debug, Clone)]
    struct Unsaid {
        makes: bool,
    }

    impl Operation for Unsaid {
        fn kind(&self) -> &'static str {
            "unsaid"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        fn describe(&self) -> Change {
            Change::Create {
                path: "/example/unsaid".into(),
                directory: false,
                words: None,
            }
        }
        fn check(&self, _: &StepContext) -> StepStatus {
            StepStatus::Pending { reversible: false }
        }
        fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
            Ok(None)
        }
        fn clone_box(&self) -> Box<dyn Operation> {
            Box::new(self.clone())
        }
        fn footprint(&self, _: &super::super::footprint::Volumes) -> Option<Footprint> {
            assert!(self.makes, "what it touches is beyond it");
            Some(Footprint::default().made(Path::new("/example/unsaid")))
        }
        fn makes(&self, _: &StepContext) -> Option<super::super::Made> {
            assert!(!self.makes, "what it makes is beyond it");
            None
        }
    }

    /// A step that panics saying what it touches runs alone, and the plans
    /// after it still start; one that panics saying what it makes refuses
    /// its plan before anything applies, which says so.
    #[test]
    fn a_step_that_panics_before_it_runs_never_stops_the_executor() {
        let executor = Executor::new(Scheduler::new(1));
        let unsaid = |makes| {
            Plan::with_steps(
                Words::as_written("unsaid"),
                vec![Box::new(Unsaid { makes }) as Box<dyn Operation>],
            )
        };
        let r = executor.execute_blocking(&unsaid(false), &CancelToken::new());
        assert_eq!((r.applied, r.error), (1, None), "alone");
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let after = Gate::new("/elsewhere/it’s after", false, true, &log);
        assert_eq!(
            executor
                .execute_blocking(&after.plan(), &CancelToken::new())
                .applied,
            1
        );
        let r = executor
            .submit_blocking(
                Work::Execute {
                    plan: Arc::new(unsaid(true)),
                    whole: true,
                    continues: None,
                },
                &CancelToken::new(),
            )
            .expect("a result");
        assert_eq!(r.applied, 0);
        let error = r.error.map(|e| e.english()).unwrap_or_default();
        assert!(error.contains("failed unexpectedly"), "{error}");
    }

    /// A step whose check reads until its plan is cancelled, as one
    /// comparing a large tree with what is there does.
    #[derive(Debug, Clone)]
    struct Reading;

    impl Operation for Reading {
        fn kind(&self) -> &'static str {
            "reading"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        fn describe(&self) -> Change {
            Change::Create {
                path: "/example/it’s read".into(),
                directory: false,
                words: None,
            }
        }
        fn check(&self, ctx: &StepContext) -> StepStatus {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if ctx.check_cancelled().is_err() {
                    return StepStatus::Conflict {
                        reason: Words::as_written("cancelled as it read"),
                    };
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            StepStatus::Pending { reversible: false }
        }
        fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
            Ok(None)
        }
        fn clone_box(&self) -> Box<dyn Operation> {
            Box::new(self.clone())
        }
        fn footprint(&self, _: &super::super::footprint::Volumes) -> Option<Footprint> {
            Some(Footprint::default().made(Path::new("/example/it’s read")))
        }
    }

    /// A plan is told started before its checks, which may read whole
    /// trees: Cancel reaches it there, and it applies nothing.
    #[test]
    fn a_plan_is_shown_and_cancelled_while_it_is_checked() {
        let executor = Executor::new(Scheduler::new(1));
        let plan = Plan::with_steps(
            Words::as_written("read"),
            vec![Box::new(Reading) as Box<dyn Operation>],
        );
        let id = plan.id;
        executor.execute_whole(plan, CancelToken::new());
        events_until(
            &executor,
            |e| matches!(e, ExecEvent::Started { plan, .. } if *plan == id),
        );
        assert!(executor.cancel(id), "Cancel reaches it in its checks");
        let ended = events_until(&executor, |e| matches!(e, ExecEvent::Finished { .. }));
        assert!(
            matches!(
                ended.last(),
                Some(ExecEvent::Finished { plan, applied: 0, cancelled: true, .. }) if *plan == id
            ),
            "{ended:?}"
        );
    }

    /// A step that cannot say what it touches runs alone (ADR-079).
    #[test]
    fn a_plan_that_cannot_say_what_it_touches_runs_alone() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let copy = Gate::new("/stick/photos", true, false, &log);
        executor.execute(copy.plan(), CancelToken::new());
        assert!(logged(&log, "began /stick/photos"));
        let applied = Arc::new(AtomicUsize::new(0));
        let unknown = Plan::with_steps(
            Words::as_written("unknown"),
            vec![Box::new(Probe {
                applied: Arc::clone(&applied),
                conflict: false,
            }) as Box<dyn Operation>],
        );
        executor.execute(unknown, CancelToken::new());
        let later = Gate::new("/elsewhere", false, true, &log);
        executor.execute(later.plan(), CancelToken::new());
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(applied.load(Ordering::SeqCst), 0);
        assert!(
            !log.lock().iter().any(|l| l == "began /elsewhere"),
            "after it, not beside"
        );
        copy.opened();
        assert!(logged(&log, "ended /elsewhere"));
        assert_eq!(applied.load(Ordering::SeqCst), 1);
    }

    /// A plan asked after an undo drops its redo (ADR-079, 10).
    #[test]
    fn a_plan_asked_after_an_undo_drops_its_redo() {
        let executor = Executor::new(Scheduler::new(2));
        let log = Arc::new(parking_lot::Mutex::new(Vec::new()));
        executor.execute_blocking(
            &Gate::new("/a", false, true, &log).plan(),
            &CancelToken::new(),
        );
        executor.undo_blocking(&CancelToken::new()).unwrap();
        assert!(executor.can_redo());
        executor.execute_blocking(
            &Gate::new("/b", false, true, &log).plan(),
            &CancelToken::new(),
        );
        assert!(!executor.can_redo());
    }

    /// A step that panics when applied.
    #[derive(Debug, Clone)]
    struct Panics;

    impl Operation for Panics {
        fn kind(&self) -> &'static str {
            "panics"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        fn describe(&self) -> Change {
            Change::Trash {
                path: "/example/panics".into(),
            }
        }
        fn check(&self, _: &StepContext) -> StepStatus {
            StepStatus::Pending { reversible: false }
        }
        fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
            panic!("a bug in a step");
        }
        fn clone_box(&self) -> Box<dyn Operation> {
            Box::new(self.clone())
        }
    }

    /// A step its volume refuses with `kind`, as a copy's write is.
    #[derive(Debug, Clone)]
    struct Refused(std::io::ErrorKind);

    impl Operation for Refused {
        fn kind(&self) -> &'static str {
            "refused"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        fn describe(&self) -> Change {
            Change::Trash {
                path: "/example/it's a film.mkv".into(),
            }
        }
        fn check(&self, _: &StepContext) -> StepStatus {
            StepStatus::Pending { reversible: false }
        }
        fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
            Err(anyhow::Error::new(std::io::Error::from(self.0))
                .context(Words::as_written("“it's a film.mkv” could not be copied")))
        }
        fn clone_box(&self) -> Box<dyn Operation> {
            Box::new(self.clone())
        }
    }

    /// A step its volume refused as larger than it keeps (`EFBIG`: a FAT
    /// volume not told so, through FUSE, ext2 on small blocks) is no
    /// Retry's: one would meet it again. A drive full is, once room is
    /// made.
    #[test]
    fn a_file_too_large_for_its_volume_is_not_retried() {
        let executor = Executor::new(Scheduler::new(1));
        let plan = Plan::with_steps(
            Words::as_written("copy"),
            vec![Box::new(Refused(std::io::ErrorKind::FileTooLarge))],
        );
        let r = executor.execute_blocking(&plan, &CancelToken::new());
        assert!(r.error.is_some());
        assert!(!executor.can_retry(plan.id), "no Retry");
        let plan = Plan::with_steps(
            Words::as_written("copy"),
            vec![Box::new(Refused(std::io::ErrorKind::StorageFull))],
        );
        executor.execute_blocking(&plan, &CancelToken::new());
        assert!(executor.can_retry(plan.id), "Retry once room is made");
    }

    /// A step that finds, as it runs, it has nothing to make.
    #[derive(Debug, Clone)]
    struct Needless;

    impl Operation for Needless {
        fn kind(&self) -> &'static str {
            "needless"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        fn describe(&self) -> Change {
            Change::Trash {
                path: "/example/needless".into(),
            }
        }
        fn check(&self, _: &StepContext) -> StepStatus {
            StepStatus::Pending { reversible: true }
        }
        fn apply(&self, ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
            ctx.say(Words::as_written("“needless” was read twice"));
            Err(super::super::Unneeded(Words::as_written("as small as it gets already")).into())
        }
        fn clone_box(&self) -> Box<dyn Operation> {
            Box::new(self.clone())
        }
    }

    /// A step with nothing to make is done already: the plan goes on, the
    /// steps after it applied, and nothing failed or was cancelled. What it
    /// said, and why it made nothing, the plan's end carries, for its
    /// answer.
    #[test]
    fn a_step_with_nothing_to_make_lets_the_plan_go_on() {
        let executor = Executor::new(Scheduler::new(1));
        let applied = Arc::new(AtomicUsize::new(0));
        let probe = || {
            Box::new(Probe {
                applied: Arc::clone(&applied),
                conflict: false,
            }) as Box<dyn Operation>
        };
        let plan = Plan::with_steps(
            Words::as_written("copies"),
            vec![probe(), Box::new(Needless), probe()],
        );
        let r = executor.execute_blocking(&plan, &CancelToken::new());
        assert_eq!((r.applied, r.skipped, r.error), (2, 1, None));
        assert!(!r.cancelled);
        assert_eq!(applied.load(Ordering::SeqCst), 2);
        let ended = events_until(&executor, |e| matches!(e, ExecEvent::Finished { .. }));
        assert!(
            matches!(
                ended.last(),
                Some(ExecEvent::Finished { said, .. })
                    if said.iter().map(Words::english).collect::<Vec<_>>()
                        == ["“needless” was read twice", "as small as it gets already"]
            ),
            "{ended:?}"
        );
    }

    /// The journal keeps the latest actions, never more than its bound,
    /// and the latest whatever it holds.
    #[test]
    fn the_journal_keeps_the_latest_actions_within_its_bound() {
        let executor = Executor::new(Scheduler::new(1));
        let applied = Arc::new(AtomicUsize::new(0));
        for n in 0..JOURNAL_ENTRIES + 5 {
            let plan = Plan::with_steps(
                Words::as_written(format!("plan {n}")),
                vec![Box::new(Probe {
                    applied: Arc::clone(&applied),
                    conflict: false,
                }) as Box<dyn Operation>],
            );
            executor.execute_blocking(&plan, &CancelToken::new());
        }
        let j = executor.journal.lock();
        assert_eq!(j.undo.len(), JOURNAL_ENTRIES);
        assert_eq!(
            j.undo.first().map(|e| e.title.english()).as_deref(),
            Some("plan 5")
        );
        let mut big = Journal::default();
        for n in 0..3 {
            big.undo.push(JournalEntry {
                title: Words::as_written(n.to_string()),
                applied_at: SystemTime::now(),
                plan: Some(Plan::with_steps(
                    Words::as_written("x"),
                    (0..=JOURNAL_BYTES / 256)
                        .map(|_| Box::new(Panics) as Box<dyn Operation>)
                        .collect(),
                )),
                partial: Vec::new(),
                seq: n,
                stacked: n,
                asked: Vec::new(),
                touched: Arc::default(),
                blocked_by: BTreeSet::new(),
                going: false,
                asking: None,
                by_itself: false,
            });
        }
        big.bound();
        assert_eq!(big.undo.len(), 1, "the latest stays, however much it holds");
        assert_eq!(big.undo[0].title.english(), "2");
    }

    /// A step that panics fails its plan as an error would, after what was
    /// applied before it, and the executor runs the next plan.
    #[test]
    fn a_step_that_panics_fails_its_plan_and_the_executor_goes_on() {
        let executor = Executor::new(Scheduler::new(1));
        let applied = Arc::new(AtomicUsize::new(0));
        let probe = || {
            Box::new(Probe {
                applied: Arc::clone(&applied),
                conflict: false,
            }) as Box<dyn Operation>
        };
        let plan = Plan::with_steps(
            Words::as_written("panics"),
            vec![probe(), Box::new(Panics), probe()],
        );
        let r = executor.execute_blocking(&plan, &CancelToken::new());
        assert_eq!(r.applied, 1);
        assert_eq!(
            r.error.as_ref().map(Words::english).as_deref(),
            Some("it failed unexpectedly")
        );
        let next = Plan::with_steps(Words::as_written("next"), vec![probe()]);
        let r = executor.execute_blocking(&next, &CancelToken::new());
        assert_eq!((r.applied, r.error), (1, None));
        assert_eq!(applied.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_whole_plan_with_a_conflict_applies_nothing_and_says_why() {
        let executor = Executor::new(Scheduler::new(1));
        let applied = Arc::new(AtomicUsize::new(0));
        let probe = |conflict| {
            Box::new(Probe {
                applied: Arc::clone(&applied),
                conflict,
            }) as Box<dyn Operation>
        };
        let done = Arc::new(Mutex::new(None));
        let (tx, rx) = crossbeam_channel::bounded(1);
        let finished = Arc::clone(&done);
        executor.set_waker(Some(Arc::new(move || {
            let _ = tx.try_send(());
        })));
        let plan = Plan::with_steps(Words::as_written("two"), vec![probe(false), probe(true)]);
        let id = plan.id;
        executor.execute_whole(plan, CancelToken::new());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while finished.lock().unwrap().is_none() {
            let _ = rx.recv_timeout(deadline - std::time::Instant::now());
            for event in executor.events().try_iter() {
                if let ExecEvent::Finished {
                    plan,
                    error,
                    applied,
                    ..
                } = event
                {
                    assert_eq!(plan, id);
                    *finished.lock().unwrap() = Some((applied, error.map(|e| e.english())));
                }
            }
            assert!(std::time::Instant::now() < deadline, "the plan finished");
        }
        assert_eq!(
            done.lock().unwrap().clone(),
            Some((0, Some("in the way".to_owned())))
        );
        assert_eq!(applied.load(Ordering::SeqCst), 0, "not even the first step");
        assert!(!executor.can_undo());
    }

    /// The executor's events until one `last` accepts, ten seconds at most.
    fn events_until(executor: &Executor, last: impl Fn(&ExecEvent) -> bool) -> Vec<ExecEvent> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut seen = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let event = executor
                .events()
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("no such event in {seen:?}"));
            let done = last(&event);
            seen.push(event);
            if done {
                return seen;
            }
        }
    }

    /// A plan stopped on a server that does not answer goes on by itself
    /// once it answers again, one action in the history (ADR-080, 9); one
    /// stopped by something else on a server that answers at once waits
    /// for Retry alone.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_plan_its_server_stopped_goes_on_once_the_server_answers() {
        use std::os::unix::fs::PermissionsExt;
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("t-")
            .tempdir_in(base)
            .unwrap();
        let served = tmp.path().join("served");
        std::fs::create_dir(&served).unwrap();
        crate::fs::reach::pretend_remote(&served);
        let executor = Executor::new(Scheduler::new(2));
        executor.set_server_look(Duration::from_millis(100));
        let mkdir = |name: &str| {
            Box::new(super::super::Mkdir {
                path: served.join(name),
            }) as Box<dyn Operation>
        };
        let mode = |mode: u32| {
            std::fs::set_permissions(&served, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        // The server gone: its top read by no one.
        mode(0o000);
        let plan = Plan::with_steps(
            Words::as_written("make folders"),
            vec![mkdir("a"), mkdir("b")],
        );
        let r = executor.execute_blocking(&plan, &CancelToken::new());
        assert!(r.error.is_some() && r.applied == 0, "{r:?}");
        events_until(
            &executor,
            |e| matches!(e, ExecEvent::WaitsForServer { plan: p } if *p == plan.id),
        );
        assert!(executor.waits_for_server(plan.id));
        // Meanwhile an action elsewhere, undone: its Redo stays once the
        // plan goes on by itself, which was asked before it.
        let elsewhere = tmp.path().join("elsewhere");
        executor.execute_blocking(
            &Plan::with_steps(
                Words::as_written("make one here"),
                vec![Box::new(super::super::Mkdir { path: elsewhere })],
            ),
            &CancelToken::new(),
        );
        executor.undo_blocking(&CancelToken::new()).unwrap();
        assert!(executor.can_redo());
        executor.events().try_iter().for_each(drop);
        // Back: it goes on by itself.
        mode(0o755);
        let seen = events_until(&executor, |e| matches!(e, ExecEvent::Finished { .. }));
        let next = seen
            .iter()
            .find_map(|e| match e {
                ExecEvent::GoesOn { plan: p, next, .. } if *p == plan.id => Some(*next),
                _ => None,
            })
            .expect("it went on by itself");
        assert!(matches!(
            seen.last(),
            Some(ExecEvent::Finished { plan: p, applied: 2, error: None, .. }) if *p == next
        ));
        assert!(served.join("a").is_dir() && served.join("b").is_dir());
        assert!(!executor.can_retry(plan.id) && !executor.can_retry(next));
        assert!(executor.can_redo(), "going on dropped no Redo");
        let undone = executor.undo_blocking(&CancelToken::new()).unwrap();
        assert_eq!(undone.applied, 2, "one action");

        // In the way, on a server that answers: Retry alone.
        std::fs::write(served.join("a file"), "x").unwrap();
        let blocked = Box::new(super::super::Mkdir {
            path: served.join("a file").join("below"),
        }) as Box<dyn Operation>;
        let plan = Plan::with_steps(Words::as_written("make below"), vec![blocked]);
        let r = executor.execute_blocking(&plan, &CancelToken::new());
        assert!(r.error.is_some(), "{r:?}");
        std::thread::sleep(Duration::from_millis(600));
        assert!(executor.can_retry(plan.id) && !executor.waits_for_server(plan.id));
        assert!(
            executor.events().try_iter().all(|e| !matches!(
                e,
                ExecEvent::GoesOn { .. } | ExecEvent::WaitsForServer { .. }
            )),
            "never waited for its server"
        );
    }

    /// What the question said of a name taken is what its Replace does:
    /// the plan's dry runs and its run name each folder once, so a link
    /// re-pointed into a network folder while the dialog waits leaves
    /// what is there going to the trash, as said (there refused, in
    /// words), never deleted for good unsaid. On a real filesystem, where a
    /// trash can be made: the step fails for the server alone.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_replace_does_what_its_question_said_whatever_a_link_does_meanwhile() {
        use super::super::clash::{Answer, FileChoice, FolderChoice, Policy};
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("t-")
            .tempdir_in(base)
            .unwrap();
        let root = crate::os_path::canonical(tmp.path()).unwrap();
        let (here, there, served) = (root.join("here"), root.join("there"), root.join("served"));
        for (dir, says) in [(&here, "mine"), (&there, "kept"), (&served, "theirs")] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("it's a.txt"), says).unwrap();
        }
        crate::fs::reach::pretend_remote(&served);
        let link = root.join("tablet");
        std::os::unix::fs::symlink(&there, &link).unwrap();
        let executor = Executor::new(Scheduler::new(2));
        let said = Arc::new(Mutex::new(Vec::new()));
        executor.set_clash_asker(Some(Arc::new({
            let (said, link, served) = (Arc::clone(&said), link.clone(), served.clone());
            move |_: &Words, clashes: &[super::super::clash::Clash]| {
                said.lock()
                    .unwrap()
                    .extend(clashes.iter().map(|c| c.for_good));
                std::fs::remove_file(&link).unwrap();
                std::os::unix::fs::symlink(&served, &link).unwrap();
                let (tx, rx) = crossbeam_channel::bounded(1);
                tx.send(Some(Answer::all(Policy {
                    files: FileChoice::Replace,
                    folders: FolderChoice::Merge,
                })))
                .unwrap();
                Some(rx)
            }
        })));
        let plan = Plan::with_steps(
            Words::as_written("copy 1 item to tablet"),
            vec![Box::new(super::super::Copy {
                entry: super::super::EntryRef::from_path(here.join("it's a.txt")).unwrap(),
                dest_dir: link.clone(),
                new_name: None,
                preserve_attributes: true,
            }) as Box<dyn Operation>],
        );
        executor.execute_whole(plan, CancelToken::new());
        let seen = events_until(&executor, |e| matches!(e, ExecEvent::Finished { .. }));
        assert_eq!(*said.lock().unwrap(), [false], "asked: to the trash");
        let steps: Vec<&Progress> = seen
            .iter()
            .filter_map(|e| match e {
                ExecEvent::Step(progress) => Some(progress),
                _ => None,
            })
            .collect();
        assert!(
            !steps
                .iter()
                .any(|p| matches!(p.change, Change::Delete { .. })),
            "never deleted for good unsaid: {steps:?}"
        );
        let trashed = steps
            .iter()
            .find(|p| matches!(p.change, Change::Trash { .. }))
            .unwrap_or_else(|| panic!("{steps:?}"));
        let error = trashed
            .error
            .as_ref()
            .map(Words::english)
            .unwrap_or_default();
        assert!(
            error.contains("a network folder a program mounts keeps no trash"),
            "refused there, in words: {error:?}"
        );
        assert_eq!(
            std::fs::read_to_string(served.join("it's a.txt")).unwrap(),
            "theirs",
            "what is there stays"
        );
    }

    /// A plan stopped on a server it reached through a link (`~/tablet`)
    /// waits for that server as one named by its own path does, and goes
    /// on by itself once it answers (ADR-080, 9; ADR-083 amended).
    /// What a plan brings from two servers, one reached through a link,
    /// is read each in its own lane: never one's in the other's, where
    /// the other stopping would hold it; this machine's where the reading
    /// runs.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_a_plan_brings_from_two_servers_is_read_in_each_ones_lane() {
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("t-")
            .tempdir_in(base)
            .unwrap();
        let root = crate::os_path::canonical(tmp.path()).unwrap();
        let (first, second, here) = (root.join("first"), root.join("second"), root.join("here"));
        for folder in [&first, &second, &here] {
            std::fs::create_dir(folder).unwrap();
        }
        let tablet = root.join("tablet");
        std::os::unix::fs::symlink(&second, &tablet).unwrap();
        crate::fs::reach::pretend_remote(&first);
        crate::fs::reach::pretend_remote(&second);
        let lane_of = |point: &Path| crate::fs::reach::of(point).unwrap().lane();
        let sources = vec![
            first.join("a.jpg"),
            tablet.join("b.jpg"),
            here.join("c.jpg"),
            first.join("d.jpg"),
        ];
        let met = crate::fs::reach::Met::default();
        let (mine, elsewhere) = super::by_lane(sources, lane_of(&first), &met);
        assert_eq!(
            mine,
            [first.join("a.jpg"), here.join("c.jpg"), first.join("d.jpg")]
        );
        assert_eq!(elsewhere, [(lane_of(&second), vec![tablet.join("b.jpg")])]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_plan_stopped_through_a_link_waits_for_its_server() {
        use std::os::unix::fs::PermissionsExt;
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("t-")
            .tempdir_in(base)
            .unwrap();
        let root = crate::os_path::canonical(tmp.path()).unwrap();
        let served = root.join("served");
        std::fs::create_dir(&served).unwrap();
        crate::fs::reach::pretend_remote(&served);
        let link = root.join("tablet");
        std::os::unix::fs::symlink(&served, &link).unwrap();
        let executor = Executor::new(Scheduler::new(2));
        executor.set_server_look(Duration::from_millis(100));
        let mode = |mode: u32| {
            std::fs::set_permissions(&served, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        mode(0o000);
        let plan = Plan::with_steps(
            Words::as_written("make a folder"),
            vec![Box::new(super::super::Mkdir {
                path: link.join("a"),
            }) as Box<dyn Operation>],
        );
        let r = executor.execute_blocking(&plan, &CancelToken::new());
        assert!(r.error.is_some() && r.applied == 0, "{r:?}");
        events_until(
            &executor,
            |e| matches!(e, ExecEvent::WaitsForServer { plan: p } if *p == plan.id),
        );
        mode(0o755);
        let seen = events_until(&executor, |e| matches!(e, ExecEvent::Finished { .. }));
        assert!(
            seen.iter()
                .any(|e| matches!(e, ExecEvent::GoesOn { plan: p, .. } if *p == plan.id)),
            "it went on by itself"
        );
        assert!(served.join("a").is_dir());
    }

    /// An action undone while it waits for its server never goes on by
    /// itself once the server answers, nor is retried: what it had left
    /// goes with what it did.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_action_undone_while_it_waits_for_its_server_does_not_go_on() {
        use std::os::unix::fs::PermissionsExt;
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("t-")
            .tempdir_in(base)
            .unwrap();
        let served = tmp.path().join("served share");
        std::fs::create_dir(&served).unwrap();
        crate::fs::reach::pretend_remote(&served);
        let executor = Executor::new(Scheduler::new(2));
        executor.set_server_look(Duration::from_millis(100));
        let mode = |mode: u32| {
            std::fs::set_permissions(&served, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        let here = tmp.path().join("it's here");
        let plan = Plan::with_steps(
            Words::as_written("make folders"),
            vec![
                Box::new(super::super::Mkdir { path: here.clone() }) as Box<dyn Operation>,
                Box::new(super::super::Mkdir {
                    path: served.join("there"),
                }),
            ],
        );
        mode(0o000);
        let r = executor.execute_blocking(&plan, &CancelToken::new());
        assert!(r.error.is_some() && r.applied == 1, "{r:?}");
        events_until(
            &executor,
            |e| matches!(e, ExecEvent::WaitsForServer { plan: p } if *p == plan.id),
        );
        let undone = executor
            .undo_of_blocking(plan.id, &CancelToken::new())
            .unwrap();
        assert!(undone.error.is_none() && !here.exists(), "{undone:?}");
        assert!(!executor.can_retry(plan.id) && executor.last_stopped().is_none());
        executor.events().try_iter().for_each(drop);
        mode(0o755);
        // Several looks at the server, answering.
        std::thread::sleep(Duration::from_millis(600));
        assert!(!served.join("there").exists() && !here.exists());
        assert!(
            executor
                .events()
                .try_iter()
                .all(|e| !matches!(e, ExecEvent::GoesOn { .. })),
            "it did not go on"
        );
    }

    /// A dialog's plan that goes on by itself is still the dialog's
    /// (ADR-080, 9; ADR-144, 1): stopped again, the dialog's Retry finds
    /// it, though nothing asked it on the thread that queued it.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_dialog_s_plan_going_on_by_itself_stays_the_dialog_s() {
        use std::os::unix::fs::PermissionsExt;
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("t-")
            .tempdir_in(base)
            .unwrap();
        let served = tmp.path().join("served's");
        std::fs::create_dir(&served).unwrap();
        crate::fs::reach::pretend_remote(&served);
        let executor = Executor::new(Scheduler::new(2));
        executor.set_server_look(Duration::from_millis(100));
        let mode = |mode: u32| {
            std::fs::set_permissions(&served, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        let dialog = PaneId(7);
        // A step on the server that fails until told otherwise.
        let down = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let step = Flaky {
            path: served.join("a folder"),
            undoing: false,
            down: Arc::clone(&down),
            blocked: Arc::default(),
            log: Arc::default(),
        };
        let plan = Plan::with_steps(Words::as_written("paste"), vec![Box::new(step)]);
        mode(0o000);
        let r = {
            let _asking = crate::app::asking_in(Some(dialog));
            executor.execute_blocking(&plan, &CancelToken::new())
        };
        assert!(r.error.is_some() && r.applied == 0, "{r:?}");
        events_until(
            &executor,
            |e| matches!(e, ExecEvent::WaitsForServer { plan: p } if *p == plan.id),
        );
        assert_eq!(executor.last_stopped_of(Some(dialog)), Some(plan.id));
        // Back, it goes on by itself, and stops again.
        mode(0o755);
        let next = std::cell::Cell::new(None);
        events_until(&executor, |e| match e {
            ExecEvent::GoesOn {
                plan: p, next: n, ..
            } if *p == plan.id => {
                next.set(Some(*n));
                false
            }
            ExecEvent::Finished { plan: p, .. } => Some(*p) == next.get(),
            _ => false,
        });
        let next = next.get().expect("it went on by itself");
        assert_eq!(executor.last_stopped_of(Some(dialog)), Some(next));
        assert_eq!(executor.last_stopped_of(Some(PaneId(8))), None);
    }

    #[test]
    fn a_waker_may_call_the_executor_back() {
        // Pausing a plan from the waker as it starts tells it, which wakes
        // again from inside the waker: called under its own lock, it held
        // the plans' thread for good (a test's waker did, on CI).
        let executor = Executor::new(Scheduler::new(1));
        let applied = Arc::new(AtomicUsize::new(0));
        let plan = Plan::with_steps(
            Words::as_written("one"),
            vec![Box::new(Probe {
                applied: Arc::clone(&applied),
                conflict: false,
            }) as Box<dyn Operation>],
        );
        let id = plan.id;
        let weak = Arc::downgrade(&executor);
        executor.set_waker(Some(Arc::new(move || {
            if let Some(executor) = weak.upgrade() {
                executor.pause(id);
            }
        })));
        executor.execute(plan, CancelToken::new());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let event = executor
                .events()
                .recv_timeout(left)
                .expect("the plan was paused");
            if matches!(event, ExecEvent::Paused { plan } if plan == id) {
                break;
            }
        }
        assert!(executor.wind_down(std::time::Duration::from_secs(10)));
        assert_eq!(applied.load(Ordering::SeqCst), 0, "held before its step");
    }

    /// Cancelled all, a plan held before its step ends having done
    /// nothing, and the executor takes the next one, unlike a wind-down.
    #[test]
    fn cancelled_all_it_takes_the_next_plan() {
        let executor = Executor::new(Scheduler::new(1));
        let applied = Arc::new(AtomicUsize::new(0));
        let probe = || {
            Plan::with_steps(
                Words::as_written("one"),
                vec![Box::new(Probe {
                    applied: Arc::clone(&applied),
                    conflict: false,
                }) as Box<dyn Operation>],
            )
        };
        let (held, next) = (probe(), probe());
        let (held_id, next_id) = (held.id, next.id);
        let weak = Arc::downgrade(&executor);
        executor.set_waker(Some(Arc::new(move || {
            if let Some(executor) = weak.upgrade() {
                executor.pause(held_id);
            }
        })));
        executor.execute(held, CancelToken::new());
        events_until(
            &executor,
            |e| matches!(e, ExecEvent::Paused { plan } if *plan == held_id),
        );
        executor.cancel_all();
        events_until(
            &executor,
            |e| matches!(e, ExecEvent::Finished { plan, .. } if *plan == held_id),
        );
        assert_eq!(applied.load(Ordering::SeqCst), 0, "held before its step");
        executor.execute(next, CancelToken::new());
        events_until(
            &executor,
            |e| matches!(e, ExecEvent::Finished { plan, .. } if *plan == next_id),
        );
        assert_eq!(applied.load(Ordering::SeqCst), 1, "the next plan ran");
    }

    /// Cancelled all, a plan stopped that waits for its server does not go
    /// on by itself once the server answers (Stop and quit with a viewer
    /// up, ADR-151, 4): nothing keeps the program for it, and Retry alone
    /// takes it on.
    #[cfg(target_os = "linux")]
    #[test]
    fn cancelled_all_a_plan_waiting_for_its_server_waits_no_more() {
        use std::os::unix::fs::PermissionsExt;
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("t-")
            .tempdir_in(base)
            .unwrap();
        let served = tmp.path().join("served");
        std::fs::create_dir(&served).unwrap();
        crate::fs::reach::pretend_remote(&served);
        let executor = Executor::new(Scheduler::new(2));
        executor.set_server_look(Duration::from_millis(100));
        let mode = |mode: u32| {
            std::fs::set_permissions(&served, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        // The server gone: its top read by no one.
        mode(0o000);
        let plan = Plan::with_steps(
            Words::as_written("make a folder"),
            vec![Box::new(super::super::Mkdir {
                path: served.join("a"),
            }) as Box<dyn Operation>],
        );
        let r = executor.execute_blocking(&plan, &CancelToken::new());
        assert!(r.error.is_some() && r.applied == 0, "{r:?}");
        events_until(
            &executor,
            |e| matches!(e, ExecEvent::WaitsForServer { plan: p } if *p == plan.id),
        );
        assert!(executor.busy_or_waiting(), "it keeps the program");
        executor.cancel_all();
        assert!(!executor.waits_for_server(plan.id));
        assert!(!executor.busy_or_waiting(), "nothing keeps the program");
        // Back: it does not go on.
        mode(0o755);
        std::thread::sleep(Duration::from_millis(600));
        assert!(
            executor
                .events()
                .try_iter()
                .all(|e| !matches!(e, ExecEvent::GoesOn { .. } | ExecEvent::Started { .. })),
            "it went on by itself"
        );
        assert!(!served.join("a").exists());
        assert!(executor.can_retry(plan.id), "Retry takes it on");
    }

    /// A step held by its server (a write on sshfs waiting) as everything
    /// is stopped fails later of that, not of Cancel: it stops for Retry,
    /// and never waits for its server to go on by itself (ADR-151, 4).
    #[cfg(target_os = "linux")]
    #[test]
    fn cancelled_all_a_step_held_by_its_server_does_not_wait_for_it() {
        use std::os::unix::fs::PermissionsExt;
        /// Makes `path` once `open`, then fails as a server gone would.
        #[derive(Debug, Clone)]
        struct Held {
            path: PathBuf,
            began: Arc<std::sync::atomic::AtomicBool>,
            open: Arc<(parking_lot::Mutex<bool>, parking_lot::Condvar)>,
        }
        impl Operation for Held {
            fn kind(&self) -> &'static str {
                "held"
            }
            fn args(&self) -> serde_json::Value {
                serde_json::json!({})
            }
            fn describe(&self) -> Change {
                Change::Create {
                    path: self.path.clone(),
                    directory: false,
                    words: None,
                }
            }
            fn check(&self, _: &StepContext) -> StepStatus {
                StepStatus::Pending { reversible: true }
            }
            fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
                self.began.store(true, Ordering::SeqCst);
                let mut open = self.open.0.lock();
                while !*open {
                    self.open.1.wait(&mut open);
                }
                Err(std::io::Error::from_raw_os_error(5).into())
            }
            fn clone_box(&self) -> Box<dyn Operation> {
                Box::new(self.clone())
            }
            fn footprint(&self, _: &super::super::footprint::Volumes) -> Option<Footprint> {
                Some(Footprint::default().made(&self.path))
            }
        }
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("t-")
            .tempdir_in(base)
            .unwrap();
        let served = tmp.path().join("served");
        std::fs::create_dir(&served).unwrap();
        crate::fs::reach::pretend_remote(&served);
        let executor = Executor::new(Scheduler::new(2));
        executor.set_server_look(Duration::from_millis(100));
        let mode = |mode: u32| {
            std::fs::set_permissions(&served, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        let held = Held {
            path: served.join("a"),
            began: Arc::default(),
            open: Arc::new((parking_lot::Mutex::new(false), parking_lot::Condvar::new())),
        };
        let plan = Plan::with_steps(
            Words::as_written("write to the server"),
            vec![Box::new(held.clone()) as Box<dyn Operation>],
        );
        executor.execute(plan.clone(), CancelToken::new());
        let deadline = Instant::now() + Duration::from_secs(10);
        while !held.began.load(Ordering::SeqCst) {
            assert!(Instant::now() < deadline, "the step never began");
            std::thread::sleep(Duration::from_millis(10));
        }
        // Stopped while held; the server is gone, then the step fails.
        executor.cancel_all();
        mode(0o000);
        *held.open.0.lock() = true;
        held.open.1.notify_all();
        events_until(
            &executor,
            |e| matches!(e, ExecEvent::Finished { plan: p, .. } if *p == plan.id),
        );
        std::thread::sleep(Duration::from_millis(600));
        mode(0o755);
        std::thread::sleep(Duration::from_millis(600));
        assert!(
            executor.events().try_iter().all(|e| !matches!(
                e,
                ExecEvent::WaitsForServer { .. } | ExecEvent::GoesOn { .. }
            )),
            "it waited for its server"
        );
        assert!(!executor.waits_for_server(plan.id));
        assert!(!executor.busy_or_waiting(), "nothing keeps the program");
        assert!(executor.can_retry(plan.id), "Retry takes it on");
    }

    /// Files deleted for good from a folder that keeps others are not
    /// looked for again once the plan has run: none was removed ahead,
    /// so no folder is listed for a step done. Applied again, the plan
    /// finds them gone in one listing of their folder.
    #[cfg(unix)]
    #[test]
    fn a_plan_s_deletions_are_not_looked_for_again() {
        use super::super::listed::READ;
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let name = |i: usize| tmp.path().join(format!("it's {i}.txt"));
        for i in 0..400 {
            std::fs::write(name(i), b"").unwrap();
        }
        let steps: Vec<Box<dyn Operation>> = (0..400)
            .step_by(2)
            .map(|i| -> Box<dyn Operation> {
                Box::new(super::super::Delete {
                    entry: super::super::EntryRef::from_path(name(i)).unwrap(),
                })
            })
            .collect();
        let plan = Plan::with_steps(Words::as_written("Delete"), steps);
        let executor = Executor::new(Scheduler::new(2));
        let before = READ.load(Ordering::Relaxed);
        let done = executor.execute_blocking(&plan, &CancelToken::new());
        assert_eq!((done.applied, done.error), (200, None));
        assert_eq!(READ.load(Ordering::Relaxed) - before, 0, "nothing listed");
        assert!(!name(0).exists() && name(1).exists());
        let before = READ.load(Ordering::Relaxed);
        let again = executor.execute_blocking(&plan, &CancelToken::new());
        assert_eq!((again.applied, again.skipped), (0, 200), "already done");
        assert_eq!(READ.load(Ordering::Relaxed) - before, 1, "one listing");
    }

    /// What a plan takes from under what is kept open: a tree removed,
    /// all below it; a move to another volume, told by the mount table in
    /// memory, what it moves (copied, then removed), never a move on one
    /// volume elsewhere than on Windows. Where another file is put (on
    /// Windows), a folder copied there takes only the files its own has a
    /// counterpart of.
    #[test]
    fn what_a_plan_takes_from_under_what_is_kept_open() {
        let p = |path: &str| PathBuf::from(path);
        let changes = vec![
            Change::Delete {
                path: p("/made up/an album"),
            },
            Change::Move {
                from: p("/made up/one's/song.ogg"),
                to: p("/made up/another/song.ogg"),
            },
        ];
        let taken = TakenAway::of(&changes, crate::os_path::as_compared);
        assert!(taken.takes(Path::new("/made up/an album/it's a song.ogg")));
        assert!(!taken.takes(Path::new("/made up/an album's/song.ogg")));
        assert_eq!(
            taken.takes(Path::new("/made up/one's/song.ogg")),
            cfg!(windows),
            "a move on one volume leaves it open where it went"
        );
        #[cfg(target_os = "linux")]
        {
            let across = vec![Change::Move {
                from: p("/proc/made up/song.ogg"),
                to: p("/made up/song.ogg"),
            }];
            let taken = TakenAway::of(&across, crate::os_path::as_compared);
            assert!(taken.takes(Path::new("/proc/made up/song.ogg")));
        }

        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let (from, to) = (tmp.path().join("new album"), tmp.path().join("album"));
        std::fs::create_dir_all(from.join("disc 1")).unwrap();
        std::fs::write(from.join("disc 1/it's a song.ogg"), b"").unwrap();
        let mut placed = TakenAway::of(&[], crate::os_path::as_compared);
        let compared = |path: &Path| crate::os_path::as_compared(path).into_owned();
        placed.placed.insert(compared(&to), Some(&from));
        let link = to.join("a link.ogg");
        placed.placed.insert(compared(&link), None);
        assert!(placed.takes(&to.join("disc 1/it's a song.ogg")), "replaced");
        assert!(
            !placed.takes(&to.join("disc 1/another.ogg")),
            "left by a merge"
        );
        assert!(placed.takes(&link) && !placed.takes(&to.join("a link.ogg/x")));
    }

    /// What a plan takes from under a file kept open is found however the
    /// plan and the holder spell it, as the system compares names: on
    /// Windows and a Mac in any case (here by the key Windows uses, on
    /// every system), byte for byte elsewhere.
    #[test]
    fn what_a_plan_takes_is_found_as_the_system_compares_names() {
        let p = PathBuf::from;
        let changes = vec![
            Change::Delete {
                path: p("/Music/It's Here, ÉTÉ"),
            },
            Change::Trash {
                path: p("/made up/Song.ogg"),
            },
        ];
        let taken = TakenAway::of(&changes, |path: &Path| {
            std::borrow::Cow::Owned(crate::os_path::folded(path, false))
        });
        assert!(taken.takes(Path::new("/music/it's here, été/a.ogg")));
        assert!(taken.takes(Path::new("/MUSIC/IT'S HERE, ÉTÉ")));
        assert!(taken.takes(Path::new("/made up/song.OGG")));
        assert!(!taken.takes(Path::new("/music/it's here")), "above it");
        assert!(
            !taken.takes(Path::new("/made up/song.ogg, too")),
            "beside it"
        );
        let taken = TakenAway::of(&changes, |path: &Path| std::borrow::Cow::Borrowed(path));
        assert!(!taken.takes(Path::new("/music/it's here, été/a.ogg")));
        assert!(taken.takes(Path::new("/Music/It's Here, ÉTÉ/a.ogg")));
    }

    /// What this process keeps open that a plan removes is let go of
    /// before the step runs, the plan waiting for it to be closed, and the
    /// plan tells its observers even where it changed nothing, so the
    /// holder takes it up again. Elsewhere than on Windows a rename leaves
    /// it open (ADR-136).
    #[test]
    fn what_is_kept_open_is_let_go_of_before_a_plan_removes_it() {
        use crate::fs::kept_open::keep_open;
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let song = tmp.path().join("it's a song.ogg");
        std::fs::write(&song, b"").unwrap();
        let (told, heard) = std::sync::mpsc::channel();
        let kept = Arc::new(parking_lot::Mutex::new(None));
        let closes = Arc::clone(&kept);
        let at = song.clone();
        *kept.lock() = Some(keep_open(song.clone(), move |plan| {
            told.send((plan, at.exists())).unwrap();
            closes.lock().take();
        }));
        let observed = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let sink = Arc::clone(&observed);
        let executor = Executor::new(Scheduler::new(2));
        executor.observe_plans(
            "test",
            Arc::new(move |plan, changes| sink.lock().push((plan, changes.len()))),
        );

        #[cfg(not(windows))]
        {
            let rename = Plan::with_steps(
                Words::as_written("Rename"),
                vec![Box::new(super::super::Rename {
                    entry: super::super::EntryRef::from_path(&song).unwrap(),
                    new_name: "it's the song.ogg".into(),
                }) as Box<dyn Operation>],
            );
            let done = executor.execute_blocking(&rename, &CancelToken::new());
            assert_eq!((done.applied, done.error), (1, None));
            assert!(heard.try_recv().is_err(), "a rename leaves it open");
            assert!(kept.lock().is_some());
            std::fs::rename(tmp.path().join("it's the song.ogg"), &song).unwrap();
            observed.lock().clear();
        }

        let delete = Plan::with_steps(
            Words::as_written("Delete"),
            vec![Box::new(super::super::Delete {
                entry: super::super::EntryRef::from_path(&song).unwrap(),
            }) as Box<dyn Operation>],
        );
        let done = executor.execute_blocking(&delete, &CancelToken::new());
        assert_eq!((done.applied, done.error), (1, None));
        assert_eq!(
            heard.try_recv().unwrap(),
            (delete.id, true),
            "before the step"
        );
        assert!(kept.lock().is_none() && !song.exists());
        assert_eq!(*observed.lock(), [(delete.id, 1)]);
        observed.lock().clear();

        // Kept open again, and the plan cancelled once it let go: it
        // changed nothing, and tells so all the same, by its id.
        std::fs::write(&song, b"").unwrap();
        let cancel = CancelToken::new();
        let (closes, cancels) = (Arc::clone(&kept), cancel.clone());
        *kept.lock() = Some(keep_open(song.clone(), move |_| {
            cancels.cancel();
            closes.lock().take();
        }));
        let again = Plan::with_steps(
            Words::as_written("Delete"),
            vec![Box::new(super::super::Delete {
                entry: super::super::EntryRef::from_path(&song).unwrap(),
            }) as Box<dyn Operation>],
        );
        let done = executor.execute_blocking(&again, &cancel);
        assert_eq!((done.applied, done.cancelled), (0, true));
        assert!(song.exists());
        assert_eq!(*observed.lock(), [(again.id, 0)]);
    }

    /// A run counts what it found done already apart from what it did, by
    /// the plan's items: never as done. Each step an item, then each item
    /// its own steps, one done where any of them applied; not counted
    /// where its steps are not known for its items.
    #[test]
    fn a_run_counts_what_it_found_done_already_apart() {
        use super::super::{Delete, EntryRef, ItemSaid, ItemSteps, Items, Tally};
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let name = |n: &str| tmp.path().join(n);
        let make = |names: &[&str]| {
            for n in names {
                std::fs::write(name(n), b"").unwrap();
            }
        };
        let delete = |n: &str| -> Box<dyn Operation> {
            Box::new(Delete {
                entry: EntryRef::from_path(name(n)).unwrap(),
            })
        };
        let gone = |n: &str| Some(Change::Delete { path: name(n) });
        let executor = Executor::new(Scheduler::new(2));
        let tally_of = |plan: &Plan| -> Option<Tally> {
            executor.execute_blocking(plan, &CancelToken::new());
            let seen = events_until(
                &executor,
                |e| matches!(e, ExecEvent::Finished { plan: p, .. } if *p == plan.id),
            );
            match seen.last() {
                Some(ExecEvent::Finished { tally, .. }) => tally.as_deref().cloned(),
                _ => unreachable!(),
            }
        };
        make(&["it's a.txt", "b.txt", "c.txt"]);
        let plan = Plan::with_steps(
            Words::as_written("delete"),
            vec![delete("it's a.txt"), delete("b.txt"), delete("c.txt")],
        );
        std::fs::remove_file(name("b.txt")).unwrap();
        let tally = tally_of(&plan).expect("counted");
        assert_eq!((tally.done.count, tally.already.count), (2, 1));
        assert_eq!(tally.done.first, gone("it's a.txt"));
        assert_eq!(tally.already.first, gone("b.txt"));
        // Again, all of it was.
        let tally = tally_of(&plan).expect("counted");
        assert_eq!((tally.done.count, tally.already.count), (0, 3));
        assert_eq!(tally.already.first, gone("it's a.txt"));
        assert_eq!(tally.done.first, None);
        // Two items: the first of one step, found gone; the second of two,
        // one gone and one there, done, said by its last step.
        make(&["it's a.txt", "b.txt", "c.txt"]);
        let mut plan = Plan::with_steps(
            Words::as_written("delete"),
            vec![delete("it's a.txt"), delete("b.txt"), delete("c.txt")],
        );
        for n in ["it's a.txt", "b.txt"] {
            std::fs::remove_file(name(n)).unwrap();
        }
        plan.items = Some(Box::new(Items {
            first: Change::Delete {
                path: name("it's a.txt"),
            },
            count: 2,
            placed: Vec::new(),
            steps: vec![
                ItemSteps {
                    start: 0,
                    said: ItemSaid::Step(0),
                },
                ItemSteps {
                    start: 1,
                    said: ItemSaid::Step(2),
                },
            ],
        }));
        let tally = tally_of(&plan).expect("counted");
        assert_eq!((tally.done.count, tally.already.count), (1, 1));
        assert_eq!(tally.done.first, gone("c.txt"));
        assert_eq!(tally.already.first, gone("it's a.txt"));
        // A file in a folder deleted before it, and a file asked twice:
        // done by the run, not found done.
        std::fs::create_dir(name("it's in")).unwrap();
        make(&["it's in/d.txt", "e.txt"]);
        let nested = Plan::with_steps(
            Words::as_written("delete"),
            vec![
                Box::new(super::super::Delete {
                    entry: EntryRef::from_path(name("it's in")).unwrap(),
                }) as Box<dyn Operation>,
                delete("it's in/d.txt"),
                delete("e.txt"),
                delete("e.txt"),
            ],
        );
        let tally = tally_of(&nested).expect("counted");
        assert_eq!((tally.done.count, tally.already.count), (4, 0));
        // Its steps not known for its items (what a retry has left): not
        // counted.
        if let Some(items) = &mut plan.items {
            items.steps.clear();
        }
        assert_eq!(tally_of(&plan), None);
    }

    /// A step found done is the run's only where the run acted: at what it
    /// places, not at what it read. A folder and a file in it both pasted,
    /// the file already there: the copy of the folder did not place it, so
    /// it is found done. Written through two names, one file: the second
    /// is done by the run, not found done.
    #[test]
    fn a_step_found_done_is_the_runs_only_where_it_acted() {
        use super::super::{Copy, EntryRef, Tally};
        let base = dirs::home_dir().unwrap().join(".cache/skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::tempdir_in(base).unwrap();
        let name = |n: &str| tmp.path().join(n);
        let executor = Executor::new(Scheduler::new(2));
        let tally_of = |plan: &Plan| -> Tally {
            executor.execute_blocking(plan, &CancelToken::new());
            let seen = events_until(
                &executor,
                |e| matches!(e, ExecEvent::Finished { plan: p, .. } if *p == plan.id),
            );
            match seen.last() {
                Some(ExecEvent::Finished { tally, .. }) => {
                    tally.as_deref().cloned().expect("counted")
                }
                _ => unreachable!(),
            }
        };
        std::fs::create_dir_all(name("it's d")).unwrap();
        std::fs::create_dir_all(name("Docs")).unwrap();
        std::fs::write(name("it's d/x.txt"), b"same").unwrap();
        std::fs::write(name("Docs/x.txt"), b"same").unwrap();
        // Whole: a copy already there has its source's time.
        let when = std::fs::metadata(name("it's d/x.txt"))
            .unwrap()
            .modified()
            .unwrap();
        std::fs::File::options()
            .write(true)
            .open(name("Docs/x.txt"))
            .unwrap()
            .set_modified(when)
            .unwrap();
        let copy = |from: &str| -> Box<dyn Operation> {
            Box::new(Copy {
                entry: EntryRef::from_path(name(from)).unwrap(),
                dest_dir: name("Docs"),
                new_name: None,
                preserve_attributes: true,
            })
        };
        let plan = Plan::with_steps(
            Words::as_written("copy"),
            vec![copy("it's d"), copy("it's d/x.txt")],
        );
        let tally = tally_of(&plan);
        assert_eq!((tally.done.count, tally.already.count), (1, 1));
        // Two links to one file: the second's already there before the run.
        std::fs::create_dir_all(name("A")).unwrap();
        std::fs::create_dir_all(name("B")).unwrap();
        std::fs::write(name("target.txt"), b"t").unwrap();
        #[cfg(unix)]
        {
            use super::super::Link;
            std::os::unix::fs::symlink(name("target.txt"), name("B/target.txt")).unwrap();
            let link = |to: &str| -> Box<dyn Operation> {
                Box::new(Link {
                    entry: EntryRef::from_path(name("target.txt")).unwrap(),
                    dest_dir: name(to),
                    new_name: None,
                })
            };
            let tally = tally_of(&Plan::with_steps(
                Words::as_written("link"),
                vec![link("A"), link("B")],
            ));
            assert_eq!((tally.done.count, tally.already.count), (1, 1));
        }
        // One file written through two of its names.
        std::fs::write(name("one"), b"").unwrap();
        std::fs::hard_link(name("one"), name("two")).unwrap();
        let wrote = std::sync::Arc::new(parking_lot::Mutex::new(false));
        let mark = |n: &str| -> Box<dyn Operation> {
            Box::new(Mark {
                entry: EntryRef::from_path(name(n)).unwrap(),
                wrote: std::sync::Arc::clone(&wrote),
            })
        };
        let tally = tally_of(&Plan::with_steps(
            Words::as_written("tag"),
            vec![mark("one"), mark("two")],
        ));
        assert_eq!((tally.done.count, tally.already.count), (2, 0));
        // Already written before this run: found done.
        let tally = tally_of(&Plan::with_steps(
            Words::as_written("tag"),
            vec![mark("one")],
        ));
        assert_eq!((tally.done.count, tally.already.count), (0, 1));
    }

    /// A step that writes a field of its file, as a note's does: done once
    /// `wrote` says so, wherever it is asked from.
    #[derive(Clone, Debug)]
    struct Mark {
        entry: super::super::EntryRef,
        wrote: std::sync::Arc<parking_lot::Mutex<bool>>,
    }

    impl Operation for Mark {
        fn kind(&self) -> &'static str {
            "test-mark"
        }
        fn args(&self) -> serde_json::Value {
            serde_json::Value::Null
        }
        fn describe(&self) -> Change {
            Change::Metadata {
                path: self.entry.path.clone(),
                field: "tags".into(),
                words: None,
            }
        }
        fn check(&self, _ctx: &StepContext) -> StepStatus {
            if *self.wrote.lock() {
                StepStatus::AlreadyDone
            } else {
                StepStatus::Pending { reversible: true }
            }
        }
        fn apply(&self, _ctx: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
            *self.wrote.lock() = true;
            Ok(None)
        }
        fn clone_box(&self) -> Box<dyn Operation> {
            Box::new(self.clone())
        }
        fn file(&self) -> Option<crate::entry::FileId> {
            Some(self.entry.id)
        }
    }
}
