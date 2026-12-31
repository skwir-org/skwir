//! Review of proposed plans (from editors, agents, background work): a modal
//! listing each step's change and status, Apply or Cancel. A question an
//! agent asks before a command that acts without a plan (ADR-044) waits
//! in the same queue and is answered the same way: Allow or Refuse; so do
//! the names a copy, a move or a link found taken (ADR-054, `clashes.rs`).

use crate::sizes::TextSizes;
use crate::sizes::sized;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use gpui::{AnyElement, Context, FocusHandle, UniformListScrollHandle, Window, div, prelude::*};
use skwir_core::Plan;
use skwir_core::app::{Asker, ClashQuestion, Question};
use skwir_core::op::clash::Act;
use skwir_core::op::{Change, Reviewed, StepMark, StepStatus};
use skwir_core::words;
use skwir_core::words::Words;

use crate::controls::{self, ButtonStyle};
use crate::elements::clip::clipped;
use crate::keymap;
use crate::modal::{self, FocusReturn, ListMove, Rows};
use crate::shell::Shell;
use crate::theme::Theme;

/// How a diff line renders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Pending,
    Done,
    Conflict,
    /// Not applied, and no failure: what it acts on changed since the plan
    /// was made (`op::seen`).
    LeftOut,
}

impl LineKind {
    /// The color of its line's text.
    fn color(self, theme: &Theme) -> gpui::Hsla {
        match self {
            LineKind::Pending => theme.text,
            LineKind::Done | LineKind::LeftOut => theme.text_muted,
            LineKind::Conflict => theme.error,
        }
    }
}

/// A step's row, and the rows in sight before the list scrolls.
const ROWS: Rows = Rows {
    // A line of Body text, as the delete dialog's rows (ADR-117).
    height: 24.,
    shown: 16,
};

/// A step's row where the plan's steps carry marks (ADR-095, 3): its line
/// of Body text, and under it how sure its maker is and why, in Small.
const MARKED_ROWS: Rows = Rows {
    height: 44.,
    shown: 9,
};

/// The width of a mark's bar, at 100 %.
const BAR: f32 = 40.;

/// A step's line: the change, its paths in `folder` written from there,
/// a status label, and its kind. Said where its row is drawn.
pub fn line(
    change: &Change,
    status: &StepStatus,
    folder: Option<&Path>,
) -> (Words, Words, LineKind) {
    // A step that says what it will do in words of its own says them; any
    // other as its change says it.
    let said = change.words(folder);
    match status {
        StepStatus::Pending { reversible: true } => (
            said,
            words!(
                review_step_pending = "pending",
                note = "Beside a step of a plan under review: it is still to be done, and can \
                        be undone."
            ),
            LineKind::Pending,
        ),
        StepStatus::Pending { reversible: false } => (
            said,
            words!(
                review_step_pending_for_good = "pending, not undoable",
                note = "Beside a step of a plan under review: it is still to be done, and \
                        cannot be undone."
            ),
            LineKind::Pending,
        ),
        StepStatus::AlreadyDone => (
            said,
            words!(
                review_step_already_done = "already done",
                note = "Beside a step of a plan under review: what it does is done already."
            ),
            LineKind::Done,
        ),
        StepStatus::Conflict { reason } => (
            words!(
                review_step_conflict = "{ $change } — { $reason }",
                change = said,
                reason = reason.clone(),
                note = "A step of a plan under review that cannot be done: the step (rename \
                        a.txt -> b.txt), then why (the file is gone)."
            ),
            words!(
                review_step_conflicts = "conflict",
                note = "Beside a step of a plan under review: it cannot be done as it is."
            ),
            LineKind::Conflict,
        ),
        StepStatus::LeftOut { reason } => (
            words!(
                review_step_left_out_line = "{ $change } — { $reason }",
                change = said,
                reason = reason.clone(),
                note = "A step of a plan under review that will be left out as it applies, since \
                        what it acts on changed since the plan was made: the step (trash \
                        a.txt), then why (“a.txt” changed since the plan was made)."
            ),
            words!(
                review_step_left_out = "left out",
                note = "Beside a step of a plan under review: it will not be applied, as what it \
                        acts on changed since the plan was made; the rest applies."
            ),
            LineKind::LeftOut,
        ),
    }
}

/// The folder every step's paths are in, said once above the lines and
/// left out of them: the deepest that holds each path's own folder, so no
/// line says the folder itself as nothing. None at the root of a drive,
/// where nothing would be left out.
fn shared_folder(steps: &[(Change, StepStatus)]) -> Option<PathBuf> {
    let mut folders = steps
        .iter()
        .flat_map(|(change, _)| change.paths())
        .filter_map(Path::parent);
    let mut shared = folders.next()?.to_path_buf();
    for folder in folders {
        while !folder.starts_with(&shared) {
            if !shared.pop() {
                return None;
            }
        }
    }
    shared.parent().is_some().then_some(shared)
}

/// A plan's dry run as the dialog shows it, kept from when it is done:
/// every step and whether it applies. A step is made into its line only
/// while its row is on screen: a plan of ten thousand steps formats the
/// dozen shown.
pub struct Checked {
    /// Its steps as it will be done (a folder merged is many), each with
    /// what its dry run found.
    steps: Vec<(Change, StepStatus)>,
    /// For each line, the step asked it comes from (`Plan::reviewed`).
    origins: Vec<usize>,
    /// The folder its steps' paths share (`shared_folder`), and how the
    /// line above the steps writes it (`~/…`).
    folder: Option<(PathBuf, skwir_core::os_path::SaidPath)>,
    /// The names it finds taken that the user is asked about as it is
    /// applied (ADR-054): its lines show them settled as the defaults
    /// would.
    asked: usize,
    /// The steps asked it shows left out (`StepStatus::LeftOut`: what they
    /// act on changed since the plan was made, or cannot be read), with
    /// why: Apply leaves them out whatever it reads then.
    left: HashMap<usize, Words>,
    /// The steps asked a line of which cannot be done as it is.
    conflicting: HashSet<usize>,
    /// How many steps asked Apply applies, and how many of those conflict:
    /// kept as each is kept or left out, never counted as it is drawn.
    applies: usize,
    conflicts_applied: usize,
    /// Where its steps carry marks (ADR-095, 3): how sure their maker is,
    /// which the user keeps, and the line the keys are on.
    marks: Option<Marks>,
    /// For each line, what its step says the user should know of it
    /// (`PlanDiff::notes`); empty where none says anything.
    notes: Vec<Vec<Words>>,
    /// Whether a step of it stays done: Undo does not take it back.
    for_good: bool,
}

/// The marks of a plan's steps, as its review shows them.
pub(crate) struct Marks {
    /// Each step asked's mark, by its index; none for a step that is no
    /// guess, which is always kept.
    each: Vec<Option<StepMark>>,
    /// Whether each step asked is kept.
    kept: Vec<bool>,
    /// Under it a mark is unsure (`Plan::unsure_below`).
    threshold: f32,
    /// Whether the unsure start left out (`Plan::unsure_left_out`).
    unsure_left_out: bool,
    /// The line the keys are on (`ui.list_move`), whose step Space keeps or
    /// leaves out.
    cursor: usize,
    /// How many marked steps it has a box for (none shown left out), and
    /// how many of them are kept: kept as each is kept or left out.
    marked: usize,
    kept_count: usize,
    /// How many of those are unsure, and how many of them are kept: what
    /// Alt+U does (`Checked::keeps_unsure`), kept likewise.
    unsure: usize,
    unsure_kept: usize,
}

impl Marks {
    /// The marks of `plan`'s steps, read on the review's worker; `None`
    /// for a plan none of whose steps is marked, and for one whose steps say
    /// more of themselves (`Operation::notes`): it is applied or discarded
    /// whole, what they say in full in place of how sure its maker is.
    fn of(plan: &Plan) -> Option<Self> {
        let marked = plan.is_marked() && plan.steps.iter().all(|step| step.notes().is_empty());
        marked.then(|| Marks {
            each: plan.steps.iter().map(|step| step.mark().cloned()).collect(),
            kept: vec![true; plan.steps.len()],
            threshold: plan.unsure_below(),
            unsure_left_out: plan.unsure_left_out,
            cursor: 0,
            marked: 0,
            kept_count: 0,
            unsure: 0,
            unsure_kept: 0,
        })
    }
}

impl Checked {
    /// Where its steps' paths are, which their lines leave out: the
    /// folder they share, its controls shown, never obeyed.
    fn within(&self) -> Option<Words> {
        self.folder.as_ref().map(|(_, said)| {
            words!(
                review_within = "In { $folder }",
                folder = said,
                note = "Above a proposed plan's steps: the folder their paths are in, as \
                            the address writes it (~/Documents), which the steps leave out."
            )
        })
    }

    /// The dry run of a plan of `asked` steps, as `reviewed` says it, their
    /// marks `marks`, the unsure left out where they start so. Counts what
    /// Apply applies once, here, on the review's worker.
    fn of(reviewed: Reviewed, marks: Option<Marks>, asked: usize) -> Self {
        let Reviewed {
            diff,
            asked: names_asked,
            origins,
        } = reviewed;
        let origin = |line: usize| origins.get(line).copied().unwrap_or(line);
        let mut left = HashMap::new();
        let mut conflicting = HashSet::new();
        for (line, (_, status)) in diff.steps.iter().enumerate() {
            match status {
                StepStatus::LeftOut { reason } => {
                    left.insert(origin(line), reason.clone());
                }
                StepStatus::Conflict { .. } => {
                    conflicting.insert(origin(line));
                }
                StepStatus::Pending { .. } | StepStatus::AlreadyDone => {}
            }
        }
        let marks = marks.map(|mut marks| {
            let boxed = || {
                marks
                    .each
                    .iter()
                    .enumerate()
                    .filter(|(step, _)| !left.contains_key(step))
                    .filter_map(|(_, mark)| mark.as_ref())
            };
            let marked = boxed().count();
            let unsure = boxed()
                .filter(|mark| mark.is_unsure(marks.threshold))
                .count();
            (marks.marked, marks.kept_count) = (marked, marked);
            (marks.unsure, marks.unsure_kept) = (unsure, unsure);
            marks
        });
        let home = skwir_core::os_path::home();
        let mut checked = Checked {
            folder: shared_folder(&diff.steps).map(|folder| {
                let said = skwir_core::os_path::from_home_given(&folder, home.as_deref());
                (folder, said)
            }),
            for_good: diff
                .steps
                .iter()
                .any(|(_, status)| matches!(status, StepStatus::Pending { reversible: false })),
            steps: diff.steps,
            notes: diff.notes,
            asked: names_asked,
            applies: asked.saturating_sub(left.len()),
            conflicts_applied: conflicting.len(),
            origins,
            left,
            conflicting,
            marks,
        };
        if checked
            .marks
            .as_ref()
            .is_some_and(|marks| marks.unsure_left_out)
        {
            checked.set_unsure(false);
        }
        checked
    }

