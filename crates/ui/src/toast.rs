//! Toasts: what just happened, with the way back. One answer at a time,
//! drawn over the files at the last pane's lower right, above Activity's
//! strip (`activity.rs`, ADR-114), or over the preview on the whole screen.
//! What runs is not a toast: Activity shows it, docked at the window's foot.
//! A plan's answer is built here as it ends ("Moved 3 items to Trash",
//! Undo), and kept in Activity's `Earlier` too. A question that stays
//! (`App::ask_quietly`) stands beneath: what is said meanwhile is drawn
//! over it, and it comes back once that goes.
//!
//! The only animation is a short entrance that ends by itself; nothing here
//! keeps the UI awake.

use crate::sides::Sides;
use crate::sizes::TextSizes;
use crate::sizes::sized;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{Animation, AnimationExt, AnyElement, Context, SharedString, div, prelude::*, px};
use skwir_core::op::{Change, Counted, PlanId, RunKind, Tally, Tenses, Transfer};
use skwir_core::words;
use skwir_core::words::{Folder, Name, Size, Words};

use crate::controls::{self, ButtonStyle};
use crate::format;
use crate::shell::Shell;
use crate::theme::Theme;
use crate::work::Taken;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Info,
    Success,
    Error,
}

/// A button on a toast: a label, the command it runs, and whether it
/// answers the toast.
#[derive(Clone, Debug)]
pub struct Action {
    /// Said where it is drawn, in the window's language.
    pub label: Words,
    pub command: String,
    pub args: serde_json::Value,
    /// Whether pressing it answers the toast, which then goes: every
    /// button but a link that answers nothing (`NotifyAction::answers`), which
    /// leaves it up.
    pub answers: bool,
}

#[derive(Clone, Debug)]
pub struct Toast {
    /// What it says first; what was said after it since is `after`.
    pub text: Words,
    pub tone: Tone,
    /// Its buttons, in their order (a plan stopped by an error: Retry,
    /// Undo).
    pub actions: Vec<Action>,
    /// What it says after `text`, in the order it was said: the parts it is
    /// made of, kept as data, never read back from what it says (ADR-139).
    after: Vec<After>,
    /// The plugin that said it (`App::notify_from`): turned off, what it
    /// said goes, its words no longer said nor its buttons run.
    owner: Option<String>,
    /// Its own focus handles, made as it is first drawn (`render_answer`)
    /// and kept with it, joined again included (`Shell::say_with`).
    keys: Option<Keys>,
}

/// The focus handles of one toast's buttons and Close, stops of the
/// window's Tab (`window.focus_next` walks only those), and its own: never
/// lent to the buttons of another drawn where they were (a question that
/// stays and the toast said over it, a toast and the one replacing it).
/// The keyboard on one of them stays there while the toast is drawn, and
/// once it is not, the pane takes it (the shell's focus-lost fallback),
/// never another toast's button, which a key meant for this one would
/// press (an Enter meant for a question's No undoing a copy).
#[derive(Clone, Debug)]
struct Keys {
    close: gpui::FocusHandle,
    /// One for each of its buttons, in their order.
    actions: Vec<gpui::FocusHandle>,
}

/// What a toast says after what it said first.
#[derive(Clone, Debug, PartialEq)]
enum After {
    /// Words said with it while it was shown (`Shell::say_with`): what a
    /// reveal says of the answer it joins.
    Said(Words),
    /// Its plan, stopped by its server, goes on by itself once the server
    /// answers again (`Taken::WaitsForServer`).
    GoesOn,
}

impl Toast {
    /// A toast saying `text`, with its buttons.
    pub fn new(text: impl Into<Words>, tone: Tone, actions: Vec<Action>) -> Toast {
        Toast {
            text: text.into(),
            tone,
            actions,
            after: Vec::new(),
            owner: None,
            keys: None,
        }
    }

    /// Said for the plugin `owner`, where one said it: it goes once that is
    /// turned off (`Shell::follow_owners`).
    pub(crate) fn said_by(mut self, owner: Option<String>) -> Toast {
        self.owner = owner;
        self
    }

    /// What it says, whole: what it said first, then what was said after
    /// it, in order. Said where it is drawn.
    pub fn said(&self) -> Words {
        self.after
            .iter()
            .fold(self.text.clone(), |said, after| match after {
                After::Said(then) => words!(
                    toast_joined = "{ $said }. { $then }",
                    said = said,
                    then = then.clone(),
                    note = "An answer, then what was said while it was shown (Renamed “a.txt” \
                            to “.a.txt”. Hidden files are shown, “.a.txt” among them)."
                ),
                After::GoesOn => goes_on(said),
            })
    }
}

/// `said` of an action its server stopped, then that it goes on by itself
/// once the server answers again: its toast's and the desktop's notice.
pub(crate) fn goes_on(said: Words) -> Words {
    words!(
        toast_goes_on = "{ $said }. It goes on by itself once the server answers again",
        said = said,
        note = "said: what the action's answer says, its server not answering (Couldn't copy \
                “a.txt” to Docs: …)."
    )
}

/// What the end of a run is said as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ToldAs {
    /// What its steps did (Deleted 3 items permanently).
    #[default]
    Steps,
    /// The end of a move another application made by copying the files
    /// cut here, which it removes (`Work::ends_move`, ADR-062, 8): that
    /// move (Moved 3 items to where they were pasted).
    MoveEnd,
}

/// A plan being applied.
#[derive(Clone, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts of a run, each said or drawn on its own"
)]
pub struct Running {
    pub plan: PlanId,
    pub title: Words,
    pub run: RunKind,
    /// For an undo, the title of the action it takes back, which the toast
    /// says (`ExecEvent::Started::undoes`).
    pub(crate) undoes: Option<Words>,
    /// Applied by Skwir by itself (`Plan::by_itself`): done, it is said by
    /// the History alone.
    pub by_itself: bool,
    /// The trash of the server keeping what it deletes for good, as the
    /// plan's maker worked it out (`ExecEvent::Started::kept_in`): what
    /// the toast says they went to.
    pub(crate) kept_in: Option<Words>,
    pub total: usize,
    /// First change that was applied, to name a single item in the result,
    /// and the name the user knows its file by where its path says another
    /// (`Progress::named`: an item of a trash).
    first: Option<Change>,
    first_named: Option<String>,
    /// The change whose step failed, to say what could not be done, and
    /// its file's name as the user knows it.
    failed: Option<Change>,
    failed_named: Option<String>,
    /// What stopped it, said alone, where its error began with the step's
    /// own words (`Progress::reason`).
    failed_reason: Option<Words>,
    /// What the user asked for, where the steps are not its items (a
    /// merge, a replace), as `Started` said it, before the plan was
    /// checked: what the result says when `Finished` says nothing better.
    /// Shared: a retried plan's names every item placed, and what runs is
    /// read once a frame (`activity::Under`).
    items: Option<Arc<skwir_core::op::Items>>,
    /// Waiting where it would answer Cancel, until resumed.
    pub(crate) paused: bool,
    pub(crate) cancelling: bool,
    /// What a plan its server stopped had left, going on by itself once
    /// the server answered again (ADR-080, 9).
    pub(crate) going_on: bool,
    /// What its end is said as: what its steps did, or the move it ends.
    pub(crate) told_as: ToldAs,
    /// The share its bar said last (`f32` bits: in order as the shares
    /// are, none being below 0), kept for every copy a frame reads
    /// (`activity::Under`): what `said_share` never goes back from.
    pub(crate) said: Arc<std::sync::atomic::AtomicU32>,
}

impl Running {
    /// A plan just started (`ExecEvent::Started`): `going_on` when it goes
    /// on from one its server stopped (`ExecEvent::GoesOn`).
    pub(crate) fn started(
        plan: PlanId,
        title: Words,
        run: RunKind,
        total: usize,
        items: Option<skwir_core::op::Items>,
        going_on: bool,
    ) -> Self {
        Running {
            plan,
            title,
            run,
            undoes: None,
            by_itself: false,
            kept_in: None,
            total,
            first: None,
            first_named: None,
            failed: None,
            failed_named: None,
            failed_reason: None,
            items: items.map(Arc::new),
            paused: false,
            cancelling: false,
            going_on,
            told_as: ToldAs::Steps,
            said: Arc::default(),
        }
    }

    /// How far its bar is (`share`), never back from what it said before:
    /// into a mount that sends after, a plan not sized is as far as the
    /// server has of what it wrote, counted by its items, which a large
    /// item written to the mount's cache would take back.
    pub(crate) fn said_share(&self, t: &Transfer) -> f32 {
        let now = share(self.total, t);
        let before = self
            .said
            .fetch_max(now.to_bits(), std::sync::atomic::Ordering::Relaxed);
        now.max(f32::from_bits(before))
    }

    /// A step made (`ExecEvent::Step`): the count, and the change that
    /// names what was done or what could not be.
    pub(crate) fn stepped(&mut self, progress: &skwir_core::op::Progress) {
        self.total = progress.total;
        if progress.error.is_some() {
            self.failed = Some(progress.change.clone());
            self.failed_named.clone_from(&progress.named);
            self.failed_reason.clone_from(&progress.reason);
        } else if self.first.is_none() {
            self.first = Some(progress.change.clone());
            self.first_named.clone_from(&progress.named);
        }
    }

    /// The first change applied.
    pub(crate) fn first(&self) -> Option<&Change> {
        self.first.as_ref()
    }

    /// A plan just started, for tests elsewhere.
    #[cfg(test)]
    pub(crate) fn for_test(plan: PlanId, title: &str, run: RunKind, total: usize) -> Self {
        Running::started(
            plan,
            Words::as_written(title.to_owned()),
            run,
            total,
            None,
            false,
        )
    }
}

#[derive(Default)]
pub struct ToastState {
    /// The one said last, drawn over what stands.
    pub current: Option<Toast>,
    /// The questions that stay (`App::ask_quietly`, ADR-142 5), beneath
    /// what is said over them: the first drawn while nothing else is and
    /// again once that goes, ended by its own answers or its Close, and by
    /// its owner (`App::question_stands`); the next one stands then. Each
    /// owner has one at most, asked again in place of the one it asked;
    /// another owner's waits its turn (ADR-153, 5: the question asked once
    /// is never lost to another's).
    standing: std::collections::VecDeque<Standing>,
    /// Counts the questions that stood, which a button drawn on one names.
    stood: u64,
    /// Moves whenever what is drawn changes: each is drawn anew, its
    /// entrance played and its live region heard.
    generation: u64,
    /// Whether the time of the current one runs: from when it is said, or,
    /// held back while the History is open, from when it is first drawn.
    timed: bool,
}

/// A question that stays, beneath what is said over it.
struct Standing {
    toast: Toast,
    /// Who asked it and which of its questions it is
    /// (`Notification::question`): its owner turned off, or the question
    /// taken back or asked again, it goes, and its buttons run nothing.
    asked: Option<Asked>,
    /// Which one it is (`ToastState::stood`).
    id: u64,
    /// Whether it was drawn: its asker is told the first time
    /// (`ToastState::question_drawn`, `App::question_drawn`).
    drawn: bool,
}

/// Who asked a question that stays, and which of its questions it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) owner: String,
    pub(crate) question: u64,
}

/// The toast a frame drew, which the buttons drawn on it and its Close
/// end, though another was said over it since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drawn {
    /// One said over what stands, by its generation.
    Said(u64),
    /// What stands, by its count (`Standing::id`).
    Standing(u64),
}

impl ToastState {
    /// `toast` is said, replacing the current one: its generation, and how
    /// many seconds it stays from now, unless `held` (the History is open,
    /// and none is drawn): its time then begins as it is first drawn
    /// (`drawn`).
    fn say(&mut self, toast: Toast, held: bool) -> (u64, Option<u64>) {
        let seconds = shown_for(&toast);
        self.current = Some(toast);
        self.generation += 1;
        self.timed = !held;
        (self.generation, self.timed.then_some(seconds))
    }

    /// The toast of generation `answer`, while it is the one shown, saying
    /// `said` after what it says, its actions kept (`Shell::say_with`).
    fn joined(&self, answer: Option<u64>, said: &Words) -> Option<Toast> {
        let toast = self
            .current
            .as_ref()
            .filter(|_| answer == Some(self.generation))?;
        let mut joined = toast.clone();
        joined.after.push(After::Said(said.clone()));
        Some(joined)
    }

    /// The current one is drawn: its generation and how many seconds it
    /// stays, when its time begins now.
    fn drawn(&mut self) -> Option<(u64, u64)> {
        if self.timed {
            return None;
        }
        let seconds = shown_for(self.current.as_ref()?);
        self.timed = true;
        Some((self.generation, seconds))
    }

    /// Who asked the question that stays drawn now, the first time it is
    /// (`App::question_drawn`: a question asked once counts itself asked
    /// then, ADR-153, 5); `None` while what is said is drawn over it, or
    /// once it was told.
    fn question_drawn(&mut self) -> Option<Asked> {
        if self.current.is_some() {
            return None;
        }
        let standing = self.standing.front_mut()?;
        if standing.drawn {
            return None;
        }
        standing.drawn = true;
        standing.asked.clone()
    }

    /// `toast`, a question that stays, stands beneath what is said: in
    /// place of the one its owner asked before, wherever that waits, else
    /// after those of other owners. Drawn now where it is first and nothing
    /// is said over it.
    fn stand(&mut self, toast: Toast, asked: Option<Asked>) {
        self.stood += 1;
        let owner = asked.as_ref().map(|asked| asked.owner.clone());
        let standing = Standing {
            toast,
            asked,
            id: self.stood,
            drawn: false,
        };
        let same = self
            .standing
            .iter()
            .position(|waiting| waiting.asked.as_ref().map(|asked| &asked.owner) == owner.as_ref());
        let first = if let Some(at) = same {
            self.standing[at] = standing;
            at == 0
        } else {
            self.standing.push_back(standing);
            self.standing.len() == 1
        };
        if first && self.current.is_none() {
            self.generation += 1;
        }
    }

    /// The focus handles of what is drawn (`shown`), its own, made by
    /// `make` as it is first drawn (`Keys`).
    fn shown_keys(&mut self, mut make: impl FnMut() -> gpui::FocusHandle) -> Option<Keys> {
        let toast = match (&mut self.current, self.standing.front_mut()) {
            (Some(toast), _) => toast,
            (None, Some(standing)) => &mut standing.toast,
            (None, None) => return None,
        };
        let buttons = toast.actions.len();
        let keys = toast.keys.get_or_insert_with(|| Keys {
            close: make(),
            actions: Vec::new(),
        });
        while keys.actions.len() < buttons {
            keys.actions.push(make());
        }
        Some(keys.clone())
    }

