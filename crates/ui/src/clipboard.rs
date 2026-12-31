//! Files on the system's clipboard (ADR-062). What a copy or a cut hands the
//! window (`Outcome::Files`) goes there as the system's file manager puts
//! it, with the paths as text; a command that wants the clipboard
//! (`WantsClipboard`: a paste with nothing in Skwir's own) runs again with
//! what another application put there; once Skwir's files are gone from it,
//! Skwir's own clipboard forgets them, and once Skwir's own is empty (a cut
//! pasted, or forgotten), so is the system's of Skwir's files.
//!
//! Where the clipboard names no file, a paste makes a new one of the text
//! it holds, or else of the picture (ADR-062, 10): read off the UI thread
//! too, and handed over beside the command's arguments, which are logged.
//!
//! Each system has its own way, in vendored gpui: Linux file managers'
//! (`x-special/gnome-copied-files`, KDE's cut mark, `text/uri-list`; 0024),
//! Explorer's (`CF_HDROP`, a cut's `Preferred DropEffect`; 0099) and
//! Finder's (a file URL an item; 0100). A Mac's pasteboard says no cut:
//! Finder moves what was copied as it pastes (Option held). So a Mac's
//! files have no Cut, as in Finder: Move Item Here (`clipboard_paste` with
//! `move`) moves what was copied, Skwir's or Finder's, and Paste copies,
//! whichever application pastes (ADR-062, 7). Finder's copy names its
//! files by references, which follow them; Skwir's names paths, so once a
//! plan of the window moved them, applied whole, the pasteboard is written
//! again where they went, while it holds what Skwir wrote (`Written`).
//!
//! A cut is over once pasted, whoever cut it and whoever pasted it
//! (ADR-062, 5). The application that pastes Skwir's says so on Windows
//! (its "Paste Succeeded", heard by gpui as the files gone). Once Skwir's
//! plan pasting another application's cut applied whole, Skwir tells that
//! application where the system has a way (Windows'), and empties the
//! clipboard of that cut while it holds it still (`PastedCuts`,
//! `clipboard_files_moved`). Only where that plan took the files from
//! where they were (a move into a folder, into the trash): a tag given
//! them leaves them there, and their application keeps its cut. A cut is a move wherever it
//! is pasted: where the application that pastes Skwir's copies it and asks
//! for the originals to go (Windows' delete-on-paste), Skwir removes them,
//! but for what the cut did not hold as it was made: the move's end
//! (`files_to_remove`, ADR-062, 8). What the clipboard says of Skwir's files the program hears,
//! with a window up or none (`follow`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{Context, Window};
use skwir_core::command::{ClipboardArg, ClipboardContent, Invocation, Outcome};
use skwir_core::op::{Change, Followed, Plan, PlanId};
use skwir_core::words;
use skwir_core::words::Words;
use skwir_core::{CancelToken, Location};

use crate::shell::Shell;
use crate::work::Work;

/// What of Skwir's the system's clipboard may hold: the program's, as the
/// clipboard and what waits for a paste (`App::pending`) are, never a
/// window's. The program hears it gone (`follow`); whichever window finds
/// Skwir's own clipboard empty acts on it: the one that copied or cut may
/// be closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Held {
    /// Nothing Skwir put there, or not any more.
    #[default]
    Nothing,
    /// Files a copy or a cut put there, until anything else is copied.
    Files,
}

impl gpui::Global for Held {}

impl Held {
    /// What the system's clipboard holds of Skwir's now.
    fn now(cx: &gpui::App) -> Held {
        cx.try_global::<Held>().copied().unwrap_or_default()
    }

    /// The files Skwir put there are gone from it: whether they were
    /// still held, told once.
    fn gone(&mut self) -> bool {
        std::mem::take(self) == Held::Files
    }
}

/// Another application's cut a window pastes: its files as the clipboard
/// named them, from the read until the run that pastes them answers, then,
/// where that run made a plan taking them from where they were, with that
/// plan until it is applied (`PastedCuts` then). The window's own: what no
/// plan came of goes as the run answers, and a plan never applied (a
/// question dismissed) with the next paste's answer, whatever it is, or
/// with the window; never kept by the program.
#[derive(Debug, Default)]
pub(crate) struct Pasting {
    asked: Option<Vec<PathBuf>>,
    made: Option<(PlanId, Vec<PathBuf>)>,
    /// A Mac's: the plan of the window that moves or renames files, and
    /// what it changes, until it ends: the pasteboard is written again
    /// where Skwir's files went (`Written`).
    moving: Option<(PlanId, Vec<Change>)>,
}