    /// The step asked that line `line` comes from.
    fn origin(&self, line: usize) -> usize {
        self.origins.get(line).copied().unwrap_or(line)
    }

    /// Whether the step asked `step` is shown left out.
    fn is_left(&self, step: usize) -> bool {
        self.left.contains_key(&step)
    }

    /// Whether Apply applies the step asked `step`: not shown left out, and
    /// kept where it is marked.
    fn kept(&self, step: usize) -> bool {
        !self.is_left(step)
            && self
                .marks
                .as_ref()
                .is_none_or(|marks| marks.kept.get(step).copied().unwrap_or(true))
    }

    /// The mark of the step line `line` comes from, if it has one.
    fn mark(&self, line: usize) -> Option<&StepMark> {
        let step = self.origin(line);
        self.marks.as_ref()?.each.get(step)?.as_ref()
    }

    /// Whether line `line` has a box: its step is marked and not shown
    /// left out.
    fn boxed(&self, line: usize) -> bool {
        self.mark(line).is_some() && !self.is_left(self.origin(line))
    }

    /// Whether it keeps a step to apply.
    fn keeps_any(&self) -> bool {
        self.applies > 0
    }

    /// Whether Apply applies it: something kept, and no step kept that
    /// cannot be done as it is.
    fn applicable(&self) -> bool {
        self.keeps_any() && self.conflicts_applied == 0
    }

    /// Whether Apply leaves a step out: shown left out, or unchecked.
    fn leaves_any(&self) -> bool {
        !self.left.is_empty()
            || self
                .marks
                .as_ref()
                .is_some_and(|marks| marks.kept_count < marks.marked)
    }

    /// Why Apply leaves out the step asked `step`, and whether the user
    /// did (`Plan::leaving_out`); `None` for one it applies.
    fn left_out(&self, step: usize) -> Option<(Words, bool)> {
        if let Some(why) = self.left.get(&step) {
            return Some((why.clone(), false));
        }
        (!self.kept(step)).then(|| (skwir_core::op::left_by_user(), true))
    }

    /// How many marked steps are kept, of how many have a box.
    fn marked_kept(&self) -> Option<(usize, usize)> {
        self.marks
            .as_ref()
            .map(|marks| (marks.kept_count, marks.marked))
    }

    /// The step asked `step` kept or left out by the user: counted.
    fn set_kept(&mut self, step: usize, kept: bool) {
        let conflicts = self.conflicting.contains(&step);
        let shown_left = self.is_left(step);
        let Some(marks) = self.marks.as_mut() else {
            return;
        };
        let unsure = !shown_left
            && marks
                .each
                .get(step)
                .and_then(Option::as_ref)
                .is_some_and(|mark| mark.is_unsure(marks.threshold));
        let Some(was) = marks.kept.get_mut(step) else {
            return;
        };
        if *was == kept {
            return;
        }
        *was = kept;
        if kept {
            marks.kept_count += 1;
            marks.unsure_kept += usize::from(unsure);
            self.applies += 1;
            self.conflicts_applied += usize::from(conflicts);
        } else {
            marks.kept_count -= 1;
            marks.unsure_kept -= usize::from(unsure);
            self.applies -= 1;
            self.conflicts_applied -= usize::from(conflicts);
        }
    }

    /// Keep or leave out the step line `line` comes from, where it has a
    /// box; whether it had.
    fn toggle(&mut self, line: usize) -> bool {
        if !self.boxed(line) {
            return false;
        }
        let step = self.origin(line);
        self.set_kept(step, !self.kept(step));
        true
    }

    /// Whether Alt+U keeps the unsure (`ui.review_unsure`, its button "Keep
    /// the unsure"): some marked step with a box is under the plan's
    /// threshold, and none of them is kept. Else it leaves them out. Read
    /// from the boxes as they stand, never from the last press, so one
    /// checked by hand makes it leave them out; counted as steps are kept
    /// or left out, never as the review is drawn.
    fn keeps_unsure(&self) -> bool {
        self.marks
            .as_ref()
            .is_some_and(|marks| marks.unsure > 0 && marks.unsure_kept == 0)
    }

    /// Alt+U: "Keep the unsure" where none of them is kept
    /// (`keeps_unsure`), else "Leave out the unsure". How many steps it
    /// changed: none only where no step with a box is unsure.
    fn press_unsure(&mut self) -> usize {
        let keep = self.keeps_unsure();
        self.set_unsure(keep)
    }

    /// Keep, or leave out, every marked step with a box under the plan's
    /// threshold. How many it changed.
    fn set_unsure(&mut self, kept: bool) -> usize {
        let Some(marks) = &self.marks else {
            return 0;
        };
        let unsure: Vec<usize> = marks
            .each
            .iter()
            .zip(&marks.kept)
            .enumerate()
            .filter(|(step, (mark, was))| {
                **was != kept
                    && !self.left.contains_key(step)
                    && mark
                        .as_ref()
                        .is_some_and(|mark| mark.is_unsure(marks.threshold))
            })
            .map(|(step, _)| step)
            .collect();
        for &step in &unsure {
            self.set_kept(step, kept);
        }
        unsure.len()
    }
}

/// What waits for the user's answer.
pub enum Review {
    /// A proposed plan, with its dry run once a worker has done it (it
    /// stats every step's files).
    Plan {
        plan: Plan,
        diff: Option<Box<Checked>>,
    },
    /// A question: an agent asks to run a command that acts.
    Question(Question),
    /// What becomes of the names a copy, a move or a link found taken.
    Clashes(Box<crate::clashes::Clashes>),
}

impl Review {
    fn applicable(&self) -> Option<bool> {
        match self {
            Review::Plan { diff, .. } => diff.as_deref().map(Checked::applicable),
            Review::Question(_) | Review::Clashes(_) => Some(true),
        }
    }

    /// Its dry run, once done, where its steps carry marks.
    fn marked(&self) -> Option<&Checked> {
        match self {
            Review::Plan {
                diff: Some(checked),
                ..
            } if checked.marks.is_some() => Some(checked),
            _ => None,
        }
    }

    fn marked_mut(&mut self) -> Option<&mut Checked> {
        match self {
            Review::Plan {
                diff: Some(checked),
                ..
            } if checked.marks.is_some() => Some(checked),
            _ => None,
        }
    }

    pub fn is_question(&self) -> bool {
        matches!(self, Review::Question(_) | Review::Clashes(_))
    }
}

/// The keyboard while a proposal is shown: its own focus, and what had it;
/// where its list is scrolled to.
pub struct ReviewFocus {
    pub focus: FocusHandle,
    pub(crate) cancel: FocusHandle,
    pub(crate) apply: FocusHandle,
    /// "Leave out the unsure", where the plan's steps carry marks.
    pub(crate) unsure: FocusHandle,
    scroll: UniformListScrollHandle,
    back: FocusReturn,
}

impl Shell {
    /// Queue proposals and dry-run each on a worker, in the lane of what
    /// its first step names (a proposal's steps lie together), a link on
    /// the way followed (`fs::reach::Reads::first`).
    pub fn add_reviews(&mut self, plans: Vec<Plan>, window: &mut Window, cx: &mut Context<Self>) {
        for plan in plans {
            let id = plan.id;
            let dry = plan.clone();
            let companions = std::sync::Arc::clone(&self.app.companions);
            // Its first step's path, read nowhere: a move out of the
            // trash says where it goes only once its item's records are
            // read, which is no work for the window's thread.
            let first = skwir_core::fs::reach::Reads::first(plan.steps.first().and_then(|step| {
                match step.asked_of() {
                    Some(path) => Some(path.to_path_buf()),
                    None => step
                        .describe()
                        .paths()
                        .next()
                        .map(std::path::Path::to_path_buf),
                }
            }));
            self.reviews.push_back(Review::Plan { plan, diff: None });
            self.off_thread(
                first,
                "review-diff",
                move || {
                    let marks = Marks::of(&dry);
                    Checked::of(dry.reviewed(&companions), marks, dry.steps.len())
                },
                move |this, done, _, cx| {
                    let waiting = this.reviews.iter_mut().find_map(|r| match r {
                        Review::Plan { plan, diff } if plan.id == id => Some(diff),
                        _ => None,
                    });
                    if let Some(diff) = waiting {
                        *diff = Some(Box::new(done));
                        cx.notify();
                    }
                },
                window,
                cx,
            );
        }
        cx.notify();
    }

    /// Queue questions asked of the user, after what waits already.
    pub fn add_questions(&mut self, questions: Vec<Question>, cx: &mut Context<Self>) {
        self.reviews
            .extend(questions.into_iter().map(Review::Question));
        cx.notify();
    }

    /// Queue the names plans found taken, after what waits already, what
    /// each brings pictured as it is read.
    pub fn add_clash_questions(&mut self, questions: Vec<ClashQuestion>, cx: &mut Context<Self>) {
        for question in questions {
            let mut clashes = crate::clashes::Clashes::new(question);
            crate::clashes::read_pictures(&self.app, &mut clashes, cx);
            self.reviews.push_back(Review::Clashes(Box::new(clashes)));
        }
        cx.notify();
    }