    /// What is drawn: the one said last, else the first that stands.
    fn shown(&self) -> Option<(&Toast, Drawn)> {
        match (&self.current, self.standing.front()) {
            (Some(toast), _) => Some((toast, Drawn::Said(self.generation))),
            (None, Some(standing)) => Some((&standing.toast, Drawn::Standing(standing.id))),
            (None, None) => None,
        }
    }

    /// What its owner no longer says goes: the one said, where the plugin
    /// that said it is off (`on` false for it), and the question standing,
    /// where it no longer stands (`stands` false for it,
    /// `App::question_stands`): its owner turned off, or the question
    /// answered or made moot elsewhere, or asked again. Gone, its words are
    /// no longer said, nor its buttons run. Whether one went.
    fn owners_gone(&mut self, on: impl Fn(&str) -> bool, stands: impl Fn(&Asked) -> bool) -> bool {
        let said = self
            .current
            .as_ref()
            .and_then(|toast| toast.owner.as_deref())
            .is_some_and(|owner| !on(owner));
        if said {
            self.dismiss();
        }
        let gone: Vec<u64> = self
            .standing
            .iter()
            .filter(|standing| standing.asked.as_ref().is_some_and(|asked| !stands(asked)))
            .map(|standing| standing.id)
            .collect();
        gone.into_iter()
            .fold(said, |went, id| self.close(Drawn::Standing(id)) || went)
    }

    /// Who asked what `drawn` is, while it is the question standing.
    fn asked(&self, drawn: Drawn) -> Option<&Asked> {
        let Drawn::Standing(id) = drawn else {
            return None;
        };
        self.standing
            .iter()
            .find(|standing| standing.id == id)?
            .asked
            .as_ref()
    }

    /// The one said over what stands goes (its caller done with it, its
    /// time over), and what stands is drawn again.
    fn dismiss(&mut self) {
        if self.current.take().is_some() {
            self.generation += 1;
        }
    }

    /// The toast a frame drew goes (its Close, an answer pressed on it),
    /// while it is there still: one said over a question ends that one,
    /// never the question, and a question's answer ends the question,
    /// though a toast was said over it since. Whether it went.
    fn close(&mut self, drawn: Drawn) -> bool {
        match drawn {
            Drawn::Said(generation) => {
                if generation != self.generation || self.current.is_none() {
                    return false;
                }
                self.dismiss();
            }
            Drawn::Standing(id) => {
                let Some(at) = self.standing.iter().position(|standing| standing.id == id) else {
                    return false;
                };
                self.standing.remove(at);
                // The next that stands is drawn in its place.
                if at == 0 && self.current.is_none() {
                    self.generation += 1;
                }
            }
        }
        true
    }

    /// One of the buttons drawn on `drawn` is pressed: it goes where the
    /// button answers it, and a link that answers nothing leaves it up, a
    /// question to be answered once the page is read (ADR-142 5). Whether
    /// it went.
    fn pressed(&mut self, drawn: Drawn, action: &Action) -> bool {
        action.answers && self.close(drawn)
    }

    /// The time of the one said at `generation` is over: it goes, unless
    /// another replaced it since, and what stands is drawn again. Whether
    /// it went.
    fn over(&mut self, generation: u64) -> bool {
        self.close(Drawn::Said(generation))
    }
}

/// How a sentence about `change` names a path: the file it acts on by
/// `named` where the step said it (an item of a trash, by the name it had),
/// any other path by its own name. The name is bare: the message quotes
/// it, as its language quotes (`Name`).
fn naming<'a>(change: Option<&'a Change>, named: Option<&'a str>) -> impl Fn(&Path) -> Name + 'a {
    let subject = change.and_then(Change::subject);
    move |path: &Path| match named {
        Some(named) if subject == Some(path) => Name(named.to_owned()),
        _ => Name::of(path),
    }
}

/// What the toast names a run by: an undo by the action it takes back
/// (`Running::undoes`), any other by its title.
fn said_title(running: &Running) -> Words {
    match (&running.undoes, running.run) {
        (Some(undoes), RunKind::Undo) => undoes.clone(),
        _ => running.title.clone(),
    }
}

/// What an applied plan did, in a sentence: the item by name when there is
/// one (by `named`, where the step said the name the user knows it by), a
/// count otherwise. Falls back to the plan's title (`title`: an undo's,
/// the action it takes back, `said_title`). A title or a step's own words
/// that begin the sentence are its heading (`Words::heading`).
pub fn describe(
    title: &Words,
    run: RunKind,
    first: Option<&Change>,
    named: Option<&str>,
    applied: usize,
    kept_in: Option<&Words>,
) -> Words {
    let name = naming(first, named);
    let one = applied == 1;
    match first {
        _ if run == RunKind::Undo => words!(
            toast_undid = "Undid: { $title }",
            title = title.clone(),
            note = "title: the action an undo took back (copy 3 items to Docs)."
        ),
        Some(Change::Trash { path }) => words!(
            toast_trashed = "{ $count ->
                [1] Moved { $name } to Trash
               *[other] Moved { $count } items to Trash
            }",
            count = applied,
            name = name(path)
        ),
        Some(Change::Restore { path }) => words!(
            toast_restored = "{ $count ->
                [1] Restored { $name }
               *[other] Restored { $count } items
            }",
            count = applied,
            name = name(path)
        ),
        // Kept by its server (a cloud's trash, ADR-086), never said gone.
        Some(Change::Delete { path }) => {
            if let Some(trash) = kept_in {
                words!(
                    toast_deleted_kept = "{ $count ->
                        [1] Deleted { $name } (in { $trash })
                       *[other] Deleted { $count } items (in { $trash })
                    }",
                    count = applied,
                    name = name(path),
                    trash = trash.clone(),
                    note = "trash: the trash the server keeps what is deleted in, as it names \
                            it (Google Drive's trash), words said inside a sentence that carry \
                            their own determiner: add no article before it."
                )
            } else {
                words!(
                    toast_deleted = "{ $count ->
                        [1] Deleted { $name } permanently
                       *[other] Deleted { $count } items permanently
                    }",
                    count = applied,
                    name = name(path)
                )
            }
        }
        Some(Change::Rename { from, to }) => words!(
            toast_renamed = "{ $count ->
                [1] Renamed { $name } to { $to }
               *[other] Renamed { $count } items
            }",
            count = applied,
            name = name(from),
            to = name(to)
        ),
        // By the name it arrived under: a file of the trash goes back to
        // its own (`draft.txt`, not the trash's `draft.txt.2`).
        Some(Change::Move { to, .. }) => words!(
            toast_moved = "{ $count ->
                [1] Moved { $name } to { $folder }
               *[other] Moved { $count } items to { $folder }
            }",
            count = applied,
            name = name(to),
            folder = Folder::of(to)
        ),
        Some(Change::Copy { from, to }) => words!(
            toast_copied = "{ $count ->
                [1] Copied { $name } to { $folder }
               *[other] Copied { $count } items to { $folder }
            }",
            count = applied,
            name = name(from),
            folder = Folder::of(to)
        ),
        Some(Change::Link { from, to }) => words!(
            toast_linked = "{ $count ->
                [1] Made a link to { $name } in { $folder }
               *[other] Made { $count } links in { $folder }
            }",
            count = applied,
            name = name(from),
            folder = Folder::of(to)
        ),
        Some(Change::Create {
            words: Some(words), ..
        }) if one => words.did.heading(),
        Some(Change::Create {
            path,
            directory: true,
            ..
        }) if one => words!(
            toast_created_folder = "Created folder { $name }",
            name = name(path)
        ),
        Some(Change::Create { path, .. }) if one => {
            words!(toast_created = "Created { $name }", name = name(path))
        }
        // A step that says what it did says it best.
        Some(Change::Metadata {
            words: Some(words), ..
        }) if one => words.did.heading(),
        _ if applied == 0 => words!(
            toast_nothing_to_do = "{ $title }: nothing to do",
            title = title.heading(),
            note = "title: the action, capitalised (Copy 3 items to Docs), which found nothing \
                    to do."
        ),
        _ => words!(
            toast_done_items = "{ $title } ({ $count ->
                [one] { $count } item
               *[other] { $count } items
            })",
            title = title.heading(),
            count = applied,
            note = "What an action did, by its title, capitalised (Copy 3 items to Docs), and \
                    how many items it went through."
        ),
    }
}

/// What the originals of a move another application made by copying
/// them, removed here, say (ADR-062, 8): that move, done. The one by its
/// name (`named` as [`describe`] has it), several by their count.
fn moved_where_pasted(first: Option<&Change>, named: Option<&str>, count: usize) -> Words {
    let name = naming(first, named);
    let path = first.and_then(Change::subject).unwrap_or(Path::new(""));
    words!(
        toast_moved_where_pasted = "{ $count ->
            [1] Moved { $name } to where it was pasted
           *[other] Moved { $count } items to where they were pasted
        }",
        count = count,
        name = name(path),
        note = "Said once Skwir removed the files cut in it that another application pasted \
                by copying them (Windows): their move is over. name: the one's name."
    )
}

/// What the end of a move another application made by copying could not
/// do: the file not removed, by name, then why (as [`failure`] says it).
fn move_not_ended(
    failed: Option<&Change>,
    named: Option<&str>,
    error: &Words,
    reason: Option<&Words>,
) -> Words {
    let name = naming(failed, named);
    let path = failed.and_then(Change::subject).unwrap_or(Path::new(""));
    words!(
        toast_move_not_ended = "Couldn't finish moving { $name }: { $why }",
        name = name(path),
        why = reason.unwrap_or(error).clone(),
        note = "Said where Skwir could not remove a file cut in it that another application \
                pasted by copying it (Windows): the file stays here, beside its copy. why: \
                what stopped it, as the system said it (it is used by another program)."
    )
}

/// What a plan that did nothing could not do, in a sentence: the step that
/// failed, by name (`named`, as `describe`), then why. An error that began
/// with the step's own words naming its file ("“a.txt” could not be renamed
/// …", "… could not all be deleted") gives its reason alone after it
/// (`reason`, `Progress::reason`). The error is said link by link in the
/// reader's language (`Words::of_error`).
pub fn failure(
    title: &Words,
    failed: Option<&Change>,
    named: Option<&str>,
    error: &Words,
    reason: Option<&Words>,
) -> Words {
    let name = naming(failed, named);
    let why = reason.unwrap_or(error).clone();
    match failed {
        Some(Change::Copy { from, to }) => words!(
            toast_copy_failed = "Couldn't copy { $name } to { $folder }: { $why }",
            name = name(from),
            folder = Folder::of(to),
            why = why,
            note = "why: what stopped it, as the system or the step said it (permission denied)."
        ),
        Some(Change::Move { from, to }) => words!(
            toast_move_failed = "Couldn't move { $name } to { $folder }: { $why }",
            name = name(from),
            folder = Folder::of(to),
            why = why,
            note = "why: what stopped it, as the system or the step said it (permission denied)."
        ),
        Some(Change::Link { from, to }) => words!(
            toast_link_failed = "Couldn't make a link to { $name } in { $folder }: { $why }",
            name = name(from),
            folder = Folder::of(to),
            why = why,
            note = "why: what stopped it, as the system or the step said it (permission denied)."
        ),
        Some(Change::Trash { path }) => words!(
            toast_trash_failed = "Couldn't move { $name } to Trash: { $why }",
            name = name(path),
            why = why,
            note = "why: what stopped it, as the system or the step said it (permission denied)."
        ),
        Some(Change::Restore { path }) => words!(
            toast_restore_failed = "Couldn't restore { $name }: { $why }",
            name = name(path),
            why = why,
            note = "why: what stopped it, as the system or the step said it (permission denied)."
        ),
        Some(Change::Delete { path }) => words!(
            toast_delete_failed = "Couldn't delete { $name }: { $why }",
            name = name(path),
            why = why,
            note = "why: what stopped it, as the system or the step said it (permission denied)."
        ),
        Some(Change::Rename { from, to }) => words!(
            toast_rename_failed = "Couldn't rename { $name } to { $to }: { $why }",
            name = name(from),
            to = name(to),
            why = why,
            note = "why: what stopped it, as the system or the step said it (permission denied)."
        ),
        // What it said it would do, it could not.
        Some(Change::Create {
            words: Some(words), ..
        }) => words!(
            toast_could_not = "Couldn't { $what }: { $why }",
            what = words.will.clone(),
            why = why,
            note = "what: what the step said it would do, words that begin with a verb as an \
                    instruction does (extract “a.zip” to Downloads): where the word before it \
                    would change with the verb's first sound (de, d’), say it so none does; \
                    why: what stopped it, as the system or the step said it (permission \
                    denied)."
        ),
        Some(Change::Create {
            path,
            directory: true,
            ..
        }) => words!(
            toast_create_folder_failed = "Couldn't create folder { $name }: { $why }",
            name = name(path),
            why = why,
            note = "why: what stopped it, as the system or the step said it (permission denied)."
        ),
        Some(Change::Create { path, .. }) => words!(
            toast_create_failed = "Couldn't create { $name }: { $why }",
            name = name(path),
            why = why,
            note = "why: what stopped it, as the system or the step said it (permission denied)."
        ),
        _ => words!(
            toast_failed = "{ $title }: { $error }",
            title = title.heading(),
            error = error.clone(),
            note = "title: the action, capitalised (Copy 3 items to Docs); error: what stopped \
                    it, as the system or the step said it (permission denied)."
        ),
    }
}

/// What a running plan's bar says: how far it is, from 0 to 1 (`share`),
/// and in words. A plan whose bytes are known in all (sized before it
/// began, ADR-113) moves by them, its items counted beside; one of one item
/// counts the bytes it said as it began. Else it counts its items, the
/// bytes of the one under way moving the bar between two counts: its bytes
/// are known only as each item starts. One writing into a mount that sends
/// after is as far as the server has it (`share`).
pub fn bar(items: usize, t: &Transfer) -> (f32, String) {
    (share(items, t), amount(items, t).say())
}