/// Whether the system's clipboard is written again where Skwir's files
/// went once a plan moved them: a Mac's, whose Finder copies files by
/// references that follow them (ADR-062, 7). Linux's file managers and
/// Explorer copy paths, which stay where they were, as theirs.
const FOLLOWS_MOVES: bool = cfg!(target_os = "macos");

impl Pasting {
    /// The run with `args` answered, with `plan` where it made one: where
    /// it pasted the clipboard, what was asked is let go, kept with the plan
    /// where that takes the files from where they were (`takes_away`), and
    /// what an earlier paste made goes, its plan never applied. On a Mac,
    /// a plan that moves files is kept, with what it changes, until it ends
    /// (`moving`).
    fn ran(&mut self, args: &serde_json::Value, plan: Option<&Plan>) {
        if FOLLOWS_MOVES && let Some(plan) = plan {
            let changes: Vec<Change> = plan
                .steps
                .iter()
                .map(|step| step.describe())
                .filter(|change| {
                    change
                        .subject()
                        .is_some_and(|subject| change.follow(subject) != Followed::Same)
                })
                .collect();
            if !changes.is_empty() {
                self.moving = Some((plan.id, changes));
            }
        }
        if args.get(ClipboardArg::FIELD).is_none() {
            return;
        }
        self.made = (self.asked.take())
            .zip(plan)
            .filter(|(paths, plan)| takes_away(plan, paths))
            .map(|(paths, plan)| (plan.id, paths));
    }

    /// `plan` is applied: the cut it pastes, where it is the one made here.
    fn applied(&mut self, plan: PlanId) -> Option<Vec<PathBuf>> {
        self.made
            .take_if(|(made, _)| *made == plan)
            .map(|(_, paths)| paths)
    }

    /// `plan` ended (`done`: applied whole): where it is the one moving
    /// files kept, where `written` went through it, if anywhere else.
    fn moved(&mut self, plan: PlanId, done: bool, written: &[PathBuf]) -> Option<Vec<PathBuf>> {
        let (_, changes) = self.moving.take_if(|(moving, _)| *moving == plan)?;
        if !done {
            return None;
        }
        written_where_moved(written, &changes)
    }
}

/// What Skwir wrote on a Mac's pasteboard, as it named the files, while
/// it holds them (`Held::Files`): written again where they went once a
/// plan of a window moved them (`FOLLOWS_MOVES`).
#[derive(Debug, Default)]
pub(crate) struct Written {
    paths: Vec<PathBuf>,
    cut: bool,
}

impl gpui::Global for Written {}

impl Written {
    /// The pasteboard holds Skwir's files no more: let go of what it was
    /// written.
    fn forget(cx: &mut gpui::App) {
        if cx.has_global::<Written>() {
            cx.set_global(Written::default());
        }
    }
}

/// Where `written` went through `changes`, applied whole: `None` where
/// none of them moved. One deleted or trashed is left out; where none is
/// left, nothing is written.
fn written_where_moved(written: &[PathBuf], changes: &[Change]) -> Option<Vec<PathBuf>> {
    let follow = skwir_core::op::Follow::new(changes);
    let mut moved = false;
    let now: Vec<PathBuf> = written
        .iter()
        .filter_map(|path| {
            let through = follow.through(path);
            moved |= through.moved;
            through.at
        })
        .collect();
    (moved && !now.is_empty()).then_some(now)
}

/// Whether `plan` takes any of `paths` from where it is, as its steps say
/// they change it: moved (into a folder, out of the trash) or trashed. A
/// tag given, a place on the shelf or a link made leaves it there. Read
/// until the first step that does: a paste's first.
fn takes_away(plan: &Plan, paths: &[PathBuf]) -> bool {
    let named: HashSet<&Path> = paths.iter().map(PathBuf::as_path).collect();
    plan.steps.iter().any(|step| {
        let change = step.describe();
        change.subject().is_some_and(|subject| {
            named.contains(subject) && change.follow(subject) != Followed::Same
        })
    })
}

/// Another application's cuts pasted, by the plans that move them, applied
/// and not ended yet: once one applied whole, the cut is over
/// (`clipboard_files_moved`: the application that cut them told, the
/// clipboard emptied of them). Every plan applied ends, its window there
/// or not.
#[derive(Debug, Default)]
pub(crate) struct PastedCuts {
    planned: HashMap<PlanId, Vec<PathBuf>>,
}

impl gpui::Global for PastedCuts {}

impl PastedCuts {
    /// `plan` ended: the files of the cut it pasted, where it applied whole.
    fn ended(&mut self, plan: PlanId, done: bool) -> Option<Vec<PathBuf>> {
        self.planned.remove(&plan).filter(|_| done)
    }
}