    /// The front proposal takes the keyboard once no other dialog holds it
    /// (a proposal arriving under an open prompt waits for the prompt), and
    /// gives it back when the last one is answered.
    pub fn sync_review_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (self.reviews.is_empty(), self.review_focus.is_some()) {
            (false, false) if !self.modal_open() => {
                let back = FocusReturn::capture(window, cx);
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                self.review_focus = Some(ReviewFocus {
                    focus,
                    cancel: cx.focus_handle(),
                    apply: cx.focus_handle(),
                    unsure: cx.focus_handle(),
                    scroll: UniformListScrollHandle::new(),
                    back,
                });
                cx.notify();
            }
            (true, true) => {
                if let Some(review) = self.review_focus.take() {
                    review.back.restore(window, &self.ui().focus, cx);
                }
                cx.notify();
            }
            _ => {}
        }
    }

    /// Set the proposal or question shown aside unanswered, as it stands
    /// (its steps marked), to take the keyboard again once no dialog holds
    /// it (`sync_review_focus`): Quit's question stands alone
    /// (`Shell::quit`).
    pub(crate) fn set_review_aside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(review) = self.review_focus.take() {
            review.back.restore(window, &self.ui().focus, cx);
            cx.notify();
        }
    }

    /// The front proposal, answered: the next one is read from its top.
    fn take_review(&mut self) -> Option<Review> {
        if let Some(focus) = &mut self.review_focus {
            focus.scroll = UniformListScrollHandle::new();
        }
        self.reviews.pop_front()
    }

    /// Up, Down and the page keys while a proposal has the keyboard
    /// (`ui.list_move`): they scroll its steps, or what a question says.
    /// The names a plan found taken are rows one walks (`clashes_move`).
    pub(crate) fn review_move(
        &mut self,
        mv: ListMove,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(review) = self
            .review_focus
            .as_ref()
            .filter(|r| r.focus.contains_focused(window, cx))
        else {
            return false;
        };
        // Marked, the keys walk the steps: Space keeps or leaves out the
        // one they are on, which stays in sight.
        if let Some(checked) = self.reviews.front_mut().and_then(Review::marked_mut)
            && let Some(marks) = checked.marks.as_mut()
        {
            let last = checked.steps.len().saturating_sub(1);
            let page = isize::try_from(MARKED_ROWS.shown.saturating_sub(1).max(1)).unwrap_or(1);
            let at = marks.cursor;
            marks.cursor = match mv {
                ListMove::By(rows) => at.saturating_add_signed(rows).min(last),
                ListMove::Page(pages) => at
                    .saturating_add_signed(pages.saturating_mul(page))
                    .min(last),
                ListMove::First => 0,
                ListMove::Last => last,
            };
            review
                .scroll
                .scroll_to_item(marks.cursor, gpui::ScrollStrategy::Nearest);
            cx.notify();
            return true;
        }
        ROWS.scroll(&review.scroll, mv, crate::sizes::Scale::of(window));
        cx.notify();
        true
    }

    /// Space in a review of marked steps (`ui.review_toggle`): keep or leave
    /// out the step the keys are on (ADR-095, 3).
    pub fn review_toggle(&mut self, cx: &mut Context<Self>) {
        let Some(checked) = self.reviews.front_mut().and_then(Review::marked_mut) else {
            return;
        };
        let line = checked.marks.as_ref().map_or(0, |marks| marks.cursor);
        if checked.toggle(line) {
            cx.notify();
        }
    }

    /// A step's row pressed: the keys go there, and its step is kept or left
    /// out, as Space does.
    fn review_press(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(review) = &self.review_focus {
            window.focus(&review.focus, cx);
        }
        if let Some(marks) = self
            .reviews
            .front_mut()
            .and_then(Review::marked_mut)
            .and_then(|checked| checked.marks.as_mut())
        {
            marks.cursor = line;
        }
        self.review_toggle(cx);
    }

    /// Alt+U (`ui.review_unsure`), its button saying which it does: every
    /// marked step under the plan's threshold left out ("Leave out the
    /// unsure"), or kept once none of them is ("Keep the unsure",
    /// `Checked::keeps_unsure`); said where none is unsure.
    pub fn review_unsure(&mut self, cx: &mut Context<Self>) {
        let Some(checked) = self.reviews.front_mut().and_then(Review::marked_mut) else {
            return;
        };
        if checked.press_unsure() == 0 {
            self.set_status(
                words!(
                    review_none_unsure = "No step you can keep or leave out is unsure",
                    note = "Said when Leave out the unsure (Alt+U) is pressed in a plan's review \
                            and no step with a checkbox is under the plan's threshold of \
                            confidence."
                ),
                false,
                cx,
            );
        }
        cx.notify();
    }

    /// Where Tab goes in the review in front (`Shell::walk_dialog`): its
    /// buttons; where its steps are marked, their list first, then "Leave
    /// out the unsure".
    pub(crate) fn review_stops(&self) -> Vec<FocusHandle> {
        let Some(review) = &self.review_focus else {
            return Vec::new();
        };
        if self.reviews.front().and_then(Review::marked).is_some() {
            vec![
                review.focus.clone(),
                review.unsure.clone(),
                review.cancel.clone(),
                review.apply.clone(),
            ]
        } else {
            vec![review.cancel.clone(), review.apply.clone()]
        }
    }

    /// Apply the front proposal, if its dry run found no conflict. It
    /// stays in front otherwise, for the user to discard.
    pub fn review_apply(&mut self, cx: &mut Context<Self>) {
        match self.reviews.front().map(Review::applicable) {
            Some(Some(true)) => match self.take_review() {
                // Checked again when its turn comes: all or nothing. The
                // steps the user left out are not in it (ADR-095, 3), nor
                // those it showed left out, whatever they read now: what
                // is kept applies as one plan, one undo entry.
                Some(Review::Plan { plan, diff }) => {
                    let plan = match diff.as_deref().filter(|checked| checked.leaves_any()) {
                        Some(checked) => plan.leaving_out(|step| checked.left_out(step)),
                        None => plan,
                    };
                    // Asked here: what it does goes to this window.
                    crate::finishing::ran(cx, plan.id, self.window_id);
                    self.app.apply_whole(plan);
                }
                Some(Review::Question(question)) if !self.app.answer(question.id, true) => {
                    let said = match question.asker {
                        Asker::Agent => words!(
                            review_agent_stopped_waiting =
                                "The agent stopped waiting: nothing was run"
                        ),
                        Asker::Room => words!(
                            review_copy_stopped_waiting =
                                "The copy stopped waiting: nothing was copied",
                            note = "A copy short of room asked whether to go on, and stopped \
                                    waiting for the answer."
                        ),
                        Asker::Connection => words!(
                            review_connection_stopped_waiting =
                                "It stopped waiting: nothing was connected",
                            note = "A connection to a server asked whether to go on, and \
                                    stopped waiting for the answer."
                        ),
                        Asker::Forget => words!(
                            review_forget_stopped_waiting =
                                "It stopped waiting: nothing was forgotten",
                            note = "Skwir asked whether to forget a password it keeps in the \
                                    keyring, and stopped waiting for the answer."
                        ),
                    };
                    self.set_status(said, false, cx);
                }
                Some(Review::Clashes(clashes))
                    if !self
                        .app
                        .answer_clashes(clashes.question.id, Some(clashes.answer())) =>
                {
                    self.set_status(
                        words!(
                            review_clashes_stopped_waiting = "It stopped waiting: nothing was done",
                            note = "An operation that found names taken asked what becomes of \
                                    them, and stopped waiting for the answer."
                        ),
                        false,
                        cx,
                    );
                }
                Some(Review::Question(_) | Review::Clashes(_)) | None => {}
            },
            Some(Some(false)) => {
                let nothing = match self.reviews.front() {
                    Some(Review::Plan {
                        diff: Some(checked),
                        ..
                    }) if !checked.keeps_any() => {
                        Some(checked.marked_kept().is_some_and(|(_, boxes)| boxes > 0))
                    }
                    _ => None,
                };
                let said = if nothing == Some(true) {
                    words!(
                        review_nothing_kept =
                            "Every step is left out: check one to apply, or discard the plan",
                        note = "Said when Apply is pressed in a plan's review where the user \
                                left out (unchecked) every step."
                    )
                } else if nothing == Some(false) {
                    words!(
                        review_all_left_out = "Every step is left out, as what it acts on \
                                               changed since the plan was made: discard the plan",
                        note = "Said when Apply is pressed in a plan's review where every step \
                                is left out, as the files they act on changed (or cannot be read) \
                                since the plan was made."
                    )
                } else {
                    words!(
                        review_has_conflicts =
                            "This proposal has conflicts; discard it or fix them"
                    )
                };
                self.set_status(said, true, cx);
            }
            Some(None) | None => {}
        }
        cx.notify();
    }

    pub fn review_cancel(&mut self, cx: &mut Context<Self>) {
        match self.take_review() {
            Some(Review::Plan { plan, .. }) => {
                self.app.dismissed(plan.id);
                self.set_status(
                    words!(
                        review_discarded = "Discarded proposal: { $title }",
                        title = plan.title.clone(),
                        note = "title: the plan proposed, by its title (rename 3 items)."
                    ),
                    false,
                    cx,
                );
            }
            Some(Review::Question(question)) => {
                self.app.answer(question.id, false);
                let said = match question.asker {
                    Asker::Agent => words!(
                        review_refused = "Refused: the agent was told",
                        note = "An agent asked to run a command that acts, and the user refused."
                    ),
                    Asker::Room => words!(
                        review_room_cancelled = "Cancelled: nothing was copied",
                        note = "A copy short of room asked whether to go on, and the user \
                                cancelled it."
                    ),
                    Asker::Connection => words!(
                        review_connection_cancelled = "Cancelled: nothing was connected",
                        note = "A connection to a server asked whether to go on, and the user \
                                cancelled it."
                    ),
                    Asker::Forget => words!(
                        review_forget_cancelled = "Cancelled: nothing was forgotten",
                        note = "Skwir asked whether to forget a password it keeps in the \
                                keyring, and the user cancelled."
                    ),
                };
                self.set_status(said, false, cx);
            }
            Some(Review::Clashes(clashes)) => {
                self.app.answer_clashes(clashes.question.id, None);
                let said = match clashes.question.clashes.first().map(|c| &c.act) {
                    Some(Act::Move) => words!(
                        review_clashes_cancelled_move = "Cancelled: nothing was moved",
                        note = "A move that found names taken asked what becomes of them, and \
                                the user cancelled it."
                    ),
                    Some(Act::Link) => words!(
                        review_clashes_cancelled_link = "Cancelled: nothing was linked",
                        note = "Links that found names taken asked what becomes of them, and \
                                the user cancelled them."
                    ),
                    // What it makes says it in words of its own.
                    Some(Act::Make { words, .. }) => words.cancelled.clone(),
                    Some(Act::Copy) | None => words!(
                        review_clashes_cancelled_copy = "Cancelled: nothing was copied",
                        note = "A copy that found names taken asked what becomes of them, and \
                                the user cancelled it."
                    ),
                };
                self.set_status(said, false, cx);
            }
            None => return,
        }
        cx.notify();
    }
}