/// How far a running plan is, in words, as its bar says it (`bar`).
pub(crate) fn amount(items: usize, t: &Transfer) -> Words {
    if items <= 1 {
        let whole = t.planned.unwrap_or(t.total).max(t.done);
        let said = words!(
            toast_bar_bytes = "{ $done } of { $whole }",
            done = Size(t.done),
            whole = Size(whole),
            note = "How far the copy of one item is: what it moved of its size (1.1 GB of 4.3 GB)."
        );
        return said;
    }
    if let Some(planned) = t.planned.filter(|&planned| planned > 0) {
        // Items as they come whole, a batch's before their steps place
        // them (`Transfer::finished`).
        let said = words!(
            toast_bar_items_bytes = "{ $finished ->
                [one] { $finished } of { $count ->
                    [one] { $count } item
                   *[other] { $count } items
                }
               *[other] { $finished } of { $count ->
                    [one] { $count } item
                   *[other] { $count } items
                }
            } · { $done } of { $whole }",
            finished = t.finished,
            count = items,
            done = Size(t.done),
            whole = Size(planned.max(t.done)),
            note = "How far an operation is: the items it finished of all, then what it moved of \
                    all it moves (1 of 3 items · 3.2 GB of 8.6 GB). Each count chooses its \
                    words: where the noun follows the first number, choose it by finished."
        );
        return said;
    }
    if t.done > 0 {
        words!(
            toast_bar_items_moved = "{ $finished ->
                [one] { $finished } of { $count ->
                    [one] { $count } item
                   *[other] { $count } items
                }
               *[other] { $finished } of { $count ->
                    [one] { $count } item
                   *[other] { $count } items
                }
            } · { $done }",
            finished = t.finished,
            count = items,
            done = Size(t.done),
            note = "How far an operation is: the items it finished of all, then what it moved \
                    (1,286 of 40,000 items · 82.3 kB). Each count chooses its words: where the \
                    noun follows the first number, choose it by finished."
        )
    } else {
        words!(
            toast_bar_items = "{ $finished ->
                [one] { $finished } of { $count ->
                    [one] { $count } item
                   *[other] { $count } items
                }
               *[other] { $finished } of { $count ->
                    [one] { $count } item
                   *[other] { $count } items
                }
            }",
            finished = t.finished,
            count = items,
            note = "How far an operation is: the items it finished of all (0 of 2 items). Each \
                    count chooses its words: where the noun follows the first number, choose \
                    it by finished."
        )
    }
}

/// How far a running plan's bar is, from 0 to 1, as `bar` says it: by its
/// bytes where they are known in all, else by its items. A plan writing
/// into a mount that sends to its server after is as far as the server
/// has it (ADR-113, amended): of how far it wrote (`written`, drawn under
/// it), the share the server has of the bytes written.
pub(crate) fn share(items: usize, t: &Transfer) -> f32 {
    let written = written(items, t);
    match t.on_server {
        Some(on_server) => written * (on_server as f32 / t.done.max(1) as f32).clamp(0., 1.),
        None => written,
    }
}

/// How far a running plan wrote, from 0 to 1: its bar's `share`, but for
/// a plan writing into a mount that sends after, where what the server
/// does not have yet is drawn between the two.
pub(crate) fn written(items: usize, t: &Transfer) -> f32 {
    let by_bytes = |whole: u64| (t.done as f32 / whole.max(1) as f32).clamp(0., 1.);
    if items <= 1 {
        return by_bytes(t.planned.unwrap_or(t.total).max(t.done));
    }
    if let Some(planned) = t.planned.filter(|&planned| planned > 0) {
        return by_bytes(planned.max(t.done));
    }
    let within = if t.step_total > 0 {
        (t.step_done as f32 / t.step_total as f32).clamp(0., 1.)
    } else {
        0.
    };
    ((t.ended as f32 + within) / items as f32).clamp(0., 1.)
}

/// What Quit asks while a plan runs (ADR-115): which (`running`: its
/// title, and whether it is paused, when it has begun), and the two ways
/// on, for it and the `waiting` ones behind it: Skwir finishes without its
/// window, then quits; or stops now. No figures: the bar under the
/// question goes on with them. What runs is said by its title, its
/// heading (`Words::heading`).
pub fn quit_question(running: Option<(&Words, bool)>, others: usize, waiting: usize) -> Words {
    let what = match (running, others) {
        (Some((title, true)), 0) => words!(
            toast_quit_paused = "{ $title } is paused.",
            title = title.heading(),
            note = "What Quit asks while an operation is paused, first: the operation by its title, \
                    capitalised (Copy 3 items to Docs)."
        ),
        (Some((title, false)), 0) => words!(
            toast_quit_running = "{ $title } is still running.",
            title = title.heading(),
            note = "What Quit asks while an operation runs, first: the operation by its title, \
                    capitalised (Copy 3 items to Docs)."
        ),
        // Plans that share nothing run at once (ADR-079).
        (Some((title, true)), others) => words!(
            toast_quit_paused_beside = "{ $title } is paused, and { $count ->
                [one] { $count } other operation
               *[other] { $count } other operations
            } beside it.",
            title = title.heading(),
            count = others,
            note = "What Quit asks while operations run, first: the one paused, by its title, \
                    capitalised (Copy 3 items to Docs); count: how many others run beside it."
        ),
        (Some((title, false)), others) => words!(
            toast_quit_running_beside = "{ $title } is still running, and { $count ->
                [one] { $count } other operation
               *[other] { $count } other operations
            } beside it.",
            title = title.heading(),
            count = others,
            note = "What Quit asks while operations run, first: one of them, by its title, \
                    capitalised (Copy 3 items to Docs); count: how many others run beside it."
        ),
        (None, _) => words!(toast_quit_about_to_begin = "A change is about to begin."),
    };
    // What it finishes: the one that runs, or it and those beside it.
    let finishes = if running.is_some() { others + 1 } else { 1 };
    let how = words!(
        toast_quit_how = "{ $running ->
            [1] { $waiting ->
                [0] Skwir can finish it without its window, then quit. Or stop now: what it \
                    finished stays, what it was in the middle of is taken back.
                [one] Skwir can finish it, and the { $waiting } operation waiting after it, \
                    without its window, then quit. Or stop now: what it finished stays, what \
                    it was in the middle of is taken back.
               *[other] Skwir can finish it, and the { $waiting } operations waiting after it, \
                    without its window, then quit. Or stop now: what it finished stays, what \
                    it was in the middle of is taken back.
            }
           *[other] { $waiting ->
                [0] Skwir can finish them without its window, then quit. Or stop now: what \
                    they finished stays, what they were in the middle of is taken back.
                [one] Skwir can finish them, and the { $waiting } operation waiting after them, \
                    without its window, then quit. Or stop now: what they finished stays, \
                    what they were in the middle of is taken back.
               *[other] Skwir can finish them, and the { $waiting } operations waiting after \
                    them, without its window, then quit. Or stop now: what they finished \
                    stays, what they were in the middle of is taken back.
            }
        }",
        running = finishes,
        waiting = waiting,
        note = "What Quit asks while operations run, after what runs. running: how many operations \
                run, which Skwir finishes or stops; waiting: how many wait their turn after \
                them, which Skwir finishes too."
    );
    words!(
        toast_quit = "{ $what } { $how }",
        what = what,
        how = how,
        note = "What Quit asks while operations run. what: what runs (Copy to stick is paused.); \
                how: the two ways on (Skwir can finish it…)."
    )
}

/// The share of a toast's row its words keep at most beside its buttons,
/// before the buttons go under them (`elements::beside`): a short sentence
/// keeps only its own width, its buttons beside it where both fit.
const TEXTS_SHARE: f32 = 0.5;

/// Characters (grapheme clusters, spaces included) read in a second,
/// unhurried: three English words of five letters and a space, as the
/// toast counted words before, and a count a language written without
/// spaces between its words has too.
const READ_A_SECOND: u64 = 18;

/// How many seconds `toast` stays: by its weight, and at least the time its
/// words take to read.
fn shown_for(toast: &Toast) -> u64 {
    use unicode_segmentation::UnicodeSegmentation;
    let weight = match (&toast.tone, toast.actions.is_empty()) {
        (Tone::Error, _) => 10,
        (_, false) => 8,
        _ => 4,
    };
    // Counted as said: how long its words take to read in the reader's
    // language, its parts joined; plainly, as no mark isolating a name is
    // read.
    let read = toast.said().say_plain().graphemes(true).count() as u64;
    weight.max(read.div_ceil(READ_A_SECOND))
}

impl Shell {
    /// Show `toast` (`show_toast`), and keep it in Activity's Earlier: what
    /// a toast said is found there again once it has gone. A plan's answer
    /// is kept by `Work` as the plan ends, unless the History holds it.
    pub fn toast(&mut self, toast: Toast, cx: &mut Context<Self>) {
        crate::activity::keep(
            &mut self.work.borrow_mut().earlier,
            crate::activity::Ended::said(&toast),
        );
        self.forget_earlier_rows();
        self.show_toast(toast, cx);
    }

    /// Show `toast`, a question that stays (`App::ask_quietly`), beneath
    /// what is said (`ToastState::stand`): a toast said meanwhile is drawn
    /// over it, and it comes back once that one goes. Only its answers and
    /// its Close end it; not kept in Earlier, and not timed.
    pub(crate) fn stand(&mut self, toast: Toast, asked: Option<Asked>, cx: &mut Context<Self>) {
        let toast = self.toast_here(toast);
        self.toasts.stand(toast, asked);
        cx.notify();
    }

    /// What a plugin said or asks goes once it no longer would, checked at
    /// each sync: the plugin turned off (ADR-142 4: off, a plugin says and
    /// asks nothing; the gate the plugin host closes before it withdraws),
    /// or its question taken back, answered or made moot elsewhere, or
    /// asked again (`App::question_stands`).
    pub(crate) fn follow_owners(&mut self, cx: &mut Context<Self>) {
        let app = &self.app;
        let gate = app.registry.gate();
        if self.toasts.owners_gone(
            |owner| gate.is_open(owner),
            |asked| app.question_stands(&asked.owner, asked.question),
        ) {
            cx.notify();
        }
    }

    /// Show `toast` for as long as what it says lasts (a plan being worked
    /// out, `shell/planning.rs`): not kept in Earlier, and not timed. It
    /// goes when its caller dismisses it, or another toast replaces it.
    pub(crate) fn notice(&mut self, toast: Toast, cx: &mut Context<Self>) {
        self.toasts.current = Some(self.toast_here(toast));
        self.toasts.generation += 1;
        // Its time is its caller's: never started (`Toasts::drawn`).
        self.toasts.timed = true;
        cx.notify();
    }

    /// Show `toast`, replacing the current one, for a time that fits its
    /// weight: errors and anything with a button stay longer, and a long
    /// one (what a plan's steps said after what it did) as long as it
    /// takes to read. Held back while the History is open, it keeps its
    /// time: that begins as it is first drawn (`render_answer`).
    fn show_toast(&mut self, toast: Toast, cx: &mut Context<Self>) {
        let toast = self.toast_here(toast);
        let held = self.undo_history_open();
        if let (generation, Some(seconds)) = self.toasts.say(toast, held) {
            self.time_toast(generation, seconds, cx);
        }
        cx.notify();
    }

    /// `toast` with the buttons this window runs (`Shell::runs_here`,
    /// ADR-144, 1): in a dialog's window, none for what it does not offer,
    /// whatever said it.
    fn toast_here(&self, mut toast: Toast) -> Toast {
        toast
            .actions
            .retain(|action| self.runs_here(&action.command, &action.args));
        toast
    }

