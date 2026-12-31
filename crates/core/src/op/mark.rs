//! How sure a step's maker is of it, and why (ADR-095, 3): a step of a
//! plan proposed for review may carry a mark ([`StepMark`]: a confidence
//! and a reason), which the review shows beside it, with a bar and a
//! checkbox; "Leave out the unsure" unchecks those under the plan's
//! threshold (`Plan::threshold`), and Apply applies the steps kept as one
//! plan, one undo entry (`Plan::keeping`). A step left out so is no
//! failure: it is not applied, and not in the undo. A plan without marks
//! reviews as before.

use std::path::PathBuf;

use crate::entry::FileId;
use crate::words::Words;

use super::{Change, Made, MadeTree, Operation, Placing, Seen, StepContext, StepStatus, footprint};

/// How sure the maker of a step is of it, and why. As data (a plan given
/// or shown to an agent or a script, `OpData::mark`, `PlanDiff::marks`):
/// its reason in English where it leaves the process, as written where it
/// comes in, its confidence kept within 0 and 1 where a step is built of
/// it (`OpRegistry::build`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct StepMark {
    /// From 0 (a guess) to 1 (sure); kept within them.
    pub confidence: f32,
    /// Why, a whole sentence of the maker's, said beside the step in the
    /// review ("A copy of “a.jpg”, which is kept").
    pub reason: Words,
}

impl StepMark {
    /// A mark of `confidence` (kept within 0 and 1; a number that is none
    /// is a guess, 0) for `reason`.
    pub fn new(confidence: f32, reason: impl Into<Words>) -> Self {
        StepMark {
            confidence: if confidence.is_nan() {
                0.
            } else {
                confidence.clamp(0., 1.)
            },
            reason: reason.into(),
        }
    }

    /// Whether it is under `threshold`: what "Leave out the unsure"
    /// unchecks.
    pub fn is_unsure(&self, threshold: f32) -> bool {
        self.confidence < threshold
    }
}

/// A step carrying a mark ([`StepMark`]): the step itself in every other
/// way (its kind, its data, its checks, what it does, what it was seen
/// as), so that what reads a step by its type reads the step it holds.
#[derive(Clone, Debug)]
pub struct Marked {
    step: Box<dyn Operation>,
    mark: StepMark,
}

impl Marked {
    /// `step`, marked `mark`.
    pub fn new(step: impl Operation + 'static, mark: StepMark) -> Self {
        Marked::boxed(Box::new(step), mark)
    }

    /// [`Marked::new`] for a step boxed already (one held to what was
    /// seen, `AsSeen`, among them).
    pub fn boxed(step: Box<dyn Operation>, mark: StepMark) -> Self {
        Marked { step, mark }
    }
}

impl Operation for Marked {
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
    fn asked_of(&self) -> Option<&std::path::Path> {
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
    fn unfolds(&self, ctx: &StepContext) -> Option<Vec<Box<dyn Operation>>> {
        self.step.unfolds(ctx)
    }
    fn seen(&self) -> Option<&Seen> {
        self.step.seen()
    }
    fn mark(&self) -> Option<&StepMark> {
        Some(&self.mark)
    }
}