pub fn render(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let review = shell.reviews.front()?;
    let handles = shell.review_focus.as_ref()?;
    if let Review::Clashes(clashes) = review {
        let pending = shell.reviews.len() - 1;
        return Some(crate::clashes::render(clashes, handles, pending, cx));
    }
    let focus = handles.focus.clone();
    let (cancel_focus, apply_focus) = (handles.cancel.clone(), handles.apply.clone());
    let theme = cx.global::<Theme>().clone();
    let applicable = review.applicable();
    let pending = shell.reviews.len() - 1;
    // What is asked, how much there is, what it leaves out, its lines, and
    // the words of its keys and buttons.
    let (title, size, note, list, hint, refuse, allow) = match review {
        Review::Plan { plan, diff } => {
            let steps = diff.as_ref().map_or(plan.steps.len(), |d| d.steps.len());
            // Marked (ADR-095, 3): how many of its marked steps are kept.
            let kept = diff.as_deref().and_then(Checked::marked_kept);
            // The names taken, asked about as it is applied: its lines say
            // what the defaults would do.
            let asked = diff.as_ref().map_or(0, |d| d.asked);
            let asked = (asked > 0).then(|| {
                words!(
                    review_names_taken = "{ $count ->
                        [one] { $count } name already taken: you choose what becomes of it as \
                            it is applied (shown here as both kept, folders merged).
                       *[other] { $count } names already taken: you choose what becomes of \
                            them as it is applied (shown here as both kept, folders merged).
                    }",
                    count = asked,
                    note = "Under a plan proposed for review: names it finds taken where it \
                            puts items, which the user is asked about as it is applied; its \
                            steps are listed as if both were kept."
                )
            });
            let note = match (plan.note.clone(), asked) {
                (Some(note), Some(asked)) => Some(words!(
                    review_note_then_names_taken = "{ $said } { $asked }",
                    said = note,
                    asked = asked,
                    note = "A proposed plan's own note (what it leaves out), then that names are \
                            taken where it puts items."
                )),
                (note, asked) => note.or(asked),
            };
            (
                match &plan.by {
                    Some(who) => words!(
                        review_proposes = "{ $who } proposes: { $title }",
                        who = who.clone(),
                        title = plan.title.clone(),
                        note = "The title of a plan proposed for review. who: who proposes it, \
                                as it names itself (an agent, a plugin); title: the plan's \
                                title (rename 3 items)."
                    ),
                    None => words!(
                        review_proposed = "Proposed: { $title }",
                        title = plan.title.clone(),
                        note = "The title of a plan proposed for review; title: the plan's \
                                title (rename 3 items)."
                    ),
                },
                if let Some((kept, marked)) = kept {
                    if pending > 0 {
                        words!(
                            review_kept_and_waiting = "{ $count ->
                                [one] { $kept } of { $count } step kept
                               *[other] { $kept } of { $count } steps kept
                            } · { $waiting } more waiting",
                            kept = kept,
                            count = marked,
                            waiting = pending,
                            note = "Beside the title of a proposed plan whose steps the user may \
                                    leave out (each has a checkbox): how many are kept (checked) \
                                    of how many, then how many other proposals and questions \
                                    wait after it."
                        )
                    } else {
                        words!(
                            review_kept = "{ $count ->
                                [one] { $kept } of { $count } step kept
                               *[other] { $kept } of { $count } steps kept
                            }",
                            kept = kept,
                            count = marked,
                            note = "Beside the title of a proposed plan whose steps the user may \
                                    leave out (each has a checkbox): how many are kept (checked) \
                                    of how many."
                        )
                    }
                } else if pending > 0 {
                    words!(
                        review_steps_and_waiting = "{ $count ->
                            [one] { $count } step
                           *[other] { $count } steps
                        } · { $waiting } more waiting",
                        count = steps,
                        waiting = pending,
                        note = "Beside a proposed plan's title: how many steps it has, then how \
                                many other proposals and questions wait after it."
                    )
                } else {
                    words!(
                        review_steps = "{ $count ->
                            [one] { $count } step
                           *[other] { $count } steps
                        }",
                        count = steps,
                        note = "Beside a proposed plan's title: how many steps it has."
                    )
                },
                note,
                plan_lines(diff.as_deref(), &handles.scroll, shell.a11y, &theme, cx),
                plan_hint(
                    diff.as_deref(),
                    shell.keys_for("ui.review_unsure", &serde_json::json!({})),
                ),
                words!(
                    review_discard = "Discard",
                    note = "A button: drop a plan proposed for review, doing nothing."
                ),
                words!(
                    review_apply = "Apply",
                    note = "A button: carry out a plan proposed for review."
                ),
            )
        }
        Review::Clashes(_) => return None,
        Review::Question(question) => {
            let (note, hint, refuse, allow) = match question.asker {
                Asker::Agent => (
                    words!(
                        review_agent_asks = "It acts without a plan to review: allow it this \
                                             once, or refuse and the agent is told.",
                        note = "Under what an agent asks to run: a command that acts at once."
                    ),
                    words!(
                        review_agent_hint = "Enter allows it once, Escape refuses",
                        note = "The keys of what an agent asks to run."
                    ),
                    words!(
                        review_refuse = "Refuse",
                        note = "A button: refuse what an agent asks to run; the agent is told."
                    ),
                    words!(
                        review_allow = "Allow",
                        note = "A button: let an agent run what it asks, this once."
                    ),
                ),
                Asker::Room => (
                    words!(
                        review_room_asks = "Nothing is copied until you answer.",
                        note = "Under the question of a copy short of room where it writes."
                    ),
                    words!(
                        review_room_hint = "Enter copies anyway, Escape cancels",
                        note = "The keys of the question of a copy short of room."
                    ),
                    words!(
                        review_cancel = "Cancel",
                        note = "A button: answer a question by doing nothing."
                    ),
                    words!(
                        review_copy_anyway = "Copy anyway",
                        note = "A button: copy although there may not be room where it writes."
                    ),
                ),
                Asker::Connection => (
                    words!(
                        review_connection_asks = "Nothing is sent to the server until you answer.",
                        note = "Under the question of a connection to a server Skwir cannot \
                                vouch for."
                    ),
                    words!(
                        review_connection_hint = "Enter connects, Escape cancels",
                        note = "The keys of the question of a connection to a server."
                    ),
                    words!(
                        review_cancel = "Cancel",
                        note = "A button: answer a question by doing nothing."
                    ),
                    words!(
                        review_connect = "Connect",
                        note = "A button: connect to the server although Skwir cannot vouch for \
                                it."
                    ),
                ),
                Asker::Forget => (
                    words!(
                        review_forget_asks = "Nothing is forgotten until you answer.",
                        note = "Under the question before Skwir forgets a password it keeps in \
                                the keyring."
                    ),
                    words!(
                        review_forget_hint = "Enter forgets it, Escape cancels",
                        note = "The keys of the question before Skwir forgets a password it \
                                keeps in the keyring."
                    ),
                    words!(
                        review_cancel = "Cancel",
                        note = "A button: answer a question by doing nothing."
                    ),
                    words!(
                        review_forget = "Forget",
                        note = "A button: have Skwir remove from the keyring the password it \
                                keeps, which it cannot bring back."
                    ),
                ),
            };
            (
                question.title.clone(),
                if pending > 0 {
                    words!(
                        review_waiting = "{ $waiting } more waiting",
                        waiting = pending,
                        note = "Beside a question's title: how many other proposals and \
                                questions wait after it."
                    )
                } else {
                    Words::default()
                },
                Some(note),
                ROWS.text(
                    "review-detail",
                    // What forgetting does is a sentence, not a command's
                    // arguments: in the words' font.
                    div()
                        .text_color(theme.text)
                        .when(question.asker == Asker::Forget, |d| {
                            d.font_family(theme.font.clone())
                        })
                        .child(question.detail.say()),
                    &handles.scroll,
                    &theme,
                ),
                hint,
                refuse,
                allow,
            )
        }
    };
    // Where the steps' paths are, which their lines leave out.
    let within = match review {
        Review::Plan {
            diff: Some(checked),
            ..
        } => checked.within().map(|within| within.say()),
        _ => None,
    };
    let (title, size) = (title.say(), size.say());
    // Marked, "Leave out the unsure" before Discard and Apply, or "Keep
    // the unsure" once none of them is kept: what Alt+U does now.
    let unsure = review.marked().map(|checked| {
        let said = if checked.keeps_unsure() {
            words!(
                review_keep_unsure = "Keep the unsure",
                note = "A button of a plan's review whose steps say how sure their maker is, \
                        where every step under the plan's threshold of confidence is unchecked: \
                        check them all again. In its place, once one is checked: Leave out the \
                        unsure."
            )
        } else {
            words!(
                review_leave_out_unsure = "Leave out the unsure",
                note = "A button of a plan's review whose steps say how sure their maker is: \
                        uncheck every step under the plan's threshold of confidence. In its \
                        place, once none of them is checked: Keep the unsure."
            )
        };
        modal::pressed(
            controls::button(
                "review-unsure",
                said.say(),
                None,
                ButtonStyle::Plain,
                &handles.unsure,
                &theme,
            ),
            |this, _, cx| this.review_unsure(cx),
            cx,
        )
    });
    let panel = modal::panel("review", 720., &theme)
        .when(shell.a11y, |d| d.aria_label(title.clone()))
        .p_3()
        .gap_2()
        .track_focus(&focus)
        .key_context(keymap::REVIEW)
        .child(
            div()
                .flex()
                .items_center()
                .child(div().flex_1().text_title().child(title))
                .child(div().text_small().text_color(theme.text_muted).child(size)),
        )
        // What the plan left out, and why; what a question means.
        .when_some(note, |d, note| {
            d.child(
                div()
                    .text_body()
                    .text_color(theme.text_muted)
                    .child(note.say()),
            )
        })
        .when_some(within, |d, within| {
            d.child(clipped(
                div()
                    .id("review-folder")
                    .text_small()
                    .text_color(theme.text_muted)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_middle(),
                within,
            ))
        })
        .child(list.text_body().font_family(theme.code_font.clone()))
        .child(modal::footer(
            hint.say(),
            unsure.into_iter().chain([
                modal::pressed(
                    controls::button(
                        "review-cancel",
                        refuse.say(),
                        None,
                        ButtonStyle::Plain,
                        &cancel_focus,
                        &theme,
                    ),
                    |this, _, cx| this.review_cancel(cx),
                    cx,
                ),
                modal::pressed(
                    controls::button(
                        "review-apply",
                        allow.say(),
                        Some("check"),
                        // What cannot be undone is said so.
                        if matches!(review, Review::Question(q) if q.asker == Asker::Forget) {
                            ButtonStyle::Danger
                        } else {
                            ButtonStyle::Plain
                        },
                        &apply_focus,
                        &theme,
                    )
                    .when(applicable != Some(true), |d| d.opacity(0.5)),
                    |this, _, cx| this.review_apply(cx),
                    cx,
                ),
            ]),
            &theme,
        ));
    // Neither a press outside nor Escape on another dialog discards a
    // proposal: only its own buttons and keys answer it.
    Some(modal::modal(panel, 80., 6, |_, _, _| {}, &theme, cx))
}