    /// The toast said at `generation` goes in `seconds`, unless another
    /// replaced it by then.
    fn time_toast(&mut self, generation: u64, seconds: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(seconds))
                .await;
            this.update(cx, |shell, cx| {
                if shell.toasts.over(generation) {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The toast shown now, by its generation.
    pub(crate) fn toast_shown(&self) -> u64 {
        self.toasts.generation
    }

    /// Say `said` with the toast of generation `answer` (a plan's answer,
    /// whose Undo stays) while it is still the one shown, after what it
    /// says: said again, whole, as a toast of its own generation, so its
    /// time is counted for what it says now, from now, and a screen reader
    /// hears it (a new live region, never a text changed in place); else in
    /// a toast of its own. The generation of the toast that now says it,
    /// joined: what else joins it names that one.
    pub(crate) fn say_with(
        &mut self,
        answer: Option<u64>,
        said: Words,
        cx: &mut Context<Self>,
    ) -> Option<u64> {
        if let Some(joined) = self.toasts.joined(answer, &said) {
            self.show_toast(joined, cx);
            Some(self.toasts.generation)
        } else {
            self.toast(Toast::new(said, Tone::Info, Vec::new()), cx);
            None
        }
    }

    /// The toast said last goes (its caller done with it), and a question
    /// standing beneath is drawn again.
    pub fn dismiss_toast(&mut self, cx: &mut Context<Self>) {
        self.toasts.dismiss();
        cx.notify();
    }

    /// What the plans this window ran did, as the program took it from
    /// the executor (`Work::take`, `finishing::deliver`): the window shows
    /// what a plan made, and one toast saying what it did and offering the
    /// way back.
    pub(crate) fn take_plans(&mut self, taken: Vec<Taken>, cx: &mut Context<Self>) {
        if taken.is_empty() {
            return;
        }
        for taken in taken {
            match taken {
                Taken::Nothing => {}
                Taken::Replays(plan) => self.replays(plan),
                Taken::Step(progress) => self.made_step(&progress),
                // Its toast says it goes on by itself, while it is the
                // one shown (its Retry names the plan).
                Taken::WaitsForServer(plan) => {
                    if let Some(toast) = self.toasts.current.as_mut()
                        && toast.actions.iter().any(|a| {
                            a.command == "retry" && a.args["plan"] == serde_json::json!(plan)
                        })
                        && !toast.after.contains(&After::GoesOn)
                    {
                        toast.after.push(After::GoesOn);
                    }
                }
                Taken::Ended {
                    plan,
                    done,
                    items,
                    answer,
                } => {
                    self.made(plan, done, items.as_ref());
                    self.menu_press_ended(plan);
                    self.cut_paste_ended(plan, done, cx);
                    if let Some(answer) = answer {
                        self.forget_earlier_rows();
                        self.show_toast(answer, cx);
                        self.answered(plan);
                    }
                }
            }
        }
        cx.notify();
    }
}

/// What the toast of `running`, ended, says: what it did, item by item
/// when it went through (`items`, as done: unfolded, names taken settled,
/// which `Started` could not say yet; else what it was asked), as far as
/// its steps went when cut short; what stopped it; or that it was
/// cancelled, before anything was done (a question about names taken
/// answered Cancel) or after. What it found done already it says it
/// found (`tally`), never that it did it: alone when it did nothing else
/// ("“photos.zip” was already extracted to Downloads"), else after what it
/// did ("Copied 3 items to Docs; 2 were already there"). What the steps
/// said follows; alone when they did nothing else (a smaller copy not
/// made). Words, said where the toast and Earlier draw them.
pub(crate) fn ended(running: Running, end: End<'_>) -> (Words, Tone) {
    let End {
        applied,
        error,
        cancelled,
        items,
        kept_in,
        said,
        moved,
        ran,
        tally,
        skipped,
    } = end;
    // What the steps said, each a sentence of its own, one after the other.
    let said = said.iter().cloned().reduce(|said, then| {
        words!(
            toast_said_then = "{ $said }. { $then }",
            said = said,
            then = then,
            note = "What an action's steps said beside what it did, each sentence after the \
                    one before (“a.pdf”: its last page was left out. Fold each sheet in half)."
        )
    });
    let already = tally.filter(|t| t.already.count > 0 && error.is_none() && !cancelled);
    let nothing_else = applied == 0 && error.is_none() && !cancelled && already.is_none();
    let (title, run) = (said_title(&running), running.run);
    let (mut text, tone) = match already {
        Some(tally) if tally.done.count == 0 => {
            (found_done(&title, run, &tally.already), Tone::Info)
        }
        Some(tally) => (
            describe(
                &title,
                run,
                tally.done.first.as_ref(),
                tally.done.named.as_deref(),
                tally.done.count,
                kept_in,
            ),
            Tone::Success,
        ),
        None => ended_as(running, applied, skipped, error, cancelled, items, kept_in),
    };
    // A long one says how much it moved, in how long (ADR-113).
    if tone == Tone::Success && moved > 0 && ran >= AVERAGED_FROM {
        text = words!(
            toast_moved_in = "{ $done } ({ $size } in { $took })",
            done = text,
            size = Size(moved),
            took = format::took_words(ran),
            note = "done: what an action did (Copied 3 items to Docs); size: what it moved; \
                    took: how long it ran (3 min 20 s)."
        );
    }
    if let Some(tally) = already.filter(|t| t.done.count > 0) {
        text = words!(
            toast_done_and_found = "{ $done }; { $found }",
            done = text,
            found = found_done_too(run, &tally.already),
            note = "done: what an action did (Copied 3 items to Docs); found: what it found \
                    done already (2 were already there)."
        );
    }
    // What the steps said follows.
    let whole = match (said, nothing_else) {
        (None, _) => text,
        (Some(said), true) => return (said, Tone::Info),
        (Some(said), false) => words!(
            toast_done_then_said = "{ $done }. { $said }",
            done = text,
            said = said,
            note = "done: what an action did; said: what its steps said after (Fold each \
                    sheet in half)."
        ),
    };
    (whole, tone)
}

/// From how long a plan ran its toast says what it moved in that time.
const AVERAGED_FROM: Duration = Duration::from_secs(5);

/// What a plan that found all it was asked done already says
/// (`Tally::already`): its item by name where there is one, else how
/// many, as its change says it ("“photos.zip” was already extracted to
/// Downloads", "3 items were already in Docs").
pub fn found_done(title: &Words, run: RunKind, found: &Counted) -> Words {
    let (first, count) = (found.first.as_ref(), found.count);
    let name = naming(first, found.named.as_deref());
    let one = count == 1;
    match first {
        _ if run == RunKind::Undo => words!(
            toast_already_undone = "Already undone: { $title }",
            title = title.clone(),
            note = "title: the action an undo found taken back already (copy 3 items to Docs)."
        ),
        // In the folder, under the name it would have had there.
        Some(Change::Copy { to, .. } | Change::Move { to, .. }) => words!(
            toast_already_in = "{ $count ->
                [1] { $name } was already in { $folder }
               *[other] { $count } items were already in { $folder }
            }",
            count = count,
            name = name(to),
            folder = Folder::of(to)
        ),
        Some(Change::Link { from, to }) => words!(
            toast_link_already_in = "{ $count ->
                [1] A link to { $name } was already in { $folder }
               *[other] { $count } links were already in { $folder }
            }",
            count = count,
            name = name(from),
            folder = Folder::of(to)
        ),
        Some(Change::Trash { path } | Change::Delete { path } | Change::Remove { path }) => words!(
            toast_already_gone = "{ $count ->
                [1] { $name } was already gone
               *[other] { $count } items were already gone
            }",
            count = count,
            name = name(path)
        ),
        Some(Change::Restore { path }) => words!(
            toast_already_restored = "{ $count ->
                [1] { $name } was already restored
               *[other] { $count } items were already restored
            }",
            count = count,
            name = name(path)
        ),
        Some(Change::Rename { from, to }) => words!(
            toast_already_named = "{ $count ->
                [1] { $name } was already named { $to }
               *[other] { $count } items already had their names
            }",
            count = count,
            name = name(from),
            to = name(to)
        ),
        Some(Change::Swap { a, b }) if one => words!(
            toast_already_swapped = "{ $first } and { $second } were already swapped",
            first = name(a),
            second = name(b)
        ),
        // A step that says what it found says it best.
        Some(
            Change::Create {
                words:
                    Some(Tenses {
                        already: Some(already),
                        ..
                    }),
                ..
            }
            | Change::Metadata {
                words:
                    Some(Tenses {
                        already: Some(already),
                        ..
                    }),
                ..
            },
        ) if one => already.heading(),
        Some(Change::Create {
            path,
            directory: true,
            ..
        }) if one => words!(
            toast_folder_already_there = "Folder { $name } was already there",
            name = name(path)
        ),
        Some(Change::Create { path, .. }) if one => words!(
            toast_already_there = "{ $name } was already there",
            name = name(path)
        ),
        Some(Change::Metadata { path, .. }) if one => words!(
            toast_already_as_asked = "{ $name } was already as asked",
            name = name(path)
        ),
        _ => words!(
            toast_already_done = "{ $title }: already done",
            title = title.heading(),
            note = "title: the action, capitalised (Copy 3 items to Docs), which found all it \
                    was asked done already."
        ),
    }
}

/// What a plan that did some of what it was asked says, after what it
/// did, of what it found done already (`Tally::already`): "Copied 3
/// items to Docs; 2 were already there".
pub fn found_done_too(run: RunKind, found: &Counted) -> Words {
    let (first, count) = (found.first.as_ref(), found.count);
    let name = naming(first, found.named.as_deref());
    let one = count == 1;
    match first {
        _ if run == RunKind::Undo => {
            words!(
                toast_also_undone = "part of it was already undone",
                note = "Said after what an action did (Copied 3 items to Docs; …)."
            )
        }
        Some(Change::Copy { to, .. } | Change::Move { to, .. }) => words!(
            toast_also_there = "{ $count ->
                [1] { $name } was already there
               *[other] { $count } were already there
            }",
            count = count,
            name = name(to),
            note = "Said after what an action did (Copied 3 items to Docs; …)."
        ),
        Some(Change::Link { from, .. }) => words!(
            toast_also_link_there = "{ $count ->
                [1] a link to { $name } was already there
               *[other] { $count } were already there
            }",
            count = count,
            name = name(from),
            note = "Said after what an action did (Copied 3 items to Docs; …)."
        ),
        Some(Change::Trash { path } | Change::Delete { path } | Change::Remove { path }) => words!(
            toast_also_gone = "{ $count ->
                [1] { $name } was already gone
               *[other] { $count } were already gone
            }",
            count = count,
            name = name(path),
            note = "Said after what an action did (Copied 3 items to Docs; …)."
        ),
        Some(Change::Restore { path }) => words!(
            toast_also_restored = "{ $count ->
                [1] { $name } was already restored
               *[other] { $count } were already restored
            }",
            count = count,
            name = name(path),
            note = "Said after what an action did (Copied 3 items to Docs; …)."
        ),
        Some(Change::Rename { from, to }) => words!(
            toast_also_named = "{ $count ->
                [1] { $name } was already named { $to }
               *[other] { $count } already had their names
            }",
            count = count,
            name = name(from),
            to = name(to),
            note = "Said after what an action did (Copied 3 items to Docs; …)."
        ),
        Some(Change::Swap { a, b }) if one => words!(
            toast_also_swapped = "{ $first } and { $second } were already swapped",
            first = name(a),
            second = name(b),
            note = "Said after what an action did (Copied 3 items to Docs; …)."
        ),
        Some(
            Change::Create {
                words:
                    Some(Tenses {
                        already: Some(already),
                        ..
                    }),
                ..
            }
            | Change::Metadata {
                words:
                    Some(Tenses {
                        already: Some(already),
                        ..
                    }),
                ..
            },
        ) if one => already.clone(),
        Some(Change::Create { path, .. }) if one => words!(
            toast_also_made_there = "{ $name } was already there",
            name = name(path),
            note = "Said after what an action did (Copied 3 items to Docs; …)."
        ),
        Some(Change::Metadata { path, .. }) if one => words!(
            toast_also_as_asked = "{ $name } was already as asked",
            name = name(path),
            note = "Said after what an action did (Copied 3 items to Docs; …)."
        ),
        _ => words!(
            toast_also_done = "{ $count ->
                [one] { $count } was already done
               *[other] { $count } were already done
            }",
            count = count,
            note = "Said after what an action did (Copied 3 items to Docs; …)."
        ),
    }
}

/// How a plan ended, as `ExecEvent::Finished` says it, for its toast.
#[derive(Default)]
pub(crate) struct End<'a> {
    pub applied: usize,
    pub error: Option<Words>,
    pub cancelled: bool,
    pub items: Option<skwir_core::op::Items>,
    /// Deleted where its server keeps a trash (ADR-086): that trash.
    pub kept_in: Option<&'a Words>,
    /// What its steps said beside what they did (`ExecEvent::Finished`).
    pub said: &'a [Words],
    pub moved: u64,
    pub ran: Duration,
    /// Its items done and found done already (`ExecEvent::Finished`).
    pub tally: Option<&'a Tally>,
    /// Its steps found done already: what a run has to go by with no
    /// `tally`, that of a retry or of what went on by itself.
    pub skipped: usize,
}

/// What the toast of `running`, ended, says of what was done (`ended`).
fn ended_as(
    running: Running,
    applied: usize,
    skipped: usize,
    error: Option<Words>,
    cancelled: bool,
    items: Option<skwir_core::op::Items>,
    kept_in: Option<&Words>,
) -> (Words, Tone) {
    let said = said_title(&running);
    let (title, run) = (running.title, running.run);
    let (first, named, count) = match items.map(Arc::new).or(running.items) {
        Some(items) if error.is_none() && !cancelled => {
            (Some(items.first.clone()), None, items.count)
        }
        _ => (running.first, running.first_named, applied),
    };
    // All it had left it found done (a retry's, what went on by itself):
    // said so, never "Moved 0 items".
    if count == 0 && skipped > 0 && error.is_none() && !cancelled {
        let found = Counted {
            count: skipped,
            first,
            named,
        };
        return (found_done(&said, run, &found), Tone::Info);
    }
    let done = if running.told_as == ToldAs::MoveEnd {
        moved_where_pasted(first.as_ref(), named.as_deref(), count)
    } else {
        describe(&said, run, first.as_ref(), named.as_deref(), count, kept_in)
    };
    match (error, cancelled) {
        (Some(error), _) if applied > 0 => (
            words!(
                toast_then_stopped = "{ $done }, then stopped: { $error }",
                done = done,
                error = error,
                note = "done: what an action did before an error stopped it (Copied 3 items \
                        to Docs); error: what stopped it, as the system or the step said it."
            ),
            Tone::Error,
        ),
        (Some(error), _) if running.told_as == ToldAs::MoveEnd => (
            move_not_ended(
                running.failed.as_ref(),
                running.failed_named.as_deref(),
                &error,
                running.failed_reason.as_ref(),
            ),
            Tone::Error,
        ),
        (Some(error), _) => (
            failure(
                &title,
                running.failed.as_ref(),
                running.failed_named.as_deref(),
                &error,
                running.failed_reason.as_ref(),
            ),
            Tone::Error,
        ),
        (None, true) if applied == 0 => (
            words!(
                toast_cancelled_before = "{ $title }: cancelled before anything was done",
                title = title.heading(),
                note = "title: the action, capitalised (Copy 3 items to Docs)."
            ),
            Tone::Info,
        ),
        (None, true) => (
            words!(
                toast_cancelled_after = "Cancelled. { $done }",
                done = done,
                note = "done: what the action did before it was cancelled (Copied 3 items to \
                        Docs)."
            ),
            Tone::Info,
        ),
        (None, false) => (done, Tone::Success),
    }
}

/// The buttons of the toast saying `plan` ended, in their order: Retry
/// first for one a step's error stopped (`Executor::retry`), then Redo
/// after an undo, else Undo of what it did. Undo names the plan it
/// reports, never the last one asked (a rename beside a long copy): taken
/// back alone when nothing asked after it touched what it did, else its
/// run says why (`Executor::undo_of`).
pub(crate) fn finished_actions(
    plan: PlanId,
    run: RunKind,
    undoes: bool,
    retries: bool,
    redoes: bool,
) -> Vec<Action> {
    let mut actions = Vec::new();
    if retries {
        actions.push(Action {
            label: words!(
                toast_retry = "Retry",
                note = "A button on what an error stopped: try what failed again."
            ),
            command: "retry".into(),
            args: serde_json::json!({ "plan": plan }),
            answers: true,
        });
    }
    if run == RunKind::Undo {
        actions.extend(redoes.then(|| Action {
            label: words!(
                toast_redo = "Redo",
                note = "A button on what an undo did: do again what it took back."
            ),
            command: "redo".into(),
            args: serde_json::json!({}),
            answers: true,
        }));
    } else if undoes {
        actions.push(Action {
            label: words!(
                toast_undo = "Undo",
                note = "A button on what an action did: take it back."
            ),
            command: "undo".into(),
            args: serde_json::json!({ "plan": plan }),
            answers: true,
        });
    }
    actions
}

/// What `running` made alone, done: the one thing a plan made new (a PDF
/// saved, an archive made, a folder), under the name settled; `None` for
/// any other plan.
pub(crate) fn made_alone(
    running: &Running,
    items: Option<&skwir_core::op::Items>,
) -> Option<PathBuf> {
    if let Some(items) = items {
        return match (&items.first, items.placed.as_slice()) {
            (Change::Create { .. }, [made]) => Some(made.clone()),
            _ => None,
        };
    }
    match running.first() {
        Some(Change::Create { path, .. }) if running.total == 1 => Some(path.clone()),
        _ => None,
    }
}

/// Show: the folder `made` is in, `made` selected there (`navigate`'s
/// `select`), in the pane commands act on; Back returns.
pub(crate) fn show_action(made: &Path) -> Action {
    use skwir_core::os_path::PathArg;
    Action {
        label: words!(
            toast_show = "Show",
            note = "A button on what an action made: show it, selected in its folder."
        ),
        command: "navigate".into(),
        args: serde_json::json!({
            "location": PathArg::from(made.parent().unwrap_or(made)),
            "select": made.file_name().map(|name| PathArg::from(Path::new(name))),
        }),
        answers: true,
    }
}

/// An action waiting its turn, as its row under the cards of what runs
/// says it (ADR-079, 12): what it is ("Rename to b.txt"), and what it
/// waits for ("Waits for copy to /media/stick"), its title its heading
/// (`Words::heading`).
pub(crate) fn waiting_words(waiting: &skwir_core::op::Waiting) -> (Words, Words) {
    (
        waiting.named.heading(),
        waits_for(&waiting.waits_for, false),
    )
}

