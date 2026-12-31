//! skwir plugin: ops-basic. The default keymap and context menu, the
//! clipboard (copy / cut / paste as plans) and Copy Path, the paths as text.
//!
//! The clipboard is the system's (ADR-062): Copy and Cut hand their files to
//! the window (`Outcome::Files`), and remember them here by identity while
//! they are there (the window forgets them with `clipboard_clear` once
//! anything else is copied). Paste with nothing remembered asks the window
//! for what the system's holds (`WantsClipboard`), and takes it as
//! `clipboard`; where that is no file but a text or a picture, the window
//! asks for a new file holding it (`clipboard_paste_content`, ADR-062, 10).
//!
//! # The `when` mini-language
//!
//! Key bindings and menu items carry an optional `when` string of
//! space-separated tokens that must all hold:
//!
//! - `selection`: at least one entry is selected
//! - `single`: exactly one entry is selected
//! - `dir`: every selected entry is a directory
//! - `file`: every selected entry is a regular file
//! - `empty`: nothing is selected; for a menu, the one opened on the
//!   folder's background, about the folder itself
//! - `folder`: the pane shows a folder
//! - `place`: every selected entry is a place, no file (a tag's)
//! - `refs`, `drops`, `creates`: the location shown lists files kept
//!   elsewhere, takes files dropped or pasted, makes new places
//!   (`skwir_core::location::Verbs`)
//! - `!token`: the token does not hold
//!
//! Absent (`None`) means always. For key bindings the UI also filters by
//! focus context: `pane` (the file list), `address`, `palette`, or none
//! for global bindings; that context is carried in the same `when` string
//! as its first token.

use std::sync::Arc;

use parking_lot::Mutex;
use skwir_core::app::{App, PaneArg, TargetsArgs};
use skwir_core::command::{
    ClipboardArg, ClipboardContent, ClipboardContentArg, Form, Invocation, Outcome, Topic,
    WantsClipboard,
};
use skwir_core::op::{
    Change, Content, Copy, CutHeld, EntryRef, Move, Operation, Plan, PlanId, WriteNew,
};
use skwir_core::plugin::Plugin;
use skwir_core::registry::{KeyBinding, MenuItem};
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;

const ID: &str = "ops-basic";

#[derive(Debug, Default)]
struct Clipboard {
    entries: Vec<EntryRef>,
    /// The cut, if they were cut (else copied).
    cut: Option<Cut>,
    /// Where they were cut or copied: a paste into a place that takes
    /// files (a tag's) is told, so a cut from another tag moves them.
    from: Option<skwir_core::Location>,
    /// Places cut or copied (a tag's): pasted in a folder, copied there as
    /// their location says (`Verbs::export`); in a place, given to it.
    places: Vec<skwir_core::Location>,
    /// The cut was pasted on a place (a tag's), as this plan, which gives
    /// the files their notes there. Each file is done once that plan, or
    /// its retry, gave it them (`follow`), kept while the plan is refused,
    /// dismissed, fails or is cancelled; another plan's notes (a rating,
    /// another tag, the same tag given apart, an undo's or a redo's) leave
    /// it there.
    pasted: Option<PlanId>,
}

/// `clipboard_paste`: into a pane, from Skwir's clipboard or, when given,
/// what the system's holds.
#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct PasteArgs {
    /// The pane to paste into; the active pane when omitted.
    #[serde(default)]
    pane: Option<PaneId>,
    /// Files to paste instead of Skwir's clipboard: what another
    /// application copied or cut, as the window read it.
    #[serde(default)]
    clipboard: Option<ClipboardArg>,
    /// Move what was copied, as if it was cut: a Mac's Move Item Here
    /// (Option+Cmd+V), where files have no Cut (ADR-062, 7).
    #[serde(default, rename = "move")]
    moves: bool,
}

/// A cut, and what it held as it was made (`CutHeld`), read on a worker
/// in its lane as it is made where another application may paste it by
/// copying it and ask for the originals to go (Windows: `cut_pasted`,
/// `EndMove`), to remove only that; stopped and let go with the cut.
#[derive(Debug, Default)]
struct Cut {
    /// Filled once read whole. Read where the system asks for the
    /// originals to go (`cut_pasted`, Windows'), and in tests.
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    held: Arc<std::sync::OnceLock<Arc<CutHeld>>>,
    /// Stops the reading, as the cut goes.
    reading: Option<skwir_core::CancelToken>,
}

/// Whether what a cut holds is read as it is made: where the system's
/// clipboard may ask for the originals to go (Windows), and in this
/// crate's tests.
const READS_CUT: bool = cfg!(any(windows, test));

impl Cut {
    /// The cut of `entries`, made now, what they hold read where
    /// [`READS_CUT`] says.
    fn made(app: &App, entries: &[EntryRef]) -> Cut {
        let held = Arc::new(std::sync::OnceLock::new());
        if !READS_CUT || entries.is_empty() {
            return Cut {
                held,
                reading: None,
            };
        }
        let token = app.lifetime().child();
        let paths: Vec<std::path::PathBuf> =
            entries.iter().map(|entry| entry.path.clone()).collect();
        let (slot, stop) = (Arc::clone(&held), token.clone());
        app.scheduler.spawn_reading(
            skwir_core::fs::reach::Reads::first(&paths),
            skwir_core::scheduler::Priority::Normal,
            "cut-held",
            token.clone(),
            move || {
                let read = CutHeld::read(paths.iter().map(std::path::PathBuf::as_path), &|| {
                    stop.is_cancelled()
                });
                if let Some(read) = read {
                    slot.set(Arc::new(read)).ok();
                }
            },
        );
        Cut {
            held,
            reading: Some(token),
        }
    }

    /// What it held as it was made, once read.
    // Asked where the system asks for the originals to go (Windows').
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    fn held(&self) -> Option<Arc<CutHeld>> {
        self.held.get().cloned()
    }
}

impl Drop for Cut {
    fn drop(&mut self) {
        if let Some(reading) = &self.reading {
            reading.cancel();
        }
    }
}

/// What a copy or a cut hands the window for the system's clipboard: the
/// files' paths; nothing for places alone (a tag's), which have none.
fn handed(entries: &[EntryRef], cut: bool) -> Outcome {
    if entries.is_empty() {
        return Outcome::Done;
    }
    Outcome::Files {
        paths: entries.iter().map(|entry| entry.path.clone()).collect(),
        cut,
    }
}

/// What a paste takes: the files, whether they were cut, places, and where
/// they were taken from; from Skwir's clipboard, else what the window read
/// of the system's.
type Taken = (
    Vec<EntryRef>,
    bool,
    Vec<skwir_core::Location>,
    Option<skwir_core::Location>,
);

fn nothing_to_paste() -> Words {
    words!(
        ops_basic_nothing_to_paste = "nothing to paste",
        note = "An error of Paste: the clipboard named no file. In lower case."
    )
}

fn taken(clipboard: &Mutex<Clipboard>, given: Option<ClipboardArg>) -> anyhow::Result<Taken> {
    if let Some(given) = given {
        let entries = skwir_core::op::EntryArg::refs(given.entries)?;
        if entries.is_empty() {
            anyhow::bail!(nothing_to_paste());
        }
        return Ok((entries, given.cut, Vec::new(), None));
    }
    let c = clipboard.lock();
    if c.entries.is_empty() && c.places.is_empty() {
        return Err(WantsClipboard.into());
    }
    Ok((
        c.entries.clone(),
        c.cut.is_some(),
        c.places.clone(),
        c.from.clone(),
    ))
}

/// The ops-basic plugin.
#[derive(Debug)]
pub struct OpsBasicPlugin {
    clipboard: Arc<Mutex<Clipboard>>,
    /// Whether files have a Cut: this system's answer (`HAS_CUT`), the
    /// other's in a test of what it registers there.
    has_cut: bool,
}

impl Default for OpsBasicPlugin {
    fn default() -> Self {
        Self {
            clipboard: Arc::default(),
            has_cut: HAS_CUT,
        }
    }
}

/// The selection's files, and its places (a tag's), what a copy or a cut
/// remembers; or the entries given, from where they are.
fn take_selection(
    app: &App,
    pane: Option<PaneId>,
    entries: Vec<skwir_core::op::EntryArg>,
) -> anyhow::Result<(Vec<EntryRef>, Vec<skwir_core::Location>)> {
    if !entries.is_empty() {
        return Ok((skwir_core::op::EntryArg::refs(entries)?, Vec::new()));
    }
    let pane = app.pane_or_active(pane);
    let refs = app.selected_refs(pane);
    // Where opening an entry runs something of the place's own, one that is
    // no file is no folder either, though it may lead to one: pasted, it
    // would be nothing. What the clipboard holds stays.
    if refs.is_empty() && app.opens_with(pane).is_some() {
        let some = app.workspace.read().pane(pane).map(|p| p.selection.len());
        anyhow::ensure!(
            some.unwrap_or(0) == 0,
            words!(
                ops_basic_no_file = "What is selected is no file: it cannot be copied or moved",
                note = "Why Copy and Cut do nothing on what is listed but is no file or folder (an application)."
            )
        );
    }
    let places: Vec<skwir_core::Location> = {
        let ws = app.workspace.read();
        ws.pane(pane)
            .map(|p| {
                p.selection
                    .iter()
                    .filter_map(|id| p.location_of(id))
                    .collect()
            })
            .unwrap_or_default()
    };
    if refs.is_empty() && places.is_empty() {
        return Err(skwir_core::command::NothingSelected.into());
    }
    Ok((refs, places))
}