/// The keys a plan's review says beside its buttons, as its dry run
/// (`checked`, `None` while each step is checked) stands: where nothing is
/// kept, how to keep some, first the keys bound to keep the unsure
/// (`unsure`, `ui.review_unsure`'s: Alt+U unless the user binds others)
/// where unsure steps are left out (`Checked::keeps_unsure`) and a key
/// keeps them.
fn plan_hint(checked: Option<&Checked>, unsure: Option<String>) -> Words {
    // Marked (ADR-095, 3): how many of its marked steps are kept.
    let kept = checked.and_then(Checked::marked_kept);
    let nothing_kept = checked.is_some_and(|d| !d.keeps_any());
    let marked = kept.is_some_and(|(_, boxes)| boxes > 0);
    let unsure =
        unsure.filter(|_| nothing_kept && marked && checked.is_some_and(Checked::keeps_unsure));
    match (checked.map(Checked::applicable), unsure) {
        (Some(true), _) if kept.is_some() => words!(
            review_marked_hint = "Space keeps or leaves out a step, Enter applies \
                                  what is kept (undoable), Escape discards",
            note = "The keys of a plan proposed for review whose steps the user may \
                    leave out (each has a checkbox)."
        ),
        (Some(true), _) if checked.is_some_and(|checked| checked.for_good) => words!(
            review_apply_for_good_hint =
                "Enter applies, and Undo does not take it all back; Escape discards",
            note = "The keys of a plan proposed for review a step of which cannot be undone (an application removed by Flatpak)."
        ),
        (Some(true), _) => words!(
            review_apply_hint = "Enter applies (undoable), Escape discards",
            note = "The keys of a plan proposed for review."
        ),
        (Some(false), Some(keys)) => words!(
            review_nothing_kept_unsure_hint = "Nothing is kept to apply: { $keys } keeps the \
                                               unsure, Space keeps a step, Escape discards",
            keys = skwir_core::words::Keys(keys),
            note = "Where the keys of a proposed plan are said, when the user left out \
                    (unchecked) every step and some of them are unsure (under the plan's \
                    threshold of confidence). keys: the keys that check those again (Alt+U)."
        ),
        (Some(false), None) if nothing_kept && marked => words!(
            review_nothing_kept_hint = "Nothing is kept to apply: Space keeps a step, \
                                        Escape discards",
            note = "Where the keys of a proposed plan are said, when the user left \
                    out (unchecked) every step."
        ),
        (Some(false), None) if nothing_kept => words!(
            review_all_left_out_hint = "Every step is left out, as what it acts on \
                                        changed: Escape discards",
            note = "Where the keys of a proposed plan are said, when every step is \
                    left out as the files they act on changed (or cannot be read) \
                    since the plan was made."
        ),
        (Some(false), None) => words!(
            review_cannot_apply = "Cannot apply: fix the conflicts first",
            note = "Where the keys of a proposed plan are said, when a step of it \
                    cannot be done."
        ),
        (None, _) => words!(
            review_checking = "Checking…",
            note = "Where the keys of a proposed plan are said, while each step is \
                    checked."
        ),
    }
}

/// A plan's steps, each one's change and status once its dry run is done,
/// all of them under a scrollbar.
fn plan_lines(
    diff: Option<&Checked>,
    scroll: &UniformListScrollHandle,
    a11y: bool,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> gpui::Stateful<gpui::Div> {
    match diff {
        // Its steps marked: each a check box, the keys' the active
        // descendant, in a group the count of what is kept names.
        Some(checked) if checked.marks.is_some() => {
            let named = a11y
                .then(|| checked.marked_kept())
                .flatten()
                .map(|(kept, count)| {
                    words!(
                        review_steps_group = "{ $count ->
                            [one] Steps, { $kept } of { $count } kept
                           *[other] Steps, { $kept } of { $count } kept
                        }",
                        kept = kept,
                        count = count,
                        note = "What a screen reader calls the list of a plan's steps the user \
                                may leave out (each a checkbox): how many are kept of how many."
                    )
                    .say()
                });
            MARKED_ROWS
                .list(
                    "review-steps",
                    checked.steps.len(),
                    scroll,
                    theme,
                    |shell, range, window, cx| marked_rows(shell, range, window, cx),
                    cx,
                )
                .role(gpui::Role::Group)
                .when_some(named, gpui::StatefulInteractiveElement::aria_label)
        }
        // Its steps say more of themselves than a line does: all of it,
        // however long, under each.
        Some(checked) if !checked.notes.is_empty() => ROWS
            .text(
                "review-steps",
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(noted_steps(checked, a11y, theme)),
                scroll,
                theme,
            )
            .role(gpui::Role::List),
        Some(checked) => ROWS
            .list(
                "review-steps",
                checked.steps.len(),
                scroll,
                theme,
                |shell, range, _, cx| step_rows(shell, range, cx),
                cx,
            )
            .role(gpui::Role::List),
        None => ROWS.text(
            "review-steps",
            div().text_color(theme.text_muted).child(
                words!(
                    review_checking_steps = "Checking each step…",
                    note = "Where a proposed plan's steps are listed, while each is checked."
                )
                .say(),
            ),
            scroll,
            theme,
        ),
    }
}

/// Each step of a plan whose steps say more of themselves than what they do
/// (`Operation::notes`): its line whole, its state, and under them what it
/// says. A plan of these is of a few steps (the files dropped to install),
/// so that all are made.
fn noted_steps(checked: &Checked, a11y: bool, theme: &Theme) -> Vec<gpui::Stateful<gpui::Div>> {
    let folder = checked.folder.as_ref().map(|(folder, _)| folder.as_path());
    checked
        .steps
        .iter()
        .enumerate()
        .map(|(i, (change, status))| {
            let (text, status, kind) = line(change, status, folder);
            let notes = checked.notes.get(i).map_or(&[][..], Vec::as_slice);
            let said = a11y.then(|| step_said(&text, &status, notes));
            div()
                .id(("step-row", i))
                .role(gpui::Role::ListItem)
                .when_some(said, |d, said| d.aria_label(said).aria_position_in_set(i))
                .w_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .text_body()
                        .font_family(theme.code_font.clone())
                        .text_color(kind.color(theme))
                        .child(div().flex_1().min_w_0().child(text.say()))
                        .child(
                            div()
                                .flex_none()
                                .text_color(theme.text_muted)
                                .child(status.say()),
                        ),
                )
                .children(notes.iter().map(|note| {
                    div()
                        .pl_2()
                        .font_family(theme.font.clone())
                        .text_small()
                        .text_color(theme.text_muted)
                        .child(note.say())
                }))
        })
        .collect()
}

/// What a screen reader says of a step: the step, its state, then what the
/// user should know of it.
fn step_said(text: &Words, status: &Words, notes: &[Words]) -> String {
    let step = words!(
        review_step_said = "{ $step }, { $status }",
        step = text.clone(),
        status = status.clone(),
        note = "What a screen reader says of a proposed plan's step: the step, then \
                its state (pending)."
    );
    if notes.is_empty() {
        return step.say();
    }
    let more: Vec<String> = notes.iter().map(Words::say).collect();
    words!(
        review_step_said_more = "{ $step }. { $more }",
        step = step,
        more = more.join(" "),
        note = "What a screen reader says of a proposed plan's step whose review says more of it: the step and its state, then sentences of what the user should know."
    )
    .say()
}