/// An action waiting its turn, as the strip says it while only it waits:
/// what it is, and what it waits for, said after it ("… · waits for the
/// disk").
pub(crate) fn waiting_next(waiting: &skwir_core::op::Waiting) -> (Words, Words) {
    (waiting.named.heading(), waits_for(&waiting.waits_for, true))
}

/// What an action waiting its turn waits for: alone, as its row says it
/// ("Waits for the disk"), or `after` what it is, inside a sentence
/// ("waits for the disk").
pub(crate) fn waits_for(waits_for: &skwir_core::op::WaitsFor, after: bool) -> Words {
    use skwir_core::op::WaitsFor;
    match (waits_for, after) {
        (WaitsFor::Action(named), false) => words!(
            toast_waits_for = "Waits for { $action }",
            action = named.clone(),
            note = "action: the operation asked before it that touches what it does, by its \
                    title (copy to /media/stick)."
        ),
        (WaitsFor::Action(named), true) => words!(
            toast_waits_for_after = "waits for { $action }",
            action = named.clone(),
            note = "Said after the title of an operation waiting its turn (Rename to b.txt · …). \
                    action: the operation asked before it that touches what it does, by its title \
                    (copy to /media/stick)."
        ),
        (WaitsFor::Disk, false) => words!(toast_waits_for_disk = "Waits for the disk"),
        (WaitsFor::Disk, true) => words!(
            toast_waits_for_disk_after = "waits for the disk",
            note = "Said after the title of an operation waiting its turn (Rename to b.txt · …)."
        ),
        (WaitsFor::Server, false) => words!(toast_waits_for_server = "Waits for the server"),
        (WaitsFor::Server, true) => words!(
            toast_waits_for_server_after = "waits for the server",
            note = "Said after the title of an operation waiting its turn (Rename to b.txt · …)."
        ),
        (WaitsFor::Room, false) => words!(
            toast_waits_for_room = "{ $count ->
                [one] Waits for the { $count } running to end
               *[other] Waits for one of the { $count } running to end
            }",
            count = skwir_core::op::ACTIONS_AT_ONCE,
            note = "count: how many operations run at once (4)."
        ),
        (WaitsFor::Room, true) => words!(
            toast_waits_for_room_after = "{ $count ->
                [one] waits for the { $count } running to end
               *[other] waits for one of the { $count } running to end
            }",
            count = skwir_core::op::ACTIONS_AT_ONCE,
            note = "Said after the title of an operation waiting its turn (Rename to b.txt · …). \
                    count: how many operations run at once (4)."
        ),
        (WaitsFor::Everything, false) => {
            words!(toast_waits_for_everything = "Waits for what was asked before it")
        }
        (WaitsFor::Everything, true) => words!(
            toast_waits_for_everything_after = "waits for what was asked before it",
            note = "Said after the title of an operation waiting its turn (Rename to b.txt · …)."
        ),
        (WaitsFor::Starting, false) => words!(
            toast_starts = "Starts",
            note = "What an operation waiting its turn waits for: nothing more, it starts."
        ),
        (WaitsFor::Starting, true) => words!(
            toast_starts_after = "starts",
            note = "Said after the title of an operation waiting its turn (Rename to b.txt · …): \
                    it waits for nothing more, it starts."
        ),
    }
}

/// What a plan copying onto a mount that sends later says while the
/// server takes what it wrote: after other words, or `opening` a sentence.
pub(crate) fn sending(files: usize, opening: bool) -> Words {
    if opening {
        return words!(
            toast_sending_opening = "{ $count ->
                [0] Sending to the server
                [one] Sending { $count } file to the server
               *[other] Sending { $count } files to the server
            }",
            count = files,
            note = "What a copy onto a server's folder does while the server takes what it \
                    wrote, beginning a sentence; count: the files it still sends."
        );
    }
    words!(
        toast_sending = "{ $count ->
            [0] sending to the server
            [one] sending { $count } file to the server
           *[other] sending { $count } files to the server
        }",
        count = files,
        note = "What a copy onto a server's folder does while the server takes what it \
                wrote; count: the files it still sends. Said after other words: begins in \
                lower case."
    )
}

/// How fast a running plan goes and how long it has left, when that can
/// be told (ADR-113): `23.4 MB/s · about 3 min left`; writing into a
/// mount that sends after, which its end waits for, why no time is said.
pub fn pace(t: &Transfer) -> Option<String> {
    let speed = t.speed.map(format::speed_words);
    let left = t.left.map(format::time_left_words);
    let said = match (speed, left, t.then_sends) {
        // A speed or a time left alone, as `format` says it.
        (Some(alone), None, false) | (None, Some(alone), _) => return Some(alone.say()),
        (None, None, false) => return None,
        (Some(speed), Some(left), _) => words!(
            toast_pace = "{ $speed } · { $left }",
            speed = speed,
            left = left,
            note = "How fast an operation goes (23.4 MB/s), and how long it has left (about 3 \
                    min left)."
        ),
        (Some(speed), None, true) => words!(
            toast_pace_then_sent = "{ $speed } · then sent to the server",
            speed = speed,
            note = "How fast an operation writes into a server's folder (23.4 MB/s), which then \
                    sends it to the server: why no time left is said."
        ),
        (None, None, true) => words!(
            toast_then_sent = "then sent to the server",
            note = "Under the bar of an operation that writes into a server's folder, which \
                    then sends it to the server: why no time left is said."
        ),
    };
    Some(said.say())
}

/// Where the answer said last is drawn: one place a frame
/// (`Shell::answer_at`), so it is never drawn twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerAt {
    /// Over the files at the last pane's lower right, above Activity's
    /// strip (`Shell::render_pane`).
    Files,
    /// Above Activity, open there (`activity::panel`), which it would
    /// otherwise cover.
    Activity,
    /// Over the preview on the whole screen, or over the files: the panel
    /// would cover it there.
    Screen,
}

impl AnswerAt {
    /// Over the window while the preview covers the files, all of them or
    /// some (`over_files`), else above Activity while it is drawn, else over
    /// the files.
    fn of(over_files: bool, activity_shown: bool) -> AnswerAt {
        if over_files {
            AnswerAt::Screen
        } else if activity_shown {
            AnswerAt::Activity
        } else {
            AnswerAt::Files
        }
    }
}

impl Shell {
    /// Where the answer said last is drawn this frame (`AnswerAt`).
    pub(crate) fn answer_at(&self) -> AnswerAt {
        AnswerAt::of(
            self.preview.fullscreen.is_some() || self.preview_floats(),
            self.activity_shown(),
        )
    }
}