/// Where a copy or a cut takes its files from: the pane's location for
/// its selection (a cut from a tag moves the files out of it), nowhere
/// in particular for entries named by path.
fn taken_from(app: &App, a: &TargetsArgs) -> Option<skwir_core::Location> {
    a.entries
        .is_empty()
        .then(|| app.pane_location(app.pane_or_active(a.pane)))
        .flatten()
}

/// The paths of the selection, or of the entries given, as text: one per
/// line, as other applications take them (a file chooser, a chat). With
/// nothing selected, the folder shown. A path that is not text is
/// refused: written lossily, it would name another file.
fn copy_paths(app: &App, a: TargetsArgs) -> anyhow::Result<Outcome> {
    let pane = app.pane_or_active(a.pane);
    let paths = match app.targets(Some(pane), a.entries) {
        Ok(refs) => refs.into_iter().map(|r| r.path).collect(),
        Err(e) if skwir_core::command::is_nothing_selected(&e) => {
            vec![app.pane_dir(pane).map_err(|_| e)?]
        }
        Err(e) => return Err(e),
    };
    let lines = paths
        .iter()
        .map(|path| {
            path.to_str().ok_or_else(|| {
                anyhow::anyhow!(words!(
                    ops_basic_path_not_text =
                        "The path of { $name } is not text the clipboard can hold",
                    name = Name::of(path),
                    note =
                        "An error of Copy Path: a file's name is bytes no text spells (not UTF-8)."
                ))
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    let said = words!(
        ops_basic_copied_paths = "{ $count ->
            [1] Copied the path
           *[other] Copied { $count } paths
        }",
        count = lines.len(),
        note = "What Copy Path says once the paths are on the clipboard, as text."
    );
    Ok(Outcome::Clipboard {
        text: lines.join("\n"),
        said,
    })
}

/// Let every view show what is waiting for a paste.
fn publish(app: &App, entries: &[EntryRef], cut: bool) {
    let named = entries
        .iter()
        .filter_map(|entry| Some((entry.id, entry.path.file_name()?.to_owned())));
    app.pending.set(ID, named, cut);
    app.wake();
}

/// Follow what the clipboard holds through applied changes. A cut entry
/// that was moved (by its paste or otherwise), trashed or deleted leaves
/// it, as does one pasted on a place once given its notes there; once
/// none is left, nothing waits for a paste. So a paste that is refused,
/// fails or is cancelled keeps what was cut.
fn follow(clipboard: &Mutex<Clipboard>, plan: PlanId, changes: &[Change], app: &App) {
    let mut c = clipboard.lock();
    if c.entries.is_empty() {
        return;
    }
    let before = c.entries.len();
    // The plan the cut was pasted as, by its id: kept until the clipboard
    // is, a retry of what it had left continuing it.
    let pasted = c.pasted == Some(plan);
    let cut = c.cut.is_some();
    let follow = skwir_core::op::Follow::new(changes);
    let noted: Vec<&std::path::Path> = changes
        .iter()
        .filter_map(|change| match change {
            Change::Metadata { path, .. } => Some(path.as_path()),
            _ => None,
        })
        .collect();
    c.entries.retain_mut(|entry| {
        let through = follow.through(&entry.path);
        match through.at {
            None => false,
            // A cut entry that moved went where it was going.
            Some(_) if cut && through.moved => false,
            // One pasted on a place is there once given its notes.
            Some(at)
                if cut
                    && pasted
                    && noted
                        .iter()
                        .any(|p| *p == entry.path.as_path() || *p == at.as_path()) =>
            {
                false
            }
            Some(at) => {
                entry.path = at;
                true
            }
        }
    });
    if c.entries.len() != before {
        if c.entries.is_empty() {
            *c = Clipboard::default();
            app.pending.clear();
            app.wake();
        } else {
            publish(app, &c.entries, cut);
        }
    }
}

/// The end of a move another application made by copying what was cut
/// here, asking for the originals to go (Windows' delete-on-paste, ADR-062,
/// 8): each file cut among `paths` removed for good, known by the identity
/// it had when cut, but for what the cut did not hold as it is now, which
/// stays (`EndMove`); nothing where what it held was not read yet.
/// Nothing changes until the plan applies: the cut follows it as it
/// follows any plan (`follow`). Nothing where nothing is cut, or what is
/// held was copied. Only the system's clipboard asks it, on Windows alone.
#[cfg(any(windows, test))]
fn cut_pasted(clipboard: &Mutex<Clipboard>, a: &skwir_core::command::CutPastedArg) -> Outcome {
    let pasted: std::collections::HashSet<&std::path::Path> =
        a.paths.iter().map(|path| path.0.as_path()).collect();
    let (entries, held): (Vec<EntryRef>, _) = {
        let c = clipboard.lock();
        let Some(cut) = &c.cut else {
            return Outcome::Done;
        };
        let entries = c
            .entries
            .iter()
            .filter(|entry| pasted.contains(entry.path.as_path()))
            .cloned()
            .collect();
        (entries, cut.held())
    };
    if entries.is_empty() {
        return Outcome::Done;
    }
    let title = words!(
        ops_basic_end_move_title = "{ $count ->
            [1] finish moving { $name }, pasted in another application
           *[other] finish moving { $count } items, pasted in another application
        }",
        count = entries.len(),
        name = Name::of(&entries[0].path),
        note = "An action's title, in the list of actions and the History: the files cut in \
                Skwir that another application pasted by copying them, removed here to end \
                their move. Begins in lower case: said inside other words too."
    );
    let steps: Vec<Box<dyn Operation>> = entries
        .into_iter()
        .map(|entry| {
            let held = held.clone();
            Box::new(skwir_core::op::EndMove { entry, held }) as Box<dyn Operation>
        })
        .collect();
    Outcome::Plan(Plan::with_steps(title, steps))
}

fn paste(
    clipboard: &Mutex<Clipboard>,
    a: PasteArgs,
    has_cut: bool,
    app: &App,
) -> anyhow::Result<Outcome> {
    let pane = app.pane_or_active(a.pane);
    // The folder shown; the Folders pane's under its cursor (ADR-154, 7).
    let Ok(dest) = app.works_in(pane) else {
        let asked = Asked {
            given: a.clipboard,
            moves: a.moves,
            has_cut,
        };
        return paste_on_place(clipboard, pane, asked, app);
    };
    let (entries, cut, places, _) = taken(clipboard, a.clipboard)?;
    let moves = cut || a.moves;
    // Places (a tag's) are copied in as their location says: a folder of
    // their files.
    for place in places {
        if let Some(mut export) = app.verbs(&place).export {
            if !export.args.is_object() {
                export.args = serde_json::json!({});
            }
            export.args["dest"] =
                serde_json::json!(skwir_core::os_path::PathArg::from(dest.as_path()));
            app.dispatch(&export)?;
        }
    }
    if entries.is_empty() {
        return Ok(Outcome::Done);
    }
    let steps: Vec<Box<dyn Operation>> = entries
        .into_iter()
        .map(|entry| -> Box<dyn Operation> {
            if moves {
                Box::new(Move::new(entry, dest.clone()))
            } else {
                Box::new(Copy::from_settings(entry, dest.clone(), &app.settings))
            }
        })
        .collect();
    let sources: Vec<std::path::PathBuf> = steps
        .iter()
        .filter_map(|step| step.describe().subject().map(std::path::Path::to_path_buf))
        .collect();
    Ok(Outcome::Plan(Plan::with_steps(
        paste_title(moves, &sources, &dest),
        steps,
    )))
}

/// A paste of what is no file, a picture or a text, as a new file in the
/// folder shown (ADR-062, 10), named after what it is and when it was
/// pasted, beside what has that name already.
fn paste_content(a: ClipboardContentArg, app: &App) -> anyhow::Result<Outcome> {
    // Never `WantsClipboard`: the window would read the clipboard and run
    // this again, without end where a key is bound to it and the clipboard
    // holds files.
    let Some(content) = a.content else {
        anyhow::bail!(nothing_to_paste());
    };
    let Ok(dest) = app.works_in(app.pane_or_active(a.pane)) else {
        anyhow::bail!(words!(
            ops_basic_content_needs_folder =
                "a picture or a text is pasted as a file: open a folder first",
            note = "An error of Paste: the clipboard holds a picture or a text, and what the pane shows is no folder (a tag, a search, the trash). In lower case."
        ));
    };
    let name = pasted_name(&content, &skwir_core::locale::now());
    let taken = |name: &std::ffi::OsStr| dest.join(name).symlink_metadata().is_ok();
    let name = if taken(&name) {
        skwir_core::op::clash::kept_name(&name, "", false, taken)
    } else {
        name
    };
    let path = dest.join(name);
    let folder = skwir_core::words::Folder::of(&path);
    let (title, content) = match content {
        ClipboardContent::Picture { bytes, .. } => (
            words!(
                ops_basic_paste_picture = "paste a picture in { $folder }",
                folder = folder,
                note = "An action's title: the picture on the clipboard is made a new file in the folder. Begins in lower case: said inside other words too."
            ),
            Content::new(bytes),
        ),
        ClipboardContent::Text(text) => (
            words!(
                ops_basic_paste_text = "paste a text in { $folder }",
                folder = folder,
                note = "An action's title: the text on the clipboard is made a new file in the folder. Begins in lower case: said inside other words too."
            ),
            Content::new(text.into_bytes()),
        ),
    };
    Ok(Outcome::Plan(Plan::with_steps(
        title,
        vec![Box::new(WriteNew {
            path,
            content: Some(content),
        })],
    )))
}

/// The name of the file a paste makes of `content` at `now`: what it is,
/// the day as ISO 8601 writes it, so that names sort as they were pasted,
/// and the time with dots, which every system takes in a name. In English
/// whatever the window's language, as every name Skwir makes
/// (`op::clash::kept_name`).
fn pasted_name(content: &ClipboardContent, now: &jiff::ZonedDateTime) -> std::ffi::OsString {
    let at = now.strftime("%Y-%m-%d at %H.%M.%S");
    match content {
        ClipboardContent::Picture { extension, .. } => format!("Pasted image {at}.{extension}"),
        ClipboardContent::Text(_) => format!("Pasted text {at}.txt"),
    }
    .into()
}

/// Why what was copied is not pasted in the trash, which keeps files, not
/// copies: how to move them there instead, as files are moved where they
/// have a Cut or none (a Mac's: Move Item Here moves what was copied).
fn copied_into_trash(has_cut: bool) -> Words {
    if has_cut {
        words!(
            ops_basic_copied_into_trash =
                "Copied files cannot be put in the trash: cut them instead",
            note = "An error of Paste in the trash: only files cut (moved) go there, never copies."
        )
    } else {
        words!(
            ops_basic_copied_into_trash_move =
                "Copied files cannot be put in the trash: move them there instead",
            note = "An error of Paste in the trash, on a Mac: only files moved go there, never copies; files are moved with Move Item Here (Option-Command-V)."
        )
    }
}

/// A Mac's Move Item Here, as Finder says it: what was copied, in Skwir or
/// in another application, moved into the folder shown (`clipboard_paste`
/// with `move`, Option+Cmd+V; ADR-062, 7).
fn move_here() -> Words {
    words!(
        ops_basic_move_here = "Move Item Here",
        note = "On a Mac, as Finder says it: a menu item and an action's title (Option-Command-V) that moves what was copied into the folder shown, where Paste would copy it."
    )
}

/// A paste's title: core's transfer's (`op::transfer_words`, ADR-135),
/// what it takes (one by its name, several by their count) and the folder
/// it goes to, by its name.
fn paste_title(cut: bool, sources: &[std::path::PathBuf], dest: &std::path::Path) -> Words {
    let taken: Vec<&std::path::Path> = sources.iter().map(std::path::PathBuf::as_path).collect();
    let carried = if cut {
        skwir_core::op::Carried::Move
    } else {
        skwir_core::op::Carried::Copy
    };
    skwir_core::op::transfer_words(carried, &taken, dest)
}

/// What a paste on a place is asked: the files given (what the window read
/// of the system's clipboard) or none (Skwir's own), whether what was
/// copied is moved, and whether files have a Cut (`HAS_CUT`).
struct Asked {
    given: Option<ClipboardArg>,
    moves: bool,
    has_cut: bool,
}

/// A paste into a location that is no folder but takes files (a tag's):
/// what its provider says a drop means there (`Verbs::drop`), with the
/// clipboard's files, whether they were cut (or are moved: `moves`), and
/// where from. A cut is done once pasted: once the plan it answers
/// applies, when it answers one. The trash keeps files, not copies of them
/// (`Verbs::restore`): what was copied is refused there, and stays copied,
/// unless it is moved.
fn paste_on_place(
    clipboard: &Mutex<Clipboard>,
    pane: PaneId,
    asked: Asked,
    app: &App,
) -> anyhow::Result<Outcome> {
    let Asked {
        given,
        moves,
        has_cut,
    } = asked;
    let shown = app.pane_location(pane).ok_or_else(|| {
        anyhow::anyhow!(words!(
            ops_basic_pane_shows_nothing = "the pane shows nothing",
            note =
                "An error of Paste: the pane pasted into shows no folder or place. In lower case."
        ))
    })?;
    let verbs = app.verbs(&shown);
    let Some(drop) = verbs.drop else {
        anyhow::bail!(words!(
            ops_basic_nothing_pasted_here = "nothing can be pasted here",
            note =
                "An error of Paste: what the pane shows (a search) takes no files. In lower case."
        ));
    };
    let own = given.is_none();
    let (entries, cut, places, from) = taken(clipboard, given)?;
    let moves = cut || moves;
    anyhow::ensure!(moves || verbs.restore.is_none(), copied_into_trash(has_cut));
    let mut invocation = drop;
    if !invocation.args.is_object() {
        invocation.args = serde_json::json!({});
    }
    // The files always; what else a paste says only where the drop's
    // command takes it: a tag's is told whether they move, the places and
    // where from, the trash's and the shelf's take the files alone, and an
    // argument a command does not take is refused (`CommandSpec::accepts`).
    let spec = app.commands.get(&invocation.name);
    let takes = |name: &str| spec.as_ref().is_some_and(|spec| spec.accepts(name));
    invocation.args["entries"] = serde_json::json!(entries);
    if takes("move") {
        invocation.args["move"] = serde_json::json!(moves);
    }
    if takes("places") {
        invocation.args["places"] =
            serde_json::json!(places.iter().map(ToString::to_string).collect::<Vec<_>>());
    }
    if let Some(from) = from
        && takes("from")
    {
        invocation.args["from"] = serde_json::json!(from.to_string());
    }
    let outcome = app.dispatch(&invocation)?;
    if cut && own {
        if let Outcome::Plan(plan) = &outcome {
            // Done once that plan applies (`follow`).
            clipboard.lock().pasted = Some(plan.id);
        } else {
            *clipboard.lock() = Clipboard::default();
            app.pending.clear();
            app.wake();
        }
    }
    Ok(outcome)
}

// Keys for the plugin's own and core commands. Keys for the shell's `ui.*`
// commands live in the shell's builtin table, so they outlive this plugin.
const BINDINGS: &[(&str, &str, Option<&str>)] = &[
    ("enter", "open", Some("pane")),
    ("backspace", "up", Some("pane")),
    ("alt-up", "up", None),
    ("alt-left", "back", None),
    ("alt-right", "forward", None),
    // The keyboard's own Back and Forward keys (XF86Back, XF86Forward). The
    // mouse's side buttons act on the pane under the pointer (`Shell`).
    ("back", "back", None),
    ("forward", "forward", None),
    // Where the location takes files out without deleting them (a tag,
    // the shelf), Delete does that instead (`take_out`, the shell's).
    // Where files from many folders are listed, the folder one is in, as
    // Nautilus's Open Item Location: never the Folders pane's tree, whose
    // folders are each in the one above (ADR-154).
    (
        "secondary-alt-o",
        "show_in_folder",
        Some("pane single !folder !place !restores !folders"),
    ),
    ("delete", "trash", Some("pane selection !refs !restores")),
    ("delete", "take_out", Some("pane selection refs")),
    // In the trash, Delete deletes for good: the shell asks first, as for
    // any plan Undo cannot take back, unless turned off (`core.delete_asks`).
    ("delete", "delete", Some("pane selection restores")),
    // Deleting for good from anywhere: the shell asks first, as for any
    // plan Undo cannot take back, unless turned off (`core.delete_asks`,
    // `Shell::apply_user_plan`).
    ("shift-delete", "delete", Some("pane selection !place")),
    // Not what is no file (an application: `opens`), as the menu.
    (
        "secondary-c",
        "clipboard_copy",
        Some("pane selection !opens"),
    ),
    // Windows' Copy as path and Dolphin's Copy Location; with nothing
    // selected, the folder's.
    ("ctrl-shift-c", "copy_paths", Some("pane selection|folder")),
    ("ctrl-alt-c", "copy_paths", Some("pane selection|folder")),
    // Into the folder shown, or a place that takes files (a tag gives
    // them itself): a search has neither.
    ("secondary-v", "clipboard_paste", Some("pane folder|drops")),
    // In the Folders pane, into the folder under the cursor (ADR-154, 7).
    ("secondary-v", "clipboard_paste", Some("pane folders")),
    ("secondary-z", "undo", None),
    ("secondary-shift-z", "redo", None),
    ("ctrl-y", "redo", None),
    ("secondary-a", "select_all", Some("pane")),
    ("secondary-shift-i", "select_invert", Some("pane")),
    ("escape", "select_none", Some("pane")),
    // With nothing selected, Escape leaves a search for the folder it looks
    // in: its pills hide the trail that would lead back. A tag keeps its
    // trail: Escape never leaves a place, as it never leaves a folder.
    // Later bindings win, and `empty` holds only then. A cut or a copy
    // waits through Escape, to be pasted where it leads (the footer's
    // count, or `clipboard_clear` in the palette, forgets it).
    ("escape", "up", Some("pane empty search")),
    ("f5", "refresh", None),
    ("secondary-r", "refresh", None),
    // The folder or search being looked at, as in Nautilus and browsers.
    ("secondary-d", "keep", None),
    // Dolphin's key for it: Ctrl+T opens a tab, as everywhere.
    ("shift-f4", "open_terminal", None),
    ("secondary-t", "tab.new", None),
    ("secondary-w", "tab.close", None),
    ("secondary-shift-t", "tab.reopen", None),
    // As in browsers and file managers: a window on the folder shown
    // (ADR-122).
    ("secondary-n", "window.new", None),
];

/// Cut, where files have one (`HAS_CUT`): in the trash too, a file of the
/// trash pasted leaves it as a restore does, to where it is pasted
/// (`op::Move`).
const CUT_KEYS: &[(&str, &str, Option<&str>)] = &[(
    "secondary-x",
    "clipboard_cut",
    Some("pane selection !opens"),
)];

/// Whether files have a Cut here. A Mac's have none, as in Finder: what
/// was copied, in Skwir or in Finder, is moved by Move Item Here
/// (`MOVE_KEYS`), and Cmd+V copies whichever application pastes: one
/// meaning on a Mac (ADR-062, 7).
const HAS_CUT: bool = !cfg!(target_os = "macos");

/// A Mac's Move Item Here, as in Finder: Option+Cmd+V moves what was
/// copied where Cmd+V would copy it, wherever it would (paste's `when`).
/// Bound where files have no Cut (`HAS_CUT`).
const MOVE_KEYS: &[(&str, &str, &str, Option<&str>)] = &[
    (
        "alt-cmd-v",
        "clipboard_paste",
        r#"{"move":true}"#,
        Some("pane folder|drops"),
    ),
    (
        "alt-cmd-v",
        "clipboard_paste",
        r#"{"move":true}"#,
        Some("pane folders"),
    ),
];

// Keys for core commands that take arguments: moving between tabs, and
// home.
const BINDINGS_ARGS: &[(&str, &str, &str)] = &[
    ("ctrl-tab", "tab.select", r#"{"delta":1}"#),
    ("ctrl-shift-tab", "tab.select", r#"{"delta":-1}"#),
    ("ctrl-pagedown", "tab.select", r#"{"delta":1}"#),
    ("ctrl-pageup", "tab.select", r#"{"delta":-1}"#),
    ("ctrl-shift-pagedown", "tab.move", r#"{"delta":1}"#),
    ("ctrl-shift-pageup", "tab.move", r#"{"delta":-1}"#),
    ("alt-1", "tab.select", r#"{"index":0}"#),
    ("alt-2", "tab.select", r#"{"index":1}"#),
    ("alt-3", "tab.select", r#"{"index":2}"#),
    ("alt-4", "tab.select", r#"{"index":3}"#),
    ("alt-5", "tab.select", r#"{"index":4}"#),
    ("alt-6", "tab.select", r#"{"index":5}"#),
    ("alt-7", "tab.select", r#"{"index":6}"#),
    ("alt-8", "tab.select", r#"{"index":7}"#),
    // The last tab, however many there are, as in browsers.
    ("alt-9", "tab.select", r#"{"index":-1}"#),
    ("alt-home", "navigate", r#"{"location":"~"}"#),
];

/// Copy Path, in the context menu: one file's, or the folder's on its
/// background.
fn copy_path() -> Words {
    words!(
        ops_basic_menu_copy_path = "Copy Path",
        note = "A context menu's item: copies the file's path (or the folder's) as text."
    )
}

fn paste_item() -> Words {
    words!(
        ops_basic_menu_paste = "Paste",
        note = "A context menu's item, on a folder's background: puts what was cut or copied in the folder."
    )
}

fn new_folder_item() -> Words {
    words!(
        ops_basic_menu_new_folder = "New Folder",
        note = "A context menu's item, on a folder's background: makes a folder in it, asking its name."
    )
}

// Context menu items: (title, command, when, order). Order follows the
// convention documented on `skwir_core::registry::MenuItem`: hundreds are
// groups (0 open it, 100 copy and keep it, 200 change it, 300 make or find
// from it, 400 views and tools, 500 describe it: ADR-099), the UI draws a
// separator between groups. "Open" and "Open
// Terminal Here" are contributed by the open-with plugin, which owns those
// commands.
/// A context menu item: its title, command, `when`, order and icon.
type MenuRow = (Words, &'static str, Option<&'static str>, i32, &'static str);

fn menu(has_cut: bool) -> Vec<MenuRow> {
    let mut rows = vec![
        (
            words!(
                ops_basic_menu_open_tab = "Open in New Tab",
                note = "A context menu's item: opens the folder in a new tab."
            ),
            "tab.open",
            Some("dir"),
            2,
            "tab-new",
        ),
        (
            words!(
                ops_basic_menu_open_window = "Open in New Window",
                note = "A context menu's item: opens the folder in a new window."
            ),
            "window.open",
            Some("dir"),
            2,
            "window-new",
        ),
        (
            words!(
                ops_basic_menu_show_in_folder = "Show in Folder",
                note = "A context menu's item, where files of many folders are listed (a search): shows the file in the folder it is in."
            ),
            "show_in_folder",
            Some("single !folder !place !restores !folders"),
            3,
            "folder",
        ),
        // Not a file of the trash, which goes elsewhere only restored.
        (
            words!(
                ops_basic_menu_rename = "Rename",
                note = "A context menu's item: renames the file."
            ),
            "ui.rename_prompt",
            Some("single !restores !opens"),
            200,
            "rename",
        ),
        (
            words!(
                ops_basic_menu_copy = "Copy",
                note = "A context menu's item: the files are copied where they are pasted."
            ),
            "clipboard_copy",
            Some("selection !opens"),
            120,
            "copy",
        ),
        // Their paths as text; a place (a tag's) has none. On the background,
        // the folder's own.
        (
            copy_path(),
            "copy_paths",
            Some("single !place"),
            125,
            "link",
        ),
        (
            words!(
                ops_basic_menu_copy_paths = "Copy Paths",
                note = "A context menu's item, for several files: copies their paths as text, one a line."
            ),
            "copy_paths",
            Some("selection !single !place"),
            125,
            "link",
        ),
        (copy_path(), "copy_paths", Some("empty folder"), 125, "link"),
        // The folder's own menu, on its background: Paste puts what was cut or
        // copied in the folder shown, never in a file right-clicked.
        (
            paste_item(),
            "clipboard_paste",
            Some("empty folder|drops"),
            130,
            "paste",
        ),
        // In the Folders pane, the folder right-clicked's own: what is pasted
        // or made goes in the folder under the cursor (ADR-154, 7).
        (
            paste_item(),
            "clipboard_paste",
            Some("folders single"),
            130,
            "paste",
        ),
        // The folder's own menu, on its background.
        (
            new_folder_item(),
            "ui.mkdir_prompt",
            Some("empty folder"),
            300,
            "folder-plus",
        ),
        (
            new_folder_item(),
            "ui.mkdir_prompt",
            Some("folders single"),
            300,
            "folder-plus",
        ),
        (
            words!(
                ops_basic_menu_new_file = "New File",
                note = "A context menu's item, on a folder's background: makes an empty file in it, asking its name."
            ),
            "ui.new_file_prompt",
            Some("empty folder"),
            301,
            "file-plus",
        ),
        // Files, never places (a tag's has no file to trash), nor what is in
        // the trash already: the end of what changes them, beside Rename.
        (
            words!(
                ops_basic_menu_trash = "Move to Trash",
                note = "A context menu's item: moves the files to the trash, from where they can be restored."
            ),
            "trash",
            Some("selection !place !restores"),
            290,
            "trash",
        ),
        (
            words!(
                ops_basic_menu_delete = "Delete Permanently",
                note = "A context menu's item: deletes the files for good, after asking."
            ),
            "delete",
            Some("selection !place"),
            295,
            "close",
        ),
        (
            words!(
                ops_basic_menu_refresh = "Refresh",
                note = "A context menu's item, on a folder's background: reads the folder again."
            ),
            "refresh",
            Some("empty"),
            490,
            "refresh",
        ),
    ];
    // A place too: a tag copied into a folder is a folder of its files,
    // cut and pasted in a tag it goes inside. A file of the trash pasted
    // elsewhere leaves the trash. Where files have no Cut (a Mac's), Move
    // Item Here beside Paste moves what was copied.
    if has_cut {
        rows.push((
            words!(
                ops_basic_menu_cut = "Cut",
                note = "A context menu's item: the files are moved where they are pasted."
            ),
            "clipboard_cut",
            Some("selection !opens"),
            110,
            "cut",
        ));
    }
    rows
}

impl Plugin for OpsBasicPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(ops_basic_plugin_title = "Basic operations")
    }

    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            ops_basic_plugin_description = "Default key bindings, context menu, and clipboard"
        )
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Essentials)
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Write, Capability::Programs])
    }
    fn register(&self, app: &App) {
        let cb = Arc::clone(&self.clipboard);
        app.commands.register::<TargetsArgs, _>(
            ID,
            Topic::Files,
            "clipboard_copy",
            words!(
                ops_basic_copy = "Copy",
                note = "A command's title, in the list of actions: the files are copied where they are pasted."
            ),
            words!(
                ops_basic_copy_description = "Remember the selection, or the entries given, for a later paste (copy)",
                note = "Read by agents and in F1's list of actions."
            ),
            move |a, app| {
                let from = taken_from(app, &a);
                let (entries, places) = take_selection(app, a.pane, a.entries)?;
                publish(app, &entries, false);
                let outcome = handed(&entries, false);
                *cb.lock() = Clipboard {
                    entries,
                    cut: None,
                    from,
                    places,
                    pasted: None,
                };
                Ok(outcome)
            },
        )
        .in_dialogs();
        // A Mac's files have none, as in Finder (`HAS_CUT`): agents and
        // scripts there copy, then paste with `move`.
        let has_cut = self.has_cut;
        if has_cut {
            let cb = Arc::clone(&self.clipboard);
            app.commands.register::<TargetsArgs, _>(
                ID,
                Topic::Files,
                "clipboard_cut",
                words!(
                    ops_basic_cut = "Cut",
                    note = "A command's title, in the list of actions: the files are moved where they are pasted."
                ),
                words!(
                    ops_basic_cut_description = "Remember the selection, or the entries given, for a later paste (move)",
                    note = "Read by agents and in F1's list of actions."
                ),
                move |a, app| {
                    let from = taken_from(app, &a);
                    let (entries, places) = take_selection(app, a.pane, a.entries)?;
                    publish(app, &entries, true);
                    let outcome = handed(&entries, true);
                    let cut = Cut::made(app, &entries);
                    *cb.lock() = Clipboard {
                        entries,
                        cut: Some(cut),
                        from,
                        places,
                        pasted: None,
                    };
                    Ok(outcome)
                },
            )
            .in_dialogs();
        }
        app.commands
            .register::<TargetsArgs, _>(
                ID, Topic::Files,
                "copy_paths",
                words!(
                    ops_basic_copy_paths = "Copy paths",
                    note = "A command's title, in the list of actions: the files' paths are copied as text."
                ),
                words!(
                    ops_basic_copy_paths_description = "The selected paths, or the entries', or with nothing selected the folder shown, as text for the clipboard, one per line",
                    note = "Read by agents and in F1's list of actions."
                ),
                |a, app| copy_paths(app, a),
            )
            .in_dialogs()
            .reads();
        let cb = Arc::clone(&self.clipboard);
        app.commands.register::<PaneArg, _>(
            ID,
            Topic::Files,
            "clipboard_clear",
            words!(
                ops_basic_clipboard_clear = "Forget cut or copied files",
                note = "A command's title, in the list of actions: nothing waits to be pasted any more."
            ),
            words!(
                ops_basic_clipboard_clear_description = "Empty the clipboard; files that were cut stay where they are",
                note = "Read by agents and in F1's list of actions."
            ),
            move |_, app| {
                *cb.lock() = Clipboard::default();
                app.pending.clear();
                app.wake();
                Ok(Outcome::Done)
            },
        )
        .in_dialogs();
        // Only Windows' clipboard asks for the originals of a cut pasted
        // elsewhere: no other system has the event, nor this command.
        #[cfg(windows)]
        {
            let cb = Arc::clone(&self.clipboard);
            let declared = app.commands.register::<skwir_core::command::CutPastedArg, _>(
                ID,
                Topic::Files,
                "clipboard_cut_pasted",
                words!(
                    ops_basic_cut_pasted = "Finish moving the files cut",
                    note = "A command's title: another application pasted the files cut in Skwir \
                            by copying them and asks Skwir to remove the originals (Windows), \
                            which ends their move."
                ),
                words!(
                    ops_basic_cut_pasted_description = "End the move of the files cut here that \
                        another application pasted by copying them, asking for the originals to \
                        go (Windows): a plan removing for good those given that are still the \
                        files cut, only what the cut held as it was made, as it was then. Asked \
                        by the system's clipboard alone, never by an agent or a script",
                    note = "A command's description, read where Skwir lists its commands for the \
                            user (no agent or script is offered it)."
                ),
                move |a, _| Ok(cut_pasted(&cb, &a)),
            );
            // The system's clipboard asks it of Skwir, no one else: no
            // list of actions, agent or script runs it.
            declared.never_from_elsewhere();
            declared.plans();
        }
        let cb = Arc::clone(&self.clipboard);
        let declared = app.commands
            .register::<PasteArgs, _>(
                ID, Topic::Files,
                "clipboard_paste",
                words!(
                    ops_basic_paste = "Paste",
                    note = "A command's title, in the list of actions: what was cut or copied is put in the folder shown."
                ),
                words!(
                    ops_basic_paste_description = "Copy or move the clipboard into the current directory (plan): Skwir's, or the files given as `clipboard`; `move` moves what was copied (a Mac's Move Item Here, where files have no Cut)",
                    note = "Read by agents and in F1's list of actions. clipboard and move are arguments' names, as typed."
                ),
                move |a, app| paste(&cb, a, has_cut, app),
            )
            .in_dialogs();
        // Where files have no Cut (a Mac's), Move Item Here is an action of
        // its own, in every list of actions and the menu bar (ADR-062, 7).
        if !has_cut {
            declared.forms([Form::new(serde_json::json!({ "move": true }), move_here())]);
        }
        declared.plans();
        let content = app.commands.register::<ClipboardContentArg, _>(
            ID,
            Topic::Files,
            ClipboardContentArg::COMMAND,
            words!(
                ops_basic_paste_content = "Paste as a file",
                note = "A command's title: the picture or the text on the clipboard is made a new file in the folder shown."
            ),
            words!(
                ops_basic_paste_content_description = "Make a new file, in the folder the pane shows, of the picture or the text on the clipboard (plan). Asked by the window that read it, never by an agent or a script",
                note = "A command's description, read where Skwir lists its commands for the user (no agent or script is offered it)."
            ),
            paste_content,
        );
        // The clipboard is the user's: only the window's own paste hands
        // what it read of it here.
        content.never_from_elsewhere();
        content.plans();
        let cb = Arc::clone(&self.clipboard);
        let weak = app.weak();
        app.executor.observe_plans(
            ID,
            Arc::new(move |plan, changes| {
                if let Some(app) = weak.upgrade() {
                    follow(&cb, plan, changes, &app);
                }
            }),
        );

        let cut_keys: &[(&str, &str, Option<&str>)] = if has_cut { CUT_KEYS } else { &[] };
        for (keys, command, when) in BINDINGS.iter().chain(cut_keys) {
            app.registry.keymap.add(
                ID,
                KeyBinding {
                    keys: (*keys).into(),
                    command: Invocation::new(*command),
                    when: when.map(str::to_owned),
                },
            );
        }
        for (keys, command, args) in BINDINGS_ARGS {
            let args: serde_json::Value = serde_json::from_str(args).expect("valid arguments");
            app.registry.keymap.add(
                ID,
                KeyBinding {
                    keys: (*keys).into(),
                    command: Invocation::with_args(*command, &args),
                    when: None,
                },
            );
        }
        let move_keys: &[(&str, &str, &str, Option<&str>)] = if has_cut { &[] } else { MOVE_KEYS };
        for (keys, command, args, when) in move_keys {
            let args: serde_json::Value = serde_json::from_str(args).expect("valid arguments");
            app.registry.keymap.add(
                ID,
                KeyBinding {
                    keys: (*keys).into(),
                    command: Invocation::with_args(*command, &args),
                    when: when.map(str::to_owned),
                },
            );
        }
        for (title, command, when, order, icon) in menu(self.has_cut) {
            app.registry.menus.add(
                ID,
                MenuItem {
                    menu: "context".into(),
                    title,
                    command: Invocation::new(command),
                    when: when.map(str::to_owned),
                    order,
                    icon: Some(icon.into()),
                    submenu: None,
                    checked: None,
                    choice: None,
                    color: None,
                    same: None,
                },
            );
        }
        // Where files have no Cut (a Mac's), Move Item Here beside Paste,
        // wherever Paste is offered: Skwir's menus show no item that
        // Option changes, so it is an item of its own.
        if !has_cut {
            for when in ["empty folder|drops", "folders single"] {
                app.registry.menus.add(
                    ID,
                    MenuItem {
                        menu: "context".into(),
                        title: move_here(),
                        command: Invocation::with_args(
                            "clipboard_paste",
                            &serde_json::json!({ "move": true }),
                        ),
                        when: Some(when.into()),
                        order: 131,
                        icon: Some("paste".into()),
                        submenu: None,
                        checked: None,
                        choice: None,
                        color: None,
                        same: None,
                    },
                );
            }
        }
    }

    fn on_disable(&self, _app: &App) {
        *self.clipboard.lock() = Clipboard::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;
    use skwir_core::location::Location;
    use std::time::Duration;

    #[test]
    fn registers_and_withdraws_bindings_menus_commands() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpsBasicPlugin::default()), &app);
        assert!(
            app.registry
                .keymap
                .all()
                .iter()
                .any(|b| b.keys == "secondary-z" && &*b.command.name == "undo")
        );
        assert!(
            app.registry
                .menus
                .all()
                .iter()
                .any(|m| m.title.english() == "Rename"
                    && m.when.as_deref() == Some("single !restores !opens"))
        );
        assert!(app.commands.get("clipboard_paste").is_some());
        app.plugins.set_enabled(ID, false, &app);
        assert!(app.registry.keymap.all().is_empty());
        assert!(app.registry.menus.all().is_empty());
        assert!(app.commands.get("clipboard_paste").is_none());
    }

    /// Files have a Cut where the system's file manager has one: on a Mac,
    /// as in Finder, none (no command, key or menu item), and Move Item
    /// Here moves what was copied, Option+Cmd+V wherever Cmd+V pastes
    /// (ADR-062, 7). This system's choice, and both halves on every
    /// system.
    #[test]
    fn files_have_a_cut_where_the_system_has_one() {
        assert_eq!(
            OpsBasicPlugin::default().has_cut,
            !cfg!(target_os = "macos")
        );
        for has_cut in [true, false] {
            let tmp = tempfile::tempdir().unwrap();
            let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
            let plugin = OpsBasicPlugin {
                has_cut,
                ..OpsBasicPlugin::default()
            };
            app.plugins.add(Arc::new(plugin), &app);
            let keys = app.registry.keymap.all();
            let menus = app.registry.menus.all();
            let bound = |stroke: &str, command: &str| {
                keys.iter()
                    .filter(|b| b.keys == stroke && &*b.command.name == command)
                    .collect::<Vec<_>>()
            };
            let cut_items = menus
                .iter()
                .filter(|m| &*m.command.name == "clipboard_cut")
                .count();
            let moved = serde_json::json!({ "move": true });
            let paste = app.commands.get("clipboard_paste").unwrap();
            if has_cut {
                assert!(app.commands.get("clipboard_cut").is_some());
                assert_eq!(bound("secondary-x", "clipboard_cut").len(), 1);
                assert_eq!(cut_items, 1);
                assert!(bound("alt-cmd-v", "clipboard_paste").is_empty());
                assert!(paste.forms.is_empty());
                continue;
            }
            assert!(app.commands.get("clipboard_cut").is_none());
            assert!(bound("secondary-x", "clipboard_cut").is_empty());
            assert_eq!(cut_items, 0);
            let pastes: Vec<Option<String>> = bound("secondary-v", "clipboard_paste")
                .iter()
                .map(|b| b.when.clone())
                .collect();
            assert!(!pastes.is_empty());
            let movers = bound("alt-cmd-v", "clipboard_paste");
            assert_eq!(
                movers.iter().map(|b| b.when.clone()).collect::<Vec<_>>(),
                pastes,
                "moved wherever it is pasted"
            );
            assert!(movers.iter().all(|b| b.command.args == moved));
            assert_eq!(paste.title_for(&moved).english(), "Move Item Here");
            let pasted_in_menus: Vec<_> = menus
                .iter()
                .filter(|m| &*m.command.name == "clipboard_paste")
                .collect();
            let moved_in_menus: Vec<_> = pasted_in_menus
                .iter()
                .filter(|m| m.command.args == moved)
                .collect();
            assert_eq!(moved_in_menus.len(), pasted_in_menus.len() / 2);
            assert!(
                moved_in_menus
                    .iter()
                    .all(|m| m.title.english() == "Move Item Here"),
                "beside each Paste"
            );
            app.plugins.set_enabled(ID, false, &app);
            assert!(app.registry.keymap.all().is_empty());
            assert!(app.registry.menus.all().is_empty());
        }
    }

    /// What was copied is moved when asked (`move`, a Mac's Move Item
    /// Here), in Skwir or from what the window read of the system's
    /// clipboard: Skwir's own copy follows the files where they went, still
    /// a copy.
    #[test]
    fn what_was_copied_is_moved_when_asked() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src’s");
        let dst = tmp.path().join("dst  two");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dst).unwrap();
        std::fs::write(src.join("a b.txt"), b"a").unwrap();
        std::fs::write(src.join("l’été.txt"), b"b").unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpsBasicPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&src)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["a b.txt"] }),
        ))
        .unwrap();
        app.dispatch(&Invocation::new("clipboard_copy")).unwrap();
        app.navigate(pane, &Location::from_path(&dst)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        let moved = Invocation::with_args("clipboard_paste", &serde_json::json!({ "move": true }));
        let Outcome::Plan(plan) = app.dispatch(&moved).unwrap() else {
            panic!("expected a plan")
        };
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].kind(), "move");
        let r = app.executor.execute_blocking(&plan, app.lifetime());
        assert!(r.error.is_none(), "{:?}", r.error);
        assert!(dst.join("a b.txt").exists() && !src.join("a b.txt").exists());
        let pending = app.pending.get();
        assert!(!pending.cut && pending.len() == 1, "still a copy");
        let Outcome::Plan(again) = app.dispatch(&Invocation::new("clipboard_paste")).unwrap()
        else {
            panic!("expected a plan")
        };
        assert_eq!(again.steps[0].kind(), "copy");
        assert_eq!(
            again.steps[0].describe().subject(),
            Some(dst.join("a b.txt").as_path()),
            "the copy follows the file where it went"
        );

        // What another application copied, as the window read it.
        let given = serde_json::json!({
            "move": true,
            "clipboard": {
                "entries": [skwir_core::os_path::PathArg::from(src.join("l’été.txt").as_path())],
                "cut": false
            }
        });
        let Outcome::Plan(plan) = app
            .dispatch(&Invocation::with_args("clipboard_paste", &given))
            .unwrap()
        else {
            panic!("expected a plan")
        };
        assert_eq!(plan.steps[0].kind(), "move");
        let r = app.executor.execute_blocking(&plan, app.lifetime());
        assert!(r.error.is_none(), "{:?}", r.error);
        assert!(dst.join("l’été.txt").exists() && !src.join("l’été.txt").exists());
    }

    #[test]
    #[cfg_attr(target_os = "macos", ignore = "a Mac's files have no Cut (ADR-062, 7)")]
    fn copy_then_paste_yields_a_copy_plan_and_cut_clears() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        let dst = tmp.path().join("dst");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dst).unwrap();
        std::fs::write(src.join("a.txt"), b"a").unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpsBasicPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        assert!(
            app.dispatch(&Invocation::new("clipboard_paste")).is_err(),
            "empty clipboard errors"
        );

        app.navigate(pane, &Location::from_path(&src)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["a.txt"] }),
        ))
        .unwrap();
        app.dispatch(&Invocation::new("clipboard_cut")).unwrap();
        let pending = app.pending.get();
        assert!(
            pending.cut && pending.len() == 1,
            "views can see what was cut"
        );
        app.navigate(pane, &Location::from_path(&dst)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        let Outcome::Plan(plan) = app.dispatch(&Invocation::new("clipboard_paste")).unwrap() else {
            panic!("expected plan")
        };
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].kind(), "move");
        let r = app.executor.execute_blocking(&plan, app.lifetime());
        assert!(r.error.is_none());
        assert!(dst.join("a.txt").exists() && !src.join("a.txt").exists());
        assert!(
            app.dispatch(&Invocation::new("clipboard_paste")).is_err(),
            "cut clears the clipboard"
        );
        assert!(
            app.pending.get().is_empty(),
            "nothing is waiting after the move"
        );
    }

    /// What is listed but is no file, though it leads to a folder, is neither copied nor cut: said, and what the clipboard held stays.
    #[test]
    fn what_is_no_file_leaves_the_clipboard_as_it_was() {
        use skwir_core::EntryId;
        use skwir_core::location::{
            EventSink, ListingEvent, LocationProvider, OpenContext, OpenLocation, Verbs,
        };
        use std::path::PathBuf;
        struct Things(PathBuf);
        struct Listed(
            Location,
            crossbeam_channel::Receiver<ListingEvent>,
            #[expect(dead_code, reason = "held: its channel ends with it")] EventSink,
            PathBuf,
        );
        impl OpenLocation for Listed {
            fn location(&self) -> &Location {
                &self.0
            }
            fn events(&self) -> &crossbeam_channel::Receiver<ListingEvent> {
                &self.1
            }
            fn hydrate(&self, _: &[EntryId], _: skwir_core::scheduler::Priority) {}
            fn path_of(&self, _: EntryId) -> Option<PathBuf> {
                None
            }
            fn location_of(&self, _: EntryId) -> Option<Location> {
                Some(Location::from_path(&self.3))
            }
            fn refresh(&self) {}
            fn close(&self) {}
        }
        impl LocationProvider for Things {
            fn scheme(&self) -> &'static str {
                "things"
            }
            fn open(
                &self,
                at: &Location,
                ctx: OpenContext,
            ) -> anyhow::Result<Arc<dyn OpenLocation>> {
                let (sink, events) = ctx.channel();
                sink.send(ListingEvent::Added(vec![skwir_core::Entry::new(
                    EntryId::place(5),
                    "thing",
                    skwir_core::entry::EntryKind::Directory,
                )]));
                sink.send(ListingEvent::Complete);
                Ok(Arc::new(Listed(at.clone(), events, sink, self.0.clone())))
            }
            fn verbs(&self, _: &Location) -> Verbs {
                Verbs {
                    open: Some(Invocation::new("things.start")),
                    ..Verbs::default()
                }
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("a.txt"), b"a").unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let plugin = OpsBasicPlugin::default();
        let clipboard = Arc::clone(&plugin.clipboard);
        app.plugins.add(Arc::new(plugin), &app);
        app.register_provider("test", Arc::new(Things(tmp.path().into())));
        let pane = app.workspace.read().active_id();
        let select = |at: &Location, name: &str| {
            app.navigate(pane, at).unwrap();
            assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
            app.dispatch(&Invocation::with_args(
                "select",
                &serde_json::json!({ "names": [name] }),
            ))
            .unwrap();
        };
        select(&Location::from_path(&src), "a.txt");
        app.dispatch(&Invocation::new("clipboard_copy")).unwrap();
        select(&Location::new("things", ""), "thing");
        for command in ["clipboard_copy", "clipboard_cut"] {
            if command == "clipboard_cut" && !HAS_CUT {
                continue;
            }
            let refused = app.dispatch(&Invocation::new(command)).unwrap_err();
            assert!(refused.to_string().contains("no file"), "{refused}");
            let held = clipboard.lock();
            assert_eq!(held.entries.len(), 1, "{command}");
            assert_eq!(held.entries[0].path, src.join("a.txt"));
            assert!(held.places.is_empty());
        }
        for (_, command, when) in BINDINGS.iter().chain(CUT_KEYS) {
            if command.starts_with("clipboard_c") {
                assert!(when.unwrap().contains("!opens"), "{command}");
            }
        }
    }

    /// Another application pasted the files cut here by copying them and
    /// asks for the originals to go (Windows' delete-on-paste): those cut
    /// among the files it names are removed for good once the plan
    /// applies, and leave the cut then; one replaced since stays, left out
    /// and said; what was copied is never removed, nor what it does not
    /// name. The plan is made as the system's clipboard asks it of the
    /// window (`cut_pasted`, the command on Windows alone).
    #[test]
    #[cfg_attr(target_os = "macos", ignore = "a Mac's files have no Cut (ADR-062, 7)")]
    fn a_cut_pasted_by_copying_elsewhere_removes_the_originals_still_cut() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("it's here");
        std::fs::create_dir_all(src.join("a folder")).unwrap();
        for name in [
            "a b.txt",
            "l’été.txt",
            "not pasted.txt",
            "a folder/in it.txt",
        ] {
            std::fs::write(src.join(name), name).unwrap();
        }
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let plugin = Arc::new(OpsBasicPlugin::default());
        app.plugins
            .add(Arc::clone(&plugin) as Arc<dyn Plugin>, &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&src)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        let pasted = |paths: &[&str]| {
            let paths = paths
                .iter()
                .map(|name| src.join(name).as_path().into())
                .collect();
            cut_pasted(
                &plugin.clipboard,
                &skwir_core::command::CutPastedArg { paths },
            )
        };
        let all = ["a b.txt", "l’été.txt", "not pasted.txt", "a folder"];
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": all }),
        ))
        .unwrap();

        // Copied: nothing is removed, and the clipboard keeps them.
        app.dispatch(&Invocation::new("clipboard_copy")).unwrap();
        assert!(matches!(pasted(&all), Outcome::Done));
        assert_eq!(app.pending.get().len(), 4);

        app.dispatch(&Invocation::new("clipboard_cut")).unwrap();
        held_read(&plugin);
        // Replaced since it was cut: another file under its name.
        let other = tmp.path().join("another.txt");
        std::fs::write(&other, "another").unwrap();
        std::fs::rename(&other, src.join("l’été.txt")).unwrap();
        let Outcome::Plan(plan) = pasted(&["a b.txt", "l’été.txt", "a folder"]) else {
            panic!("expected the plan that ends the move");
        };
        assert_eq!(
            app.pending.get().len(),
            4,
            "nothing changes until it applies"
        );
        assert_eq!(
            plan.title.english(),
            "finish moving 3 items, pasted in another application"
        );
        assert!(plan.steps.iter().all(|step| step.kind() == "end_move"));
        assert!(!plan.undoable());
        let ran = app.executor.execute_blocking(&plan, app.lifetime());
        assert!(ran.error.is_none(), "{:?}", ran.error);
        assert_eq!((ran.applied, ran.left_out), (2, 1));
        assert!(!src.join("a b.txt").exists() && !src.join("a folder").exists());
        assert_eq!(
            std::fs::read_to_string(src.join("l’été.txt")).unwrap(),
            "another",
            "what took its name stays"
        );
        assert!(src.join("not pasted.txt").exists(), "not named: stays");
        // The cut follows what applied: those removed leave it, the one
        // left out and the one not named wait still.
        assert_eq!(app.pending.get().len(), 2);
    }

    /// Wait until what the cut held as it was made is read, on a worker.
    fn held_read(plugin: &OpsBasicPlugin) {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while plugin
            .clipboard
            .lock()
            .cut
            .as_ref()
            .and_then(Cut::held)
            .is_none()
        {
            assert!(
                std::time::Instant::now() < deadline,
                "what the cut held is read"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Pasted elsewhere before what the cut held was read: nothing is
    /// removed, each said, and the cut stays whole. Once read, what it held
    /// is let go with the cut, its reading stopped.
    #[test]
    #[cfg_attr(target_os = "macos", ignore = "a Mac's files have no Cut (ADR-062, 7)")]
    fn a_cut_pasted_before_what_it_held_is_read_ends_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("it's here");
        std::fs::create_dir_all(src.join("a folder")).unwrap();
        for name in ["a b.txt", "a folder/l’été.txt"] {
            std::fs::write(src.join(name), name).unwrap();
        }
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let plugin = Arc::new(OpsBasicPlugin::default());
        app.plugins
            .add(Arc::clone(&plugin) as Arc<dyn Plugin>, &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&src)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        let all = ["a b.txt", "a folder"];
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": all }),
        ))
        .unwrap();
        app.dispatch(&Invocation::new("clipboard_cut")).unwrap();
        held_read(&plugin);
        let held = plugin.clipboard.lock().cut.as_ref().and_then(Cut::held);
        assert_eq!(held.as_ref().map(|held| held.len()), Some(3));
        // Not read yet when pasted.
        plugin.clipboard.lock().cut = Some(Cut::default());
        let paths = all
            .iter()
            .map(|name| src.join(name).as_path().into())
            .collect();
        let Outcome::Plan(plan) = cut_pasted(
            &plugin.clipboard,
            &skwir_core::command::CutPastedArg { paths },
        ) else {
            panic!("expected the plan that ends the move");
        };
        let ran = app.executor.execute_blocking(&plan, app.lifetime());
        assert!(ran.error.is_none(), "{:?}", ran.error);
        assert_eq!((ran.applied, ran.left_out), (0, 2));
        assert!(src.join("a b.txt").is_file() && src.join("a folder/l’été.txt").is_file());
        assert_eq!(app.pending.get().len(), 2, "the cut stays whole");
        // Copied since: the cut goes, and what it held with it, but for
        // the plan above, which holds none.
        app.dispatch(&Invocation::new("clipboard_copy")).unwrap();
        assert!(plugin.clipboard.lock().cut.is_none());
        assert_eq!(held.map(|held| Arc::strong_count(&held)), Some(1));
    }

    fn copied(app: &App) -> (String, String) {
        match app.dispatch(&Invocation::new("copy_paths")).unwrap() {
            Outcome::Clipboard { text, said } => (text, said.english()),
            other => panic!("expected text for the clipboard, got {other:?}"),
        }
    }

    #[test]
    fn copy_paths_gives_plain_text_and_the_folder_with_nothing_selected() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("it's a folder");
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["a b.txt", "café's.txt"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpsBasicPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&dir)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        assert_eq!(
            copied(&app),
            (dir.to_str().unwrap().to_owned(), "Copied the path".into()),
            "nothing selected: the folder shown, unquoted"
        );

        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["a b.txt", "café's.txt"] }),
        ))
        .unwrap();
        let (text, said) = copied(&app);
        let mut lines: Vec<&str> = text.lines().collect();
        lines.sort_unstable();
        assert_eq!(
            lines,
            [
                dir.join("a b.txt").to_str().unwrap(),
                dir.join("café's.txt").to_str().unwrap(),
            ],
            "one path a line, as it is"
        );
        assert_eq!(said, "Copied 2 paths");
    }

    /// A name that is not UTF-8 has no text that names it: the copy is
    /// refused rather than naming another file.
    #[cfg(target_os = "linux")]
    #[test]
    fn copy_paths_refuses_a_path_that_is_not_text() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("latin1");
        std::fs::create_dir_all(&dir).unwrap();
        let name = skwir_core::os_path::from_bytes(b"caf\xe9.txt".to_vec());
        std::fs::write(dir.join(&name), b"x").unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpsBasicPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&dir)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        app.dispatch(&Invocation::new("select_all")).unwrap();
        let error = app.dispatch(&Invocation::new("copy_paths")).unwrap_err();
        assert!(
            error.to_string().contains("is not text"),
            "refused: {error}"
        );
    }

    /// ADR-062, 10: a picture or a text on the clipboard is pasted as a new
    /// file in the folder shown, named after what it is and when it was
    /// pasted; undone, it is gone from there. An agent or a script cannot
    /// ask it. (On a place that is no folder: `paste_on_places.rs`.)
    #[test]
    fn a_picture_or_a_text_is_pasted_as_a_new_file() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("it's here");
        std::fs::create_dir_all(&folder).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpsBasicPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        let paste = |content| {
            app.dispatch_args(
                ClipboardContentArg::COMMAND,
                ClipboardContentArg {
                    pane: Some(pane),
                    content,
                },
            )
        };
        let text = || Some(ClipboardContent::Text("l’été\n".to_owned()));
        app.navigate(pane, &Location::from_path(&folder)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        let picture = ClipboardContent::Picture {
            bytes: b"\x89PNG pixels".to_vec(),
            extension: "png",
        };
        let mut made = Vec::new();
        for (content, says, begins, ends, bytes) in [
            (
                Some(picture),
                "paste a picture in",
                "Pasted image 2",
                ".png",
                &b"\x89PNG pixels"[..],
            ),
            (
                text(),
                "paste a text in",
                "Pasted text 2",
                ".txt",
                "l’été\n".as_bytes(),
            ),
        ] {
            let Outcome::Plan(plan) = paste(content).unwrap() else {
                panic!("a plan")
            };
            let title = plan.title.english();
            assert!(
                title.starts_with(says) && title.contains("it's here"),
                "{title}"
            );
            let done = app.executor.execute_blocking(&plan, app.lifetime());
            assert!(done.error.is_none(), "{:?}", done.error);
            let file = plan.steps[0].describe().subject().unwrap().to_path_buf();
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            assert!(name.starts_with(begins) && name.ends_with(ends), "{name}");
            assert_eq!(std::fs::read(&file).unwrap(), bytes);
            made.push(file);
        }
        // Undone to the trash, which Wine's shell does not keep.
        if !skwir_core::system::under_wine("undoing a paste through the shell's trash") {
            let undone = app.executor.undo_blocking(app.lifetime()).unwrap();
            assert!(undone.error.is_none(), "{:?}", undone.error);
            assert!(made[0].exists() && !made[1].exists(), "the last one undone");
        }

        // Asked with nothing read (a key bound to it): said, and the window
        // is never sent to the clipboard and back.
        let error = paste(None).unwrap_err();
        assert!(!skwir_core::command::wants_clipboard(&error), "{error}");
        let spec = app.commands.get(ClipboardContentArg::COMMAND).unwrap();
        assert!(spec.never_from_elsewhere() && spec.asked_only);
    }

    /// The day sorts as it is written, the time has no colon (Windows takes
    /// none in a name), and a name taken is kept: the next goes beside it.
    #[test]
    fn a_pasted_file_is_named_by_what_it_is_and_when() {
        let now: jiff::ZonedDateTime = "2026-12-30T09:05:07+02:00[Africa/Cairo]".parse().unwrap();
        let text = ClipboardContent::Text("x".into());
        let picture = ClipboardContent::Picture {
            bytes: Vec::new(),
            extension: "webp",
        };
        assert_eq!(
            pasted_name(&picture, &now),
            "Pasted image 2026-12-30 at 09.05.07.webp"
        );
        let name = pasted_name(&text, &now);
        assert_eq!(name, "Pasted text 2026-12-30 at 09.05.07.txt");
        assert_eq!(
            skwir_core::op::clash::kept_name(&name, "", false, |n| n == name),
            "Pasted text 2026-12-30 at 09.05.07 (2).txt"
        );
    }

    /// ADR-062: Copy and Cut hand their files to the window; Paste with
    /// nothing in Skwir's clipboard asks for the system's, and takes it as
    /// `clipboard`, a copy or a move as it says.
    #[test]
    #[cfg_attr(target_os = "macos", ignore = "a Mac's files have no Cut (ADR-062, 7)")]
    fn the_clipboard_is_handed_to_the_window_and_taken_from_it() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("it's from");
        let dst = tmp.path().join("to");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dst).unwrap();
        std::fs::write(src.join("a b.txt"), b"a").unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpsBasicPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&src)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["a b.txt"] }),
        ))
        .unwrap();
        for (command, was_cut) in [("clipboard_copy", false), ("clipboard_cut", true)] {
            let Outcome::Files { paths, cut } = app.dispatch(&Invocation::new(command)).unwrap()
            else {
                panic!("{command}: files for the window");
            };
            assert_eq!((paths, cut), (vec![src.join("a b.txt")], was_cut));
        }
        app.dispatch(&Invocation::new("clipboard_clear")).unwrap();

        app.navigate(pane, &Location::from_path(&dst)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        let error = app
            .dispatch(&Invocation::new("clipboard_paste"))
            .unwrap_err();
        assert!(
            skwir_core::command::wants_clipboard(&error),
            "nothing of Skwir's: the window reads the system's ({error})"
        );
        let given = |cut: bool| {
            Invocation::with_args(
                "clipboard_paste",
                &serde_json::json!({ "clipboard": {
                    "entries": [skwir_core::os_path::PathArg::from(src.join("a b.txt"))],
                    "cut": cut,
                }}),
            )
        };
        for (cut, kind) in [(false, "copy"), (true, "move")] {
            let Outcome::Plan(plan) = app.dispatch(&given(cut)).unwrap() else {
                panic!("expected a plan")
            };
            assert_eq!(plan.steps.len(), 1);
            assert_eq!(plan.steps[0].kind(), kind);
        }
        let Outcome::Plan(plan) = app.dispatch(&given(true)).unwrap() else {
            panic!("expected a plan")
        };
        assert!(
            app.executor
                .execute_blocking(&plan, app.lifetime())
                .error
                .is_none()
        );
        assert!(dst.join("a b.txt").exists() && !src.join("a b.txt").exists());
        let gone = app.dispatch(&given(false)).unwrap_err();
        assert!(gone.to_string().contains("does not exist"), "{gone}");
    }

    #[test]
    #[cfg_attr(target_os = "macos", ignore = "a Mac's files have no Cut (ADR-062, 7)")]
    fn a_cut_survives_a_paste_that_fails() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        let dst = tmp.path().join("dst");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dst).unwrap();
        std::fs::write(src.join("a.txt"), b"a").unwrap();
        std::fs::write(dst.join("a.txt"), b"in the way").unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(OpsBasicPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&src)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["a.txt"] }),
        ))
        .unwrap();
        app.dispatch(&Invocation::new("clipboard_cut")).unwrap();
        app.navigate(pane, &Location::from_path(&dst)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        let Outcome::Plan(plan) = app.dispatch(&Invocation::new("clipboard_paste")).unwrap() else {
            panic!("expected plan")
        };
        assert!(
            app.pending.get().cut,
            "building the plan keeps the cut until it is applied"
        );
        let r = app.executor.execute_blocking(&plan, app.lifetime());
        assert!(r.error.is_some(), "the name is taken");
        assert_eq!(app.pending.get().len(), 1, "still waiting");

        std::fs::remove_file(dst.join("a.txt")).unwrap();
        let Outcome::Plan(plan) = app.dispatch(&Invocation::new("clipboard_paste")).unwrap() else {
            panic!("expected plan")
        };
        assert!(
            app.executor
                .execute_blocking(&plan, app.lifetime())
                .error
                .is_none()
        );
        assert!(dst.join("a.txt").exists());
        assert!(app.pending.get().is_empty());
    }
}