/// The steps in `range` of the plan shown, the only ones made into lines.
fn step_rows(shell: &Shell, range: Range<usize>, cx: &mut Context<Shell>) -> Vec<AnyElement> {
    let Some(Review::Plan {
        diff: Some(checked),
        ..
    }) = shell.reviews.front()
    else {
        return Vec::new();
    };
    let theme = cx.global::<Theme>();
    let font = theme.code_font.clone();
    range
        .filter_map(|i| {
            let (change, status) = checked.steps.get(i)?;
            let folder = checked.folder.as_ref().map(|(folder, _)| folder.as_path());
            let (text, status, kind) = line(change, status, folder);
            let color = kind.color(theme);
            let said = shell.a11y.then(|| step_said(&text, &status, &[]));
            let (text, status) = (text.say(), status.say());
            Some(
                div()
                    .id(("step-row", i))
                    .role(gpui::Role::ListItem)
                    .when_some(said, |d, said| d.aria_label(said).aria_position_in_set(i))
                    .w_full()
                    .h(sized(ROWS.height))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_body()
                    .font_family(font.clone())
                    .text_color(color)
                    // Cut in the middle: a line ends with what it comes
                    // to (the new name, where it goes).
                    .child(clipped(
                        div()
                            .id(("step", i))
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis_middle(),
                        text,
                    ))
                    .child(div().flex_none().text_color(theme.text_muted).child(status))
                    .into_any_element(),
            )
        })
        .collect()
}