/// The answer said last, as a card: what it says, its buttons, and Close,
/// where `at` is the place it is drawn this frame (`Shell::answer_at`),
/// else nothing. Not while the History is open, where it would cover it:
/// one said meanwhile keeps its time, which begins once it is drawn
/// (`ToastState::drawn`).
pub fn render_answer(
    shell: &mut Shell,
    at: AnswerAt,
    cx: &mut Context<Shell>,
) -> Option<AnyElement> {
    if shell.undo_history_open() || shell.answer_at() != at {
        return None;
    }
    // Its own keys (`Keys`), before it is taken to be drawn: stops of the
    // window's Tab, as a question that stays is answered by the keyboard
    // too.
    let keys = shell
        .toasts
        .shown_keys(|| cx.focus_handle().tab_stop(true))?;
    let (toast, drawn) = shell
        .toasts
        .shown()
        .map(|(toast, drawn)| (toast.clone(), drawn))?;
    // Said as it is drawn, in the window's language.
    let text: SharedString = toast.said().say().into();
    // Held back while the History was open, its time begins now.
    if let Some((generation, seconds)) = shell.toasts.drawn() {
        shell.time_toast(generation, seconds, cx);
    }
    // A question that stays, drawn the first time: its asker is told.
    if let Some(asked) = shell.toasts.question_drawn() {
        shell.app.question_drawn(&asked.owner, asked.question);
    }
    // An Undo that cannot take its plan back now is said, not offered,
    // with why, as the History says it (`history::undo_held`), rather
    // than refused once pressed.
    let by_plan = toast
        .actions
        .iter()
        .any(|action| action.command == "undo")
        .then(|| shell.history_by_plan());
    let held: Vec<Option<String>> = toast
        .actions
        .iter()
        .map(|action| {
            by_plan
                .as_ref()
                .and_then(|by_plan| crate::history::undo_held(action, by_plan))
        })
        .collect();
    let theme = cx.global::<Theme>().clone();
    let close = keys.close.clone();
    let generation = shell.toasts.generation;
    let a11y = shell.a11y;
    // Said as it appears: a failure at once, the rest after what is being
    // said.
    let error = matches!(toast.tone, Tone::Error);
    let glyph = match toast.tone {
        Tone::Success => controls::glyph("check", theme.success, 15.),
        Tone::Error => controls::glyph("warning", theme.error, 15.),
        Tone::Info => controls::glyph("info", theme.text_muted, 15.),
    };
    let card = div()
        .id(("toast-card", generation))
        .max_w(sized(480.))
        .min_w(sized(220.))
        .pad_start(crate::sides::step(3.))
        .pad_end(crate::sides::step(1.))
        .py_1()
        .flex()
        .items_center()
        .gap_3()
        .rounded_lg()
        .border_1()
        .border_color(if error { theme.error } else { theme.border })
        .bg(theme.bg)
        .shadow_lg()
        .occlude()
        // A click on the toast leaves the keyboard where it was: the keys
        // must go on acting on the pane. Tab still reaches its buttons.
        .capture_any_mouse_down(|_, window, _| window.prevent_default())
        .role(if error {
            gpui::Role::Alert
        } else {
            gpui::Role::Status
        })
        .aria_live(if error {
            gpui::Live::Assertive
        } else {
            gpui::Live::Polite
        })
        .when(a11y, |d| d.aria_label(text.clone()))
        .child(glyph);
    let said = div()
        .flex_1()
        .min_w_0()
        .py_1()
        .flex()
        .flex_col()
        .child(text)
        // Why an Undo is held, under what was said.
        .children(held.iter().flatten().map(|why| {
            div()
                .text_body()
                .text_color(theme.text_muted)
                .child(why.clone())
        }));
    let has_actions = !toast.actions.is_empty();
    let mut actions = div().flex().items_center().gap_2();
    for ((n, action), held) in toast.actions.into_iter().enumerate().zip(held) {
        let focus = keys.actions[n].clone();
        let label = action.label.say();
        if let Some(why) = held {
            // Said, not offered: no frame but the keyboard's.
            let accent = theme.accent;
            actions = actions.child(
                controls::inert_button(format!("toast-action-{n}"), label, &focus, &theme)
                    .aria_live(gpui::Live::Off)
                    .when(a11y, |d| d.aria_description(why))
                    .border_color(gpui::transparent_black())
                    .focus(move |s| s.border_color(accent)),
            );
            continue;
        }
        actions = actions.child(
            controls::button(
                format!("toast-action-{n}"),
                label,
                None,
                ButtonStyle::Plain,
                &focus,
                &theme,
            )
            // Its buttons are not part of what is announced.
            .aria_live(gpui::Live::Off)
            .text_color(theme.accent_text)
            .on_click(cx.listener(move |this, _, window, cx| {
                // A question its owner took back since (answered or made
                // moot elsewhere, its owner off) goes, and runs nothing:
                // an answer would undo the one given elsewhere.
                if let Some(asked) = this.toasts.asked(drawn)
                    && !this.app.question_stands(&asked.owner, asked.question)
                {
                    this.toasts.close(drawn);
                    cx.notify();
                    return;
                }
                if this.toasts.pressed(drawn, &action) {
                    cx.notify();
                }
                this.run(&action.command, action.args.clone(), window, cx);
            })),
        );
    }
    // What it says beside its buttons, or the buttons under it where the
    // card is too narrow for both (a question's answers, a long label in
    // another language): never a sentence squeezed to a letter a line.
    let card = card
        .child(if has_actions {
            div()
                .flex_1()
                .min_w_0()
                .child(crate::elements::beside::beside(said, actions, TEXTS_SHARE).fit())
                .into_any_element()
        } else {
            said.into_any_element()
        })
        .child(
            controls::icon_button(
                "toast-close",
                "close",
                words!(toast_close = "Close").say(),
                &close,
                &theme,
            )
            .aria_live(gpui::Live::Off)
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.toasts.close(drawn) {
                    cx.notify();
                }
            })),
        );
    Some(
        card.with_animation(
            ("toast", generation),
            Animation::new(Duration::from_millis(140)).with_easing(gpui::ease_out_quint()),
            |card, delta| card.opacity(delta).relative().top(px(8. * (1. - delta))),
        )
        .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::{
        Action, After, Asked, Drawn, End, Running, Toast, ToastState, ToldAs, Tone, bar,
        finished_actions, made_alone, pace, share, show_action, shown_for, waiting_words, written,
    };
    use skwir_core::op::{Change, PlanId, RunKind, Transfer};
    use skwir_core::words::Words;
    use std::path::PathBuf;
    use std::time::Duration;

    /// `toast::ended`, its words in English, as a test reads them.
    fn ended(running: Running, end: End<'_>) -> (String, Tone) {
        let (said, tone) = super::ended(running, end);
        (said.english(), tone)
    }

    /// `toast::describe` of a plan titled as text.
    fn describe(
        title: &str,
        run: RunKind,
        first: Option<&Change>,
        named: Option<&str>,
        applied: usize,
        kept_in: Option<&str>,
    ) -> Words {
        let kept_in = kept_in.map(|kept| Words::as_written(kept.to_owned()));
        super::describe(
            &Words::as_written(title.to_owned()),
            run,
            first,
            named,
            applied,
            kept_in.as_ref(),
        )
    }

    /// `toast::failure` of a plan titled as text, its error and reason as
    /// text.
    fn failure(
        title: &str,
        failed: Option<&Change>,
        named: Option<&str>,
        error: &str,
        reason: Option<&str>,
    ) -> Words {
        let reason = reason.map(|reason| Words::as_written(reason.to_owned()));
        super::failure(
            &Words::as_written(title.to_owned()),
            failed,
            named,
            &Words::as_written(error.to_owned()),
            reason.as_ref(),
        )
    }

    /// `toast::quit_question` of a plan titled as text.
    fn quit_question(running: Option<(&str, bool)>, others: usize, waiting: usize) -> String {
        let running = running.map(|(title, paused)| (Words::as_written(title.to_owned()), paused));
        super::quit_question(
            running.as_ref().map(|(title, paused)| (title, *paused)),
            others,
            waiting,
        )
        .english()
    }

    /// A plan ended says what it did as it was done: one file replaced is
    /// one item, though its steps were two (put in the trash, then copied),
    /// which `Started` could not know before the names taken were settled.
    /// Cancelled before anything was done, it says so.
    #[test]
    fn a_plan_ended_says_what_was_done_as_it_was_done() {
        let running = |items: Option<skwir_core::op::Items>| Running {
            plan: skwir_core::op::Plan::new(Words::as_written("copy to /example/it's here")).id,
            title: Words::as_written("copy to /example/it's here"),
            run: RunKind::Apply,
            undoes: None,
            by_itself: false,
            kept_in: None,
            total: 1,
            first: Some(Change::Trash {
                path: PathBuf::from("/example/it's here/a.txt"),
            }),
            first_named: None,
            failed: None,
            failed_named: None,
            failed_reason: None,
            items: items.map(std::sync::Arc::new),
            paused: false,
            cancelling: false,
            going_on: false,
            told_as: ToldAs::Steps,
            said: std::sync::Arc::default(),
        };
        let copied = skwir_core::op::Items {
            first: Change::Copy {
                from: PathBuf::from("/example/a.txt"),
                to: PathBuf::from("/example/it's here/a.txt"),
            },
            count: 1,
            placed: vec![PathBuf::from("/example/it's here/a.txt")],
            steps: Vec::new(),
        };
        assert_eq!(
            ended(
                running(None),
                End {
                    applied: 2,
                    items: Some(copied.clone()),
                    ..End::default()
                }
            ),
            ("Copied “a.txt” to it's here".to_owned(), Tone::Success)
        );
        // Said as asked when nothing better comes.
        assert_eq!(
            ended(
                running(Some(copied)),
                End {
                    applied: 2,
                    ..End::default()
                }
            )
            .0,
            "Copied “a.txt” to it's here"
        );
        assert_eq!(
            ended(
                running(None),
                End {
                    cancelled: true,
                    ..End::default()
                }
            ),
            (
                "Copy to /example/it's here: cancelled before anything was done".to_owned(),
                Tone::Info
            )
        );
    }

    /// A retry, or what went on by itself, with all it had left found done
    /// (and so no `Tally`, counted for a whole run only) says it found it
    /// so, from what it was told of its steps, never "Moved 0 items".
    #[test]
    fn a_run_with_nothing_left_to_do_says_it_found_it_done() {
        let trashing = || Running {
            first: Some(Change::Trash {
                path: PathBuf::from("/example/it's here/c.txt"),
            }),
            ..Running::for_test(
                skwir_core::op::Plan::new(Words::as_written("trash")).id,
                "move to trash",
                RunKind::Apply,
                1,
            )
        };
        let found = ended(
            trashing(),
            End {
                skipped: 1,
                ..End::default()
            },
        );
        assert_eq!(found, ("“c.txt” was already gone".to_owned(), Tone::Info));
        let found = ended(
            trashing(),
            End {
                skipped: 3,
                ..End::default()
            },
        );
        assert_eq!(found, ("3 items were already gone".to_owned(), Tone::Info));
        // What it did, it says it did; found done with an error is not.
        let did = ended(
            trashing(),
            End {
                applied: 2,
                skipped: 1,
                ..End::default()
            },
        );
        assert_eq!(did, ("Moved 2 items to Trash".to_owned(), Tone::Success));
        let failed = ended(
            trashing(),
            End {
                skipped: 1,
                error: Some(Words::as_written("no room")),
                ..End::default()
            },
        );
        assert_eq!(failed.1, Tone::Error);
    }

    /// What a plan found done already it says it found, never that it did
    /// it: alone, by name or by count, as information; after what it did,
    /// what it did said by what it did. An extraction says it in its
    /// step's words; a copy, a trash, a rename and an undo by their kind.
    #[test]
    fn a_plan_says_what_it_found_done_already() {
        use skwir_core::op::{Counted, Plan, Tally, Tenses};
        fn end(tally: &Tally) -> End<'_> {
            End {
                tally: Some(tally),
                ..End::default()
            }
        }
        // An undo's run as the executor tells it: its own title, and the
        // action it takes back (`title` here).
        let running = |title: &str, run: RunKind| {
            let mut running = Running::for_test(
                Plan::new(Words::as_written(title.to_owned())).id,
                title,
                run,
                1,
            );
            if run == RunKind::Undo {
                running.title = Words::as_written(format!("undo {title}"));
                running.undoes = Some(Words::as_written(title.to_owned()));
            }
            running
        };
        let counted = |first: Change, count: usize| Counted {
            count,
            first: Some(first),
            named: None,
        };
        let copy = |name: &str| Change::Copy {
            from: PathBuf::from("/example").join(name),
            to: PathBuf::from("/example/it's here").join(name),
        };
        let extracted = Change::Create {
            path: PathBuf::from("/example/Downloads/photos"),
            directory: true,
            words: Some(Tenses {
                will: Words::as_written("extract “photos.zip” to Downloads"),
                did: Words::as_written("extracted “photos.zip” to Downloads"),
                already: Some(Words::as_written(
                    "“photos.zip” was already extracted to Downloads",
                )),
            }),
        };
        let all = |found: Counted| Tally {
            done: Counted::default(),
            already: found,
        };
        let cases = [
            (
                "extract “photos.zip”",
                RunKind::Apply,
                all(counted(extracted.clone(), 1)),
                "“photos.zip” was already extracted to Downloads",
            ),
            (
                "extract 2 archives",
                RunKind::Apply,
                all(counted(extracted, 2)),
                "Extract 2 archives: already done",
            ),
            (
                "copy to /example/it's here",
                RunKind::Apply,
                all(counted(copy("a.txt"), 1)),
                "“a.txt” was already in it's here",
            ),
            (
                "copy to /example/it's here",
                RunKind::Apply,
                all(counted(copy("a.txt"), 3)),
                "3 items were already in it's here",
            ),
            (
                "trash “it's.txt”",
                RunKind::Apply,
                all(counted(
                    Change::Trash {
                        path: PathBuf::from("/example/it's.txt"),
                    },
                    1,
                )),
                "“it's.txt” was already gone",
            ),
            (
                "rename “a.txt”",
                RunKind::Apply,
                all(counted(
                    Change::Rename {
                        from: PathBuf::from("/example/a.txt"),
                        to: PathBuf::from("/example/b.txt"),
                    },
                    1,
                )),
                "“a.txt” was already named “b.txt”",
            ),
            (
                "rename “a.txt” to “b.txt”",
                RunKind::Undo,
                all(counted(
                    Change::Rename {
                        from: PathBuf::from("/example/b.txt"),
                        to: PathBuf::from("/example/a.txt"),
                    },
                    1,
                )),
                "Already undone: rename “a.txt” to “b.txt”",
            ),
        ];
        for (title, run, tally, said) in &cases {
            assert_eq!(
                ended(running(title, *run), end(tally)),
                ((*said).to_owned(), Tone::Info),
                "{title}"
            );
        }
        // Some done: said by what was done, then what was found.
        let some = |done: usize, found: usize| Tally {
            done: counted(copy("a.txt"), done),
            already: counted(copy("b.txt"), found),
        };
        let copying = || running("copy to /example/it's here", RunKind::Apply);
        assert_eq!(
            ended(copying(), end(&some(3, 2))),
            (
                "Copied 3 items to it's here; 2 were already there".to_owned(),
                Tone::Success
            )
        );
        assert_eq!(
            ended(copying(), end(&some(1, 1))).0,
            "Copied “a.txt” to it's here; “b.txt” was already there"
        );
        // A long one says what it moved after what it did.
        let (moved, ran) = (3_000_000, Duration::from_secs(6));
        assert_eq!(
            ended(
                copying(),
                End {
                    moved,
                    ran,
                    ..end(&some(3, 2))
                }
            )
            .0,
            format!(
                "Copied 3 items to it's here ({} in {}); 2 were already there",
                crate::format::size(moved),
                crate::format::took_words(ran).english()
            )
        );
        // What the steps said follows.
        let said = [Words::as_written("Fold each sheet in half")];
        assert_eq!(
            ended(
                copying(),
                End {
                    said: &said,
                    ..end(&all(counted(copy("a.txt"), 1)))
                }
            ),
            (
                "“a.txt” was already in it's here. Fold each sheet in half".to_owned(),
                Tone::Info
            )
        );
        // Stopped by an error, it says that, as before.
        let failed = ended(
            copying(),
            End {
                error: Some(Words::as_written("disk full")),
                ..end(&some(1, 1))
            },
        );
        assert_eq!(failed.1, Tone::Error);
        assert!(!failed.0.contains("already"), "{}", failed.0);
    }

    /// What the steps said follows what was done, in the plan's own toast:
    /// nothing covers it, nor does it cover the Undo. Said alone when the
    /// steps did nothing else.
    #[test]
    fn what_the_steps_said_follows_what_was_done() {
        let running = || Running {
            plan: skwir_core::op::Plan::new(Words::as_written("save “it's.md” as booklet")).id,
            title: Words::as_written("save “it's.md” as booklet"),
            run: RunKind::Apply,
            undoes: None,
            by_itself: false,
            kept_in: None,
            total: 1,
            first: Some(Change::Create {
                path: PathBuf::from("/example/it's (booklet).pdf"),
                directory: false,
                words: Some(skwir_core::op::Tenses {
                    will: Words::as_written("save “it's.md” as “it's (booklet).pdf”"),
                    did: Words::as_written("saved “it's.md” as “it's (booklet).pdf”"),
                    already: Some(Words::as_written("“it's (booklet).pdf” was already saved")),
                }),
            }),
            first_named: None,
            failed: None,
            failed_named: None,
            failed_reason: None,
            items: None,
            paused: false,
            cancelling: false,
            going_on: false,
            told_as: ToldAs::Steps,
            said: std::sync::Arc::default(),
        };
        assert_eq!(
            ended(
                running(),
                End {
                    applied: 1,
                    said: &[Words::as_written("Fold each sheet in half twice")],
                    ..End::default()
                }
            ),
            (
                "Saved “it's.md” as “it's (booklet).pdf”. Fold each sheet in half twice".to_owned(),
                Tone::Success
            )
        );
        assert_eq!(
            ended(
                running(),
                End {
                    said: &[Words::as_written("“it's.md” is as small as it gets")],
                    ..End::default()
                }
            ),
            ("“it's.md” is as small as it gets".to_owned(), Tone::Info)
        );
    }

    /// A toast stays by its weight, and a long one as long as it takes to
    /// read.
    #[test]
    fn a_long_toast_stays_until_read() {
        let toast = |text: &str, tone, actions: Vec<Action>| {
            Toast::new(Words::as_written(text.to_owned()), tone, actions)
        };
        let undo = || {
            vec![Action {
                label: Words::as_written("Undo"),
                command: "undo".into(),
                args: serde_json::json!({}),
                answers: true,
            }]
        };
        assert_eq!(
            shown_for(&toast("Renamed “a”", Tone::Success, Vec::new())),
            4
        );
        assert_eq!(shown_for(&toast("Renamed “a”", Tone::Success, undo())), 8);
        assert_eq!(shown_for(&toast("It failed", Tone::Error, Vec::new())), 10);
        let folding = "Saved “it's.md” as “it's (booklet).pdf”. Fold each sheet in half three times, page 1 outside and upright, cut its closed folds open, and put the sheets one after another";
        assert_eq!(shown_for(&toast(folding, Tone::Success, undo())), 10);
        // A language that writes no spaces between its words is read by its
        // characters, never as one long word.
        let unspaced = "字".repeat(180);
        assert_eq!(shown_for(&toast(&unspaced, Tone::Info, Vec::new())), 10);
    }

    /// A toast's Undo takes back the plan it reports, by its id, as the
    /// core's `undo` takes it; Retry names it too, and Redo follows an undo.
    #[test]
    fn a_toasts_buttons_name_the_plan_it_reports() {
        let tmp = tempfile::tempdir().unwrap();
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let plan = skwir_core::op::Plan::new(Words::as_written("rename “it's”")).id;
        let actions = finished_actions(plan, RunKind::Apply, true, true, false);
        let named: Vec<(String, &str)> = actions
            .iter()
            .map(|a| (a.label.english(), a.command.as_str()))
            .collect();
        assert_eq!(
            named,
            [("Retry".to_owned(), "retry"), ("Undo".to_owned(), "undo")]
        );
        for action in &actions {
            assert_eq!(action.args["plan"], serde_json::json!(plan));
            let asked =
                skwir_core::command::Invocation::with_args(action.command.as_str(), &action.args);
            app.commands.check(&asked).expect("the command takes it");
        }
        // Nothing done: no Undo. After an undo: Redo, of the last undone.
        assert!(finished_actions(plan, RunKind::Apply, false, false, false).is_empty());
        let redo = finished_actions(plan, RunKind::Undo, true, false, true);
        assert_eq!(redo.len(), 1);
        assert_eq!(redo[0].command, "redo");
    }

    #[test]
    fn what_waits_says_what_for() {
        use skwir_core::op::{Waiting, WaitsFor};
        let words = |named: &str, waits_for| {
            let (what, why) = waiting_words(&Waiting {
                asked: 7,
                named: Words::as_written(named.to_owned()),
                plan: None,
                waits_for,
                steps: Some(1),
                heavy: false,
                counts: false,
            });
            format!("{what} / {why}")
        };
        assert_eq!(
            words(
                "rename to b.txt",
                WaitsFor::Action(Words::as_written("copy to /media/stick"))
            ),
            "Rename to b.txt / Waits for copy to /media/stick"
        );
        assert_eq!(
            words("copy to /media/it's here", WaitsFor::Disk),
            "Copy to /media/it's here / Waits for the disk"
        );
        assert_eq!(
            words("copy to /mnt/server", WaitsFor::Server),
            "Copy to /mnt/server / Waits for the server"
        );
        assert_eq!(
            words("undo copy to /tmp", WaitsFor::Room),
            "Undo copy to /tmp / Waits for one of the 4 running to end"
        );
        assert_eq!(
            words("tag", WaitsFor::Everything),
            "Tag / Waits for what was asked before it"
        );
    }

    #[test]
    fn quitting_while_a_plan_runs_says_what_finishes_and_what_stops() {
        assert_eq!(
            quit_question(Some(("copy to /media/stick", true)), 0, 2),
            "Copy to /media/stick is paused. Skwir can finish it, and the 2 operations waiting \
             after it, without its window, then quit. Or stop now: what it finished stays, \
             what it was in the middle of is taken back."
        );
        assert_eq!(
            quit_question(Some(("move to Trash", false)), 0, 0),
            "Move to Trash is still running. Skwir can finish it without its window, then \
             quit. Or stop now: what it finished stays, what it was in the middle of is \
             taken back."
        );
        assert_eq!(
            quit_question(Some(("copy to /media/stick", false)), 2, 1),
            "Copy to /media/stick is still running, and 2 other operations beside it. Skwir \
             can finish them, and the 1 operation waiting after them, without its window, then \
             quit. Or stop now: what they finished stays, what they were in the middle of \
             is taken back."
        );
        assert_eq!(
            quit_question(None, 0, 0),
            "A change is about to begin. Skwir can finish it without its window, then quit. \
             Or stop now: what it finished stays, what it was in the middle of is taken back."
        );
    }

    #[test]
    fn a_bar_counts_items_and_moves_with_the_bytes_of_the_one_under_way() {
        // Many small files: the count, never a byte total that grows as
        // fast as the bytes do.
        let small = Transfer {
            done: 82_304,
            total: 82_368,
            ended: 1286,
            finished: 1286,
            step_done: 0,
            step_total: 64,
            ..Transfer::default()
        };
        let (fraction, words) = bar(40_000, &small);
        assert_eq!(words, "1,286 of 40,000 items · 82.3\u{a0}kB");
        assert!((fraction - 1286. / 40_000.).abs() < 1e-6);
        // Three large folders: halfway through the second is half of a third.
        let large = Transfer {
            done: 3 << 30,
            total: 4 << 30,
            ended: 1,
            finished: 1,
            step_done: 1 << 30,
            step_total: 2 << 30,
            ..Transfer::default()
        };
        assert!((bar(3, &large).0 - 0.5).abs() < 1e-6);
        // Nothing moved yet, or nothing to move: the count alone.
        assert_eq!(bar(2, &Transfer::default()), (0., "0 of 2 items".into()));
        // One item counts its bytes, known before it starts.
        let one = Transfer {
            done: 1 << 30,
            total: 4 << 30,
            ..Transfer::default()
        };
        assert_eq!(bar(1, &one), (0.25, "1.1\u{a0}GB of 4.3\u{a0}GB".into()));
        // Sized before it began (ADR-113): its bytes in all move it, its
        // items counted beside.
        let sized = Transfer {
            planned: Some(8 << 30),
            ..large
        };
        assert_eq!(
            bar(3, &sized),
            (0.375, "1 of 3 items · 3.2\u{a0}GB of 8.6\u{a0}GB".into())
        );
        // Items a batch finished before their steps place them count as
        // they come whole; the bar still by the bytes.
        let batched = Transfer {
            ended: 0,
            finished: 2,
            ..sized
        };
        assert_eq!(
            bar(3, &batched),
            (0.375, "2 of 3 items · 3.2\u{a0}GB of 8.6\u{a0}GB".into())
        );
        // One item sized before it began: what it was sized at.
        let one_sized = Transfer {
            planned: Some(4 << 30),
            total: 0,
            ..one
        };
        assert_eq!(
            bar(1, &one_sized),
            (0.25, "1.1\u{a0}GB of 4.3\u{a0}GB".into())
        );
    }

    /// Into a mount that sends after (ADR-113, amended): the bar is as far
    /// as the server has it, of how far it wrote, which is drawn under it;
    /// counted by its bytes or its items alike. Any other plan wrote as far
    /// as its bar is.
    #[test]
    fn a_bar_into_a_mount_that_sends_after_is_what_the_server_has() {
        let sized = Transfer {
            done: 3 << 30,
            total: 4 << 30,
            ended: 1,
            finished: 1,
            planned: Some(4 << 30),
            ..Transfer::default()
        };
        assert_eq!((share(3, &sized), written(3, &sized)), (0.75, 0.75));
        let writing = Transfer {
            on_server: Some(0),
            ..sized
        };
        assert_eq!((share(3, &writing), written(3, &writing)), (0., 0.75));
        let sending = Transfer {
            done: 4 << 30,
            ended: 3,
            finished: 3,
            sending: Some(1),
            on_server: Some(1 << 30),
            ..writing
        };
        assert_eq!((share(3, &sending), written(3, &sending)), (0.25, 1.));
        assert_eq!(
            bar(3, &sending).1,
            "3 of 3 items · 4.3\u{a0}GB of 4.3\u{a0}GB",
            "what it wrote, in words"
        );
        // Not sized: by its items, half of what it wrote half sent.
        let items = Transfer {
            done: 100,
            total: 100,
            ended: 2,
            finished: 2,
            on_server: Some(50),
            ..Transfer::default()
        };
        assert_eq!((share(4, &items), written(4, &items)), (0.25, 0.5));
    }

    /// Not sized, into a mount that sends after, its share is an estimate
    /// by its items of what the server has: a large item written to the
    /// mount's cache after a small one the server has never takes its bar
    /// back, which goes on once the server has more than it said (UB-4).
    #[test]
    fn a_bar_into_a_mount_that_sends_after_never_goes_back() {
        let running = Running::for_test(
            skwir_core::op::Plan::new(Words::as_written("copy")).id,
            "copy",
            RunKind::Apply,
            2,
        );
        let first = Transfer {
            done: 10,
            total: 10,
            ended: 1,
            finished: 1,
            on_server: Some(10),
            ..Transfer::default()
        };
        assert!((running.said_share(&first) - 0.5).abs() < 1e-6);
        let second = Transfer {
            done: 1010,
            total: 1010,
            ended: 2,
            finished: 2,
            ..first
        };
        assert!(share(2, &second) < 0.02, "the estimate falls");
        assert!(
            (running.said_share(&second) - 0.5).abs() < 1e-6,
            "the bar does not"
        );
        // A copy a frame reads keeps what it said.
        let copy = running.clone();
        let sent = Transfer {
            on_server: Some(1010),
            ..second
        };
        assert!((copy.said_share(&sent) - 1.).abs() < 1e-6);
        assert!((running.said_share(&second) - 1.).abs() < 1e-6);
    }

    /// How fast and how long, when that can be told: nothing before, a
    /// speed alone, both; writing into a mount that sends after, why no
    /// time is said.
    #[test]
    fn a_card_says_its_speed_and_time_left_when_it_can() {
        assert_eq!(pace(&Transfer::default()), None);
        let speed = Transfer {
            speed: Some(24.0 * 1024.0 * 1024.0),
            ..Transfer::default()
        };
        assert_eq!(pace(&speed).as_deref(), Some("25.2\u{a0}MB/s"));
        let both = Transfer {
            left: Some(Duration::from_secs(170)),
            ..speed
        };
        assert_eq!(
            pace(&both).as_deref(),
            Some("25.2\u{a0}MB/s · about 3\u{a0}min left")
        );
        let then = Transfer {
            then_sends: true,
            ..speed
        };
        assert_eq!(
            pace(&then).as_deref(),
            Some("25.2\u{a0}MB/s · then sent to the server")
        );
        // A plan of no bytes: its time left alone.
        let steps = Transfer {
            left: Some(Duration::from_secs(40)),
            ..Transfer::default()
        };
        assert_eq!(pace(&steps).as_deref(), Some("about 40\u{a0}s left"));
    }

    /// A long copy says what it moved, in how long; a short one, or one
    /// that failed, does not.
    #[test]
    fn a_long_copy_says_what_it_moved_in_how_long() {
        let running = || Running {
            plan: skwir_core::op::Plan::new(Words::as_written("copy to /example/it's here")).id,
            title: Words::as_written("copy to /example/it's here"),
            run: RunKind::Apply,
            undoes: None,
            by_itself: false,
            kept_in: None,
            total: 1,
            first: Some(Change::Copy {
                from: PathBuf::from("/example/it's big.iso"),
                to: PathBuf::from("/example/it's here/it's big.iso"),
            }),
            first_named: None,
            failed: None,
            failed_named: None,
            failed_reason: None,
            items: None,
            paused: false,
            cancelling: false,
            going_on: false,
            told_as: ToldAs::Steps,
            said: std::sync::Arc::default(),
        };
        let long = End {
            applied: 1,
            moved: 5 << 30,
            ran: Duration::from_secs(200),
            ..End::default()
        };
        assert_eq!(
            ended(running(), long).0,
            "Copied “it's big.iso” to it's here (5.4\u{a0}GB in 3\u{a0}min 20\u{a0}s)"
        );
        let short = End {
            applied: 1,
            moved: 5 << 20,
            ran: Duration::from_secs(2),
            ..End::default()
        };
        assert_eq!(
            ended(running(), short).0,
            "Copied “it's big.iso” to it's here"
        );
    }

    /// The originals of a cut another application pasted by copying them,
    /// removed here, are said as that move (ADR-062, 8): done, by name or
    /// count; not done, the file that stayed and why.
    #[test]
    fn a_move_ended_here_is_said_as_the_move() {
        let running = |total: usize| Running {
            plan: skwir_core::op::Plan::new(Words::as_written("finish moving")).id,
            title: Words::as_written("finish moving"),
            run: RunKind::Apply,
            undoes: None,
            by_itself: false,
            kept_in: None,
            total,
            first: Some(Change::Delete {
                path: PathBuf::from("/example/l’été.txt"),
            }),
            first_named: None,
            failed: None,
            failed_named: None,
            failed_reason: None,
            items: None,
            paused: false,
            cancelling: false,
            going_on: false,
            told_as: ToldAs::MoveEnd,
            said: std::sync::Arc::default(),
        };
        let done = |applied: usize| End {
            applied,
            ..End::default()
        };
        assert_eq!(
            ended(running(1), done(1)),
            (
                "Moved “l’été.txt” to where it was pasted".to_owned(),
                Tone::Success
            )
        );
        assert_eq!(
            ended(running(3), done(3)).0,
            "Moved 3 items to where they were pasted"
        );
        let mut held = running(3);
        held.failed = held.first.clone();
        let failed = End {
            error: Some(Words::as_written("it is used by another program")),
            ..End::default()
        };
        assert_eq!(
            ended(held, failed),
            (
                "Couldn't finish moving “l’été.txt”: it is used by another program".to_owned(),
                Tone::Error
            )
        );
    }

    #[test]
    fn a_failure_says_what_could_not_be_done_and_why() {
        let copy = Change::Copy {
            from: PathBuf::from("/a/notes/it's a draft.txt"),
            to: PathBuf::from("/a/locked/it's a draft.txt"),
        };
        assert_eq!(
            failure(
                "copy to /a/locked",
                Some(&copy),
                None,
                "permission denied",
                None
            )
            .english(),
            "Couldn't copy “it's a draft.txt” to locked: permission denied"
        );
        let rename = Change::Rename {
            from: PathBuf::from("/a/a.txt"),
            to: PathBuf::from("/a/b.txt"),
        };
        assert_eq!(
            failure(
                "rename",
                Some(&rename),
                None,
                "“a.txt” could not be renamed “b.txt”: the name is too long, or not allowed there",
                Some("the name is too long, or not allowed there"),
            )
            .english(),
            "Couldn't rename “a.txt” to “b.txt”: the name is too long, or not allowed there",
            "the reason alone, not the step twice"
        );
        let link = Change::Link {
            from: PathBuf::from("/a/notes/it's a draft.txt"),
            to: PathBuf::from("/a/locked/it's a draft.txt"),
        };
        assert_eq!(
            failure(
                "link in /a/locked",
                Some(&link),
                None,
                "“it's a draft.txt” could not be linked in “locked”: permission denied",
                Some("permission denied"),
            )
            .english(),
            "Couldn't make a link to “it's a draft.txt” in locked: permission denied"
        );
        assert_eq!(
            failure("tag 2 files", None, None, "the drive is full", None).english(),
            "Tag 2 files: the drive is full"
        );
        // An item of a trash, by the name it had: the error names the
        // trash's, and its reason alone is said.
        let trashed = Change::Delete {
            path: PathBuf::from("/a/.Trash-1000/files/it's a draft.txt.2"),
        };
        assert_eq!(
            failure(
                "delete permanently",
                Some(&trashed),
                Some("it's a draft.txt"),
                "“it's a draft.txt.2” could not all be deleted: permission denied",
                Some("permission denied"),
            )
            .english(),
            "Couldn't delete “it's a draft.txt”: permission denied"
        );
    }

    #[test]
    fn results_name_one_item_and_count_several() {
        let trash = Change::Trash {
            path: PathBuf::from("/example/it's a draft.txt"),
        };
        assert_eq!(
            describe("move to trash", RunKind::Apply, Some(&trash), None, 1, None).english(),
            "Moved “it's a draft.txt” to Trash"
        );
        assert_eq!(
            describe("move to trash", RunKind::Apply, Some(&trash), None, 3, None).english(),
            "Moved 3 items to Trash"
        );
        let copy = Change::Copy {
            from: PathBuf::from("/example/a.txt"),
            to: PathBuf::from("/example/Archive 2026/a.txt"),
        };
        assert_eq!(
            describe("copy", RunKind::Apply, Some(&copy), None, 2, None).english(),
            "Copied 2 items to Archive 2026"
        );
        let link = Change::Link {
            from: PathBuf::from("/example/a.txt"),
            to: PathBuf::from("/example/Archive 2026/a.txt"),
        };
        assert_eq!(
            describe("link", RunKind::Apply, Some(&link), None, 1, None).english(),
            "Made a link to “a.txt” in Archive 2026"
        );
        assert_eq!(
            describe("link", RunKind::Apply, Some(&link), None, 3, None).english(),
            "Made 3 links in Archive 2026"
        );
        assert_eq!(
            describe("move to trash", RunKind::Undo, Some(&trash), None, 1, None).english(),
            "Undid: move to trash"
        );
        assert_eq!(
            describe("add tag", RunKind::Apply, None, None, 2, None).english(),
            "Add tag (2 items)"
        );
        assert_eq!(
            describe("paste", RunKind::Apply, None, None, 0, None).english(),
            "Paste: nothing to do"
        );
        // An item of a trash, by the name the step said it had there; a
        // move out of it, by the name it arrived under.
        let trashed = Change::Delete {
            path: PathBuf::from("/example/Trash/files/it's a draft.txt.2"),
        };
        assert_eq!(
            describe(
                "delete permanently",
                RunKind::Apply,
                Some(&trashed),
                Some("it's a draft.txt"),
                1,
                None
            )
            .english(),
            "Deleted “it's a draft.txt” permanently"
        );
        // Kept by its server's own trash (a cloud's): never said gone.
        let on_drive = Change::Delete {
            path: PathBuf::from("/example/remote/it's a photo.jpg"),
        };
        assert_eq!(
            describe(
                "delete permanently",
                RunKind::Apply,
                Some(&on_drive),
                None,
                1,
                Some("Google Drive's trash")
            )
            .english(),
            "Deleted “it's a photo.jpg” (in Google Drive's trash)"
        );
        let out = Change::Move {
            from: PathBuf::from("/example/Trash/files/it's a draft.txt.2"),
            to: PathBuf::from("/example/Archive 2026/it's a draft.txt"),
        };
        assert_eq!(
            describe(
                "move",
                RunKind::Apply,
                Some(&out),
                Some("it's a draft.txt"),
                1,
                None
            )
            .english(),
            "Moved “it's a draft.txt” to Archive 2026"
        );
    }

    /// The answer has one place a frame: over the whole screen, whatever
    /// Activity does under it; above Activity while it is drawn; else over
    /// the files.
    #[test]
    fn the_answer_is_drawn_in_one_place() {
        use super::AnswerAt;
        assert_eq!(AnswerAt::of(true, true), AnswerAt::Screen);
        assert_eq!(AnswerAt::of(true, false), AnswerAt::Screen);
        assert_eq!(AnswerAt::of(false, true), AnswerAt::Activity);
        assert_eq!(AnswerAt::of(false, false), AnswerAt::Files);
    }

    /// A toast held back while the History is open keeps its time: it
    /// begins as the toast is first drawn, once; one said with nothing
    /// holding it back begins at once. A time over goes only with the toast
    /// it was for.
    #[test]
    fn a_toast_held_back_keeps_its_time_until_drawn() {
        let said =
            |text: &str| Toast::new(Words::as_written(text.to_owned()), Tone::Error, Vec::new());
        let mut toasts = ToastState::default();
        let (held, timed) = toasts.say(said("Could not undo “it's a.txt”"), true);
        assert_eq!(timed, None);
        let seconds = shown_for(&said("Could not undo “it's a.txt”"));
        assert_eq!(toasts.drawn(), Some((held, seconds)));
        assert_eq!(toasts.drawn(), None, "its time begins once");
        let (shown, timed) = toasts.say(said("Moved “b.txt”"), false);
        assert_eq!(timed, Some(shown_for(&said("Moved “b.txt”"))));
        assert_eq!(toasts.drawn(), None, "its time runs already");
        assert!(
            !toasts.over(held),
            "the time of one replaced is not this one's"
        );
        assert!(toasts.current.is_some());
        assert!(toasts.over(shown));
        assert!(toasts.current.is_none());
        assert_eq!(toasts.drawn(), None, "nothing to time");
    }

    /// A question's link leaves it standing, to be answered once its page
    /// is read; its answers end it.
    #[test]
    fn a_link_leaves_its_question_up() {
        let button = |label: &str, answers: bool| Action {
            label: Words::as_written(label.to_owned()),
            command: "updates.answer".into(),
            args: serde_json::json!({}),
            answers,
        };
        let (yes, link) = (
            button("Yes", true),
            button("Update with your system…", false),
        );
        let mut toasts = ToastState::default();
        toasts.stand(
            Toast::new(
                Words::as_written("Tell you when a new version is out?".to_owned()),
                Tone::Info,
                vec![yes.clone(), link.clone()],
            ),
            Some(asked_by("updates", 1)),
        );
        let (_, drawn) = toasts.shown().expect("the question");
        assert!(matches!(drawn, Drawn::Standing(_)));
        assert!(!toasts.pressed(drawn, &link));
        assert_eq!(
            toasts.shown().map(|(_, shown)| shown),
            Some(drawn),
            "the question stays up"
        );
        assert!(toasts.pressed(drawn, &yes));
        assert!(toasts.shown().is_none(), "answered, it goes");
    }

    /// Who asked question `question` of `owner`.
    fn asked_by(owner: &str, question: u64) -> Asked {
        Asked {
            owner: owner.to_owned(),
            question,
        }
    }

    /// A question that stays stands beneath what is said: a toast said
    /// meanwhile is drawn over it, and it comes back once that one's time
    /// is over or it is closed. Only its own answers or its Close end it,
    /// pressed on a frame drawn before a toast came over it too.
    #[test]
    fn a_question_stands_beneath_what_is_said() {
        let said =
            |text: &str| Toast::new(Words::as_written(text.to_owned()), Tone::Info, Vec::new());
        let button = |label: &str, answers: bool| Action {
            label: Words::as_written(label.to_owned()),
            command: "updates.answer".into(),
            args: serde_json::json!({}),
            answers,
        };
        let (yes, link) = (
            button("Yes", true),
            button("Update with your system…", false),
        );
        let asking = "Tell you when a new version is out?";
        let question = Toast::new(
            Words::as_written(asking.to_owned()),
            Tone::Info,
            vec![yes.clone(), link.clone()],
        );
        let drawn = |toasts: &ToastState| toasts.shown().map(|(toast, _)| toast.text.english());
        let mut toasts = ToastState::default();
        // What's new and the question on one look: neither takes the
        // other's place.
        let (whats_new, _) = toasts.say(said("Skwir was updated to 0.6.2"), false);
        toasts.stand(question, Some(asked_by("updates", 1)));
        assert_eq!(
            drawn(&toasts).as_deref(),
            Some("Skwir was updated to 0.6.2")
        );
        assert!(toasts.over(whats_new));
        assert_eq!(drawn(&toasts).as_deref(), Some(asking));
        let (_, asked) = toasts.shown().expect("the question");
        // A plan's answer over it, closed: the question is back.
        toasts.say(said("Copied “l'été.txt” to Docs"), false);
        let (_, over) = toasts.shown().expect("the answer");
        assert!(toasts.close(over));
        assert_eq!(
            toasts.shown().map(|(_, drawn)| drawn),
            Some(asked),
            "the same question, its buttons as they were"
        );
        // Its link leaves it up.
        assert!(!toasts.pressed(asked, &link));
        assert_eq!(drawn(&toasts).as_deref(), Some(asking));
        // Its Yes, pressed on a frame drawn before a toast came over it,
        // ends the question, not the toast.
        let (moved, _) = toasts.say(said("Moved “a b.txt” to Trash"), false);
        assert!(toasts.pressed(asked, &yes));
        assert_eq!(drawn(&toasts).as_deref(), Some("Moved “a b.txt” to Trash"));
        assert!(toasts.over(moved));
        assert!(toasts.shown().is_none(), "answered, it is gone");
    }

    /// A question that stays tells its asker once, the first time it is
    /// drawn (ADR-153, 5: the question asked once counts itself asked
    /// then): not while what is said is drawn over it, nor while it waits
    /// behind another's, nor when drawn again.
    #[test]
    fn a_question_tells_its_asker_once_it_is_first_drawn() {
        let said =
            |text: &str| Toast::new(Words::as_written(text.to_owned()), Tone::Info, Vec::new());
        let mut toasts = ToastState::default();
        toasts.say(said("Moved “a b.txt” to Trash"), false);
        toasts.stand(
            said("Index the names on STICK?"),
            Some(asked_by("skwird", 1)),
        );
        toasts.stand(said("How much of Skwir?"), Some(asked_by("plugins", 2)));
        assert_eq!(toasts.question_drawn(), None, "said over it");
        toasts.dismiss();
        assert_eq!(toasts.question_drawn(), Some(asked_by("skwird", 1)));
        assert_eq!(toasts.question_drawn(), None, "told once");
        let (_, first) = toasts.shown().unwrap();
        assert!(toasts.close(first));
        assert_eq!(toasts.question_drawn(), Some(asked_by("plugins", 2)));
        assert_eq!(toasts.question_drawn(), None);
    }

    /// Questions that stay wait their turn (ADR-153, 5): another owner's
    /// stands behind the one drawn and is drawn once that one is answered;
    /// an owner asking again replaces its own where it waits; one taken
    /// back while waiting goes unseen.
    #[test]
    fn questions_that_stay_wait_their_turn() {
        let said =
            |text: &str| Toast::new(Words::as_written(text.to_owned()), Tone::Info, Vec::new());
        let drawn = |toasts: &ToastState| toasts.shown().map(|(toast, _)| toast.text.english());
        let mut toasts = ToastState::default();
        toasts.stand(said("How much of Skwir?"), Some(asked_by("plugins", 1)));
        toasts.stand(
            said("Tell you of new versions?"),
            Some(asked_by("updates", 1)),
        );
        assert_eq!(
            drawn(&toasts).as_deref(),
            Some("How much of Skwir?"),
            "the first stays drawn"
        );
        toasts.stand(
            said("Index the names on STICK?"),
            Some(asked_by("skwird", 1)),
        );
        // Asked again, the updates question replaces its own, in its place.
        toasts.stand(
            said("Tell you of new versions, again?"),
            Some(asked_by("updates", 2)),
        );
        assert_eq!(toasts.standing.len(), 3);
        let (_, first) = toasts.shown().unwrap();
        assert!(toasts.close(first), "answered");
        assert_eq!(
            drawn(&toasts).as_deref(),
            Some("Tell you of new versions, again?")
        );
        // The drive's question, taken back while it waits, goes unseen.
        assert!(toasts.owners_gone(|_| true, |asked| asked.owner != "skwird"));
        assert_eq!(toasts.standing.len(), 1);
        let (_, second) = toasts.shown().unwrap();
        assert!(toasts.close(second));
        assert!(toasts.shown().is_none());
        // The same owner's question asked while drawn takes its place.
        toasts.stand(said("How much of Skwir?"), Some(asked_by("plugins", 2)));
        toasts.stand(
            said("How much of Skwir, asked again?"),
            Some(asked_by("plugins", 3)),
        );
        assert_eq!(toasts.standing.len(), 1);
        assert_eq!(
            drawn(&toasts).as_deref(),
            Some("How much of Skwir, asked again?")
        );
    }

    /// A question standing goes once it no longer stands (the plugin that
    /// asked it off, or the question taken back), and only then; what is
    /// said over it stays, unless the plugin said it. A button of a
    /// question that no longer stands is known as its.
    #[test]
    fn what_a_plugin_said_or_asked_goes_once_it_no_longer_would() {
        let said =
            |text: &str| Toast::new(Words::as_written(text.to_owned()), Tone::Info, Vec::new());
        let drawn = |toasts: &ToastState| toasts.shown().map(|(toast, _)| toast.text.english());
        let on = |_: &str| true;
        let mut toasts = ToastState::default();
        toasts.stand(
            said("Tell you when a new version is out?"),
            Some(asked_by("updates", 1)),
        );
        let (_, question) = toasts.shown().expect("the question");
        assert_eq!(toasts.asked(question), Some(&asked_by("updates", 1)));
        assert!(!toasts.owners_gone(on, |_| true), "standing, it stays");
        toasts.say(said("Moved “a b.txt” to Trash"), false);
        let (_, moved) = toasts.shown().expect("the answer");
        assert_eq!(toasts.asked(moved), None, "what is said asks nothing");
        // Taken back (answered in Settings), or its plugin off.
        assert!(toasts.owners_gone(on, |asked| asked.owner != "updates"));
        assert_eq!(drawn(&toasts).as_deref(), Some("Moved “a b.txt” to Trash"));
        assert!(toasts.standing.is_empty());
        assert_eq!(toasts.asked(question), None, "gone, it is no one's");
        // A plugin's notice goes with it, turned off; another's stays.
        toasts.say(
            said("Skwir was updated to 0.6.2").said_by(Some("updates".to_owned())),
            false,
        );
        assert!(!toasts.owners_gone(|owner| owner != "other", |_| false));
        assert!(toasts.owners_gone(|owner| owner != "updates", |_| false));
        assert!(toasts.shown().is_none());
    }

    /// What a reveal says joins the answer still shown, its Undo kept, and
    /// is said again whole: a new toast, timed for what it says now (a
    /// screen reader hears a new live region). Another toast shown since,
    /// it joins nothing.
    #[test]
    fn what_joins_an_answer_is_said_again_with_it() {
        let mut toasts = ToastState::default();
        let answer = Toast::new(
            Words::as_written("Renamed “l'été.txt” to “.l'été.txt”"),
            Tone::Success,
            vec![Action {
                label: Words::as_written("Undo"),
                command: "undo".into(),
                args: serde_json::json!({ "plan": 7 }),
                answers: true,
            }],
        );
        let (shown, _) = toasts.say(answer, false);
        let note = Words::as_written("Hidden files are shown, “.l'été.txt” among them");
        let joined = toasts.joined(Some(shown), &note).expect("still shown");
        assert_eq!(
            joined.said().english(),
            "Renamed “l'été.txt” to “.l'été.txt”. Hidden files are shown, “.l'été.txt” among them"
        );
        assert_eq!(joined.actions.len(), 1, "its Undo stays");
        // What it is made of is data: its server stopping its plan is said
        // after what joined it, in the order said.
        let mut waits = joined.clone();
        waits.after.push(After::GoesOn);
        assert_eq!(
            waits.said().english(),
            "Renamed “l'été.txt” to “.l'été.txt”. Hidden files are shown, “.l'été.txt” among \
             them. It goes on by itself once the server answers again"
        );
        let (again, timed) = toasts.say(joined.clone(), false);
        assert_ne!(again, shown, "said again, as a toast of its own");
        assert_eq!(timed, Some(shown_for(&joined)));
        assert!(
            toasts.joined(Some(shown), &note).is_none(),
            "replaced since"
        );
    }

    /// The one thing a plan made new is shown with Show: the folder it is
    /// in, it selected there; a plan of several steps, or of a copy, is
    /// not.
    #[test]
    fn what_a_plan_made_alone_is_shown() {
        let made = PathBuf::from("/example/l'été/ma liste.pdf");
        let create = Change::Create {
            path: made.clone(),
            directory: false,
            words: None,
        };
        let progress = |change: Change, total: usize| skwir_core::op::Progress {
            plan: PlanId(7),
            step: 0,
            total,
            change,
            named: None,
            status: skwir_core::op::StepStatus::Pending { reversible: true },
            error: None,
            reason: None,
        };
        let mut running = Running::for_test(PlanId(7), "save as PDF", RunKind::Apply, 1);
        running.stepped(&progress(create.clone(), 1));
        assert_eq!(made_alone(&running, None), Some(made.clone()));
        let action = show_action(&made);
        assert_eq!(
            (action.label.english().as_str(), action.command.as_str()),
            ("Show", "navigate")
        );
        assert_eq!(action.args["location"], "/example/l'été");
        assert_eq!(action.args["select"], "ma liste.pdf");
        let mut several = Running::for_test(PlanId(8), "save as PDFs", RunKind::Apply, 2);
        several.stepped(&progress(create, 2));
        assert_eq!(made_alone(&several, None), None);
        let mut copied = Running::for_test(PlanId(9), "copy", RunKind::Apply, 1);
        copied.stepped(&progress(
            Change::Copy {
                from: PathBuf::from("/example/a.txt"),
                to: PathBuf::from("/example/b/a.txt"),
            },
            1,
        ));
        assert_eq!(made_alone(&copied, None), None);
    }
}