/// The paths as text, one a line, as Copy Path writes them; a path that is
/// no text as its URI, which names it byte for byte (Thunar's choice).
fn text_of(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| match path.to_str() {
            Some(text) => text.to_owned(),
            None => skwir_platform::uri::file_uri(path),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl Shell {
    /// Put the files a copy or a cut handed over on the system's clipboard.
    pub(crate) fn put_files_on_clipboard(
        &mut self,
        paths: Vec<PathBuf>,
        cut: bool,
        cx: &mut Context<Self>,
    ) {
        let text = text_of(&paths);
        if FOLLOWS_MOVES {
            cx.set_global(Written {
                paths: paths.clone(),
                cut,
            });
        }
        cx.write_files_to_clipboard(
            gpui::ClipboardFiles {
                paths,
                cut,
                ..gpui::ClipboardFiles::default()
            },
            text,
        );
        cx.set_global(Held::Files);
    }

    /// Run `invocation` again with the files another application put on the
    /// system's clipboard as its `clipboard`: read off the UI thread, then
    /// each read from the disk on a worker, in their lane, as a drop from
    /// another application is. The pane it was asked in is the one it
    /// pastes into, whichever is active once that is done, and only while
    /// it shows what it showed: gone elsewhere meanwhile, nothing is
    /// pasted. What it acts on is what its key found (`asked`, taken now
    /// where none is given): the folder under the cursor in the Folders
    /// pane, whatever the cursor did while the clipboard was read. Where
    /// the clipboard names no file, a new one is made of what it holds
    /// (`content_of`), but by a move (a Mac's Move Item Here), which has
    /// nothing to move; where its files could not be read, nothing is.
    pub(crate) fn run_with_clipboard(
        &mut self,
        invocation: Invocation,
        asked: Option<skwir_core::app::Asked>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut invocation = invocation;
        if !invocation.args.is_object() {
            invocation.args = serde_json::json!({});
        }
        let pane = invocation
            .args
            .get("pane")
            .and_then(|pane| serde_json::from_value(pane.clone()).ok())
            .unwrap_or(self.pane);
        invocation.args["pane"] = serde_json::json!(pane);
        let at_key = asked.unwrap_or_else(|| self.app.asked(Some(pane)));
        let asked = self.pane_lifetime(pane);
        let moves = invocation.args.get("move") == Some(&serde_json::Value::Bool(true));
        let read = cx.read_files_from_clipboard();
        cx.spawn_in(window, async move |this, cx| {
            let files = read.await;
            if files.is_none() && !moves {
                let Ok(read) = this.update(cx, |_, cx| cx.read_from_clipboard_async()) else {
                    return;
                };
                // Not given in time, or held by another program: said so,
                // not taken for an empty clipboard.
                let content = read.await.map(|item| item.and_then(content_of));
                this.update_in(cx, |shell, window, cx| {
                    if shell.app.pane_location(pane) != asked.1 {
                        return;
                    }
                    match content {
                        Ok(Some(content)) => shell.paste_content(content, at_key, window, cx),
                        Ok(None) => shell.set_status(nothing_to_paste(), false, cx),
                        Err(_) => shell.set_status(unread(), true, cx),
                    }
                })
                .ok();
                return;
            }
            this.update_in(cx, |shell, window, cx| {
                shell.paste_files(invocation, (asked, at_key), files, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// What was read of the system's clipboard, for `invocation`, asked
    /// while its pane showed what `asked` says, as `at_key` found it.
    fn paste_files(
        &mut self,
        invocation: Invocation,
        (asked, at_key): ((CancelToken, Option<Location>), skwir_core::app::Asked),
        files: Option<gpui::ClipboardFiles>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pane = at_key.pane;
        let (cancel, shown) = asked;
        if self.app.pane_location(pane) != shown {
            return;
        }
        let Some(files) = files else {
            self.set_status(nothing_to_paste(), false, cx);
            return;
        };
        if let Some(said) = nothing_pasted(&files) {
            self.set_status(said, true, cx);
            return;
        }
        let reads = reads_of(&files);
        let others = files.others;
        let cut = files.cut;
        let stop = cancel.clone();
        self.off_thread_until(
            reads,
            "clipboard-entries",
            cancel,
            // Another application may name a file that is not there (Dolphin
            // writes a name that is no UTF-8 as another; a reference to a
            // file since deleted leads nowhere): said, not pasted. The paths
            // come back as the clipboard named them, for a cut's
            // application to be told of its files.
            move || {
                let (paths, gone) = followed(files.paths, &files.references, &stop);
                let entries: Vec<_> = paths
                    .iter()
                    .filter_map(skwir_core::op::EntryRef::from_path)
                    .collect();
                let gone = paths.len() - entries.len() + gone;
                (entries, gone, paths)
            },
            move |shell, (entries, gone, paths): Read, window, cx| {
                if shell.app.pane_location(pane) != shown {
                    return;
                }
                if entries.is_empty() {
                    shell.set_status(all_gone(), true, cx);
                    return;
                }
                if gone > 0 {
                    shell.set_status(
                        words!(
                            clipboard_some_gone = "{ $count ->
                                [one] { $count } copied item no longer exists
                               *[other] { $count } copied items no longer exist
                            }",
                            count = gone,
                            note = "What another application put on the clipboard names \
                                    files that are not there; count: how many."
                        ),
                        true,
                        cx,
                    );
                }
                if !others.is_empty() {
                    shell.set_status(unreachable(&others), true, cx);
                }
                shell.pasting.asked = cut.then_some(paths);
                let mut invocation = invocation;
                invocation.args[ClipboardArg::FIELD] = serde_json::json!(ClipboardArg {
                    entries: entries.into_iter().map(Into::into).collect(),
                    cut,
                });
                // Admitted and given its pane at its key: as that key found
                // the window.
                shell.carry_out_asked(&invocation.name, invocation.args, Some(at_key), window, cx);
            },
            window,
            cx,
        );
    }

    /// A command run in this window with `args` answered `outcome`: where
    /// it pasted another application's cut, its plan is the one that moves
    /// it, if it takes the files from where they were; what was read of
    /// the clipboard is let go however it answered.
    pub(crate) fn paste_ran(
        &mut self,
        args: &serde_json::Value,
        outcome: &anyhow::Result<Outcome>,
    ) {
        let plan = match outcome {
            Ok(Outcome::Plan(plan)) => Some(plan),
            _ => None,
        };
        self.pasting.ran(args, plan);
    }

    /// `plan` is applied as the user's: where it moves another
    /// application's cut, pasted here, that application is told once it
    /// applied whole (`cut_paste_ended`).
    pub(crate) fn cut_applies(&mut self, plan: PlanId, cx: &mut Context<Self>) {
        if let Some(paths) = self.pasting.applied(plan) {
            cx.default_global::<PastedCuts>()
                .planned
                .insert(plan, paths);
        }
    }

    /// `plan` ended (`done`: applied whole): where it moved another
    /// application's cut, the cut is over. That application is told, as
    /// Explorer tells it (Windows' "Paste Succeeded"), so it forgets its
    /// cut, and the clipboard is emptied of it while it holds those files
    /// still, cut (gpui 0107, ADR-062, 5).
    pub(crate) fn cut_paste_ended(&mut self, plan: PlanId, done: bool, cx: &mut Context<Self>) {
        self.files_moved(plan, done, cx);
        if !cx.has_global::<PastedCuts>() {
            return;
        }
        if let Some(paths) = cx.global_mut::<PastedCuts>().ended(plan, done) {
            cx.clipboard_files_moved(gpui::ClipboardFiles {
                paths,
                cut: true,
                ..gpui::ClipboardFiles::default()
            });
        }
    }

    /// `plan` ended (`done`: applied whole): on a Mac, where it moved the
    /// files Skwir put on the pasteboard (Move Item Here, a rename), they
    /// are written there again where they went, while it holds what Skwir
    /// wrote (`Held::Files`): Finder's copies are references that follow
    /// their files, and Skwir's copy would name where they were no more
    /// (ADR-062, 7). A plan stopped part way leaves the pasteboard as it
    /// is.
    fn files_moved(&mut self, plan: PlanId, done: bool, cx: &mut Context<Self>) {
        if !FOLLOWS_MOVES || Held::now(cx) != Held::Files {
            self.pasting.moving = None;
            return;
        }
        let Some(written) = cx.try_global::<Written>() else {
            return;
        };
        let cut = written.cut;
        if let Some(paths) = self.pasting.moved(plan, done, &written.paths) {
            self.put_files_on_clipboard(paths, cut, cx);
        }
    }

    /// Once Skwir's own clipboard is empty (a cut all pasted, or forgotten),
    /// the system's holds none of its files any more. Asked at each sync of
    /// every window: the one that copied or cut may be closed.
    pub(crate) fn sync_clipboard_files(&mut self, cx: &mut Context<Self>) {
        if Held::now(cx) == Held::Files && self.pending.is_empty() {
            cx.set_global(Held::Nothing);
            Written::forget(cx);
            cx.clear_clipboard_files();
        }
    }
}

/// What the system's clipboard says of Skwir's files is the program's to
/// hear, once, whether a window is up or not (ADR-115): Skwir's own
/// clipboard, what waits for a paste and what runs are the program's, never
/// a window's. Heard for the program's life.
pub(crate) fn follow(cx: &mut gpui::App, app: &Arc<skwir_core::App>, work: &Rc<RefCell<Work>>) {
    let forgets = Arc::clone(app);
    cx.on_clipboard_files_gone(move |cx| files_gone(&forgets, cx))
        .detach();
    let (app, work) = (Arc::clone(app), Rc::clone(work));
    cx.on_clipboard_files_to_remove(move |files, cx| files_to_remove(&app, &work, files, cx))
        .detach();
}

/// The files Skwir put on the system's clipboard are gone from it: Skwir's
/// own forgets them, and every window draws again what it dimmed
/// (`clipboard_clear` wakes them).
fn files_gone(app: &skwir_core::App, cx: &mut gpui::App) {
    Written::forget(cx);
    if cx.default_global::<Held>().gone()
        && !app.pending.get().is_empty()
        && let Err(error) = app.dispatch(&Invocation::new("clipboard_clear"))
    {
        tracing::debug!(%error, "forgetting the clipboard");
    }
}

/// The application that pasted the files Skwir cut copied them and asks
/// for the originals to go (Windows' delete-on-paste): the move's end is
/// Skwir's to make (ADR-062, 8). While the system's clipboard holds Skwir's
/// files, Skwir asks the clipboard's owner for the plan that removes those
/// still the files cut, only what the cut held as it was made
/// (`clipboard_cut_pasted`, which only the system asks: no agent or script
/// runs it), and applies it at once: the user's paste going on (ADR-080,
/// 9), never reviewed, said as their move (`Work::ends_move`) in Activity,
/// or with no window up as the desktop's notice. The cut is over: Skwir's
/// own clipboard forgets it, as `files_gone` would, which comes after and
/// finds it gone already.
fn files_to_remove(
    app: &skwir_core::App,
    work: &RefCell<Work>,
    files: &gpui::ClipboardFiles,
    cx: &mut gpui::App,
) {
    if !files.cut || !cx.default_global::<Held>().gone() {
        return;
    }
    let pasted = skwir_core::command::CutPastedArg {
        paths: files
            .paths
            .iter()
            .map(|path| path.as_path().into())
            .collect(),
    };
    match app.dispatch_args("clipboard_cut_pasted", pasted) {
        Ok(Outcome::Plan(plan)) => {
            work.borrow_mut().ends_move(plan.id);
            app.apply(plan);
        }
        Ok(_) => {}
        Err(error) => tracing::debug!(%error, "ending a move pasted elsewhere"),
    }
    if !app.pending.get().is_empty()
        && let Err(error) = app.dispatch(&Invocation::new("clipboard_clear"))
    {
        tracing::debug!(%error, "forgetting the cut pasted elsewhere");
    }
}

/// What the clipboard's files are read as on a worker: those there, how
/// many are not, and the paths as the clipboard named them.
type Read = (Vec<skwir_core::op::EntryRef>, usize, Vec<PathBuf>);

/// Whose lane reading what the clipboard names is work of: its first
/// path's; where it names a Mac's references alone (Finder's,
/// `file:///.file/id=…`), which following asks the volume, a network
/// one's server, the lane of the volume the first names (a remote's by its
/// device, else the shared one).
pub(crate) fn reads_of(files: &gpui::ClipboardFiles) -> skwir_core::fs::reach::Reads {
    use skwir_core::fs::reach::{self, Reads};
    match files
        .references
        .first()
        .and_then(|url| skwir_platform::file_reference::volume(url))
    {
        Some(volume) if files.paths.is_empty() => Reads::Lane(
            reach::of_device(volume)
                .map_or(skwir_core::scheduler::Lane::SHARED, |remote| remote.lane()),
        ),
        _ => Reads::first(&files.paths),
    }
}

/// The clipboard's paths, then where its references lead (on a worker, in
/// the lane `reads_of` says), and how many references lead nowhere (a
/// file since deleted, a volume gone); none followed once `stop` is
/// cancelled.
pub(crate) fn followed(
    paths: Vec<PathBuf>,
    references: &[String],
    stop: &CancelToken,
) -> (Vec<PathBuf>, usize) {
    let mut paths = paths;
    let mut gone = 0;
    for url in references {
        if stop.is_cancelled() {
            break;
        }
        match skwir_platform::file_reference::follow(url) {
            Some(path) => paths.push(path),
            None => gone += 1,
        }
    }
    (paths, gone)
}

/// What a paste says where the files the clipboard names give it nothing to
/// paste: their list could not be read, none of them is there any more, or
/// what it names is on another protocol, which Skwir does not speak
/// (ADR-021). `None` where it names
/// a path or a reference to a file, read then.
fn nothing_pasted(files: &gpui::ClipboardFiles) -> Option<Words> {
    if files.unread {
        return Some(unread());
    }
    if !files.paths.is_empty() || !files.references.is_empty() {
        return None;
    }
    Some(if files.others.is_empty() {
        all_gone()
    } else {
        unreachable(&files.others)
    })
}

/// What a paste makes a file of, of what the clipboard holds where it names
/// no file: its text, or else its picture. A spreadsheet's cells come as
/// both, and are a text; a picture copied in a browser, beside its HTML
/// alone.
fn content_of(item: gpui::ClipboardItem) -> Option<ClipboardContent> {
    let mut picture = None;
    let mut text = String::new();
    for entry in item.into_entries() {
        match entry {
            gpui::ClipboardEntry::String(said) if text.is_empty() => text = said.into_text(),
            gpui::ClipboardEntry::String(said) => text.push_str(said.text()),
            gpui::ClipboardEntry::Image(image) if picture.is_none() && !image.bytes.is_empty() => {
                picture = Some(ClipboardContent::Picture {
                    extension: image.format.extension(),
                    bytes: image.bytes,
                });
            }
            gpui::ClipboardEntry::Image(_) | gpui::ClipboardEntry::ExternalPaths(_) => {}
        }
    }
    if text.is_empty() {
        picture
    } else {
        Some(ClipboardContent::Text(text))
    }
}

/// What a paste says where what the clipboard holds could not be read: its
/// owner gave nothing in time, or another program held it. Whether it
/// held files or not is not known then, nor said.
fn unread() -> Words {
    words!(
        clipboard_unread = "The clipboard could not be read: try again",
        note = "Said after a paste: the application that put files, a picture or a text on the clipboard did not give them in time (it may be busy), or another program held the clipboard."
    )
}

/// What a paste says where none of the files the clipboard names is there.
fn all_gone() -> Words {
    words!(clipboard_all_gone = "The copied items no longer exist")
}

/// What a paste says where the clipboard holds nothing to make a file of.
fn nothing_to_paste() -> Words {
    words!(
        clipboard_nothing_to_paste = "Nothing to paste",
        note = "Said after a paste where the clipboard holds no files, no picture and no text."
    )
}

/// What the clipboard named that Skwir cannot reach: another protocol's
/// locations (ADR-021), by the first one's scheme.
fn unreachable(others: &[String]) -> Words {
    let scheme = others
        .first()
        .and_then(|uri| uri.split_once(':'))
        .map(|(scheme, _)| scheme.to_owned());
    let count = others.len();
    match scheme {
        Some(scheme) => words!(
            clipboard_unreachable = "{ $count ->
                [one] The clipboard holds { $count } { $scheme }: item Skwir cannot reach
               *[other] The clipboard holds { $count } { $scheme }: items Skwir cannot reach
            }",
            count = count,
            scheme = scheme,
            note = "What another application copied is on another protocol, which Skwir does \
                    not speak; scheme: the protocol, as its address writes it (sftp, smb)."
        ),
        None => words!(
            clipboard_unreachable_remote = "{ $count ->
                [one] The clipboard holds { $count } remote item Skwir cannot reach
               *[other] The clipboard holds { $count } remote items Skwir cannot reach
            }",
            count = count,
            note = "What another application copied is on another protocol, which Skwir does \
                    not speak, one whose address names none."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A paste makes a file of the clipboard's text, or else of its
    /// picture, with its type's extension; a spreadsheet's cells, which
    /// come as both, are a text; nothing, an empty text and paths alone
    /// make none.
    #[test]
    fn a_paste_takes_the_text_or_else_the_picture() {
        use gpui::{ClipboardEntry, ClipboardItem, ClipboardString, Image, ImageFormat};
        use skwir_core::command::ClipboardContent;

        let picture = |format| {
            ClipboardEntry::Image(Image {
                format,
                bytes: b"pixels".to_vec(),
                id: 1,
            })
        };
        let text = |text: &str| ClipboardEntry::String(ClipboardString::new(text.to_owned()));
        let of = |entries| super::content_of(ClipboardItem { entries });
        let Some(ClipboardContent::Picture { bytes, extension }) =
            of(vec![picture(ImageFormat::Jpeg)])
        else {
            panic!("a picture");
        };
        assert_eq!((&bytes[..], extension), (&b"pixels"[..], "jpg"));
        let Some(ClipboardContent::Text(cells)) = of(vec![picture(ImageFormat::Png), text("a\tb")])
        else {
            panic!("the cells' text");
        };
        assert_eq!(cells, "a\tb");
        let Some(ClipboardContent::Picture { .. }) = of(vec![text(""), picture(ImageFormat::Png)])
        else {
            panic!("a picture beside no text");
        };
        let paths = gpui::ExternalPaths(["/a".into()].into_iter().collect());
        for nothing in [
            vec![],
            vec![text("")],
            vec![ClipboardEntry::ExternalPaths(paths)],
        ] {
            assert!(of(nothing).is_none());
        }
    }

    #[test]
    fn the_text_is_the_paths_one_a_line() {
        let paths = vec![PathBuf::from("/data/a b.txt"), PathBuf::from("/data/it's")];
        assert_eq!(text_of(&paths), "/data/a b.txt\n/data/it's");
    }

    /// A name that is no UTF-8, which a Unix file system keeps.
    #[cfg(unix)]
    #[test]
    fn a_name_that_is_no_text_is_said_by_its_uri() {
        let paths = vec![
            PathBuf::from("/data/a b.txt"),
            PathBuf::from(skwir_core::os_path::from_bytes(
                b"/data/lat\xe9.txt".to_vec(),
            )),
        ];
        assert_eq!(text_of(&paths), "/data/a b.txt\nfile:///data/lat%E9.txt");
    }

    /// What names no path is said: no files, another protocol's items; one
    /// that names a path, or a Mac's reference to a file (followed then), is
    /// pasted.
    #[test]
    fn a_clipboard_naming_no_path_says_why_nothing_is_pasted() {
        assert_eq!(
            nothing_pasted(&gpui::ClipboardFiles::default()).map(|said| said.english()),
            Some("The copied items no longer exist".into())
        );
        let elsewhere = gpui::ClipboardFiles {
            others: vec!["sftp://host/a".into()],
            ..gpui::ClipboardFiles::default()
        };
        assert_eq!(
            nothing_pasted(&elsewhere).map(|said| said.english()),
            Some("The clipboard holds 1 sftp: item Skwir cannot reach".into())
        );
        let named = gpui::ClipboardFiles {
            paths: vec![PathBuf::from("/data/a")],
            others: vec!["sftp://host/a".into()],
            ..gpui::ClipboardFiles::default()
        };
        assert!(nothing_pasted(&named).is_none());
        let referenced = gpui::ClipboardFiles {
            references: vec!["file:///.file/id=6571367.2773272".into()],
            ..gpui::ClipboardFiles::default()
        };
        assert!(nothing_pasted(&referenced).is_none());
        // Offered and not read in time: said so, not "no files", and never
        // a text of their paths made a file (ADR-062, 10).
        let unread = gpui::ClipboardFiles {
            unread: true,
            ..gpui::ClipboardFiles::default()
        };
        assert_eq!(
            nothing_pasted(&unread).map(|said| said.english()),
            Some("The clipboard could not be read: try again".into())
        );
    }

    /// A plan of `steps`, by its id.
    fn plan(id: u64, steps: Vec<Box<dyn skwir_core::op::Operation>>) -> Plan {
        let mut plan = Plan::with_steps(Words::as_written("paste".to_owned()), steps);
        plan.id = PlanId(id);
        plan
    }

    /// What a cut a paste took names: the files as the clipboard named
    /// them, one gone since among them.
    fn named() -> (Vec<PathBuf>, skwir_core::op::EntryRef) {
        let there = skwir_core::op::EntryRef::new(skwir_core::FileId::new(1, 2), "/data/a b.txt");
        (vec![there.path.clone(), PathBuf::from("/data/gone")], there)
    }

    /// A cut pasted is kept with the plan that moves it, until that plan
    /// is applied; told once that plan applied whole, with the files as
    /// the clipboard named them. A run with no clipboard leaves what was
    /// read; one that made no plan, or one of another, lets it go.
    #[test]
    fn a_cut_pasted_is_told_once_its_plan_applied_whole() {
        let (named, there) = named();
        let cut = serde_json::json!({ "clipboard": { "entries": [], "cut": true } });
        let moves = || {
            plan(
                4,
                vec![Box::new(skwir_core::op::Move::new(
                    there.clone(),
                    PathBuf::from("/dest"),
                ))],
            )
        };
        let mut pasting = Pasting {
            asked: Some(named.clone()),
            ..Pasting::default()
        };
        pasting.ran(&serde_json::json!({ "pane": 1 }), Some(&moves()));
        assert!(pasting.made.is_none(), "another command's plan");
        pasting.ran(&cut, Some(&moves()));
        assert_eq!(pasting.applied(PlanId(3)), None, "another plan applied");
        let mut cuts = PastedCuts::default();
        let paths = pasting.applied(PlanId(4)).expect("its plan applied");
        cuts.planned.insert(PlanId(4), paths);
        assert_eq!(cuts.ended(PlanId(3), true), None);
        assert_eq!(cuts.ended(PlanId(4), true), Some(named.clone()));
        assert_eq!(cuts.ended(PlanId(4), true), None, "told once");

        cuts.planned.insert(PlanId(5), named.clone());
        assert_eq!(cuts.ended(PlanId(5), false), None, "stopped short");
        assert!(cuts.planned.is_empty());

        // What a paste read is let go whatever it answers: no plan (an
        // error, nothing to do), a plan never applied (a question
        // dismissed: the next paste's answer, whatever it is, or the
        // window's going, takes it).
        pasting.asked = Some(named.clone());
        pasting.ran(&cut, None);
        assert!(pasting.asked.is_none() && pasting.made.is_none());
        for next in [None, Some(PathBuf::from("/data/other"))] {
            pasting.asked = Some(named.clone());
            pasting.ran(&cut, Some(&moves()));
            assert!(pasting.made.is_some(), "kept for its question");
            pasting.asked = next.map(|path| vec![path]);
            pasting.ran(&cut, None);
            assert!(pasting.asked.is_none());
            assert!(pasting.made.is_none(), "the next paste's answer let it go");
        }
    }

    /// On a Mac, Skwir's copy moved by a plan of the window (Move Item Here,
    /// a rename) is written again where it went once that plan applied
    /// whole, one deleted left out; a plan stopped short, or another plan,
    /// writes nothing (`FOLLOWS_MOVES`).
    #[test]
    fn skwir_s_copy_moved_is_written_where_it_went() {
        let (named, there) = named();
        let moved = plan(
            7,
            vec![Box::new(skwir_core::op::Move::new(
                there.clone(),
                PathBuf::from("/dest"),
            ))],
        );
        let changes: Vec<Change> = moved.steps.iter().map(|step| step.describe()).collect();
        assert_eq!(
            written_where_moved(&named, &changes),
            Some(vec![
                PathBuf::from("/dest/a b.txt"),
                PathBuf::from("/data/gone")
            ])
        );
        assert_eq!(
            written_where_moved(&[PathBuf::from("/data/other")], &changes),
            None,
            "none of them moved"
        );
        let mut pasting = Pasting {
            moving: Some((PlanId(7), changes.clone())),
            ..Pasting::default()
        };
        assert_eq!(pasting.moved(PlanId(6), true, &named), None, "another plan");
        assert_eq!(
            pasting.moved(PlanId(7), false, &named),
            None,
            "stopped short"
        );
        assert!(pasting.moving.is_none(), "let go as it ended");
        pasting.moving = Some((PlanId(7), changes));
        assert_eq!(
            pasting
                .moved(PlanId(7), true, &named)
                .map(|paths| paths.len()),
            Some(2)
        );
    }

    /// A cut pasted where its files stay (a tag given them, a link made)
    /// is no move: its application keeps its cut. Into a folder or the
    /// trash, it is.
    #[test]
    fn a_cut_is_moved_only_where_its_plan_takes_the_files_away() {
        let (named, there) = named();
        let links = plan(
            1,
            vec![Box::new(skwir_core::op::Link::new(
                there.clone(),
                PathBuf::from("/dest"),
            ))],
        );
        assert!(!takes_away(&links, &named));
        let moves = plan(
            2,
            vec![Box::new(skwir_core::op::Move::new(
                there.clone(),
                PathBuf::from("/dest"),
            ))],
        );
        assert!(takes_away(&moves, &named));
        let trashes = plan(3, vec![Box::new(skwir_core::op::Trash { entry: there })]);
        assert!(takes_away(&trashes, &named));
        let elsewhere = plan(
            4,
            vec![Box::new(skwir_core::op::Move::new(
                skwir_core::op::EntryRef::new(skwir_core::FileId::new(1, 3), "/data/other"),
                PathBuf::from("/dest"),
            ))],
        );
        assert!(!takes_away(&elsewhere, &named), "not the clipboard's");

        let cut = serde_json::json!({ "clipboard": { "entries": [], "cut": true } });
        let mut pasting = Pasting {
            asked: Some(named),
            ..Pasting::default()
        };
        pasting.ran(&cut, Some(&links));
        assert_eq!(pasting.applied(PlanId(1)), None);
    }

    /// The files gone from the system's clipboard are forgotten once, by
    /// the first window to hear it, whichever copied or cut them.
    #[test]
    fn files_gone_are_forgotten_once() {
        let mut held = Held::Files;
        assert!(held.gone(), "the first window to hear it forgets");
        assert!(!held.gone(), "the next has nothing to forget");
        assert_eq!(held, Held::Nothing);
    }

    #[test]
    fn what_cannot_be_reached_is_said_by_its_scheme() {
        assert_eq!(
            unreachable(&["sftp://host/a".into()]).english(),
            "The clipboard holds 1 sftp: item Skwir cannot reach"
        );
        assert_eq!(
            unreachable(&["smb://h/a".into(), "smb://h/b".into()]).english(),
            "The clipboard holds 2 smb: items Skwir cannot reach"
        );
    }
}