/// The steps in `range` of the plan shown, where they carry marks (ADR-095,
/// 3): each line as `step_rows` makes it, a check box before it where its
/// step asked is marked, and under it how sure its maker is (a bar, unsure
/// ones in the warning's color, and how many in a hundred) and why. A row
/// pressed is Space on it. Only those on screen are made.
fn marked_rows(
    shell: &Shell,
    range: Range<usize>,
    window: &Window,
    cx: &mut Context<Shell>,
) -> Vec<AnyElement> {
    let Some(checked) = shell.reviews.front().and_then(Review::marked) else {
        return Vec::new();
    };
    let Some(marks) = &checked.marks else {
        return Vec::new();
    };
    let focused = shell
        .review_focus
        .as_ref()
        .is_some_and(|review| review.focus.is_focused(window));
    let theme = cx.global::<Theme>().clone();
    let folder = checked.folder.as_ref().map(|(folder, _)| folder.as_path());
    range
        .filter_map(|i| {
            let (change, status) = checked.steps.get(i)?;
            let (text, status, kind) = line(change, status, folder);
            let mark = checked.mark(i);
            let kept = checked.kept(checked.origin(i));
            // A step shown left out has no box: Apply leaves it out.
            let boxed = checked.boxed(i);
            let cursor = marks.cursor == i;
            let unsure = mark.is_some_and(|mark| mark.is_unsure(marks.threshold));
            let color = match kind {
                LineKind::Pending if kept => theme.text,
                LineKind::Pending | LineKind::Done | LineKind::LeftOut => theme.text_muted,
                LineKind::Conflict => theme.error,
            };
            let percent = mark.map(|mark| {
                // Within 0 and 100: a confidence is kept within 0 and 1.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let percent = (mark.confidence * 100.).round() as u32;
                percent
            });
            let said = shell.a11y.then(|| step_said(&text, &status, &[]));
            let described =
                shell
                    .a11y
                    .then(|| mark.zip(percent))
                    .flatten()
                    .map(|(mark, percent)| {
                        words!(
                            review_step_mark_said = "{ $reason } ({ $percent }% sure)",
                            reason = mark.reason.clone(),
                            percent = percent,
                            note = "What a screen reader says after a proposed plan's step whose \
                                maker says how sure it is: why (a whole sentence of its own), \
                                then how sure, in percent (80% sure)."
                        )
                        .say()
                    });
            let (text, status) = (text.say(), status.say());
            let row = div()
                .id(("step-row", i))
                .role(if boxed {
                    gpui::Role::CheckBox
                } else {
                    gpui::Role::ListItem
                })
                .when(boxed, |d| {
                    d.aria_toggled(if kept {
                        gpui::Toggled::True
                    } else {
                        gpui::Toggled::False
                    })
                })
                .when_some(said, |d, said| d.aria_label(said).aria_position_in_set(i))
                .when_some(
                    described,
                    gpui::StatefulInteractiveElement::aria_description,
                )
                .when(
                    cursor,
                    gpui::StatefulInteractiveElement::aria_active_descendant,
                )
                .w_full()
                .h(sized(MARKED_ROWS.height))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded_md()
                .border_1()
                .border_color(gpui::transparent_black())
                .when(focused && cursor, |d| d.border_color(theme.accent))
                .when(boxed, |d| {
                    d.cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.review_press(i, window, cx);
                        }))
                })
                .child(if boxed {
                    controls::check_box(kept, &theme)
                } else {
                    // As wide as a check box: the lines stand in one column.
                    div().flex_none().size(gpui::px(16.))
                });
            let words = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_body()
                        .font_family(theme.code_font.clone())
                        .text_color(color)
                        // Cut in the middle: a line ends with what it comes
                        // to (the new name, where it goes).
                        .child(clipped(
                            div()
                                .id(("step", i))
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis_middle(),
                            text,
                        ))
                        .child(div().flex_none().text_color(theme.text_muted).child(status)),
                )
                .when_some(mark.zip(percent), |d, (mark, percent)| {
                    let fill = if unsure { theme.warning } else { theme.accent };
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_small()
                            .font_family(theme.font.clone())
                            .text_color(theme.text_muted)
                            .whitespace_nowrap()
                            // How sure, as a bar: its length the share.
                            .child(
                                div()
                                    .flex_none()
                                    .w(sized(BAR))
                                    .h(gpui::px(4.))
                                    .rounded_full()
                                    .bg(theme.border)
                                    .child(
                                        div()
                                            .h_full()
                                            .rounded_full()
                                            .bg(fill)
                                            .w(gpui::relative(mark.confidence)),
                                    ),
                            )
                            .child(
                                div().flex_none().child(
                                    words!(
                                        review_mark_percent = "{ $percent }%",
                                        percent = percent,
                                        note = "Beside a bar under a proposed plan's step: how \
                                                sure its maker is of it, in percent (80%)."
                                    )
                                    .say(),
                                ),
                            )
                            .child(clipped(
                                div()
                                    .id(("step-reason", i))
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_ellipsis(),
                                mark.reason.say(),
                            )),
                    )
                });
            Some(row.child(words).into_any_element())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use skwir_core::op::{Change, PlanDiff, StepStatus};
    use skwir_core::words::Words;

    use skwir_core::op::{Reviewed, StepMark};

    use super::{Checked, LineKind, Marks, line, plan_hint, shared_folder};

    /// What a review of `steps` shows, each line its own step.
    fn reviewed(steps: Vec<(Change, StepStatus)>) -> Reviewed {
        Reviewed {
            origins: (0..steps.len()).collect(),
            diff: PlanDiff {
                title: Words::as_written("t"),
                note: None,
                steps,
                notes: Vec::new(),
                marks: Vec::new(),
                threshold: None,
                unsure_left_out: false,
            },
            asked: 0,
        }
    }

    /// A plan's marked steps are kept or left out one by one; "Leave out
    /// the unsure" leaves out those under its threshold; a step not marked
    /// is always kept; a conflict holds Apply back only while its step is
    /// kept, and leaving out every step leaves nothing to apply.
    #[test]
    fn marked_steps_are_kept_or_left_out_and_the_unsure_go_together() {
        let pending = StepStatus::Pending { reversible: true };
        let at = |name: &str| PathBuf::from(format!("/data/it's “{name}”"));
        let steps = vec![
            (Change::Trash { path: at("a") }, pending.clone()),
            (
                Change::Trash { path: at("b") },
                StepStatus::Conflict {
                    reason: Words::as_written("gone"),
                },
            ),
            (Change::Trash { path: at("c") }, pending.clone()),
            (Change::Trash { path: at("d") }, pending),
        ];
        let why = || Words::as_written("why");
        let marks = Marks {
            each: vec![
                Some(StepMark::new(0.9, why())),
                Some(StepMark::new(0.2, why())),
                None,
                Some(StepMark::new(0.4, why())),
            ],
            kept: vec![true; 4],
            threshold: 0.5,
            unsure_left_out: false,
            cursor: 0,
            marked: 0,
            kept_count: 0,
            unsure: 0,
            unsure_kept: 0,
        };
        let mut checked = Checked::of(reviewed(steps), Some(marks), 4);
        let left = |checked: &Checked| -> Vec<Option<bool>> {
            (0..4)
                .map(|step| checked.left_out(step).map(|(_, by_user)| by_user))
                .collect()
        };
        assert!(!checked.applicable(), "a conflict kept holds Apply back");
        assert_eq!(checked.marked_kept(), Some((3, 3)));
        assert!(!checked.leaves_any(), "all kept: the plan as it is");
        assert_eq!(checked.set_unsure(false), 2);
        assert_eq!(checked.set_unsure(false), 0, "none left to leave out");
        assert!(checked.applicable(), "its conflict left out");
        assert_eq!(left(&checked), [None, Some(true), None, Some(true)]);
        assert!(!checked.toggle(2), "a step not marked is always kept");
        assert!(checked.toggle(0));
        assert_eq!(checked.marked_kept(), Some((0, 3)));
        assert!(checked.keeps_any(), "the step not marked");
        assert!(checked.toggle(3));
        assert_eq!(left(&checked), [Some(true), Some(true), None, None]);
        assert!(checked.toggle(1));
        assert!(!checked.applicable(), "its conflict kept again");
    }

    /// A plan whose unsure steps start left out (`Plan::leaving_unsure_out`,
    /// ADR-095: pictures that look alike): its review starts with them
    /// unchecked, the sure and the unmarked kept, and Apply applies none of
    /// them until checked; with every step unsure, nothing is applied until
    /// one is.
    #[test]
    fn unsure_steps_start_left_out_where_the_plan_says_so() {
        use skwir_core::Plan;
        use skwir_core::op::{EntryRef, Operation, Seen, Trash};
        let pending = StepStatus::Pending { reversible: true };
        let at = |name: &str| PathBuf::from(format!("/data/it's “{name}”"));
        let why = || Words::as_written("looks like the one kept");
        let step = |name: &str, sure: Option<f32>| -> Box<dyn Operation> {
            let trash = skwir_core::op::AsSeen::new(
                Trash {
                    entry: EntryRef::new(skwir_core::FileId::new(1, 1), at(name)),
                },
                Seen::new(),
            );
            match sure {
                Some(sure) => Box::new(trash.marked(StepMark::new(sure, why()))),
                None => Box::new(trash),
            }
        };
        let plan = Plan::with_steps(
            Words::as_written("move them to the trash"),
            vec![
                step("a", Some(0.9)),
                step("b", Some(0.3)),
                step("c", None),
                step("d", Some(0.2)),
            ],
        )
        .leaving_unsure_out();
        let lines = |names: &[&str]| -> Vec<(Change, StepStatus)> {
            names
                .iter()
                .map(|name| (Change::Trash { path: at(name) }, pending.clone()))
                .collect()
        };
        let mut checked = Checked::of(reviewed(lines(&["a", "b", "c", "d"])), Marks::of(&plan), 4);
        let left = |checked: &Checked| -> Vec<Option<bool>> {
            (0..4)
                .map(|step| checked.left_out(step).map(|(_, by_user)| by_user))
                .collect()
        };
        assert_eq!(left(&checked), [None, Some(true), None, Some(true)]);
        assert_eq!(checked.marked_kept(), Some((1, 3)));
        assert!(checked.leaves_any() && checked.applicable());
        let applied = plan.clone().leaving_out(|step| checked.left_out(step));
        let paths: Vec<PathBuf> = applied
            .steps
            .iter()
            .flat_map(|step| {
                step.describe()
                    .paths()
                    .map(PathBuf::from)
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(paths, [at("a"), at("c")]);
        assert!(checked.toggle(1), "checked by the user");
        assert_eq!(left(&checked), [None, None, None, Some(true)]);
        // Without the plan's word, all start kept.
        let plan = Plan::with_steps(
            Words::as_written("t"),
            vec![step("b", Some(0.3)), step("d", Some(0.2))],
        );
        let checked = Checked::of(reviewed(lines(&["b", "d"])), Marks::of(&plan), 2);
        assert_eq!(checked.marked_kept(), Some((2, 2)));
        // Every step unsure: nothing to apply until one is checked.
        let plan = plan.leaving_unsure_out();
        let mut checked = Checked::of(reviewed(lines(&["b", "d"])), Marks::of(&plan), 2);
        assert_eq!(checked.marked_kept(), Some((0, 2)));
        assert!(!checked.keeps_any() && !checked.applicable());
        assert!(checked.toggle(1));
        assert!(checked.applicable());
        let applied = plan.leaving_out(|step| checked.left_out(step));
        assert_eq!(applied.steps.len(), 1);
    }

    /// Alt+U toggles (the user's choice, 2026-12-09). With every unsure
    /// step left out, as a review of similar pictures starts, it is "Keep
    /// the unsure" and checks them all, Apply then applying them; pressed
    /// again, "Leave out the unsure" unchecks them. Which it does is read
    /// from the boxes as they stand, never from the last press: one unsure
    /// step checked by hand makes it leave them out. A sure step, a step
    /// not marked and a step shown left out are never touched, and with no
    /// unsure step to check nothing changes.
    #[test]
    fn alt_u_keeps_the_unsure_once_none_is_kept_else_leaves_them_out() {
        use skwir_core::Plan;
        use skwir_core::op::{EntryRef, Operation, Seen, Trash};
        let pending = StepStatus::Pending { reversible: true };
        let at = |name: &str| PathBuf::from(format!("/data/it's “{name}”"));
        let why = || Words::as_written("looks like the one kept");
        let step = |name: &str, sure: Option<f32>| -> Box<dyn Operation> {
            let trash = skwir_core::op::AsSeen::new(
                Trash {
                    entry: EntryRef::new(skwir_core::FileId::new(1, 1), at(name)),
                },
                Seen::new(),
            );
            match sure {
                Some(sure) => Box::new(trash.marked(StepMark::new(sure, why()))),
                None => Box::new(trash),
            }
        };
        let changed = Words::as_written("“d” changed since the plan was made");
        let lines = |names: &[&str]| -> Vec<(Change, StepStatus)> {
            names
                .iter()
                .map(|name| {
                    let status = if *name == "d" {
                        StepStatus::LeftOut {
                            reason: changed.clone(),
                        }
                    } else {
                        pending.clone()
                    };
                    (Change::Trash { path: at(name) }, status)
                })
                .collect()
        };
        let left = |checked: &Checked, count: usize| -> Vec<Option<bool>> {
            (0..count)
                .map(|step| checked.left_out(step).map(|(_, by_user)| by_user))
                .collect()
        };
        let applied = |plan: &Plan, checked: &Checked| -> Vec<PathBuf> {
            plan.clone()
                .leaving_out(|step| checked.left_out(step))
                .steps
                .iter()
                .flat_map(|step| {
                    step.describe()
                        .paths()
                        .map(PathBuf::from)
                        .collect::<Vec<_>>()
                })
                .collect()
        };
        // a sure, b and c unsure, d unsure but shown left out (its file
        // changed), e not marked; the unsure start left out.
        let plan = Plan::with_steps(
            Words::as_written("move them to the trash"),
            vec![
                step("a", Some(0.9)),
                step("b", Some(0.3)),
                step("c", Some(0.2)),
                step("d", Some(0.1)),
                step("e", None),
            ],
        )
        .leaving_unsure_out();
        let names = ["a", "b", "c", "d", "e"];
        let mut checked = Checked::of(reviewed(lines(&names)), Marks::of(&plan), 5);
        let start = [None, Some(true), Some(true), Some(false), None];
        assert_eq!(left(&checked, 5), start);
        assert_eq!(checked.marked_kept(), Some((1, 3)));
        assert!(checked.keeps_unsure(), "none kept: Keep the unsure");
        // Pressed: every unsure step with a box kept, and applied.
        assert_eq!(checked.press_unsure(), 2);
        assert_eq!(left(&checked, 5), [None, None, None, Some(false), None]);
        assert_eq!(checked.marked_kept(), Some((3, 3)));
        assert!(!checked.keeps_unsure(), "kept: Leave out the unsure");
        assert_eq!(
            applied(&plan, &checked),
            [at("a"), at("b"), at("c"), at("e")]
        );
        // Again: left out, as it started.
        assert_eq!(checked.press_unsure(), 2);
        assert_eq!(left(&checked, 5), start);
        assert!(checked.keeps_unsure());
        // The sure step left out by hand stays so either way.
        assert!(checked.toggle(0));
        assert_eq!(checked.press_unsure(), 2);
        assert_eq!(
            left(&checked, 5),
            [Some(true), None, None, Some(false), None]
        );
        assert_eq!(checked.press_unsure(), 2);
        assert_eq!(checked.marked_kept(), Some((0, 3)));
        assert!(checked.keeps_any(), "the step not marked");
        // One unsure step checked by hand: Alt+U leaves it out, whatever
        // was pressed last.
        assert!(checked.toggle(2));
        assert!(!checked.keeps_unsure(), "one is kept");
        assert_eq!(checked.press_unsure(), 1);
        assert_eq!(
            left(&checked, 5),
            [Some(true), Some(true), Some(true), Some(false), None]
        );
        assert!(checked.keeps_unsure());

        // Every step unsure, as similar pictures are: nothing kept until
        // Alt+U keeps them all, then Apply applies every one.
        let plan = Plan::with_steps(
            Words::as_written("move them to the trash"),
            vec![step("b", Some(0.3)), step("c", Some(0.2))],
        )
        .leaving_unsure_out();
        let mut checked = Checked::of(reviewed(lines(&["b", "c"])), Marks::of(&plan), 2);
        assert!(!checked.applicable() && checked.keeps_unsure());
        // Its keys say Alt+U first, which keeps them.
        let hint = |checked: &Checked| plan_hint(Some(checked), Some("Alt+U".into())).english();
        assert_eq!(
            hint(&checked),
            "Nothing is kept to apply: Alt+U keeps the unsure, Space keeps a step, Escape \
             discards"
        );
        // The keys bound to it, whichever (a Mac names Option), and none
        // named where no key keeps the unsure.
        assert_eq!(
            plan_hint(Some(&checked), Some("⌥U".into())).english(),
            "Nothing is kept to apply: ⌥U keeps the unsure, Space keeps a step, Escape discards"
        );
        assert_eq!(
            plan_hint(Some(&checked), None).english(),
            "Nothing is kept to apply: Space keeps a step, Escape discards"
        );
        assert_eq!(checked.press_unsure(), 2);
        assert!(checked.applicable() && !checked.leaves_any());
        assert!(hint(&checked).starts_with("Space keeps or leaves out a step"));
        assert_eq!(applied(&plan, &checked), [at("b"), at("c")]);
        assert_eq!(checked.press_unsure(), 2);
        assert!(!checked.applicable());

        // No step unsure: the button leaves out, and nothing changes.
        let plan = Plan::with_steps(
            Words::as_written("t"),
            vec![step("a", Some(0.9)), step("e", None)],
        );
        let mut checked = Checked::of(reviewed(lines(&["a", "e"])), Marks::of(&plan), 2);
        assert!(!checked.keeps_unsure());
        assert_eq!(checked.press_unsure(), 0);
        assert_eq!(checked.marked_kept(), Some((1, 1)));

        // Every step sure, each left out by hand: nothing for Alt+U to
        // keep, its keys say Space.
        let plan = Plan::with_steps(Words::as_written("t"), vec![step("a", Some(0.9))]);
        let mut checked = Checked::of(reviewed(lines(&["a"])), Marks::of(&plan), 1);
        assert!(checked.toggle(0));
        assert!(!checked.keeps_any() && !checked.keeps_unsure());
        assert_eq!(
            hint(&checked),
            "Nothing is kept to apply: Space keeps a step, Escape discards"
        );
    }

    /// A plan a step of which cannot be undone is not said to be undoable.
    #[test]
    fn the_keys_say_where_undo_does_not_take_it_back() {
        let hint = |reversible: bool| {
            let trash = |name: &str| Change::Trash {
                path: PathBuf::from(format!("/data/{name}")),
            };
            let steps = vec![
                (trash("a"), StepStatus::Pending { reversible: true }),
                (trash("b"), StepStatus::Pending { reversible }),
            ];
            plan_hint(Some(&Checked::of(reviewed(steps), None, 2)), None).english()
        };
        assert_eq!(hint(true), "Enter applies (undoable), Escape discards");
        assert_eq!(
            hint(false),
            "Enter applies, and Undo does not take it all back; Escape discards"
        );
    }

    /// A step that says more of itself than what it does (`Operation::notes`).
    #[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
    struct Said(String);

    impl skwir_core::op::Kind for Said {
        const KIND: &'static str = "said";
    }

    impl skwir_core::op::Effect for Said {
        fn describe(&self) -> Change {
            Change::Trash {
                path: PathBuf::from("/data").join(&self.0),
            }
        }
        fn notes(&self) -> Vec<Words> {
            vec![Words::as_written(format!("It opens {}.", self.0))]
        }
        fn check(&self, _: &skwir_core::op::StepContext) -> StepStatus {
            StepStatus::Pending { reversible: true }
        }
        fn apply(
            &self,
            _: &skwir_core::op::StepContext,
        ) -> anyhow::Result<Option<Box<dyn skwir_core::op::Operation>>> {
            Ok(None)
        }
    }

    /// What each step says of itself is on its own lines, whoever marked
    /// the plan: marks given beside them hide none of it.
    #[test]
    fn a_step_s_notes_stay_with_it_marked_or_not() {
        use skwir_core::op::{Marked, Plan};
        let plan = Plan::with_steps(
            Words::as_written("install"),
            vec![
                Box::new(Said("a".into())),
                Box::new(Marked::new(
                    Said("b".into()),
                    StepMark::new(0.1, Words::as_written("a guess")),
                )),
            ],
        );
        assert!(Marks::of(&plan).is_none());
        let reviewed = plan.reviewed(&std::sync::Arc::default());
        let checked = Checked::of(reviewed, Marks::of(&plan), plan.steps.len());
        let notes: Vec<Vec<String>> = checked
            .notes
            .iter()
            .map(|notes| notes.iter().map(Words::english).collect())
            .collect();
        assert_eq!(notes, [["It opens a."], ["It opens b."]]);
        assert!(checked.kept(0) && checked.kept(1));
        assert_eq!(
            super::step_said(
                &Words::as_written("install a"),
                &Words::as_written("pending"),
                &checked.notes[0]
            ),
            "install a, pending. It opens a."
        );
    }

    /// A step the review shows left out (what it acts on changed since the
    /// plan was made) has no box, is not counted, and Apply leaves it out
    /// whatever it reads then (review R2A-2); with every step so, nothing
    /// is applied.
    #[test]
    fn a_step_shown_left_out_is_left_out_by_apply() {
        let pending = StepStatus::Pending { reversible: true };
        let at = |name: &str| PathBuf::from(format!("/data/“{name}”"));
        let changed = Words::as_written("“b” changed since the plan was made");
        let steps = vec![
            (Change::Trash { path: at("a") }, pending.clone()),
            (
                Change::Trash { path: at("b") },
                StepStatus::LeftOut {
                    reason: changed.clone(),
                },
            ),
            (Change::Trash { path: at("c") }, pending),
        ];
        let why = || Words::as_written("why");
        let marks = Marks {
            each: vec![Some(StepMark::new(0.9, why())); 3],
            kept: vec![true; 3],
            threshold: 0.5,
            unsure_left_out: false,
            cursor: 0,
            marked: 0,
            kept_count: 0,
            unsure: 0,
            unsure_kept: 0,
        };
        let mut checked = Checked::of(reviewed(steps.clone()), Some(marks), 3);
        assert_eq!(checked.marked_kept(), Some((2, 2)), "no box for it");
        assert!(!checked.boxed(1));
        assert!(!checked.toggle(1), "it cannot be checked again");
        assert!(checked.leaves_any());
        assert_eq!(checked.left_out(1), Some((changed.clone(), false)));
        assert_eq!(checked.left_out(0), None);
        assert!(checked.applicable());
        // A plan without marks leaves it out too.
        let checked = Checked::of(reviewed(steps), None, 3);
        assert!(checked.leaves_any() && checked.applicable());
        assert_eq!(checked.left_out(1), Some((changed.clone(), false)));
        // Every step so: nothing to apply.
        let all = vec![(
            Change::Trash { path: at("b") },
            StepStatus::LeftOut { reason: changed },
        )];
        let checked = Checked::of(reviewed(all), None, 1);
        assert!(!checked.keeps_any() && !checked.applicable());
    }

    /// The lines leave out the folder the steps share, which is said once;
    /// a step on that folder itself is said from the folder above.
    #[test]
    fn lines_are_said_from_the_folder_their_steps_share() {
        let at = |path: &str| PathBuf::from(format!("/data/it's a café{path}"));
        let pending = StepStatus::Pending { reversible: true };
        let steps = vec![
            (
                Change::Rename {
                    from: at("/sub/a  draft.txt"),
                    to: at("/sub/b.txt"),
                },
                pending.clone(),
            ),
            (
                Change::Move {
                    from: at("/c.txt"),
                    to: at("/archive/c.txt"),
                },
                pending.clone(),
            ),
        ];
        let folder = shared_folder(&steps);
        assert_eq!(folder, Some(at("")));
        let said: Vec<_> = steps
            .iter()
            .map(|(c, s)| line(c, s, folder.as_deref()).0.english())
            .collect();
        assert_eq!(
            said,
            [
                "rename sub/a  draft.txt -> sub/b.txt",
                "move c.txt -> archive/c.txt"
            ]
        );
        // The folder itself made: said from its own folder.
        let mut with_it = steps.clone();
        with_it.push((
            Change::Create {
                path: at(""),
                directory: true,
                words: None,
            },
            pending.clone(),
        ));
        assert_eq!(shared_folder(&with_it), Some(PathBuf::from("/data")));
        // Nothing shared but the root, or no step: every path whole.
        let apart = vec![(
            Change::Move {
                from: PathBuf::from("/a/x"),
                to: PathBuf::from("/b/x"),
            },
            pending,
        )];
        assert_eq!(shared_folder(&apart), None);
        assert_eq!(shared_folder(&[]), None);
        // The dry run says it as the address writes it.
        let count = steps.len();
        let checked = Checked::of(reviewed(steps), None, count);
        let (folder, said) = checked.folder.clone().unwrap();
        assert_eq!(folder, at(""));
        assert_eq!(said, skwir_core::os_path::from_home(&at("")));
        assert_eq!(
            checked.within().map(|within| within.english()),
            Some(format!("In {}", said.controls_shown()))
        );
    }

    /// The folder a plan's steps share is said with its controls shown,
    /// never obeyed: `a` + U+202E + `gpj.exe` never reads `aexe.jpg` above
    /// the steps the user is asked to confirm.
    #[test]
    fn the_folder_above_a_plan_shows_its_controls() {
        let at = |path: &str| PathBuf::from(format!("/data/a\u{202e}gpj.exe{path}"));
        let pending = StepStatus::Pending { reversible: true };
        let steps = vec![
            (Change::Delete { path: at("/x.txt") }, pending.clone()),
            (Change::Delete { path: at("/y.txt") }, pending),
        ];
        let count = steps.len();
        let checked = Checked::of(reviewed(steps), None, count);
        let within = checked.within().expect("a folder shared");
        for said in [within.say_plain(), within.english(), within.say()] {
            assert!(said.contains("a⟨RLO⟩gpj.exe"), "{said:?}");
            assert!(!said.contains('\u{202e}'), "{said:?}");
        }
    }

    #[test]
    fn diff_lines_carry_change_text_and_status() {
        let diff = PlanDiff {
            title: Words::as_written("t"),
            note: None,
            steps: vec![
                (
                    Change::Rename {
                        from: PathBuf::from("/a/x"),
                        to: PathBuf::from("/a/y"),
                    },
                    StepStatus::Pending { reversible: true },
                ),
                (
                    Change::Trash {
                        path: PathBuf::from("/a/z"),
                    },
                    StepStatus::AlreadyDone,
                ),
                (
                    Change::Metadata {
                        path: PathBuf::from("/a/w"),
                        field: "tags".into(),
                        words: None,
                    },
                    StepStatus::Conflict {
                        reason: Words::as_written("gone"),
                    },
                ),
            ],
            notes: Vec::new(),
            marks: Vec::new(),
            threshold: None,
            unsure_left_out: false,
        };
        let l: Vec<_> = diff
            .steps
            .iter()
            .map(|(c, s)| {
                let (text, status, kind) = line(c, s, None);
                (text.english(), status.english(), kind)
            })
            .collect();
        assert_eq!(
            l[0],
            (
                "rename /a/x -> /a/y".into(),
                "pending".into(),
                LineKind::Pending
            )
        );
        assert_eq!(
            l[1],
            ("trash /a/z".into(), "already done".into(), LineKind::Done)
        );
        assert_eq!(
            l[2],
            (
                "set tags on /a/w — gone".into(),
                "conflict".into(),
                LineKind::Conflict
            )
        );
    }
}
