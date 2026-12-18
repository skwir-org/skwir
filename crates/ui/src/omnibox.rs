//! The address field as the one place to type (ADR-070, ADR-098): a path,
//! a search, a place to go to, a scope to search in, or a command.
//!
//! The field may hold a scope before its text, a token: where words look.
//! Words look as deep as the field says (ADR-098, `Depth`): in the folder
//! shown alone, filtered at each key, or in it and its subfolders, searched
//! a pause after the last key. Ctrl+Shift+F (`ui.filter`) starts with the
//! folder shown as the scope, this folder only; Ctrl+F (`ui.search`) with
//! its subfolders too; while typing, each switches to its own depth and
//! keeps the words, as the switch on the card's first line does. Ctrl+L
//! (`ui.focus_address`) starts with no scope and the path selected, words
//! then filtering the folder shown; Ctrl+J (`ui.jump`) with none and
//! nothing typed, places first. Over a search, Ctrl+F and Ctrl+L edit it,
//! its root as the scope. Backspace at the start of the text takes the
//! scope away (Left there selects it first); a click on the token, Down on
//! it, Alt+Down, or `@` typed first in an empty field list where else to
//! search. Ctrl+F on a highlighted folder or place makes it the scope.
//!
//! What the dropdown offers comes from sources (`skwir_core::suggest`):
//! each asked again at every change of the text, each in a job of its own,
//! its answer kept by source until the next. The query plugin answers what
//! Enter does with words (the search, or why it cannot run), what the term
//! being typed goes on with, the words read as terms, other scopes, and
//! before anything is typed the terms to add and the searches run lately
//! and saved; Jump the places one goes to; the tags plugin the tags; the
//! shell the other tabs, the pane's history, the sidebar's places and the
//! commands. The shell keeps one source of its own here: a path lists the
//! names of the folder typed that go on with it (`complete.rs`, ADR-070),
//! a place's text those its provider completes it with
//! (`LocationProvider::complete`). Rows are put in their sections' order;
//! an answer arriving later never moves the row the arrows chose. A key
//! takes no rows away: each source's stay until its answer to the new
//! text, so the card never closes or shrinks for a frame between keys;
//! one answering the text before draws after it only what it still adds,
//! and Enter and Tab, pressed before every source answered, ask them all
//! first.
//!
//! Words typed over a folder, this folder only, filter it at once (the
//! core's `filter`, which the query plugin reads: words find names, terms
//! the listing can decide hold for files). With its subfolders, the search
//! Enter would run is shown as they are typed (`Suggestion::live`), in
//! place of one step of the pane's history: the field's own, which Escape
//! takes back. A search that reads the files, or looks below a folder on a
//! server, waits for Enter. A place that is no folder may say depths of its
//! own (`App::depths`, ADR-108: a tag alone, or with its sub-tags): the
//! switch reads them, the pane shows the one chosen (the field's step, as
//! above), and words filter it at both; what only a search tells is
//! searched there, as it is shown, on Enter. Over a search of such a place,
//! words edited filter the place again. The text is drawn with the spans
//! the query plugin reads in it (`query.tokens`): keys in the accent,
//! values tinted, what cannot be read underlined.
//!
//! Tab completes (`ui.omnibox_complete`); Right or End at the end takes
//! what is drawn after the text; Enter keeps the words shown and gives the
//! files the keyboard, or runs the highlighted row; Alt+Enter runs the
//! search in the home folder, Shift+Enter opens a file a path names;
//! Shift+Delete forgets a recent search (`ui.omnibox_forget`). Enter and
//! Tab pressed while the names a path or a place goes on with are read
//! wait for them (`Held`), and are done as if pressed once they came. The
//! keyboard never leaves the field: Up and Down move through the dropdown
//! (bound in the address bar's context), a click on a row runs it without
//! taking the focus. The UI knows no query syntax.

use crate::sides::Sides;
use crate::sizes::TextSizes;
use crate::sizes::sized;
use crate::theme::Chosen;
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{AnyElement, Context, Window, div, prelude::*, px};
use skwir_core::cancel::CancelToken;
use skwir_core::command::Invocation;
use skwir_core::location::{Completions, Location, PATH_SCHEME};
use skwir_core::os_path::PathArg;
use skwir_core::scheduler::Lane;
use skwir_core::suggest::{Answer, Ask, Section, Span, SpanKind, Suggestion, Typed};
use skwir_core::words;
use skwir_core::words::{Name, Words};

use crate::complete::{self, Resolved};
use crate::elements::popover::PopoverAnchor;
use crate::input::{AtStart, Paint};
use crate::shell::Shell;
use crate::theme::Theme;

/// The folders read for completion kept while the field is typed in.
const FOLDERS_KEPT: usize = 16;

/// How long a folder is read before the dropdown says so.
const READING_SAID: Duration = Duration::from_millis(200);

/// The most scopes listed.
const SCOPES: usize = 10;

/// How long after the last key a search below the folder is shown.
const LIVE_PAUSE: Duration = Duration::from_millis(400);

/// How far the field's card reaches beyond the field: before, above and
/// after it.
const CARD_PAD: f32 = 5.;
/// The least width of the field's card, in a narrow pane.
const CARD_LEAST: f32 = 430.;
/// A row of the card, and what a piece of its list counts as until built.
const ROW_HEIGHT: f32 = 30.;

/// A row's height at the interface's size (ADR-117).
fn row_height(cx: &gpui::App) -> gpui::Pixels {
    cx.global::<crate::theme::Theme>()
        .sizes
        .scale(crate::sizes::Part::Interface)
        .px(ROW_HEIGHT)
}
/// How far beyond what the card shows its list builds rows, so that a
/// screenful scrolled shows built rows.
const LIST_OVERDRAW: f32 = 300.;
/// Where the field's card is drawn among deferred draws (the popups'): the
/// field's text draws one above it.
pub(crate) const CARD_PRIORITY: usize = 3;

/// How the field takes the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begin {
    /// Ctrl+F: words search where the pane is, and below.
    Search,
    /// Ctrl+Shift+F: words filter the folder shown.
    Filter,
    /// Ctrl+L: the path, selected.
    Path,
    /// Ctrl+J: nothing typed, places first.
    Jump,
}

/// How deep words look (ADR-098).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Depth {
    /// The folder shown alone: filtered at each key.
    #[default]
    Here,
    /// It and its subfolders: searched a pause after the last key.
    Below,
}

/// A pane's field while it is being typed in.
#[allow(clippy::struct_excessive_bools)] // Independent states of the field: its token, its list, edited, a row chosen.
#[derive(Default)]
pub struct Omni {
    /// How deep words look.
    pub depth: Depth,
    /// What the pane showed, and its filter and narrowing, when the field
    /// took the keyboard: what Escape shows again.
    before: Option<Before>,
    /// The field showed a location of its own (a search as it is typed, a
    /// search's folder to filter, a place's other depth): one step of the
    /// pane's history, which it shows in place and Escape takes back: where
    /// it is in the history, and what it shows there. The step is the
    /// field's only while the pane shows that, there: gone elsewhere by
    /// other means (Back, Up: keys bound anywhere run in the field too),
    /// even to a step showing the same location, it is a step of the pane's.
    step: Option<(usize, Location)>,
    /// The words whose search the pane shows, shown as typed, and the
    /// scope it looks in: the same words in another scope are another
    /// search.
    shown: Option<(String, Option<Location>)>,
    /// The search shown once the pause after the last key is over.
    pending: Option<gpui::Task<()>>,
    /// Where words search, drawn as a token before the text; `None`: the
    /// field goes anywhere (words then search the folder shown).
    pub scope: Option<Location>,
    /// The token is selected (Left at the start of the text): Backspace
    /// takes it away, Down lists the other scopes.
    pub token: bool,
    /// The list of scopes is open (the token clicked, Down on it, Alt+Down).
    scopes: bool,
    /// F1 or the field's `?`: the card says what the field takes, whole,
    /// as `?` alone does (`Typed::Help`), the text kept, each row writing
    /// its part where the caret is (ADR-137). Until the text changes, or
    /// Escape.
    reference: bool,
    /// The text changed since the field took the keyboard.
    edited: bool,
    /// The row Enter runs; `None` before anything is typed, until the
    /// arrows reach one.
    highlighted: Option<usize>,
    /// The highlight was moved (Up, Down, Tab): Tab takes that row, and an
    /// answer arriving later keeps it on the same row.
    chosen: bool,
    /// The rows for the text, in the order shown (`refresh_rows`).
    rows: Vec<Row>,
    /// The rows as the list draws them (`pieces`).
    pieces: Vec<Piece>,
    /// What the rows were made for: the text, the scope, and whether they
    /// list the scopes. Rows made for another start from their top.
    listed: Option<(String, Option<Location>, bool)>,
    /// The rows scroll in what the window leaves under the field, between
    /// how deep words look and the footer; the row the arrows reach is
    /// brought into view (`reveal`).
    list: Listed,
    /// What Tab fills in: the text with the part the names typed share.
    shared: Option<String>,
    /// Words that leave one name shown: its path as text, and the path.
    one_shown: Option<(String, PathBuf)>,
    /// What the folder parts typed stand for, by the folder each makes;
    /// `None` while it is read.
    folders: HashMap<PathBuf, Option<Arc<Resolved>>>,
    /// The folder being read, since when, and what stops it.
    reading: Option<(PathBuf, Instant, CancelToken)>,
    /// A provider's completions and the text they were asked for; the
    /// text being asked, and what stops it.
    offered: Option<(String, Option<Completions>)>,
    offering: Option<(String, CancelToken)>,
    /// A completion taken, as the text it made and the path it stands
    /// for: a name that is not UTF-8 is written approximately and kept
    /// exactly here.
    taken: Option<(String, PathBuf)>,
    /// What the sources were asked last, and what stops their jobs.
    asked: Option<(Ask, CancelToken)>,
    /// The sources asked last that have not answered yet.
    waiting: Vec<String>,
    /// Each source's last answer, and the text and scope it answered.
    answers: Vec<(String, (String, Option<Location>), Answer)>,
    /// The answers the card showed before it said what the field takes,
    /// for the same text: shown again as it goes back, never asked anew,
    /// so the card never empties between the two (ADR-137).
    kept: Option<Vec<(String, (String, Option<Location>), Answer)>>,
    /// A key pressed while the names the text completes with were read
    /// (`completing`): done once they come. Another text, or the arrows,
    /// forget it.
    held: Option<Held>,
}

/// How far the field's `?` stands from the end of the frame around it:
/// the field's, or the card's while it stands around the field.
pub(crate) const QUESTION_INSET: f32 = 6.;

/// The field's `?` (ADR-137): what it takes in the card, or the card back
/// to what the text goes on with; the field keeps the keyboard.
pub(crate) fn question(shell: &Shell, cx: &mut Context<Shell>) -> AnyElement {
    let open = shell.ui().omni.as_ref().is_some_and(|o| o.reference);
    crate::reference::question(
        format!("address-reference-{}", shell.pane.0),
        open,
        crate::reference::tip(shell.keys_for("ui.field_reference", &serde_json::Value::Null)),
        |this: &mut Shell, window, cx| this.omnibox_reference_toggle(window, cx),
        shell.a11y,
        cx,
    )
}

/// As much room as the field's `?` takes, where the card draws it.
pub(crate) fn question_room() -> AnyElement {
    div()
        .flex_none()
        .size(sized(crate::controls::HEIGHT - 8.))
        .margin_end(px(-4.))
        .into_any_element()
}

/// The list of a field's rows: only those in view are built. A clone is
/// the same list.
#[derive(Clone)]
pub struct Listed(gpui::ListState);

impl Default for Listed {
    fn default() -> Self {
        Listed(gpui::ListState::new(
            0,
            gpui::ListAlignment::Top,
            px(LIST_OVERDRAW),
        ))
    }
}

/// A key that takes a row, held until the names it chooses among are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    /// Enter, Alt+Enter (`everywhere`), Shift+Enter (`open`).
    Submit { everywhere: bool, open: bool },
    /// Tab.
    Complete,
}

impl Omni {
    /// Bring row `row` into view, scrolling the least that shows it, in
    /// the prepaint of the frame that draws it; its section's title with
    /// it when it is the first of its section.
    fn reveal(&self, row: usize) {
        let child = self.pieces.partition_point(|p| p.rows.end <= row);
        if child < self.pieces.len() {
            self.list.0.scroll_to_reveal_item(child);
        }
    }

    /// Whether every source has answered `text` in the scope as it is: the
    /// rows are the text's own.
    fn answered(&self, text: &str) -> bool {
        self.waiting.is_empty()
            && self
                .answers
                .iter()
                .all(|(_, (asked, scope), _)| asked == text && *scope == self.scope)
    }
}

/// What a pane showed when its field took the keyboard.
struct Before {
    location: Option<Location>,
    /// Where words filter: the location shown, or the folder a search
    /// shown looks in (the place it lists).
    folder: Option<Location>,
    filter: Option<String>,
    /// The words of the pane's lens when the field began without them (on
    /// a path, Ctrl+L, or on nothing, Ctrl+J): words typed add to the lens
    /// (ADR-107), they never take its place.
    kept: Option<String>,
    /// The two depths of the place shown, when it is no folder (a tag's,
    /// ADR-108): the switch shows one or the other, filtered by the words,
    /// where a folder's searches below.
    depths: Option<skwir_core::location::Depths>,
}

impl Drop for Omni {
    fn drop(&mut self) {
        if let Some((.., cancel)) = &self.reading {
            cancel.cancel();
        }
        if let Some((_, cancel)) = &self.offering {
            cancel.cancel();
        }
        if let Some((_, cancel)) = &self.asked {
            cancel.cancel();
        }
    }
}

/// A row of the dropdown.
#[derive(Clone, Debug, PartialEq)]
enum Row {
    /// Go to the location the text names: a folder, a file shown in its
    /// folder.
    Go,
    /// A name of the folder typed, or of one its names start (`folder`
    /// then says which): Enter goes there or shows the file, Tab writes
    /// `text`, and `rest` is what it adds after the text typed.
    Name {
        path: PathBuf,
        dir: bool,
        label: String,
        folder: Option<String>,
        text: String,
        rest: Option<String>,
    },
    /// A place a provider's text goes on with, or a scheme words start:
    /// Enter goes there, Tab writes `text`.
    Offered {
        location: Location,
        label: String,
        text: String,
        rest: Option<String>,
    },
    /// What the field takes (`?`): Enter or Tab writes `example`.
    Help {
        label: String,
        detail: String,
        icon: &'static str,
        example: String,
    },
    /// Where words could search: Enter makes it the scope.
    Scope {
        location: Location,
        label: String,
        icon: &'static str,
        detail: Option<String>,
    },
    /// A source's row.
    Source(Box<Suggestion>),
}

impl Row {
    /// A row that only says something: it runs, writes and searches
    /// nothing and is no error (a reference's note, ADR-137; the tags past
    /// those offered). The arrows pass over it, and Enter, Tab and a press
    /// take nothing from it; one without an icon is drawn as a note.
    fn says_only(&self) -> bool {
        matches!(self, Row::Source(s) if s.run.is_none()
            && s.alt.is_none()
            && s.completion.is_none()
            && s.scope.is_none()
            && !s.error)
    }

    /// A row drawn as a note: it says only, with no icon of its own.
    fn is_note(&self) -> bool {
        self.says_only() && matches!(self, Row::Source(s) if s.icon.is_none())
    }

    /// What Tab writes, for a completion.
    fn completion(&self) -> Option<&str> {
        match self {
            Row::Name { text, .. } | Row::Offered { text, .. } => Some(text),
            Row::Help { example, .. } => Some(example),
            Row::Source(s) => s.completion.as_deref(),
            _ => None,
        }
    }

    /// What the row adds after the text typed, drawn there.
    fn rest(&self) -> Option<&str> {
        match self {
            Row::Name { rest, .. } | Row::Offered { rest, .. } => rest.as_deref(),
            Row::Source(s) => s.rest.as_deref(),
            _ => None,
        }
    }

    /// Where Ctrl+F on the row searches.
    fn scope(&self, app: &skwir_core::App) -> Option<Location> {
        match self {
            Row::Name {
                path, dir: true, ..
            } => Some(Location::from_path(path)),
            Row::Offered { location, .. } | Row::Scope { location, .. } => {
                crate::suggestions::scope_of(app, location)
            }
            Row::Source(s) => s.scope.clone(),
            _ => None,
        }
    }

    /// The heading it stands under within its section, if any.
    fn heading(&self) -> Option<&Words> {
        match self {
            Row::Source(s) => s.heading.as_ref(),
            _ => None,
        }
    }

    fn section(&self) -> Section {
        match self {
            Row::Source(s) => s.section,
            Row::Scope { .. } => Section::Scopes,
            Row::Help { .. } => Section::Help,
            _ => Section::Run,
        }
    }

    /// What the row is, to find it again among rows made anew.
    fn key(&self) -> (Section, String) {
        let title = match self {
            Row::Go => String::new(),
            Row::Name { label, .. }
            | Row::Offered { label, .. }
            | Row::Scope { label, .. }
            | Row::Help { label, .. } => label.clone(),
            // By its English, which no language chosen changes.
            Row::Source(s) => s.title.english(),
        };
        (self.section(), title)
    }
}

/// A child of the list of rows, which scrolls: a row, or a section drawn
/// as a strip of buttons with every row of it; the section's title before
/// it when it is the section's first. A title travels with its first row,
/// so that the row brought into view shows what it is.
#[derive(Debug, PartialEq)]
struct Piece {
    rows: Range<usize>,
    title: Option<gpui::SharedString>,
    strip: bool,
}

/// The children of the list of `rows`, in their order.
fn pieces(rows: &[Row]) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut section = None;
    let mut heading = None;
    for (i, row) in rows.iter().enumerate() {
        let sec = row.section();
        // A heading within a section (a reference's group) is titled as
        // a section is.
        let under = row.heading();
        let first = section != Some(sec) || heading != under;
        section = Some(sec);
        heading = under;
        match pieces.last_mut() {
            Some(last) if !first && sec.is_strip() => last.rows.end = i + 1,
            _ => pieces.push(Piece {
                rows: i..i + 1,
                title: under
                    .map(|h| gpui::SharedString::from(h.say()))
                    .or_else(|| sec.words().map(|words| words.say().into()))
                    .filter(|_| first),
                strip: sec.is_strip(),
            }),
        }
    }
    pieces
}

/// What a row answering an earlier text adds after `text`: the rest of its
/// completion where that goes on from `text`, nothing where `text` left it.
fn rest_after(row: &Suggestion, text: &str) -> Option<String> {
    row.rest.as_ref()?;
    row.completion
        .as_deref()?
        .strip_prefix(text)
        .filter(|rest| !rest.is_empty())
        .map(str::to_owned)
}

/// The scheme `text` starts with (`scheme:rest`), whether or not a
/// provider has it.
fn scheme_of(text: &str) -> Option<&str> {
    let (scheme, _) = text.trim_start().split_once(':')?;
    (!scheme.is_empty()
        && scheme
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
    .then_some(scheme)
}

/// The path a `file://` URI names on this machine, as the field writes it;
/// `None` for any other text, another machine's URI, or a path the field
/// could only write approximately (not UTF-8).
fn uri_path(text: &str) -> Option<String> {
    let path = skwir_platform::uri::path_of(text.trim())?;
    path.to_str().map(str::to_owned)
}

/// Words that may start a scheme's name (`tr` for `trash:`): one lowercase
/// word, two letters at least.
fn scheme_start(text: &str) -> Option<&str> {
    (text.len() >= 2 && text.chars().all(|c| c.is_ascii_lowercase() || c == '-')).then_some(text)
}

fn home() -> Option<PathBuf> {
    skwir_core::os_path::home()
}

/// What `text` is, as the sources are told: nothing typed (or the text as
/// given, not `edited`), `@` and a scope, a path, a place's address (a
/// scheme a provider opens: `query:`, `shelf:`; `kind:` is a word of the
/// query language), else words.
pub fn typed_for(app: &skwir_core::App, text: &str, edited: bool) -> Typed {
    let typed = text.trim_start();
    if !edited || typed.trim().is_empty() {
        Typed::Nothing
    } else if typed.trim() == "?" {
        Typed::Help
    } else if typed.starts_with('@') {
        Typed::Scope
    } else if complete::is_path(typed) {
        Typed::Path
    } else if scheme_of(typed).is_some_and(|s| app.provider(s).is_some()) {
        Typed::Place
    } else {
        Typed::Words
    }
}

/// A path's names as rows, read here and now: what `ui.suggest` answers
/// for a path (the field reads the folder typed in its lane as it is
/// typed). Folders first, the best first, as the field ranks them; Enter
/// goes to a folder, shows a file selected in its folder.
pub fn path_suggestions(
    app: &skwir_core::App,
    text: &str,
    base: Option<&Path>,
    pane: Option<skwir_core::workspace::PaneId>,
    cancel: &CancelToken,
) -> Vec<Suggestion> {
    let (dir, typed) = complete::split(text);
    let home = home();
    let Some(folder) = complete::resolve(dir, base, home.as_deref()) else {
        return Vec::new();
    };
    // An agent's call (`permissions::as_agent`) reads no folder that is
    // private or on a machine not reached yet, as the text resolves, and
    // is told no private name (ADR-044).
    let agent = skwir_core::permissions::agent_call();
    let mut check = agent
        .as_ref()
        .map(skwir_core::permissions::Privacy::checker);
    if check
        .as_mut()
        .is_some_and(|check| check.admits(&folder).is_err())
    {
        return Vec::new();
    }
    let resolved = complete::folders(app, &folder, false, cancel);
    let (found, _) = complete::rank(&resolved.folders, typed, false);
    found
        .into_iter()
        .filter(|m| {
            check.as_mut().is_none_or(|check| {
                let folder = &resolved.folders[m.folder];
                !check.holds(&folder.path.join(&folder.names[m.index].exact))
            })
        })
        .enumerate()
        .map(|(rank, m)| {
            let folder = &resolved.folders[m.folder];
            let name = &folder.names[m.index];
            let path = folder.path.join(&name.exact);
            let run = if name.dir {
                serde_json::json!({ "location": PathArg::from(path.clone()), "pane": pane })
            } else {
                serde_json::json!({
                    "location": PathArg::from(folder.path.clone()),
                    "select": PathArg::from(PathBuf::from(&name.exact)),
                    "pane": pane,
                })
            };
            // A name and a folder drawn alone, their controls shown.
            let mut row = Suggestion::new(Section::Go, Words::name_alone(name.text.clone()))
                .detail(Words::name_alone(complete::written(
                    &folder.path,
                    text,
                    home.as_deref(),
                )))
                .icon(if name.dir { "folder" } else { "open" })
                .rank(i32::try_from(rank).unwrap_or(i32::MAX))
                .runs(Invocation::with_args("navigate", &run));
            let sep = complete::separator_of(text);
            row.completion = Some(format!(
                "{dir}{}{}",
                name.text,
                if name.dir {
                    sep.to_string()
                } else {
                    String::new()
                }
            ));
            if name.dir {
                row.scope = Some(Location::from_path(&path));
            }
            row
        })
        .collect()
}

/// What a scope is called on its token and in the rows, as the window
/// says it: the root of the file system is the whole disk.
pub fn scope_name(app: &skwir_core::App, scope: &Location) -> String {
    scope_words(app, scope).say()
}

/// What a scope is called, as words other words hold.
fn scope_words(app: &skwir_core::App, scope: &Location) -> Words {
    match scope.path() {
        Some(path) if path.parent().is_none() => words!(
            omnibox_whole_disk = "Whole disk",
            note = "Where a search looks, the root of the file system: every folder."
        ),
        _ => app.location_title(scope),
    }
}

/// The glyph a scope's token and row wear.
fn scope_glyph(app: &skwir_core::App, scope: &Location) -> &'static str {
    match scope.path() {
        Some(path) if path.parent().is_none() => "layers",
        Some(path) if Some(path.clone()) == home() => "home",
        _ => crate::trail::glyph(app, scope),
    }
}

/// Whether a move goes down the list (Down, Page Down, End).
/// The row the arrows land on: `mv` from `from` among `rows` (nothing
/// highlighted yet: Down reaches the first, Up the last), passing over the
/// rows that only say something (`Row::says_only`) on the way the keys
/// went, round the ends as a step goes; a page, the first or the last
/// turns back at an end. `None` where every row only says.
fn landing(rows: &[Row], from: Option<usize>, mv: crate::modal::ListMove) -> Option<usize> {
    use crate::modal::ListMove;
    let count = rows.len();
    if count == 0 {
        return None;
    }
    let at = match from {
        Some(at) => mv.from(at, count),
        None if forward(mv) => 0,
        None => count - 1,
    };
    let takes = |i: &usize| !rows[*i].says_only();
    let down = match mv {
        ListMove::By(delta) | ListMove::Page(delta) => delta >= 0,
        ListMove::First => true,
        ListMove::Last => false,
    };
    match (mv, down) {
        (ListMove::By(_), true) => (0..count).map(|k| (at + k) % count).find(takes),
        (ListMove::By(_), false) => (0..count).map(|k| (at + count - k) % count).find(takes),
        (_, true) => (at..count).chain((0..at).rev()).find(takes),
        (_, false) => (0..=at).rev().chain(at + 1..count).find(takes),
    }
}

fn forward(mv: crate::modal::ListMove) -> bool {
    use crate::modal::ListMove;
    match mv {
        ListMove::By(delta) | ListMove::Page(delta) => delta > 0,
        ListMove::Last => true,
        ListMove::First => false,
    }
}

/// How the sources' spans are drawn in the field.
fn paint(kind: SpanKind, theme: &Theme) -> Option<Paint> {
    match kind {
        SpanKind::Word => None,
        SpanKind::Key => Some(Paint {
            color: Some(theme.accent_text),
            ..Paint::default()
        }),
        SpanKind::Value => Some(Paint {
            background: Some(theme.term),
            ..Paint::default()
        }),
        SpanKind::Operator => Some(Paint {
            color: Some(theme.text_muted),
            ..Paint::default()
        }),
        SpanKind::Error => Some(Paint {
            wavy: Some(theme.error),
            ..Paint::default()
        }),
    }
}

impl Shell {
    /// Whether `text` names a location rather than words to look for: a
    /// path, or a scheme a provider opens (`query:`, `shelf:`; `kind:` is
    /// a word of the query language).
    fn names_location(&self, text: &str) -> bool {
        complete::is_path(text) || scheme_of(text).is_some_and(|s| self.app.provider(s).is_some())
    }

    /// What the text is, as the sources are told: what the field takes
    /// while F1 asked it (`Omni::reference`).
    pub(crate) fn typed_of(&self, text: &str, edited: bool) -> Typed {
        if self.ui().omni.as_ref().is_some_and(|o| o.reference) {
            return Typed::Help;
        }
        typed_for(&self.app, text, edited)
    }

    /// F1 in the field: the card says what the field takes, whole, the
    /// text kept, the keyboard staying in the field (ADR-137); F1 again
    /// shows the keys here.
    pub(crate) fn omnibox_reference(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        if omni.reference {
            return self.toggle_shortcuts(window, cx);
        }
        self.omnibox_reference_on(true, window, cx);
    }

    /// The `?` inside the field: what it takes in the card, or the card
    /// back to what the text goes on with.
    pub(crate) fn omnibox_reference_toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = self.ui().omni.as_ref().is_some_and(|o| !o.reference);
        self.omnibox_reference_on(on, window, cx);
    }

    /// Whether the card says what the field takes (`on`), or what the text
    /// goes on with.
    fn omnibox_reference_on(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        if omni.reference == on {
            return;
        }
        omni.reference = on;
        omni.scopes = false;
        omni.token = false;
        omni.highlighted = None;
        omni.chosen = false;
        omni.held = None;
        self.answer_reference_switch(on, window, cx);
        self.refresh_rows(cx);
        cx.notify();
    }

    /// The card's rows as it says what the field takes (`on`), or goes back
    /// to what the text goes on with, in the same frame, so it never
    /// empties between the two: what the field takes is answered here (the
    /// sources that say it read nothing), and what showed before is kept
    /// for the way back, the text unchanged; asked anew only when nothing
    /// was kept.
    fn answer_reference_switch(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let ask = self.ask_now(cx);
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        // What was asked before answers the other way: no longer wanted.
        if let Some((_, before)) = omni.asked.take() {
            before.cancel();
        }
        if on {
            // Kept whole only: a source still to answer would be missing
            // on the way back.
            let answers = std::mem::take(&mut omni.answers);
            omni.kept = omni.waiting.is_empty().then_some(answers);
            omni.asked = Some((ask.clone(), CancelToken::new()));
            self.answer_here(&ask);
        } else if let Some(kept) = omni.kept.take().filter(|kept| {
            kept.iter()
                .all(|(_, asked, _)| asked.0 == ask.text && asked.1 == ask.scope)
        }) {
            omni.answers = kept;
            omni.waiting.clear();
            omni.asked = Some((ask, CancelToken::new()));
        } else {
            self.ask_suggestions(window, cx);
        }
    }

    /// Give the active pane's field the keyboard, as `how` says, with
    /// `text` to start from. A pane showing a search edits that search,
    /// its root as the scope (Ctrl+J starts anew); this folder only
    /// (Ctrl+Shift+F), the folder it looks in shows, filtered by its words.
    /// With the field already typed in, Ctrl+F makes the folder or place
    /// highlighted the scope, else words look below the folder; Ctrl+Shift+F
    /// brings them back to the folder alone. `text`, a command's (an agent's,
    /// a script's), is held as a paste would be (`input::held`).
    pub fn omnibox_begin(
        &mut self,
        how: Begin,
        text: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.map(crate::input::held);
        if matches!(how, Begin::Search | Begin::Filter)
            && text.is_none()
            && self.ui().omni.is_some()
            && self.ui().address.read(cx).is_focused(window)
        {
            if how == Begin::Search && self.scope_from_highlight(window, cx) {
                return;
            }
            let depth = if how == Begin::Search {
                Depth::Below
            } else {
                Depth::Here
            };
            return self.set_depth(depth, window, cx);
        }
        let pane = self.pane;
        let chips = &self.ui().chips;
        let shown_dir = self.app.pane_dir(pane).ok();
        let over_search = !chips.chips.is_empty();
        // Where words filter: the folder shown, or the one a search looks
        // in (the place it lists).
        let folder = if over_search {
            Some(
                chips
                    .within
                    .clone()
                    .unwrap_or_else(|| Location::from_path(&chips.root)),
            )
        } else {
            self.app.pane_location(pane)
        };
        // A place with depths (a tag's, ADR-108), shown or searched: its
        // words filter it, as deep as it is shown, or searched within;
        // Ctrl+F (`ui.search`) over it goes with everything within it.
        // Any other way in keeps the depth it is shown at (searched at,
        // over a search of it).
        let depths = folder.as_ref().and_then(|l| self.app.depths(l));
        let depth = match &depths {
            Some(depths)
                if (how == Begin::Search && !over_search)
                    || folder.as_ref() == Some(&depths.below) =>
            {
                Depth::Below
            }
            // Over a search, words are its, looking where it looks, but
            // for Ctrl+Shift+F's folder alone.
            None if how == Begin::Search || (over_search && how != Begin::Filter) => Depth::Below,
            Some(_) | None => Depth::Here,
        };
        // A search's words over the folder alone filter it at once.
        let filters_search = how == Begin::Filter && over_search;
        let (scope, initial, select) = if over_search && how != Begin::Jump {
            let given = text.is_some();
            (
                Some(
                    chips
                        .within
                        .clone()
                        .unwrap_or_else(|| Location::from_path(&chips.root)),
                ),
                text.unwrap_or_else(|| chips.text.clone()),
                !given,
            )
        } else {
            match how {
                // A folder filtered: its words, to edit, as deep as asked.
                Begin::Search | Begin::Filter => (
                    shown_dir.as_ref().map(Location::from_path).or_else(|| {
                        self.app
                            .pane_location(pane)
                            .filter(|l| self.app.searchable(l))
                    }),
                    text.or_else(|| {
                        self.app
                            .workspace
                            .read()
                            .pane(pane)
                            .and_then(|p| p.filter().map(str::to_owned))
                    })
                    .unwrap_or_default(),
                    false,
                ),
                Begin::Path => (
                    None,
                    text.unwrap_or_else(|| self.ui().address_shown.clone()),
                    true,
                ),
                Begin::Jump => (None, text.unwrap_or_default(), false),
            }
        };
        let given = !initial.is_empty() && !select;
        // The text holds the lens where it is the filter's or the search's
        // words; begun on a path or on nothing, the lens is kept beside it.
        let holds_lens =
            matches!(how, Begin::Search | Begin::Filter) || (how == Begin::Path && over_search);
        let before = {
            let ws = self.app.workspace.read();
            let p = ws.pane(pane);
            Before {
                location: p.and_then(|p| p.location().cloned()),
                folder,
                filter: p.and_then(|p| p.filter().map(str::to_owned)),
                kept: p
                    .and_then(|p| p.lens())
                    .filter(|_| !holds_lens)
                    .map(|l| l.words.to_string()),
                depths,
            }
        };
        let mut omni = Omni::default();
        omni.list = self.ui().card_rows.clone();
        omni.scope = scope;
        omni.edited = given || (filters_search && !initial.is_empty());
        omni.depth = depth;
        omni.before = Some(before);
        self.ui_mut().omni = Some(omni);
        let placeholder = self.placeholder();
        let address = self.ui().address.clone();
        address.update(cx, |input, cx| {
            input.send_start(true);
            input.set_placeholder(placeholder, cx);
            input.set_text(initial, cx);
            input.set_hint(None, cx);
            if select {
                input.select_all_now(cx);
            }
            input.focus(window, cx);
        });
        // A place with depths shows the one asked for, its words filtering
        // it (over a search of it, once they are edited); over a search,
        // the folder alone shows the folder it looks in.
        if !over_search || filters_search {
            match self.place_depths() {
                Some(depths) => self.show_depth(depth, &depths, cx),
                None if filters_search => self.show_here(cx),
                None => {}
            }
        }
        if given || filters_search {
            self.omnibox_changed_keep_edit(window, cx);
        } else {
            self.ask_suggestions(window, cx);
            self.refresh_rows(cx);
        }
        cx.notify();
    }

    /// How deep words look changed, or is asked to (Ctrl+F, Ctrl+Shift+F,
    /// the switch on the card): the scope says where, the pane shows what
    /// the words keep there, the words kept.
    pub(crate) fn set_depth(&mut self, depth: Depth, window: &mut Window, cx: &mut Context<Self>) {
        let shown_dir = self.app.pane_dir(self.pane).ok().map(Location::from_path);
        let typed = !self.omni_text(cx).trim().is_empty();
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        omni.depth = depth;
        // Words given, switched: they are what is looked for.
        omni.edited |= typed;
        omni.token = false;
        omni.scopes = false;
        let folder = omni.before.as_ref().and_then(|b| b.folder.clone());
        match depth {
            // The folder alone: the token names it, as it did.
            Depth::Here if omni.scope.is_some() => omni.scope = folder,
            Depth::Below if omni.scope.is_none() => omni.scope = shown_dir.or(folder),
            Depth::Here | Depth::Below => {}
        }
        // A place with depths (a tag's, ADR-108) shows the depth asked
        // for, its words filtering it there as here.
        if let Some(depths) = self.place_depths() {
            self.show_depth(depth, &depths, cx);
        } else if depth == Depth::Here {
            self.show_here(cx);
        }
        let placeholder = self.placeholder();
        let address = self.ui().address.clone();
        address.update(cx, |input, cx| input.set_placeholder(placeholder, cx));
        self.omnibox_changed_keep_edit(window, cx);
        // A switch is asked for: what it shows comes now, not after a pause.
        if depth == Depth::Below && self.place_depths().is_none() {
            self.show_live(window, cx);
        }
    }

    /// The depths of the place the field began over (a tag's, ADR-108),
    /// while its words look there (no scope, or one of its depths): the
    /// switch shows one or the other instead of searching below.
    pub(crate) fn place_depths(&self) -> Option<skwir_core::location::Depths> {
        let omni = self.ui().omni.as_ref()?;
        let depths = omni.before.as_ref()?.depths.clone()?;
        match &omni.scope {
            Some(scope) if self.depth_of(scope, &depths).is_none() => None,
            _ => Some(depths),
        }
    }

    /// Which of a place's `depths` `location` is, however it is written:
    /// its provider answers the location asked among its depths and the
    /// other as it writes it (`LocationProvider::depths`), so another
    /// spelling of the place shares one of them. `None`: another place.
    fn depth_of(
        &self,
        location: &Location,
        depths: &skwir_core::location::Depths,
    ) -> Option<Depth> {
        if *location == depths.here {
            return Some(Depth::Here);
        }
        if *location == depths.below {
            return Some(Depth::Below);
        }
        let its = self.app.depths(location)?;
        (its.here == depths.here || its.below == depths.below).then(|| {
            if *location == its.below {
                Depth::Below
            } else {
                Depth::Here
            }
        })
    }

    /// Whether words filter what the pane shows, at each key: over the
    /// folder alone, or a place with depths at either (ADR-108); else
    /// they search below the folder.
    pub(crate) fn filters_here(&self) -> bool {
        self.place_depths().is_some()
            || self
                .ui()
                .omni
                .as_ref()
                .is_none_or(|o| o.depth == Depth::Here)
    }

    /// Show `depth` of a place with depths in place of the field's step,
    /// the token naming it. The words are filtered there by the caller.
    fn show_depth(
        &mut self,
        depth: Depth,
        depths: &skwir_core::location::Depths,
        cx: &mut Context<Self>,
    ) {
        let target = match depth {
            Depth::Here => depths.here.clone(),
            Depth::Below => depths.below.clone(),
        };
        if let Some(omni) = self.ui_mut().omni.as_mut()
            && omni.scope.is_some()
        {
            omni.scope = Some(target.clone());
        }
        self.show_in_place(&target, cx);
    }

    /// The words look in the folder alone: it shows, the search shown as
    /// they were typed taken back, or, over a search, the folder it looks
    /// in shown in place of the field's step.
    fn show_here(&mut self, cx: &mut Context<Self>) {
        let folder = self
            .ui()
            .omni
            .as_ref()
            .and_then(|o| o.before.as_ref())
            .and_then(|b| b.folder.clone());
        if let Some(folder) = folder {
            self.show_in_place(&folder, cx);
        }
    }

    /// Show `target` in place of the field's own step, taken once; what
    /// the pane showed when the field began is shown by taking that step
    /// back. What showed as typed goes, and what waits to show.
    fn show_in_place(&mut self, target: &Location, cx: &mut Context<Self>) {
        let pane = self.pane;
        let own = self.own_step();
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        omni.pending = None;
        omni.shown = None;
        let began = omni.before.as_ref().and_then(|b| b.location.clone());
        if self.app.pane_location(pane).as_ref() == Some(target) {
            return;
        }
        if own && began.as_ref() == Some(target) {
            self.take_back(cx);
            return;
        }
        self.step(cx);
        if let Err(error) = self.app.navigate_in_place(pane, target) {
            tracing::warn!("address: {error:#}");
        }
        self.mark_step();
    }

    /// Whether the pane shows the field's own step: one it took, at the
    /// place in the history it took it, still showing what the field put
    /// there.
    fn own_step(&self) -> bool {
        let step = self.ui().omni.as_ref().and_then(|o| o.step.clone());
        step.is_some_and(|step| self.pane_step() == Some(step))
    }

    /// The step of its history the pane shows, and what it shows there.
    fn pane_step(&self) -> Option<(usize, Location)> {
        let ws = self.app.workspace.read();
        let p = ws.pane(self.pane)?;
        Some((p.history_pos, p.location()?.clone()))
    }

    /// The field takes a step of the pane's history of its own, once: what
    /// it shows goes in its place, and Escape takes it back. A step it took
    /// that the pane left by other means is the pane's: another is taken.
    fn step(&mut self, _cx: &mut Context<Self>) {
        if self.own_step() {
            return;
        }
        let pane = self.pane;
        if let Err(error) = self.app.step_here(pane) {
            tracing::warn!("address: {error:#}");
        }
        self.mark_step();
    }

    /// What the pane shows now is the field's step (shown in place of it).
    fn mark_step(&mut self) {
        let shown = self.pane_step();
        if let Some(omni) = self.ui_mut().omni.as_mut() {
            omni.step = shown;
        }
    }

    /// The field's own step taken back: the pane shows what it showed when
    /// the field took the keyboard; its filter is put back by the caller
    /// (`put_back`). A step the pane left by other means stays its own.
    fn take_back(&mut self, cx: &mut Context<Self>) {
        let pane = self.pane;
        let own = self.own_step();
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        omni.pending = None;
        omni.shown = None;
        if omni.step.take().is_none() || !own {
            return;
        }
        if let Err(error) = self.app.take_step_back(pane) {
            tracing::warn!("address: {error:#}");
        }
        cx.notify();
    }

    /// Put back the filter the pane had when the field began (`before`),
    /// where it shows what it showed then (the field's step taken back
    /// first): a pane gone elsewhere by other means keeps its own. A field
    /// that knew nothing of before lets go of what was typed.
    fn put_back(&mut self, before: Option<(Option<String>, Option<Location>)>) {
        match before {
            Some((filter, began)) => {
                if self.app.pane_location(self.pane) == began {
                    self.set_filter(filter.as_deref());
                }
            }
            None => self.set_filter(None),
        }
    }

    /// The filter the pane had when the field began, and what it showed.
    fn before_filter(&self) -> Option<(Option<String>, Option<Location>)> {
        let before = self.ui().omni.as_ref()?.before.as_ref()?;
        Some((before.filter.clone(), before.location.clone()))
    }

    /// Words looking below the folder: what they find is shown once the
    /// pause after the last key is over, the search waiting before
    /// dropped; none typed, what was shown before.
    fn schedule_live(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pane = self.pane;
        // What the pane shows now: shown another way since (a place
        // clicked, Back), it is not the field's to replace.
        let shown = self.app.pane_location(pane);
        // Words filtering what is shown (a place with depths at either)
        // never search as typed.
        let filters = self.filters_here();
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        omni.pending = None;
        if filters {
            return;
        }
        let task = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(LIVE_PAUSE).await;
            this.update_in(cx, |shell, window, cx| {
                // Still typed in, in a pane of the tab shown, showing what
                // it showed.
                if shell
                    .panes
                    .iter()
                    .any(|ui| ui.id == pane && ui.omni.is_some())
                    && shell.app.pane_location(pane) == shown
                {
                    shell.with_pane(pane, |shell| shell.show_live(window, cx));
                }
            })
            .ok();
        });
        if let Some(omni) = self.ui_mut().omni.as_mut() {
            omni.pending = Some(task);
        }
    }

    /// Show the search of the words typed, as typed (`Suggestion::live`):
    /// in place of the field's step. Words whose search waits for Enter
    /// leave the pane as it is; no words, what it showed before.
    fn show_live(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        // Words filtering what is shown (a place with depths at either,
        // ADR-108) show no search.
        if self.filters_here() {
            return;
        }
        let raw = self.omni_text(cx);
        let words = raw.trim().to_owned();
        let pane = self.pane;
        let over_search = self
            .app
            .pane_location(pane)
            .is_some_and(|l| self.app.is_search(&l));
        let typed = self.typed_of(&raw, true);
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        omni.pending = None;
        let searched = (words, omni.scope.clone());
        if omni.shown.as_ref() == Some(&searched) {
            return;
        }
        if searched.0.is_empty() || typed != Typed::Words {
            return self.take_back(cx);
        }
        // A search's words as they were given: it is what shows.
        if !omni.edited && over_search {
            omni.shown = Some(searched);
            return;
        }
        let Some(live) = self.run_row(&raw, cx).and_then(|row| row.live) else {
            return;
        };
        self.step(cx);
        // Dispatched directly, as the filter is: what is typed is not traced.
        match self.app.dispatch(&live) {
            Ok(_) => {
                self.mark_step();
                if let Some(omni) = self.ui_mut().omni.as_mut() {
                    omni.shown = Some(searched);
                }
            }
            Err(error) => tracing::warn!("{}: {error:#}", live.name),
        }
        cx.notify();
    }

    /// The row that says what Enter runs with the words `raw` (the search,
    /// or why it cannot run): from an answer to them, else asked now.
    fn run_row(&mut self, raw: &str, cx: &mut Context<Self>) -> Option<Suggestion> {
        if !self.has_fresh_run(raw) {
            let mut ask = self.ask_now(cx);
            raw.clone_into(&mut ask.text);
            ask.caret = raw.len();
            ask.typed = self.typed_of(raw, true);
            self.answer_here(&ask);
        }
        let omni = self.ui().omni.as_ref()?;
        omni.answers
            .iter()
            .filter(|(_, (asked, scope), _)| asked == raw && *scope == omni.scope)
            .flat_map(|(.., answer)| answer.rows.iter())
            .find(|row| row.section == Section::Run)
            .cloned()
    }

    /// What the empty field says: where words search, or what it takes.
    fn placeholder(&self) -> Words {
        let here = self.filters_here();
        match self.ui().omni.as_ref().and_then(|o| o.scope.as_ref()) {
            Some(scope) if here => words!(
                omnibox_placeholder_filter = "Filter { $scope }, or type a path",
                scope = scope_words(&self.app, scope),
                note = "The empty address field, while words filter a place; scope: the place (a folder's name)."
            ),
            Some(scope) => words!(
                omnibox_placeholder_search = "Search { $scope } and below, or type a path",
                scope = scope_words(&self.app, scope),
                note = "The empty address field, while words search a place and its folders; scope: the place."
            ),
            None if here => words!(
                omnibox_placeholder_filter_any = "A path, a place, or words to filter",
                note = "The empty address field: what it takes."
            ),
            None => words!(
                omnibox_placeholder_search_any = "A path, a place, or words to search",
                note = "The empty address field: what it takes."
            ),
        }
    }

    /// Ctrl+F in the field on a highlighted folder or place: it becomes
    /// the scope, words looking below it, the text cleared for them.
    /// Whether one was highlighted.
    fn scope_from_highlight(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let row = self
            .ui()
            .omni
            .as_ref()
            .and_then(|o| o.highlighted.and_then(|i| o.rows.get(i)))
            .and_then(|row| row.scope(&self.app));
        let Some(scope) = row else {
            return false;
        };
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return false;
        };
        omni.scope = Some(scope);
        omni.token = false;
        omni.scopes = false;
        self.scope_changed(true, window, cx);
        true
    }

    /// The scope changed: the placeholder says it, the text is cleared when
    /// `clear` (a scope chosen for words still to type), and the sources
    /// are asked again.
    fn scope_changed(&mut self, clear: bool, window: &mut Window, cx: &mut Context<Self>) {
        let typed = !clear && !self.omni_text(cx).trim().is_empty();
        // A place with depths (ADR-108), its own or none: the depth it is,
        // or the one shown, as the other ways in keep it.
        let depths = self.place_depths();
        let at = self
            .ui()
            .omni
            .as_ref()
            .and_then(|o| o.scope.as_ref())
            .zip(depths.as_ref())
            .and_then(|(scope, depths)| self.depth_of(scope, depths));
        // Another place than the one words filter is searched; no scope,
        // words filter the folder shown.
        if let Some(omni) = self.ui_mut().omni.as_mut() {
            // Words given (a search's), looked for elsewhere: they are what
            // is looked for, as a switch makes them.
            omni.edited |= typed;
            let folder = omni.before.as_ref().and_then(|b| b.folder.clone());
            omni.depth = match &omni.scope {
                _ if depths.is_some() => at.unwrap_or(omni.depth),
                None => Depth::Here,
                Some(scope) if Some(scope) != folder.as_ref() => Depth::Below,
                Some(_) => omni.depth,
            };
        }
        let depth = self.ui().omni.as_ref().map_or(Depth::Here, |o| o.depth);
        match depths {
            Some(depths) => self.show_depth(depth, &depths, cx),
            None if depth == Depth::Here => self.show_here(cx),
            None => {}
        }
        let placeholder = self.placeholder();
        let address = self.ui().address.clone();
        address.update(cx, |input, cx| {
            input.set_placeholder(placeholder, cx);
            if clear {
                input.set_text("", cx);
            }
        });
        if clear && let Some(omni) = self.ui_mut().omni.as_mut() {
            omni.edited = false;
        }
        self.omnibox_changed_keep_edit(window, cx);
        // The words searched in another scope: what they find there shows
        // now, as a switch's does, never the last scope's.
        if typed
            && self
                .ui()
                .omni
                .as_ref()
                .is_some_and(|o| o.depth == Depth::Below)
        {
            self.show_live(window, cx);
        }
    }

    /// The field's text changed: the dropdown follows, the folder typed is
    /// read, the sources are asked, and `>` goes to the palette.
    pub fn omnibox_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(omni) = self.ui_mut().omni.as_mut() {
            omni.edited = true;
        }
        self.omnibox_changed_keep_edit(window, cx);
    }

    fn omnibox_changed_keep_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // What a row of the reference wrote, or a key: the rows go on with
        // the text again, asked anew for it.
        if let Some(omni) = self.ui_mut().omni.as_mut() {
            omni.reference = false;
            omni.kept = None;
        }
        let text = self.omni_text(cx);
        if let Some(rest) = text.strip_prefix('>') {
            let rest = rest.trim_start().to_owned();
            self.omnibox_cancel(window, cx);
            self.open_palette(window, cx);
            if let Some(palette) = &self.palette {
                palette
                    .input
                    .update(cx, |input, cx| input.set_text(rest, cx));
            }
            return;
        }
        let edited = self.ui().omni.as_ref().is_some_and(|o| o.edited);
        let typed = self.typed_of(&text, edited);
        let words = text.trim().to_owned();
        // Over a search of a place with depths, words edited filter the
        // place again, as deep as chosen (ADR-108).
        if edited
            && typed == Typed::Words
            && let Some(depths) = self.place_depths()
        {
            let depth = self.ui().omni.as_ref().map_or(Depth::Here, |o| o.depth);
            self.show_depth(depth, &depths, cx);
        }
        self.filter_as_typed(if typed == Typed::Words { &words } else { "" });
        let omni = self.ui_mut().omni.get_or_insert_with(Omni::default);
        omni.highlighted = None;
        omni.chosen = false;
        omni.token = false;
        omni.held = None;
        if typed == Typed::Scope {
            omni.scopes = false;
        }
        self.ask_suggestions(window, cx);
        self.ask_completions(text.trim_start(), window, cx);
        self.refresh_rows(cx);
        self.schedule_live(window, cx);
    }

    /// Words typed over a folder (not a search: its text is the query),
    /// looking in it alone, show only what they keep, at once, in memory
    /// (the core's `filter`, read by the query plugin); looking below it,
    /// they filter nothing, the folder shown as it was.
    fn filter_as_typed(&mut self, words: &str) {
        let pane = self.pane;
        let filters = self
            .app
            .pane_location(pane)
            .is_some_and(|l| !self.app.is_search(&l));
        if !filters {
            return;
        }
        let here = self.filters_here();
        // The lens kept beside the words, they after it (ADR-107).
        let kept = self.omni_kept().unwrap_or_default();
        let text = format!("{kept} {words}");
        let text = text.trim();
        // Looking below it, the words filter nothing: the folder shows as
        // it did when the field began (its lens with it) until the search
        // as typed takes its place.
        let before = self
            .ui()
            .omni
            .as_ref()
            .and_then(|o| o.before.as_ref())
            .and_then(|b| b.filter.clone());
        let wanted = if here {
            (!text.is_empty()).then_some(text)
        } else {
            before.as_deref()
        };
        let current = self
            .app
            .workspace
            .read()
            .pane(pane)
            .and_then(|p| p.filter().map(str::to_owned));
        // A filter that reads the files' metadata has it asked for by
        // Quick filters' count, the one asker (`quick_filters.rs`).
        if current.as_deref() != wanted {
            self.set_filter(wanted);
        }
    }

    /// Show only what `text` keeps of the active pane, or all. Dispatched
    /// directly: what is typed is not traced.
    pub(crate) fn set_filter(&mut self, text: Option<&str>) {
        let pane = self.pane;
        if let Err(error) = self.app.dispatch(&Invocation::with_args(
            "filter",
            &serde_json::json!({ "text": text, "pane": pane }),
        )) {
            tracing::warn!("filter: {error:#}");
        }
    }

    /// What the sources are asked for the field's text as it is.
    /// The words of the pane's lens the field keeps beside its text: begun
    /// without them (Ctrl+L, Ctrl+J), words typed add to the lens.
    fn omni_kept(&self) -> Option<String> {
        self.ui()
            .omni
            .as_ref()
            .and_then(|o| o.before.as_ref())
            .and_then(|b| b.kept.clone())
    }

    fn ask_now(&self, cx: &gpui::App) -> Ask {
        let text = self.omni_text(cx);
        let input = self.ui().address.read(cx);
        let caret = input.caret().min(text.len());
        let omni = self.ui().omni.as_ref();
        let edited = omni.is_some_and(|o| o.edited);
        Ask {
            typed: self.typed_of(&text, edited),
            text,
            caret,
            scope: omni.and_then(|o| o.scope.clone()),
            shown: self.app.pane_location(self.pane),
            dir: self.app.pane_dir(self.pane).ok(),
            pane: Some(self.pane),
            lens: self.omni_kept(),
        }
    }

    /// Ask every source that answers what the text is, each in a job of its
    /// own in its lane; the jobs asked before stop. An answer is kept by
    /// source when it comes, and the rows are made again.
    fn ask_suggestions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ask = self.ask_now(cx);
        let pane = self.pane;
        let cancel = self.app.lifetime().child();
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        if let Some((_, before)) = omni.asked.take() {
            before.cancel();
        }
        omni.asked = Some((ask.clone(), cancel.clone()));
        let sources: Vec<_> = self
            .app
            .registry
            .suggesters
            .all()
            .into_iter()
            .filter(|s| s.0.answers(&ask))
            .collect();
        // A source no longer answering what is typed leaves nothing behind;
        // the others' rows stay until their answers come.
        let answering: Vec<String> = sources.iter().map(|s| s.0.id().to_owned()).collect();
        if let Some(omni) = self.ui_mut().omni.as_mut() {
            omni.answers.retain(|(id, ..)| answering.contains(id));
            omni.waiting = answering;
        }
        for source in sources {
            let id = source.0.id().to_owned();
            let lane = source.0.lane(&ask);
            let app = Arc::clone(&self.app);
            let asked = ask.clone();
            let stop = cancel.child();
            let worker_stop = stop.clone();
            let superseded = stop.clone();
            let answered = (ask.text.clone(), ask.scope.clone());
            self.off_thread_until(
                lane,
                "address-suggest",
                stop,
                move || source.0.suggest(&app, &asked, &worker_stop),
                move |shell, answer, _, cx| {
                    let Some(omni) = shell.pane_ui_mut(pane).and_then(|ui| ui.omni.as_mut()) else {
                        return;
                    };
                    // Asked for a text since moved on, or asked anew for
                    // it (F1 asking what the field takes of the same text,
                    // `answer_reference_switch`): the next answer is what
                    // counts, though this one was sent before it stopped.
                    if superseded.is_cancelled()
                        || omni.asked.as_ref().is_none_or(|(a, _)| {
                            (a.text.as_str(), &a.scope) != (&*answered.0, &answered.1)
                        })
                    {
                        return;
                    }
                    omni.waiting.retain(|source| *source != id);
                    omni.answers.retain(|(source, ..)| *source != id);
                    omni.answers.push((id, answered, answer));
                    shell.with_pane(pane, |shell| shell.refresh_rows(cx));
                },
                window,
                cx,
            );
        }
    }

    /// The folder a path's folder part typed makes: from where a
    /// completion taken said, else as `complete::resolve` reads it.
    fn typed_folder(&self, dir: &str) -> Option<PathBuf> {
        let omni = self.ui().omni.as_ref();
        let home = home();
        if let Some((taken, path)) = omni.and_then(|o| o.taken.as_ref())
            && let Some(rest) = dir.strip_prefix(taken.as_str())
            && (rest.is_empty() || taken.ends_with(complete::is_separator))
        {
            return complete::resolve(rest, Some(path), home.as_deref());
        }
        let base = self.app.pane_dir(self.pane).ok();
        complete::resolve(dir, base.as_deref(), home.as_deref())
    }

    /// Whether the active pane shows hidden files.
    fn shows_hidden(&self) -> bool {
        self.app
            .workspace
            .read()
            .pane(self.pane)
            .is_some_and(|p| p.sort.show_hidden)
    }

    /// Read what completes `text`, unless it is at hand: the folder a
    /// path's folder part makes, on a worker (a disk may be asleep), the
    /// one read before stopped; or a provider's completions of its text.
    fn ask_completions(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let pane = self.pane;
        if complete::is_path(text) {
            if text == "~" {
                return;
            }
            let (dir, _) = complete::split(text);
            let Some(folder) = self.typed_folder(dir) else {
                return;
            };
            let show_hidden = self.shows_hidden();
            let cancel = self.app.lifetime().child();
            let Some(omni) = self.ui_mut().omni.as_mut() else {
                return;
            };
            if omni.folders.contains_key(&folder) {
                return;
            }
            if let Some((before, _, cancel)) = omni.reading.take() {
                cancel.cancel();
                omni.folders.remove(&before);
            }
            if omni.folders.len() >= FOLDERS_KEPT {
                omni.folders.clear();
            }
            omni.folders.insert(folder.clone(), None);
            omni.reading = Some((folder.clone(), Instant::now(), cancel.clone()));
            let app = Arc::clone(&self.app);
            let asked = folder.clone();
            let stop = cancel.clone();
            self.off_thread_until(
                skwir_core::fs::reach::Reads::path(&folder),
                "address-complete",
                cancel,
                move || complete::folders(&app, &asked, show_hidden, &stop),
                move |shell, resolved, window, cx| {
                    let Some(omni) = shell.pane_ui_mut(pane).and_then(|ui| ui.omni.as_mut()) else {
                        return;
                    };
                    // Forgotten for another folder meanwhile.
                    if !omni.folders.contains_key(&folder) {
                        return;
                    }
                    if omni.reading.as_ref().is_some_and(|(r, ..)| *r == folder) {
                        omni.reading = None;
                    }
                    omni.folders.insert(folder, Some(Arc::new(resolved)));
                    shell.with_pane(pane, |shell| {
                        shell.refresh_rows(cx);
                        shell.release_held(window, cx);
                    });
                },
                window,
                cx,
            );
            // A folder still being read is said, once it takes a moment.
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(READING_SAID).await;
                this.update(cx, |_, cx| cx.notify()).ok();
            })
            .detach();
        } else if let Some(scheme) = scheme_of(text)
            && let Some(provider) = self.app.provider(scheme)
        {
            let rest = text.trim_start()[scheme.len() + 1..].to_owned();
            let cancel = self.app.lifetime().child();
            let Some(omni) = self.ui_mut().omni.as_mut() else {
                return;
            };
            if omni.offered.as_ref().is_some_and(|(t, _)| t == text)
                || omni.offering.as_ref().is_some_and(|(t, _)| t == text)
            {
                return;
            }
            if let Some((_, before)) = omni.offering.take() {
                before.cancel();
            }
            omni.offering = Some((text.to_owned(), cancel.clone()));
            let asked = text.to_owned();
            self.off_thread_until(
                Lane::SHARED,
                "address-complete-place",
                cancel,
                move || provider.complete(&rest),
                move |shell, completions, window, cx| {
                    let Some(omni) = shell.pane_ui_mut(pane).and_then(|ui| ui.omni.as_mut()) else {
                        return;
                    };
                    if omni.offering.as_ref().is_none_or(|(t, _)| *t != asked) {
                        return;
                    }
                    omni.offering = None;
                    omni.offered = Some((asked, completions));
                    shell.with_pane(pane, |shell| {
                        shell.refresh_rows(cx);
                        shell.release_held(window, cx);
                    });
                },
                window,
                cx,
            );
        }
    }

    /// Work out the dropdown's rows for the text as it is, what Tab fills
    /// in, what is drawn after the text and how the text is drawn; the
    /// field is asked to draw. A row the arrows chose stays chosen.
    fn refresh_rows(&mut self, cx: &mut Context<Self>) {
        let text = self.omni_text(cx);
        let (rows, shared) = self.omni_rows(&text);
        let one_shown = self.one_shown(text.trim());
        let typed = self.typed_of(&text, self.ui().omni.as_ref().is_some_and(|o| o.edited));
        let spans = self.fresh_spans(&text);
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        let was = omni.highlighted;
        let kept = omni
            .highlighted
            .filter(|_| omni.chosen)
            .and_then(|i| omni.rows.get(i))
            .map(Row::key);
        // Words show what they keep as typed: Enter keeps it, unless the
        // first row says what Enter does instead (a search that waits for
        // it, or why it cannot run).
        let first = match typed {
            _ if omni.scopes => (!rows.is_empty()).then_some(0),
            Typed::Nothing => None,
            Typed::Words => rows
                .first()
                .filter(|r| r.section() == Section::Run)
                .map(|_| 0),
            _ => (!rows.is_empty()).then_some(0),
        };
        omni.highlighted = match &kept {
            Some(key) => rows.iter().position(|r| r.key() == *key),
            None => first,
        };
        if kept.is_some() && omni.highlighted.is_none() {
            omni.chosen = false;
            omni.highlighted = first;
        }
        let moved = omni.highlighted != was;
        // Rows for another text, scope or list start from their top; rows
        // that came for the same stay where they were scrolled, and the row
        // the arrows chose in view as rows come before it.
        let listed = Some((text.clone(), omni.scope.clone(), omni.scopes));
        if omni.rows != rows || omni.listed != listed {
            let kept = (omni.listed == listed).then(|| omni.list.0.logical_scroll_top());
            omni.pieces = pieces(&rows);
            omni.list
                .0
                .reset_with_uniform_height(omni.pieces.len(), row_height(cx));
            if let Some(top) = kept {
                omni.list.0.scroll_to(top);
            }
            omni.listed = listed;
        }
        omni.rows = rows;
        if let Some(row) = omni.highlighted.filter(|_| omni.chosen && moved) {
            omni.reveal(row);
        }
        omni.shared = shared;
        omni.one_shown = one_shown;
        self.show_rest(cx);
        if let Some(spans) = spans {
            self.draw_spans(&text, spans, cx);
        }
        cx.notify();
    }

    /// The spans a source read in `text`, from an answer to this text; none
    /// once every source answered it without any. `None` while one has
    /// still to answer: the field keeps the spans the edit left standing.
    fn fresh_spans(&self, text: &str) -> Option<Vec<Span>> {
        let omni = self.ui().omni.as_ref()?;
        match omni
            .answers
            .iter()
            .find(|(_, (asked, _), answer)| asked == text && !answer.spans.is_empty())
        {
            Some((.., answer)) => Some(answer.spans.clone()),
            None => omni.answered(text).then(Vec::new),
        }
    }

    /// Draw `text` with `spans`.
    fn draw_spans(&mut self, text: &str, spans: Vec<Span>, cx: &mut Context<Self>) {
        let theme = cx.global::<Theme>().clone();
        let styles = spans
            .into_iter()
            .filter(|s| s.range.end <= text.len())
            .filter_map(|s| paint(s.kind, &theme).map(|p| (s.range, p)))
            .collect();
        let address = self.ui().address.clone();
        address.update(cx, |input, cx| {
            if input.text() == text {
                input.set_styles(styles, cx);
            }
        });
    }

    /// Draw after the text what the highlighted row adds to it.
    fn show_rest(&mut self, cx: &mut Context<Self>) {
        let rest = self
            .ui()
            .omni
            .as_ref()
            .filter(|o| o.edited && !o.scopes)
            .and_then(|o| o.highlighted.and_then(|i| o.rows.get(i)))
            .and_then(Row::rest)
            .map(str::to_owned);
        let address = self.ui().address.clone();
        address.update(cx, |input, cx| input.set_hint(rest, cx));
    }

    /// Words over a folder that leave one name shown: that name's path as
    /// text (from `~` under the home folder), and the path itself.
    fn one_shown(&self, words: &str) -> Option<(String, PathBuf)> {
        if words.is_empty() || self.names_location(words) || !self.ui().chips.chips.is_empty() {
            return None;
        }
        let (name, dir, folder) = {
            let ws = self.app.workspace.read();
            let pane = ws.pane(self.pane)?;
            pane.filter()?;
            let order = pane.order();
            let [id] = order.as_ref() else {
                return None;
            };
            let entry = pane.listing.get(*id)?;
            (entry.name.clone(), entry.is_dir(), pane.location()?.path()?)
        };
        let path = folder.join(name);
        let mut text = complete::written(&path, "~", home().as_deref());
        if dir {
            text.push(std::path::MAIN_SEPARATOR);
        }
        Some((text, path))
    }

    /// Up or Down in the dropdown (`ui.list_move`). On the selected token,
    /// Down lists the scopes.
    pub fn omnibox_move(
        &mut self,
        mv: crate::modal::ListMove,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = self.suggestions().len();
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        omni.held = None;
        if omni.token && forward(mv) {
            omni.token = false;
            omni.scopes = true;
            omni.highlighted = Some(0);
            omni.chosen = true;
            self.refresh_rows(cx);
            return;
        }
        if count > 0 {
            let Some(at) = landing(&omni.rows, omni.highlighted, mv) else {
                return;
            };
            omni.highlighted = Some(at);
            omni.chosen = true;
            omni.reveal(at);
            // The rows passed over were counted as one row each until
            // drawn (a heading, a note are taller): once the frame has drawn
            // and measured those around it, the row is revealed again,
            // where it really ends.
            let pane = self.pane;
            cx.on_next_frame(window, move |shell, _, cx| {
                shell.with_pane(pane, |shell| {
                    if let Some(omni) = shell
                        .ui()
                        .omni
                        .as_ref()
                        .filter(|o| o.highlighted == Some(at))
                    {
                        omni.reveal(at);
                        cx.notify();
                    }
                });
            });
            self.show_rest(cx);
            cx.notify();
        }
    }

    /// Alt+Down (`ui.omnibox_scopes`), a click on the token: list where
    /// words could search, or close the list.
    pub fn omnibox_scopes(&mut self, cx: &mut Context<Self>) {
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return;
        };
        omni.scopes = !omni.scopes;
        omni.token = false;
        omni.chosen = omni.scopes;
        omni.highlighted = omni.scopes.then_some(0);
        self.refresh_rows(cx);
    }

    /// Backspace or Left with the caret at the start (`AtStart`): Left
    /// selects the token, Backspace takes it away (from the token selected
    /// too).
    pub fn omnibox_at_start(&mut self, at: AtStart, window: &mut Window, cx: &mut Context<Self>) {
        let Some(omni) = self.ui_mut().omni.as_mut().filter(|o| o.scope.is_some()) else {
            return;
        };
        match at {
            AtStart::Left => {
                omni.token = true;
                cx.notify();
            }
            AtStart::Backspace => {
                omni.scope = None;
                omni.token = false;
                omni.scopes = false;
                self.scope_changed(false, window, cx);
            }
        }
    }

    /// Tab (`ui.omnibox_complete`): a row chosen with the arrows is taken,
    /// or what is drawn after the text; else words that leave one name
    /// shown become its path; else the part
    /// the names typed share is filled in, else the highlighted completion
    /// is taken, else the first is highlighted. A completion taken writes
    /// the text it makes, as an edit Ctrl+Z takes back: a folder ends with
    /// its separator, and its names are listed in turn. Pressed before
    /// every source answered the text, it asks them first; while the names
    /// a path or a place goes on with are read, it waits for them.
    pub fn omnibox_complete(&mut self, cx: &mut Context<Self>) {
        if self.hold(Held::Complete, cx) {
            return;
        }
        self.settle_rows(cx);
        let text = self.omni_text(cx);
        let Some(omni) = self.ui().omni.as_ref() else {
            return;
        };
        let row = omni.highlighted.and_then(|i| omni.rows.get(i));
        // A row chosen with the arrows is what is meant, and so is what a
        // source draws after the text (the value of a term being typed); a
        // path's names keep ADR-070's order below.
        if let Some(row) = row.filter(|r| {
            r.completion().is_some()
                && (omni.chosen || (matches!(r, Row::Source(_)) && r.rest().is_some()))
        }) {
            let row = row.clone();
            return self.take_row(&row, cx);
        }
        if let Some((written, path)) = omni.one_shown.clone() {
            return self.take_completion(written, Some(path), cx);
        }
        let completions: Vec<usize> = (0..omni.rows.len())
            .filter(|i| omni.rows[*i].completion().is_some())
            .collect();
        let trimmed = text.trim_start();
        if completions.is_empty() && matches!(trimmed, "~" | "." | "..") {
            let written = format!("{trimmed}{}", std::path::MAIN_SEPARATOR);
            return self.take_completion(written, None, cx);
        }
        if let Some(row) = row.filter(|r| r.completion().is_some()) {
            let row = row.clone();
            match omni.shared.clone() {
                Some(shared) => self.take_completion(shared, None, cx),
                None => self.take_row(&row, cx),
            }
            return;
        }
        match completions.as_slice() {
            [] => {}
            [one] => {
                let row = omni.rows[*one].clone();
                self.take_row(&row, cx);
            }
            [first, ..] => {
                if let Some(shared) = omni.shared.clone() {
                    self.take_completion(shared, None, cx);
                } else {
                    let first = *first;
                    if let Some(omni) = self.ui_mut().omni.as_mut() {
                        omni.highlighted = Some(first);
                        omni.chosen = true;
                    }
                    self.show_rest(cx);
                    cx.notify();
                }
            }
        }
    }

    /// Right or End at the end of the text: take what is drawn after it,
    /// the highlighted row's completion.
    pub fn omnibox_take_rest(&mut self, cx: &mut Context<Self>) {
        let row = self
            .ui()
            .omni
            .as_ref()
            .and_then(|o| o.highlighted.and_then(|i| o.rows.get(i)))
            .filter(|r| r.rest().is_some())
            .cloned();
        if let Some(row) = row {
            self.take_row(&row, cx);
        }
    }

    /// Shift+Delete (`ui.omnibox_forget`): the highlighted row is
    /// forgotten where it can be (a recent search), and the sources asked
    /// again.
    pub fn omnibox_forget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let forget = self
            .ui()
            .omni
            .as_ref()
            .and_then(|o| o.highlighted.and_then(|i| o.rows.get(i)))
            .and_then(|r| match r {
                Row::Source(s) => s.forget.clone(),
                _ => None,
            });
        if let Some(forget) = forget {
            if let Err(error) = self.app.dispatch(&forget) {
                tracing::warn!("{}: {error:#}", forget.name);
            }
            self.ask_suggestions(window, cx);
            self.refresh_rows(cx);
        }
    }

    /// Write the completion `row` makes.
    fn take_row(&mut self, row: &Row, cx: &mut Context<Self>) {
        match row {
            Row::Name { text, path, .. } => {
                self.take_completion(text.clone(), Some(path.clone()), cx);
            }
            Row::Offered { text, .. } => self.take_completion(text.clone(), None, cx),
            Row::Source(s) => {
                if let Some(text) = &s.completion {
                    self.take_completion(text.clone(), None, cx);
                }
            }
            _ => {}
        }
    }

    /// Write `text`, a completion, as an edit; `path`, what it names,
    /// kept exactly.
    fn take_completion(&mut self, text: String, path: Option<PathBuf>, cx: &mut Context<Self>) {
        if let Some(omni) = self.ui_mut().omni.as_mut() {
            omni.taken = path.map(|path| (text.clone(), path));
        }
        let address = self.ui().address.clone();
        address.update(cx, |input, cx| input.replace_all(&text, cx));
    }

    /// Enter (the row highlighted), Alt+Enter (`everywhere`: the search in
    /// the home folder) or Shift+Enter (`open`: a file named is opened,
    /// not shown in its folder). Words with no row chosen keep what they
    /// show, and the files take the keyboard (ADR-098): the folder
    /// filtered, or the search below it, run now when it waited for Enter.
    /// Text not edited does what it says: the location shown goes there
    /// again. Pressed before every source answered the text, it asks them
    /// first; while the names a path or a place goes on with are read, it
    /// waits for them: what Enter runs is the text's.
    pub fn omnibox_submit(
        &mut self,
        everywhere: bool,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.hold(Held::Submit { everywhere, open }, cx) {
            return;
        }
        self.settle_rows(cx);
        self.submit_shown(everywhere, open, window, cx);
    }

    /// What Enter does with the rows as they are shown: a row clicked runs
    /// as it reads.
    fn submit_shown(
        &mut self,
        everywhere: bool,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw = self.omni_text(cx);
        let text = raw.trim().to_owned();
        let (edited, highlighted, scoped) =
            self.ui().omni.as_ref().map_or((false, None, false), |o| {
                (o.edited, o.highlighted, o.scope.is_some())
            });
        let here = self.filters_here();
        let typed = self.typed_of(&raw, edited);
        let on_run = highlighted
            .and_then(|i| self.suggestions().get(i))
            .is_some_and(|r| r.section() == Section::Run);
        // Words, or a search's words as given, with nothing chosen but what
        // Enter does.
        let words =
            typed == Typed::Words || (typed == Typed::Nothing && scoped && !text.is_empty());
        if words && (highlighted.is_none() || on_run) && !everywhere && !open {
            // A place with depths is filtered at both: what only a search
            // can tell (what files contain) searches it, as it is shown.
            if let Some(depths) = self.place_depths() {
                if self.filter_waits() {
                    return self.search_place(&raw, &depths, window, cx);
                }
            } else if !here && !self.keep_search(&raw, window, cx) {
                return;
            }
            self.omnibox_end(cx);
            window.focus(&self.ui().focus, cx);
            cx.notify();
            return;
        }
        let rows = self.suggestions().to_vec();
        let chosen = if everywhere {
            // The search Enter runs, hidden while it shows as typed.
            self.run_row(&raw, cx)
                .filter(|s| s.alt.is_some())
                .map(|s| Row::Source(Box::new(s)))
        } else if edited && highlighted.is_none() && typed != Typed::Nothing {
            rows.first().cloned()
        } else {
            highlighted.and_then(|i| rows.get(i)).cloned()
        };
        // A scope chosen, or a row that only writes text, keeps the field;
        // one that only says something takes nothing.
        match &chosen {
            Some(row) if row.says_only() => return,
            Some(Row::Help { example, .. }) => {
                let example = example.clone();
                let address = self.ui().address.clone();
                address.update(cx, |input, cx| input.replace_all(&example, cx));
                return;
            }
            Some(Row::Scope { location, .. }) => {
                let location = location.clone();
                if let Some(omni) = self.ui_mut().omni.as_mut() {
                    omni.scope = Some(location);
                    omni.scopes = false;
                }
                let clear = typed == Typed::Scope;
                return self.scope_changed(clear, window, cx);
            }
            // Words filtering what is shown, a term completed or the words
            // read as terms filter it: Enter writes them, as Tab does.
            Some(Row::Source(s))
                if s.run.is_none()
                    || (here
                        && matches!(s.section, Section::Complete | Section::Reading)
                        && s.completion.is_some()) =>
            {
                if let Some(text) = s.completion.clone() {
                    let address = self.ui().address.clone();
                    address.update(cx, |input, cx| input.replace_all(&text, cx));
                } else {
                    // A search that cannot run says why: its row stays.
                    self.set_status(s.title.clone(), true, cx);
                }
                return;
            }
            _ => {}
        }
        let pane = self.pane;
        let named = complete::is_path(&text)
            .then(|| self.typed_folder(raw.trim_start()))
            .flatten();
        let before = self.before_filter();
        let kept = self.omni_kept();
        // A row goes from what the pane showed: the search shown as typed
        // was the field's, never a step of its own.
        self.take_back(cx);
        self.omnibox_end(cx);
        window.focus(&self.ui().focus, cx);
        match chosen {
            // Nothing typed, nothing chosen: what the text says, the
            // location shown again, with the lens kept beside the text when
            // it began without it (ADR-107: Ctrl+J, Ctrl+L). A row offered
            // before anything is typed (a place one goes to, a tab, a
            // recent search) runs below.
            None | Some(Row::Go) if text.is_empty() => {
                self.set_filter(kept.as_deref());
                let shown = self.ui().address_shown.clone();
                let address = self.ui().address.clone();
                address.update(cx, |input, cx| input.set_text(shown, cx));
            }
            None | Some(Row::Go) => match named {
                Some(path) if open => self.open_path(pane, path, window, cx),
                Some(path) => {
                    self.reveal_path(pane, &path, window, cx);
                }
                // A path read from nothing shown (`../` over a search, a
                // tag, the trash) is never the process's working folder's.
                None if complete::is_path(&text) => {
                    let why = if text.starts_with('~') {
                        words!(omnibox_no_home = "The home folder is not known")
                    } else {
                        words!(
                            omnibox_no_folder =
                                "{ $path } starts from the folder shown, and no folder is shown",
                            path = skwir_core::words::Arg::Path(text.clone()),
                            note = "A path typed in the address that starts from the folder shown (./, ../) where none is (a search, the trash); path: as typed."
                        )
                    };
                    self.set_status(why, true, cx);
                }
                None => self.run(
                    "navigate",
                    serde_json::json!({ "location": text, "pane": pane }),
                    window,
                    cx,
                ),
            },
            Some(Row::Name {
                path, dir: true, ..
            }) => {
                self.run(
                    "navigate",
                    serde_json::json!({ "location": PathArg::from(path), "pane": pane }),
                    window,
                    cx,
                );
            }
            Some(Row::Name {
                path, dir: false, ..
            }) if open => self.open_path(pane, path, window, cx),
            Some(Row::Name { path, .. }) => {
                self.reveal_path(pane, &path, window, cx);
            }
            Some(Row::Offered { location, .. }) => {
                self.run(
                    "navigate",
                    serde_json::json!({ "location": location.arg(), "pane": pane }),
                    window,
                    cx,
                );
            }
            Some(Row::Source(s)) => {
                let run = if everywhere {
                    s.alt.clone()
                } else if open {
                    s.open.clone().or(s.run.clone())
                } else {
                    s.run.clone()
                };
                // It runs over the pane as it was, filtered as it was (as
                // Escape puts it back): the words typed were the field's.
                // A row that goes elsewhere leaves the filter behind.
                self.put_back(before);
                if let Some(run) = run {
                    self.run(&run.name, run.args, window, cx);
                }
            }
            Some(Row::Scope { .. } | Row::Help { .. }) => {}
        }
        cx.notify();
    }

    /// Whether the pane's filter leaves out what only a search can tell
    /// (what files contain, where they were taken).
    fn filter_waits(&self) -> bool {
        self.app
            .workspace
            .read()
            .pane(self.pane)
            .and_then(|p| p.read_filter())
            .is_some_and(|r| !r.waits.is_empty())
    }

    /// Enter on words filtering a place with depths that only a search can
    /// tell (ADR-108): the place is searched as it is shown, from where the
    /// pane was when the field began, filtered as it was.
    fn search_place(
        &mut self,
        raw: &str,
        depths: &skwir_core::location::Depths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self
            .app
            .pane_location(self.pane)
            .filter(|l| self.depth_of(l, depths).is_some());
        if let (Some(omni), Some(shown)) = (self.ui_mut().omni.as_mut(), shown) {
            omni.scope = Some(shown);
        }
        let Some(row) = self.run_row(raw, cx) else {
            return;
        };
        let Some(run) = row.run.clone() else {
            // A search that cannot run says why: the field stays.
            self.set_status(row.title.clone(), true, cx);
            return;
        };
        let before = self.before_filter();
        self.take_back(cx);
        self.omnibox_end(cx);
        window.focus(&self.ui().focus, cx);
        self.put_back(before);
        self.run(&run.name, run.args, window, cx);
        cx.notify();
    }

    /// Enter on words looking below the folder: the search shown as they
    /// were typed is kept, else shown now (or run, when it waited for
    /// Enter), remembered as Enter's searches are. False when it cannot
    /// run: its row says why, and the field stays.
    fn keep_search(&mut self, raw: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(row) = self.run_row(raw, cx) else {
            return true;
        };
        let Some(run) = row.run.clone() else {
            self.set_status(row.title.clone(), true, cx);
            return false;
        };
        let words = raw.trim();
        let pane = self.pane;
        let over_search = self
            .app
            .pane_location(pane)
            .is_some_and(|l| self.app.is_search(&l));
        let Some(omni) = self.ui_mut().omni.as_mut() else {
            return true;
        };
        omni.pending = None;
        let shown = omni
            .shown
            .as_ref()
            .is_some_and(|(shown, scope)| shown == words && *scope == omni.scope)
            || (!omni.edited && over_search);
        if !shown {
            match row.live {
                Some(live) => {
                    self.step(cx);
                    match self.app.dispatch(&live) {
                        Ok(_) => self.mark_step(),
                        Err(error) => tracing::warn!("{}: {error:#}", live.name),
                    }
                }
                // It goes from what the pane showed.
                None => self.take_back(cx),
            }
        }
        // A search the pane shows already stays as it is: it is remembered.
        self.run(&run.name, run.args, window, cx);
        true
    }

    /// Whether an answer to `text`, in the scope as it is, holds what Enter
    /// runs with words.
    fn has_fresh_run(&self, text: &str) -> bool {
        self.ui().omni.as_ref().is_some_and(|o| {
            o.answers.iter().any(|(_, (asked, scope), a)| {
                asked == text
                    && *scope == o.scope
                    && a.rows.iter().any(|r| r.section == Section::Run)
            })
        })
    }

    /// Every source asked `ask` here and now, its answer kept as its job's
    /// would have been: a key pressed before their jobs answered. Sources
    /// answer from memory.
    fn answer_here(&mut self, ask: &Ask) {
        let cancel = CancelToken::new();
        let answers = skwir_core::suggest::each(&self.app, ask, &cancel);
        let asked = (ask.text.clone(), ask.scope.clone());
        if let Some(omni) = self.ui_mut().omni.as_mut() {
            omni.answers = answers
                .into_iter()
                .map(|(id, answer)| (id, asked.clone(), answer))
                .collect();
            omni.waiting.clear();
        }
    }

    /// Make the rows the text's own before a key takes one (Enter, Tab):
    /// while a source has yet to answer the text, they are all asked here
    /// what their jobs were (`answer_here`). The row the arrows chose stays
    /// chosen.
    fn settle_rows(&mut self, cx: &mut Context<Self>) {
        let ask = self.ask_now(cx);
        if self
            .ui()
            .omni
            .as_ref()
            .is_none_or(|omni| omni.answered(&ask.text))
        {
            return;
        }
        self.answer_here(&ask);
        self.refresh_rows(cx);
    }

    /// Whether the names `text` goes on with are still being read, on a
    /// worker: the folder a path's folder part makes, or what a place's
    /// provider completes it with. Enter and Tab choose among them.
    fn completing(&self, text: &str) -> bool {
        let Some(omni) = self.ui().omni.as_ref() else {
            return false;
        };
        let text = text.trim_start();
        match self.typed_of(text, omni.edited) {
            Typed::Path => {
                text != "~"
                    && self
                        .typed_folder(complete::split(text).0)
                        .is_some_and(|folder| matches!(omni.folders.get(&folder), Some(None)))
            }
            Typed::Place => omni
                .offering
                .as_ref()
                .is_some_and(|(asked, _)| asked == text),
            _ => false,
        }
    }

    /// Hold `key` while the names the text goes on with are read: true
    /// when it is held, to be done once they come (`release_held`).
    fn hold(&mut self, key: Held, cx: &mut Context<Self>) -> bool {
        let text = self.omni_text(cx);
        if !self.completing(&text) {
            return false;
        }
        if let Some(omni) = self.ui_mut().omni.as_mut() {
            omni.held = Some(key);
        }
        true
    }

    /// The names the text goes on with came: the key held for them is
    /// done. A Tab that then finds nothing to complete keeps the field.
    fn release_held(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.omni_text(cx);
        if self.completing(&text) {
            return;
        }
        match self
            .ui_mut()
            .omni
            .as_mut()
            .and_then(|omni| omni.held.take())
        {
            Some(Held::Submit { everywhere, open }) => {
                self.omnibox_submit(everywhere, open, window, cx);
            }
            Some(Held::Complete) => self.omnibox_complete(cx),
            None => {}
        }
    }

    /// Shift+Enter on a path: a folder is gone to, a file opened as Enter
    /// opens it in the files (`open`). Whether it is a folder, or there,
    /// is asked on a worker, in its lane, for the pane as it is: shown
    /// elsewhere since, it is left.
    fn open_path(
        &mut self,
        pane: skwir_core::workspace::PaneId,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let asked = path.clone();
        let (cancel, shown) = self.pane_lifetime(pane);
        self.off_thread_until(
            skwir_core::fs::reach::Reads::path(&path),
            "address-open",
            cancel,
            move || std::fs::metadata(&asked).map(|m| m.is_dir()),
            move |shell, is_dir, window, cx| match is_dir {
                _ if shell.app.pane_location(pane) != shown => {}
                Ok(true) => shell.run(
                    "navigate",
                    serde_json::json!({ "location": PathArg::from(path), "pane": pane }),
                    window,
                    cx,
                ),
                Ok(false) => shell.run(
                    "open",
                    serde_json::json!({ "entries": [PathArg::from(path)], "pane": pane }),
                    window,
                    cx,
                ),
                Err(_) => {
                    shell.set_status(
                        words!(
                            omnibox_not_there = "{ $name } is not there",
                            name = Name::of(&path),
                            note =
                                "A path typed in the address names nothing; name: its last part."
                        ),
                        true,
                        cx,
                    );
                }
            },
            window,
            cx,
        );
    }

    /// Pane `pane`'s field lost the keyboard while typed in (a click on a
    /// place or the files, Tab, F6): it lets go. What its words show stays,
    /// as Enter keeps it (the folder filtered, the search shown as typed,
    /// its step kept), the search waiting for the pause is dropped, and the
    /// field shows where the pane is again. A state left behind would act
    /// later on whatever the pane shows by then.
    pub(crate) fn omnibox_left(
        &mut self,
        pane: skwir_core::workspace::PaneId,
        cx: &mut Context<Self>,
    ) {
        let Some(ui) = self.pane_ui_mut(pane) else {
            return;
        };
        if ui.omni.is_none() {
            return;
        }
        // Nothing typed shows nothing of its own: the field's step (a
        // place's other depth Ctrl+F showed) is taken back, as Enter takes
        // it back.
        let nothing = ui.address.read(cx).text().trim().is_empty();
        if nothing {
            self.with_pane(pane, |shell| shell.take_back(cx));
        }
        let Some(ui) = self.pane_ui_mut(pane) else {
            return;
        };
        ui.omni = None;
        let (address, shown) = (ui.address.clone(), ui.address_shown.clone());
        address.update(cx, |input, cx| {
            input.set_hint(None, cx);
            input.set_styles(Vec::new(), cx);
            input.send_start(false);
            input.set_text(shown, cx);
        });
        cx.notify();
    }

    /// Escape: the list of scopes closes; else the pane shows what it
    /// showed when the field took the keyboard, filtered as it was, and the
    /// field shows where it is again, all of it.
    pub fn omnibox_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(omni) = self.ui_mut().omni.as_mut()
            && (omni.scopes || omni.token || omni.reference)
        {
            let asks = omni.reference;
            omni.scopes = false;
            omni.token = false;
            omni.reference = false;
            omni.highlighted = None;
            if asks {
                self.answer_reference_switch(false, window, cx);
            }
            self.refresh_rows(cx);
            return;
        }
        let before = self.before_filter();
        self.take_back(cx);
        self.omnibox_end(cx);
        self.put_back(before);
        let shown = self.ui().address_shown.clone();
        let address = self.ui().address.clone();
        address.update(cx, |input, cx| input.set_text(shown, cx));
        window.focus(&self.ui().focus, cx);
        cx.notify();
    }

    /// The field lets go: what was being read for it stops, nothing more
    /// is drawn after its text.
    fn omnibox_end(&mut self, cx: &mut Context<Self>) {
        self.ui_mut().omni = None;
        let address = self.ui().address.clone();
        address.update(cx, |input, cx| {
            input.set_hint(None, cx);
            input.set_styles(Vec::new(), cx);
            input.send_start(false);
        });
    }

    /// Whether the field's card is drawn: it is typed in and has rows. The
    /// field's text then draws above the card (`address::pane_row`).
    pub fn omnibox_card(&self) -> bool {
        self.ui().omni.is_some() && !self.suggestions().is_empty()
    }

    /// The dropdown's rows for the active pane's text, first the one Enter
    /// runs.
    fn suggestions(&self) -> &[Row] {
        self.ui().omni.as_ref().map_or(&[], |o| o.rows.as_slice())
    }

    /// The active pane's field's text as it is read: a `file://` URI typed
    /// or pasted (from a browser, a terminal's link) as the path it names
    /// here, everything else as written. The field keeps what was typed.
    fn omni_text(&self, cx: &gpui::App) -> String {
        let text = self.ui().address.read(cx).text();
        uri_path(text).unwrap_or_else(|| text.to_owned())
    }

    /// Whether Tab completes the active pane's text (the `completes` key
    /// context): a completion is offered, or words leave one name shown, or
    /// the names a path or a place goes on with are still read (Tab waits
    /// for them); before anything is typed, the row the arrows reached
    /// writes one (a term to add).
    pub fn omnibox_completes(&self, cx: &gpui::App) -> bool {
        let Some(omni) = self.ui().omni.as_ref() else {
            return false;
        };
        if !omni.edited {
            return omni
                .highlighted
                .filter(|_| omni.chosen)
                .and_then(|i| omni.rows.get(i))
                .is_some_and(|r| r.completion().is_some());
        }
        let text = self.omni_text(cx);
        omni.one_shown.is_some()
            || omni.rows.iter().any(|r| r.completion().is_some())
            || matches!(text.trim_start(), "~" | "." | "..")
            || self.completing(&text)
    }

    /// What `text` offers, first what Enter runs, and what Tab fills in.
    fn omni_rows(&self, text: &str) -> (Vec<Row>, Option<String>) {
        let Some(omni) = self.ui().omni.as_ref() else {
            return (Vec::new(), None);
        };
        let typed = self.typed_of(text, omni.edited);
        let scope = omni.scope.clone();
        // The search Enter runs with words is no row while they show what
        // they keep as typed: filtering what is shown, or below it as typed.
        // It is one while it waits for Enter (a place with depths searched
        // for what only a search tells), or cannot run.
        let here = self.filters_here() && !(self.place_depths().is_some() && self.filter_waits());
        let quiet = |r: &Suggestion| {
            typed == Typed::Words
                && r.section == Section::Run
                && !r.error
                && (here || r.live.is_some())
        };
        // Each source's rows, until its answer to this text comes: a key
        // never takes rows away before the next answer, so the card neither
        // closes nor jumps between keys. A row answering an earlier text
        // draws after this one only what it still adds; Enter and Tab ask
        // the sources first (`settle_rows`).
        let sources: Vec<Row> = {
            let fresh = |asked: &(String, Option<Location>)| asked.0 == text && asked.1 == scope;
            let answers = omni.answers.iter().map(|(id, asked, answer)| {
                let keep = fresh(asked);
                let rows = answer
                    .rows
                    .iter()
                    // What the window does not offer (a dialog's, ADR-144)
                    // is not listed: an action named, a tab to go to.
                    .filter(|row| {
                        row.run
                            .as_ref()
                            .is_none_or(|run| self.offers(&run.name, &run.args))
                    })
                    .cloned()
                    .map(|mut row| {
                        if !keep {
                            row.rest = rest_after(&row, text);
                        }
                        row
                    })
                    .collect();
                (
                    id.clone(),
                    Answer {
                        rows,
                        spans: Vec::new(),
                    },
                )
            });
            skwir_core::suggest::merge(answers)
                .rows
                .into_iter()
                .filter(|row| !quiet(row))
                .map(|mut row| {
                    if row.section == Section::Actions && row.keys.is_none() {
                        row.keys = row
                            .run
                            .as_ref()
                            .and_then(|run| self.keys_for(&run.name, &run.args));
                    }
                    Row::Source(Box::new(row))
                })
                .collect()
        };
        if omni.scopes {
            return (self.scope_rows(""), None);
        }
        let typed_text = text.trim_start();
        match typed {
            // Words with no source answering them (the query plugin off,
            // its answer not in yet) offer no "Go to": Enter keeps what
            // they show, as with any words.
            Typed::Nothing | Typed::Words => {
                let mut rows = sources;
                if typed == Typed::Words {
                    rows.extend(self.scheme_rows(text.trim()));
                }
                (rows, None)
            }
            Typed::Scope => {
                let mut rows = self.scope_rows(typed_text.trim_start_matches('@').trim());
                rows.extend(sources);
                (rows, None)
            }
            // What the field takes: its own forms with `?` alone, the
            // sources' after them (the search's whole reference).
            Typed::Help => {
                let mut rows = if text.trim() == "?" {
                    self.help_rows()
                } else {
                    Vec::new()
                };
                rows.extend(sources);
                (rows, None)
            }
            Typed::Path => {
                let (mut rows, shared) = self.path_rows(typed_text);
                rows.extend(sources);
                (rows, shared)
            }
            Typed::Place => {
                let scheme = scheme_of(typed_text).unwrap_or_default();
                let (mut rows, shared) = self.place_rows(typed_text, scheme);
                rows.extend(sources);
                (rows, shared)
            }
        }
    }

    /// What the field takes, each with an example Enter writes: a path, a
    /// place's address (the schemes providers open), a scope, words, a
    /// command. The terms of a search are the query plugin's rows.
    fn help_rows(&self) -> Vec<Row> {
        let home = if cfg!(windows) { "~\\" } else { "~/" };
        // The places the sidebar shows by address first (the trash, Recent,
        // tags), then any other scheme a provider opens.
        let mut schemes: Vec<String> = Vec::new();
        let shown = self
            .app
            .registry
            .places
            .all()
            .into_iter()
            .map(|place| place.location.scheme.to_string());
        let opened = self.app.schemes().into_iter().map(|s| s.to_string());
        for scheme in shown.chain(opened) {
            let address = format!("{scheme}:");
            let location = Location::new(&scheme, "");
            let searches = self
                .app
                .provider(&scheme)
                .is_none_or(|p| p.searches(&location));
            // Of the places the window offers (a dialog's, no Trash).
            let offered = !searches && self.offers_location(&location);
            if scheme != PATH_SCHEME && offered && !schemes.contains(&address) {
                schemes.push(address);
            }
        }
        let mut rows = vec![Row::Help {
            label: format!("{home}   /   ./"),
            detail: words!(
                omnibox_help_path = "A path; Tab completes its names",
                note = "A row of what the address field takes, beside the beginnings of a path (~/ / ./)."
            )
            .say(),
            icon: "folder",
            example: home.into(),
        }];
        if let Some(first) = schemes.first().cloned() {
            rows.push(Row::Help {
                label: schemes
                    .iter()
                    .take(4)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("   "),
                detail: words!(
                    omnibox_help_place = "A place, by its address",
                    note = "A row of what the address field takes, beside addresses of places (trash:, recent:)."
                )
                .say(),
                icon: "open",
                example: first,
            });
        }
        rows.extend([
            Row::Help {
                label: "@".into(),
                detail: words!(
                    omnibox_help_scope = "Where words search: the folder above, home, a tag…",
                    note = "A row of what the address field takes, beside @, which lists where words search."
                )
                .say(),
                icon: "layers",
                example: "@".into(),
            },
            Row::Help {
                label: words!(
                    omnibox_help_words_label = "words",
                    note = "A row of what the address field takes, in place of an example: any words typed."
                )
                .say(),
                detail: words!(
                    omnibox_help_words = "Search where the scope says; they filter the folder at once",
                    note = "A row of what the address field takes, beside words."
                )
                .say(),
                icon: "search",
                example: String::new(),
            },
            Row::Help {
                label: ">".into(),
                detail: words!(
                    omnibox_help_command = "A command, by its name, in the palette",
                    note = "A row of what the address field takes, beside >, which opens the palette."
                )
                .say(),
                icon: "command",
                example: ">".into(),
            },
        ]);
        rows
    }

    /// Where words could search, those whose names go with `words`: the
    /// folder shown and the one above, the home folder, the whole disk,
    /// the sidebar's folders, tags and Recent.
    fn scope_rows(&self, words: &str) -> Vec<Row> {
        let mut found: Vec<(i32, Row)> = Vec::new();
        let mut add = |location: Location, detail: Option<String>, rank: i32| {
            let label = scope_name(&self.app, &location);
            let at = if words.is_empty() {
                Some(rank)
            } else {
                crate::suggestions::rank_of(&label, words).map(|r| r * 100 + rank)
            };
            if let Some(at) = at
                && !found
                    .iter()
                    .any(|(_, r)| matches!(r, Row::Scope { location: l, .. } if *l == location))
            {
                found.push((
                    at,
                    Row::Scope {
                        icon: scope_glyph(&self.app, &location),
                        label,
                        detail,
                        location,
                    },
                ));
            }
        };
        let shown = self.app.pane_dir(self.pane).ok();
        if let Some(dir) = &shown {
            add(
                Location::from_path(dir),
                Some(
                    words!(
                        omnibox_scope_shown = "The folder shown",
                        note = "Under a folder's name in the list of where words search."
                    )
                    .say(),
                ),
                0,
            );
            if let Some(up) = dir.parent() {
                add(
                    Location::from_path(up),
                    Some(
                        words!(
                            omnibox_scope_above = "The folder above",
                            note = "Under a folder's name in the list of where words search: the one that holds the folder shown."
                        )
                        .say(),
                    ),
                    1,
                );
            }
        }
        if let Some(home) = home() {
            add(Location::from_path(home), None, 2);
        }
        add(
            Location::from_path(PathBuf::from(std::path::MAIN_SEPARATOR_STR)),
            Some(
                words!(
                    omnibox_scope_disk = "Every folder, by the system's index where it has one",
                    note = "Under Whole disk in the list of where words search."
                )
                .say(),
            ),
            3,
        );
        let mut rank = 10;
        // Of the places the window offers (`places_here`: a dialog's, no
        // Trash, ADR-144, 3).
        for place in self.places_here() {
            // A folder, a tag, every tag, Recent: where words can search
            // (`App::searchable`), never the trash or the shelf.
            if place.hidden || !place.is_its_location() || !self.app.searchable(&place.location) {
                continue;
            }
            add(
                place.location.clone(),
                Some(crate::suggestions::said(&place.location).say()),
                rank,
            );
            rank += 1;
        }
        found.sort_by_key(|(rank, _)| *rank);
        found.into_iter().take(SCOPES).map(|(_, row)| row).collect()
    }

    /// A path's rows: the names of the folder typed that go on with the
    /// name typed (or of the folders its names start), the best first,
    /// after Go when no name is typed or none goes on with it. A folder
    /// part that names none, with no name typed after it, offers the
    /// folders it stands for.
    fn path_rows(&self, text: &str) -> (Vec<Row>, Option<String>) {
        let mut rows = Vec::new();
        let mut shared = None;
        let (dir, typed) = complete::split(text);
        let resolved = (text != "~")
            .then(|| self.typed_folder(dir))
            .flatten()
            .and_then(|folder| self.ui().omni.as_ref()?.folders.get(&folder)?.clone());
        let mut guessed = false;
        if let Some(resolved) = resolved {
            let sep = complete::separator_of(text);
            let home = home();
            let written = |path: &Path| complete::written(path, text, home.as_deref());
            let after = |dir: bool| if dir { sep.to_string() } else { String::new() };
            if resolved.abbreviated && typed.is_empty() {
                guessed = !resolved.folders.is_empty();
                rows.extend(resolved.folders.iter().map(|folder| {
                    Row::Name {
                        path: folder.path.clone(),
                        dir: true,
                        label: folder
                            .path
                            .file_name()
                            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                        folder: folder.path.parent().map(written),
                        text: written(&folder.path) + &after(true),
                        rest: None,
                    }
                }));
            } else {
                let (found, common) = complete::rank(&resolved.folders, typed, self.shows_hidden());
                for m in found {
                    let folder = &resolved.folders[m.folder];
                    let name = &folder.names[m.index];
                    let path = folder.path.join(&name.exact);
                    let (text, rest, folder) = if resolved.abbreviated {
                        (
                            written(&path) + &after(name.dir),
                            None,
                            Some(written(&folder.path)),
                        )
                    } else {
                        (
                            format!("{dir}{}{}", name.text, after(name.dir)),
                            complete::rest_of(&name.text, typed)
                                .map(|rest| rest + &after(name.dir)),
                            None,
                        )
                    };
                    rows.push(Row::Name {
                        path,
                        dir: name.dir,
                        label: name.text.clone(),
                        folder,
                        text,
                        rest,
                    });
                }
                shared = common.map(|common| format!("{dir}{common}"));
            }
        }
        // `.` and `..` name a folder themselves. A path that names none
        // here (`../` with no folder shown) goes nowhere.
        let goes = self.typed_folder(text).is_some();
        if goes
            && ((typed.is_empty() && !guessed) || rows.is_empty() || matches!(typed, "." | ".."))
        {
            rows.insert(0, Row::Go);
        }
        (rows, shared)
    }

    /// A place's rows (`scheme:rest`): what its provider completes the
    /// name typed with (`LocationProvider::complete`), as a path's names.
    /// Rows asked for an earlier text stay until the answer comes, drawing
    /// nothing after the text.
    fn place_rows(&self, text: &str, scheme: &str) -> (Vec<Row>, Option<String>) {
        let mut rows = Vec::new();
        let mut shared = None;
        let mut typed_empty = true;
        let offered = self.ui().omni.as_ref().and_then(|o| o.offered.as_ref());
        if let Some((asked, Some(completions))) = offered
            && let Some(asked_rest) = asked.strip_prefix(scheme).and_then(|r| r.strip_prefix(':'))
            && asked_rest.get(completions.range.clone()).is_some()
        {
            let fresh = asked == text;
            typed_empty = completions.typed.is_empty();
            let names = complete::Folder {
                path: PathBuf::new(),
                names: completions
                    .items
                    .iter()
                    .map(|item| {
                        complete::Name::new(item.label.clone().into(), item.inside.is_some(), false)
                    })
                    .collect(),
            };
            let (found, common) = complete::rank(&[Arc::new(names)], &completions.typed, true);
            let (before, after) = (
                &asked_rest[..completions.range.start],
                &asked_rest[completions.range.end..],
            );
            let at_end = after.is_empty();
            for m in found {
                let item = &completions.items[m.index];
                let inside = item.inside.map(String::from).unwrap_or_default();
                rows.push(Row::Offered {
                    location: item.location.clone(),
                    label: item.label.clone(),
                    text: format!("{scheme}:{before}{}{inside}{after}", item.text),
                    rest: (fresh && at_end)
                        .then(|| complete::rest_of(&item.label, &completions.typed))
                        .flatten()
                        .map(|rest| rest + &inside),
                });
            }
            shared = common.filter(|_| fresh).map(|common| {
                let common = skwir_core::location::escape(common.as_bytes());
                format!("{scheme}:{before}{common}{after}")
            });
        }
        if typed_empty || rows.is_empty() {
            rows.insert(0, Row::Go);
        }
        (rows, shared)
    }

    /// The places of the schemes `words` start (`tr` for the trash), as
    /// providers name them; never a search's, whose text is words.
    fn scheme_rows(&self, words: &str) -> Vec<Row> {
        let Some(start) = scheme_start(words) else {
            return Vec::new();
        };
        self.app
            .schemes()
            .into_iter()
            .filter(|scheme| &**scheme != PATH_SCHEME && scheme.starts_with(start))
            .filter_map(|scheme| {
                let location = Location::new(&scheme, "");
                let provider = self.app.provider(&scheme)?;
                // A place the window offers (a dialog's, no Trash, ADR-144, 3).
                let offered = !provider.searches(&location) && self.offers_location(&location);
                offered.then(|| Row::Offered {
                    label: self.app.location_title(&location).say(),
                    text: format!("{scheme}:"),
                    location,
                    rest: None,
                })
            })
            .collect()
    }
}

/// The scope of the pane being rendered, as a token before the text while
/// its field is typed in: pressed, it lists the other scopes; selected
/// (Left at the start), it is drawn as chosen.
pub fn scope_token(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let omni = shell.ui().omni.as_ref()?;
    let scope = omni.scope.as_ref()?;
    let theme = cx.global::<Theme>().clone();
    let name = scope_name(&shell.app, scope);
    let pane = shell.pane;
    // How deep words look: a funnel over the folder alone, or a place
    // filtered at both its depths (ADR-108), a magnifier below a folder; a
    // place searched as it lists wears its own glyph.
    let filters = shell.filters_here();
    let glyph = if filters {
        "filter"
    } else if scope.path().is_some() {
        "search"
    } else {
        scope_glyph(&shell.app, scope)
    };
    let (bg, fg) = if omni.token || omni.scopes {
        (theme.selection_bg, theme.selection_text)
    } else {
        (theme.term, theme.accent_text)
    };
    Some(
        div()
            .id(("scope-token", pane.0 as usize))
            .flex_none()
            .margin_start(px(3.))
            .h(sized(22.))
            .pad_start(sized(7.))
            .pad_end(sized(5.))
            .flex()
            .items_center()
            .gap(sized(4.))
            .rounded_full()
            .bg(bg)
            .text_body()
            .text_color(fg)
            .cursor_pointer()
            .when(shell.a11y, |d| {
                d.role(gpui::Role::Button).aria_label(
                    if filters {
                        words!(
                            omnibox_token_filtering = "Filtering { $scope }",
                            scope = name.clone(),
                            note = "What a screen reader calls the token before the address field's text while words filter a place; scope: the place."
                        )
                    } else {
                        words!(
                            omnibox_token_searching = "Searching { $scope } and below",
                            scope = name.clone(),
                            note = "What a screen reader calls the token before the address field's text while words search a place and its folders; scope: the place."
                        )
                    }
                    .say(),
                )
            })
            // The field keeps the keyboard: the token acts on the press.
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    this.activate_pane(pane, cx);
                    this.omnibox_scopes(cx);
                }),
            )
            .child(
                crate::sides::symbol(glyph)
                    .size(px(13.))
                    .flex_none()
                    .text_color(fg),
            )
            .child(name)
            .child(
                gpui::svg()
                    .path("toolbar/chevron.svg")
                    .size(px(11.))
                    .flex_none()
                    .text_color(fg),
            )
            .into_any_element(),
    )
}

/// What a row draws: its icon (or the tag it stands for), title, detail,
/// whether its text is typed text, and the keys said beside it always.
struct Drawn {
    icon: String,
    tag: Option<skwir_core::metadata::TagRef>,
    title: String,
    detail: Option<String>,
    typed: bool,
    detail_typed: bool,
    keys: Option<String>,
    error: bool,
}

fn drawn(shell: &Shell, row: &Row, text: &str) -> Drawn {
    let plain = |icon: &str, title: String, detail: Option<String>| Drawn {
        icon: icon.to_owned(),
        tag: None,
        title,
        detail,
        typed: false,
        detail_typed: false,
        keys: None,
        error: false,
    };
    match row {
        Row::Go => plain(
            "open",
            words!(
                omnibox_go_to = "Go to { $text }",
                text = text,
                note = "A row of the address field's list: go where what is typed leads; text: as typed."
            )
            .say(),
            None,
        ),
        Row::Name {
            dir, label, folder, ..
        } => plain(
            if *dir { "folder" } else { "open" },
            label.clone(),
            folder.clone(),
        ),
        Row::Offered {
            location, label, ..
        } => plain(
            crate::trail::glyph(&shell.app, location),
            label.clone(),
            Some(location.to_string()),
        ),
        Row::Scope {
            icon,
            label,
            detail,
            ..
        } => plain(icon, label.clone(), detail.clone()),
        Row::Help {
            label,
            detail,
            icon,
            ..
        } => Drawn {
            typed: true,
            ..plain(icon, label.clone(), Some(detail.clone()))
        },
        Row::Source(s) => Drawn {
            icon: s.icon.clone().unwrap_or_else(|| "search".to_owned()),
            tag: s.tag.clone(),
            title: s.title.say(),
            detail: s.detail.as_ref().map(Words::say),
            typed: s.typed,
            detail_typed: s.detail_typed,
            keys: s.keys.clone(),
            error: s.error,
        },
    }
}

/// What the keys of the highlighted row do, by the keys bound to them
/// (`keys_for`: a scheme or the user may bind others; one bound to none
/// is not said). Enter and Escape are the field's own.
fn keys_of(shell: &Shell, row: &Row) -> String {
    let key = |command: &str, args: serde_json::Value| shell.keys_for(command, &args);
    // Enter, and what other keys do: none bound, Enter alone.
    let enter = || {
        words!(
            omnibox_keys_enter = "Enter",
            note = "At the end of the highlighted row of the address field's list: the key that runs it."
        )
    };
    let and = |keys: Option<String>, does: fn(String) -> Words| keys.map_or_else(enter, does);
    let tab = || key("ui.omnibox_complete", serde_json::json!({}));
    let completes = |keys: String| {
        words!(
            omnibox_keys_completes = "Enter · { $keys }",
            keys = skwir_core::words::Keys(keys),
            note = "At the end of the highlighted row of the address field's list: Enter runs it, and the key that completes it (Tab)."
        )
    };
    match row {
        Row::Help { .. } => and(tab(), |keys| {
            words!(
                omnibox_keys_writes = "Enter · { $keys } writes it",
                keys = skwir_core::words::Keys(keys),
                note = "At the end of a row of what the address field takes: Enter, or the key named (Tab), writes its example."
            )
        }),
        Row::Name { dir: false, .. } => and(
            key("ui.omnibox_submit", serde_json::json!({ "open": true })),
            |keys| {
                words!(
                    omnibox_keys_opens = "Enter · { $keys } opens",
                    keys = skwir_core::words::Keys(keys),
                    note = "At the end of a file's row in the address field's list: Enter shows it, the key named opens it."
                )
            },
        ),
        Row::Source(s) if s.error => words!(
            omnibox_keys_waits = "Enter waits",
            note = "At the end of a search's row that cannot run yet: Enter waits for it."
        ),
        Row::Source(s) if s.forget.is_some() => and(
            key("ui.omnibox_forget", serde_json::json!({})),
            |keys| {
                words!(
                    omnibox_keys_forgets = "Enter · { $keys } forgets it",
                    keys = skwir_core::words::Keys(keys),
                    note = "At the end of a recent search's row: the key named forgets it."
                )
            },
        ),
        Row::Source(s) if s.run.is_none() && s.completion.is_some() => and(tab(), completes),
        _ if row.scope(&shell.app).is_some() && !matches!(row, Row::Scope { .. }) => {
            and(key("ui.search", serde_json::json!({})), |keys| {
                words!(
                    omnibox_keys_searches = "Enter · { $keys } searches in it",
                    keys = skwir_core::words::Keys(keys),
                    note = "At the end of a folder's or a place's row: the key named searches in it."
                )
            })
        }
        _ if row.completion().is_some() => and(tab(), completes),
        _ => enter(),
    }
    .say()
}

/// What the line under the rows says the keys do, for what is typed: the
/// keys bound (`keys_for`), a phrase whose command has none left out.
fn footer(shell: &Shell, typed: Typed, listing_scopes: bool) -> String {
    let omni = shell.ui().omni.as_ref();
    let scoped = omni.is_some_and(|o| o.scope.is_some());
    // A place with depths is filtered at both (ADR-108); Enter searches it
    // for what only a search can tell.
    let depths = shell.place_depths().is_some();
    let here = shell.filters_here();
    // A phrase naming the keys bound to `command` with `args`, as `does`
    // says it: none bound, no phrase.
    let key = |command: &str, args: serde_json::Value, does: fn(String) -> Words| {
        shell.keys_for(command, &args).map(does)
    };
    let search = |does: fn(String) -> Words| key("ui.search", serde_json::json!({}), does);
    let tab = || {
        key("ui.omnibox_complete", serde_json::json!({}), |keys| {
            words!(
                omnibox_hint_completes = "{ $keys } completes",
                keys = skwir_core::words::Keys(keys),
                note = "A hint under the address field's list; keys: the key that completes what is typed (Tab)."
            )
        })
    };
    // The hints that apply, each its own words, as a list.
    let said = |phrases: Vec<Option<Words>>| {
        words!(
            omnibox_hints = "{ $hints }.",
            hints = words::List::and(phrases.into_iter().flatten()),
            note = "The line under the address field's list: what the keys do, a list of hints (Tab completes, Ctrl+O opens a file and Escape goes back)."
        )
    };
    let escape = || {
        Some(words!(
            omnibox_hint_escape = "Escape goes back",
            note = "A hint under the address field's list: Escape leaves the field."
        ))
    };
    // What the folder alone cannot tell: a search's, below it.
    let waits = shell
        .app
        .workspace
        .read()
        .pane(shell.pane)
        .and_then(|p| p.read_filter().map(|r| r.waits.clone()))
        .filter(|w| !w.is_empty() && typed == Typed::Words && here)
        .map(|w| {
            let what = words::List::and(w);
            match shell.keys_for("ui.search", &serde_json::json!({})) {
                Some(keys) if !depths => words!(
                    omnibox_waits_keys = "Only a search can tell { $what }: { $keys }.",
                    what = what,
                    keys = skwir_core::words::Keys(keys),
                    note = "Under the address field's list while words filter a folder: what they name that only a search can tell, a list (what files contain, when pictures were taken: query_waits_*), and the key that searches."
                ),
                _ => words!(
                    omnibox_waits = "Only a search can tell { $what }.",
                    what = what,
                    note = "Under the address field's list while words filter: what they name that only a search can tell, a list (what files contain, when pictures were taken: query_waits_*)."
                ),
            }
        });
    let keys = match typed {
        _ if listing_scopes => words!(
            omnibox_footer_scopes = "Enter searches there; Escape keeps the scope.",
            note = "Under the list of where words search."
        ),
        Typed::Nothing if scoped && depths => words!(
            omnibox_footer_scoped_depths = "Words filter what is shown; Backspace takes the scope away, @ lists others; > for a command.",
            note = "Under the address field's list, nothing typed after the scope (a tag's place)."
        ),
        Typed::Nothing if scoped && here => words!(
            omnibox_footer_scoped_here = "Words filter this folder; Backspace takes the scope away, @ lists others; > for a command.",
            note = "Under the address field's list, nothing typed after the scope (a folder, filtered)."
        ),
        Typed::Nothing if scoped => words!(
            omnibox_footer_scoped_below = "Words search there and below; Backspace takes the scope away, @ lists others; > for a command.",
            note = "Under the address field's list, nothing typed after the scope (a folder, searched below)."
        ),
        // What it takes, then the keys: one sentence, whole.
        Typed::Nothing => search(|keys| {
            words!(
                omnibox_footer_nothing_keys = "A path (/ or ~), a place, or words to filter; { $keys } searches below; > for a command.",
                keys = skwir_core::words::Keys(keys),
                note = "Under the address field's list, nothing typed: what it takes; keys: the key that searches the folders below; > begins a command's name."
            )
        })
        .unwrap_or_else(|| {
            words!(
                omnibox_footer_nothing = "A path (/ or ~), a place, or words to filter; > for a command.",
                note = "Under the address field's list, nothing typed: what it takes; > begins a command's name."
            )
        }),
        Typed::Path | Typed::Place => said(vec![
            tab(),
            key(
                "ui.omnibox_submit",
                serde_json::json!({ "open": true }),
                |keys| {
                    words!(
                        omnibox_hint_opens = "{ $keys } opens a file",
                        keys = skwir_core::words::Keys(keys),
                        note = "A hint under the address field's list while a path is typed; keys: the key that opens the file."
                    )
                },
            ),
            search(|keys| {
                words!(
                    omnibox_hint_searches_folder = "{ $keys } on a folder searches in it",
                    keys = skwir_core::words::Keys(keys),
                    note = "A hint under the address field's list while a path is typed; keys: the key that searches the folder named."
                )
            }),
        ]),
        Typed::Scope => words!(
            omnibox_footer_scope = "Enter searches there.",
            note = "Under the address field's list while a scope is typed (@)."
        ),
        Typed::Help => said(vec![
            Some(
                key("ui.omnibox_complete", serde_json::json!({}), |keys| {
                    words!(
                        omnibox_hint_writes_or = "Enter or { $keys } writes it",
                        keys = skwir_core::words::Keys(keys),
                        note = "A hint under the list of what the address field takes: Enter, or the key named (Tab), writes the example."
                    )
                })
                .unwrap_or_else(|| {
                    words!(
                        omnibox_hint_writes = "Enter writes it",
                        note = "A hint under the list of what the address field takes: Enter writes the example."
                    )
                }),
            ),
            escape(),
        ]),
        Typed::Words if here && depths && waits.is_some() => said(vec![
            Some(words!(
                omnibox_hint_searches = "Enter searches",
                note = "A hint under the address field's list while words are typed."
            )),
            tab(),
            escape(),
        ]),
        Typed::Words if here => said(vec![Some(goes_to_files()), tab(), escape()]),
        Typed::Words => said(vec![
            Some(goes_to_files()),
            tab(),
            key(
                "ui.omnibox_submit",
                serde_json::json!({ "everywhere": true }),
                |keys| {
                    words!(
                        omnibox_hint_home = "{ $keys } searches the home folder",
                        keys = skwir_core::words::Keys(keys),
                        note = "A hint under the address field's list while words are typed; keys: the key that searches the whole home folder."
                    )
                },
            ),
            escape(),
        ]),
    };
    match waits {
        Some(waits) => words!(
            omnibox_footer_waits = "{ $waits } { $hints }",
            waits = waits,
            hints = keys,
            note = "The line under the address field's list: what only a search can tell, then what the keys do."
        ),
        None => keys,
    }
    .say()
}

/// The hint that Enter leaves the field for the files.
fn goes_to_files() -> Words {
    words!(
        omnibox_hint_files = "Enter goes to the files",
        note = "A hint under the address field's list while words are typed: Enter goes to the files they keep."
    )
}

/// The card's first line while words are typed, or about to be: how deep
/// they look, a switch with each side's keys, and what they keep there
/// (the card hides the top of the list they change).
fn depth_line(shell: &Shell, typed: Typed, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let omni = shell.ui().omni.as_ref()?;
    let words_mode = match typed {
        Typed::Words => true,
        Typed::Nothing => omni.scope.is_some(),
        _ => false,
    };
    if omni.scopes || !words_mode {
        return None;
    }
    let theme = cx.global::<Theme>().clone();
    let pane = shell.pane;
    let a11y = shell.a11y;
    let raw = shell.omni_text(cx);
    let words = raw.trim();
    // A place with depths (a tag's, ADR-108) names its own, filtered at
    // both.
    let depths = shell.place_depths();
    let shown = omni
        .shown
        .as_ref()
        .is_some_and(|(shown, scope)| shown == words && *scope == omni.scope);
    let say = if shell.filters_here() {
        let ws = shell.app.workspace.read();
        ws.pane(pane).filter(|p| p.filter().is_some()).map(|p| {
            words!(
                omnibox_as_you_type_of = "As you type: { $shown } of { $count ->
                    [one] { $count } item
                   *[other] { $count } items
                }",
                shown = shell.ui().list.sorted.len(),
                count = p.listing.order_shown(p.sorting()).len(),
                note = "The address field's card while words filter a folder; shown: how many items they keep; count: how many the folder lists."
            )
            .say()
        })
    } else if words.is_empty() {
        None
    } else if shown {
        Some(
            words!(
                omnibox_found = "{ $count ->
                    [one] { $count } found
                   *[other] { $count } found
                }",
                count = shell.ui().list.sorted.len(),
                note = "The address field's card: how many files the search as typed found."
            )
            .say(),
        )
    } else {
        omni.answers
            .iter()
            .filter(|(_, (asked, _), _)| *asked == raw)
            .flat_map(|(.., answer)| answer.rows.iter())
            .find(|row| row.section == Section::Run)
            .and_then(|row| match () {
                () if row.error => None,
                () if row.live.is_some() => Some(
                    words!(
                        omnibox_as_you_type = "As you type",
                        note = "The address field's card: the search runs as words are typed."
                    )
                    .say(),
                ),
                () => Some(
                    words!(
                        omnibox_enter_searches = "Enter searches",
                        note = "The address field's card: the search runs once Enter is pressed."
                    )
                    .say(),
                ),
            })
    };
    let segment = |depth: Depth, icon: &str, label: &str, command: &str| {
        let on = omni.depth == depth;
        let keys = shell.keys_for(command, &serde_json::json!({}));
        let hover = theme.hover;
        div()
            .id(("omnibox-depth", depth as usize))
            .h(sized(24.))
            .px(sized(8.))
            .flex()
            .items_center()
            .gap(sized(6.))
            .rounded_md()
            .cursor_pointer()
            .when(on, |d| d.bg(theme.term).text_color(theme.accent_text))
            .when(!on, |d| {
                d.text_color(theme.text_muted).hover(move |s| s.bg(hover))
            })
            .when(a11y, |d| {
                let name = match depth {
                    _ if depths.is_some() => Words::as_written(label.to_owned()),
                    Depth::Here => words!(
                        omnibox_depth_here = "This folder only",
                        note = "What a screen reader calls a side of the switch of how deep words look: the folder shown alone."
                    ),
                    Depth::Below => words!(
                        omnibox_depth_below = "This folder and its subfolders",
                        note = "What a screen reader calls a side of the switch of how deep words look: the folder shown and every folder in it."
                    ),
                };
                d.role(gpui::Role::Button).aria_label(
                    if on {
                        words!(
                            omnibox_depth_chosen = "{ $depth }, chosen",
                            depth = name,
                            note = "What a screen reader calls the side of the switch of how deep words look that is chosen; depth: that side."
                        )
                    } else {
                        name
                    }
                    .say(),
                )
            })
            // The field keeps the keyboard: the switch acts on the press.
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    this.activate_pane(pane, cx);
                    this.set_depth(depth, window, cx);
                }),
            )
            .child(
                crate::sides::symbol(icon)
                    .size(px(13.))
                    .flex_none()
                    .text_color(if on {
                        theme.accent_text
                    } else {
                        theme.text_muted
                    }),
            )
            .child(label.to_owned())
            .children(keys.map(|keys| {
                div()
                    .px(sized(4.))
                    .rounded_sm()
                    .border_1()
                    .border_color(theme.border)
                    // On `term`, what reads there.
                    .text_color(if on {
                        theme.accent_text
                    } else {
                        theme.text_muted
                    })
                    .child(keys)
            }))
    };
    Some(
        div()
            .px_1()
            .pt_1()
            .pb_1()
            .flex()
            .items_center()
            .gap_2()
            .text_body()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .p(sized(2.))
                    .gap(sized(2.))
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .child(segment(
                        Depth::Here,
                        "filter",
                        &depths.as_ref().map_or_else(
                            || {
                                words!(
                                    omnibox_depth_here_label = "This folder",
                                    note = "A side of the switch of how deep words look, on the address field's card: the folder shown alone."
                                )
                                .say()
                            },
                            |d| d.here_label.say(),
                        ),
                        "ui.filter",
                    ))
                    .child(match &depths {
                        // Both filter: the one below holds what is within.
                        Some(d) => segment(Depth::Below, "layers", &d.below_label.say(), "ui.search"),
                        None => segment(
                            Depth::Below,
                            "search",
                            &words!(
                                omnibox_depth_below_label = "And subfolders",
                                note = "A side of the switch of how deep words look, on the address field's card: the folders in it too."
                            )
                            .say(),
                            "ui.search",
                        ),
                    }),
            )
            .child(div().flex_1())
            .children(say.map(|say| {
                div()
                    .flex_none()
                    .px_1()
                    .text_color(theme.text_muted)
                    .child(say)
            }))
            .into_any_element(),
    )
}

/// Piece `ix` of the rows of the pane being rendered (`pieces`), for
/// `text`: built only while in view, at each frame it is, as wide as the
/// list (laid out alone, it would be as wide as what it says).
fn draw_piece(shell: &Shell, ix: usize, text: &str, cx: &mut Context<Shell>) -> AnyElement {
    let Some((omni, piece)) = shell
        .ui()
        .omni
        .as_ref()
        .and_then(|omni| Some((omni, omni.pieces.get(ix)?)))
    else {
        return div().into_any_element();
    };
    let rows = &omni.rows;
    let theme = cx.global::<Theme>().clone();
    let pane = shell.pane;
    let a11y = shell.a11y;
    let field = gpui::Focusable::focus_handle(shell.ui().address.read(cx), cx);
    let title = piece.title.clone().map(|title| {
        div()
            .px_2()
            .pt_2()
            .pb_1()
            .text_small()
            .text_color(theme.text_muted)
            .child(title)
    });
    let mut strip = piece
        .strip
        .then(|| div().px_2().pb_1().flex().flex_wrap().gap(sized(6.)));
    let mut line: Option<AnyElement> = None;
    for i in piece.rows.clone() {
        let row = &rows[i];
        let d = drawn(shell, row, text);
        let highlighted = omni.highlighted == Some(i);
        let hover = theme.hover;
        let named = a11y.then(|| match &d.detail {
            Some(detail) => words!(
                omnibox_row_named = "{ $title }, { $detail }",
                title = d.title.as_str(),
                detail = detail.as_str(),
                note = "What a screen reader calls a row of the address field's list: its title, then what is said under it."
            )
            .say()
            .into(),
            None => d.title.clone().into(),
        });
        // Drawn in the selection's ink while highlighted (`Chosen`).
        let muted = theme.text_muted;
        // A row that only says something takes no press: the field keeps
        // the keyboard, and nothing is chosen.
        let takes = !row.says_only();
        let click = cx.listener(
            move |this: &mut Shell, _: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                window.prevent_default();
                if !takes {
                    return;
                }
                this.activate_pane(pane, cx);
                if let Some(omni) = this.ui_mut().omni.as_mut() {
                    omni.highlighted = Some(i);
                    omni.chosen = true;
                }
                this.submit_shown(false, false, window, cx);
            },
        );
        let icon = |color| match &d.tag {
            Some(tag) => {
                let dot = theme.tags[shell.tag_colors.of(&tag.name) % theme.tags.len()];
                div()
                    .size(px(15.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().size(px(8.)).rounded_full().bg(dot))
                    .into_any_element()
            }
            None => crate::sides::symbol(&d.icon)
                .size(px(15.))
                .flex_none()
                .text_color(color)
                .into_any_element(),
        };
        let title_font = if d.typed {
            Some(cx.global::<Theme>().code_font.clone())
        } else {
            None
        };
        if let Some(strip_div) = strip.take() {
            let button = crate::modal::option(
                div().id(crate::elements::known_by("omnibox", (&d.title, i))),
                named,
                i,
                highlighted && omni.chosen,
                &field,
            )
            .h(sized(26.))
            .px(sized(10.))
            .flex()
            .items_center()
            .gap(sized(6.))
            .rounded_full()
            .border_1()
            .border_color(theme.control_edge)
            .cursor_pointer()
            .text_body()
            .when(highlighted, |b| {
                b.chosen(&theme).border_color(theme.selection_bg)
            })
            .when(!highlighted, |b| b.hover(move |s| s.bg(hover)))
            .on_mouse_down(gpui::MouseButton::Left, click)
            .child(icon(muted))
            .child(d.title.clone())
            .children(
                d.keys
                    .clone()
                    .or_else(|| {
                        matches!(row, Row::Source(s) if s.alt.is_some())
                            .then(|| {
                                shell.keys_for(
                                    "ui.omnibox_submit",
                                    &serde_json::json!({ "everywhere": true }),
                                )
                            })
                            .flatten()
                    })
                    .map(|k| div().text_color(muted).child(k)),
            );
            strip = Some(strip_div.child(button));
            continue;
        }
        // A note (a reference's, ADR-137): said under its group's heading,
        // muted and whole, never a row to take.
        if row.is_note() {
            line = Some(
                div()
                    .id(crate::elements::known_by("omnibox-note", (&d.title, i)))
                    .w_full()
                    .px_2()
                    .pb_1()
                    .text_small()
                    .text_color(muted)
                    .whitespace_normal()
                    .on_mouse_down(gpui::MouseButton::Left, click)
                    .child(d.title.clone())
                    .into_any_element(),
            );
            continue;
        }
        let keys = if highlighted {
            Some(keys_of(shell, row))
        } else {
            d.keys.clone()
        };
        let error = d.error;
        line = Some(
            // Said as focused once the arrows reach it: while typing, the
            // field reads back its text and caret.
            crate::modal::option(
                div().id(crate::elements::known_by(
                    "omnibox",
                    (&d.title, &d.detail, i),
                )),
                named,
                i,
                highlighted && omni.chosen,
                &field,
            )
            .w_full()
            .h(sized(ROW_HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .gap(sized(10.))
            .rounded_md()
            .when(takes, gpui::Styled::cursor_pointer)
            .when(highlighted, |r| r.chosen(&theme))
            .when(!highlighted && takes, |r| r.hover(move |s| s.bg(hover)))
            .when(error && !highlighted, |r| r.text_color(theme.error))
            // The field keeps the keyboard: the row acts on the press,
            // before anything under it could take the focus.
            .on_mouse_down(gpui::MouseButton::Left, click)
            .child(icon(if error && !highlighted {
                theme.error
            } else {
                muted
            }))
            .child(crate::elements::clip::clipped(
                div()
                    .id("omni-title")
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_middle()
                    .when_some(title_font.clone(), gpui::Styled::font_family),
                d.title.clone(),
            ))
            .children(d.detail.clone().map(|detail| {
                crate::elements::clip::clipped(
                    div()
                        .id("omni-detail")
                        .max_w(sized(230.))
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis_middle()
                        .text_small()
                        .text_color(muted)
                        .when(d.detail_typed, |t| {
                            t.font_family(cx.global::<Theme>().code_font.clone())
                        }),
                    detail,
                )
            }))
            .children(keys.map(|keys| {
                div()
                    .flex_none()
                    .pad_start(crate::sides::step(4.))
                    .text_small()
                    .text_color(muted)
                    .child(keys)
            }))
            .into_any_element(),
        );
    }
    match (title, strip, line) {
        (None, None, Some(line)) => line,
        (title, strip, line) => div()
            .w_full()
            .flex()
            .flex_col()
            .children(title)
            .children(strip)
            .children(line)
            .into_any_element(),
    }
}

/// The dropdown under the field of the pane being rendered, while it is
/// typed in and something is offered; `anchor` is the field's. It hangs
/// from the field's right end, so the names the typing filters stay in
/// sight at the left. Its rows are a list box beside the field, which
/// keeps the keyboard: the row the arrows reach is its active descendant.
pub fn dropdown(
    shell: &Shell,
    anchor: &PopoverAnchor,
    cx: &mut Context<Shell>,
) -> Option<AnyElement> {
    let rows = shell.suggestions();
    if rows.is_empty() {
        return None;
    }
    let omni = shell.ui().omni.as_ref()?;
    let theme = cx.global::<Theme>().clone();
    let text = shell.omni_text(cx).trim().to_owned();
    let typed = shell.typed_of(&text, omni.edited);
    let pane = shell.pane;
    // The rows scroll in what the window leaves, and only the pieces in
    // view are built (`draw_piece`), as they come into it: thousands of tags
    // offered cost what a screenful does. Each piece is told its height
    // once built; until then it counts as a row.
    let said = text.clone();
    let list = gpui::list(
        omni.list.0.clone(),
        cx.processor(move |shell: &mut Shell, ix: usize, _, cx| {
            shell
                .with_pane(pane, |shell| draw_piece(shell, ix, &said, cx))
                .unwrap_or_else(|| gpui::Empty.into_any_element())
        }),
    )
    .with_sizing_behavior(gpui::ListSizingBehavior::Infer)
    // As wide as the card: gpui measures the rows at the width the list
    // was drawn at, kept from one opening to the next (`PaneUi::card_rows`).
    .w_full()
    .min_h_0();
    let list = crate::modal::options(
        "omnibox-rows",
        words!(
            omnibox_suggestions = "Suggestions",
            note = "What a screen reader calls the list under the address field."
        )
        .say(),
        rows.len(),
        shell.a11y,
    )
    .flex()
    .flex_col()
    .min_h_0()
    .child(list);
    // A folder that takes a moment to read (a disk asleep) says so.
    let reading = omni
        .reading
        .as_ref()
        .filter(|(_, since, _)| since.elapsed() >= READING_SAID)
        .map(|(folder, ..)| {
            words!(
                omnibox_reading = "Reading { $folder }…",
                folder = folder.display().to_string(),
                note = "The address field's card while a folder takes a moment to read (a disk asleep); folder: its path."
            )
            .say()
        });
    // How deep words look, and what they keep there.
    let depth = depth_line(shell, typed, cx);
    // The field's card: its top is the field, which draws itself above it
    // (`Shell::omnibox_card`), the rows under a line. As tall as the window
    // leaves under the field at most (`PopoverAnchor::popup_around`): the
    // rows scroll there, under a scrollbar, between how deep words look and
    // the footer, which stay in sight.
    let rows = div()
        .p_1()
        .flex()
        .flex_col()
        .min_h_0()
        .border_t_1()
        .border_color(theme.border)
        .children(depth.map(|depth| div().flex_none().child(depth)))
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .min_h_0()
                .child(list)
                .child(crate::elements::scrollbar::vertical(
                    "omnibox-rows-scrollbar",
                    crate::elements::scrollbar::Scrolls::Items(omni.list.0.clone()),
                )),
        )
        .children(reading.map(|reading| {
            div()
                .flex_none()
                .px_2()
                .py_1()
                .text_body()
                .text_color(theme.text_muted)
                .child(reading)
        }))
        .child(
            div()
                .flex_none()
                .mt_1()
                .px_2()
                .pt_2()
                .pb_1()
                .border_t_1()
                .border_color(theme.border)
                .text_body()
                .text_color(theme.text_muted)
                .child(footer(shell, typed, omni.scopes)),
        );
    let panel = div()
        .w_full()
        .flex()
        .flex_col()
        .min_h_0()
        .rounded_xl()
        .border_1()
        .border_color(theme.border)
        .bg(theme.bg)
        .text_color(theme.text)
        .shadow_md()
        .occlude()
        // The field's line: its `?` at the card's end (ADR-137), the field
        // drawn above the rest of it.
        .child(
            div()
                .flex_none()
                .h(sized(CARD_PAD + crate::address::FIELD_HEIGHT - 1.))
                .pt(sized(CARD_PAD))
                .pad_end(px(QUESTION_INSET))
                .flex()
                .items_center()
                .justify_end()
                .child(question(shell, cx)),
        )
        .child(rows);
    let scale = theme.sizes.scale(crate::sizes::Part::Interface);
    Some(anchor.popup_around(
        CARD_PRIORITY,
        scale.px(CARD_PAD),
        scale.px(CARD_LEAST),
        panel,
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        Answer, Location, Omni, Piece, Row, Section, Suggestion, landing, pieces, rest_after,
        scheme_of, scheme_start,
    };
    use skwir_core::words::Words;

    #[test]
    fn schemes_are_told_from_words() {
        assert_eq!(scheme_of("query:kind:image"), Some("query"));
        assert_eq!(scheme_of("kind:image"), Some("kind"));
        assert_eq!(scheme_of("it's: a draft"), None);
        assert_eq!(scheme_of("report"), None);
        assert_eq!(scheme_start("tr"), Some("tr"));
        assert_eq!(scheme_start("t"), None);
        assert_eq!(scheme_start("Trash"), None);
        assert_eq!(scheme_start("two words"), None);
    }

    #[test]
    fn file_uris_are_read_as_the_paths_they_name() {
        // A root and a file, as this system writes them: a drive's on
        // Windows, where `file:///` names none.
        let (root, file) = if cfg!(windows) {
            (
                ("file:///C:/", r"C:\"),
                ("file:///C:/a%20b/it's.txt", r"C:\a b\it's.txt"),
            )
        } else {
            (
                ("file:///", "/"),
                ("file:///a%20b/it's.txt", "/a b/it's.txt"),
            )
        };
        for (uri, path) in [root, file] {
            assert_eq!(super::uri_path(uri).as_deref(), Some(path), "{uri}");
        }
        if cfg!(windows) {
            assert_eq!(super::uri_path("file:///"), None);
        }
        assert_eq!(super::uri_path("/not/a/uri"), None);
    }

    #[test]
    fn a_row_answering_the_text_before_adds_only_what_still_follows_it() {
        // `dunes kind:im` answered with `image`; then `a`, then `x` typed.
        let mut row = Suggestion::new(Section::Complete, Words::as_written("Image"));
        row.completion = Some("dunes kind:image".to_owned());
        row.rest = Some("age".to_owned());
        assert_eq!(rest_after(&row, "dunes kind:ima").as_deref(), Some("ge"));
        assert_eq!(rest_after(&row, "dunes kind:imx"), None);
        assert_eq!(rest_after(&row, "dunes kind:image"), None);
        // Typed otherwise than it completes (`IM`): nothing was drawn.
        row.rest = None;
        assert_eq!(rest_after(&row, "dunes kind:ima"), None);
    }

    #[test]
    fn the_rows_are_the_texts_once_every_source_answered_it_in_its_scope() {
        let mut omni = Omni::default();
        omni.answers = vec![(
            "query".to_owned(),
            ("dunes".to_owned(), None),
            Answer::default(),
        )];
        omni.waiting = vec!["jump".to_owned()];
        assert!(!omni.answered("dunes"), "a source still to answer");
        omni.waiting.clear();
        assert!(omni.answered("dunes"));
        assert!(!omni.answered("dunes k"), "an answer to the text before");
        omni.scope = Some(Location::from_path(std::path::Path::new("/srv")));
        assert!(!omni.answered("dunes"), "an answer in another scope");
    }

    /// The list's children: a section's title travels with its first row,
    /// and a strip's rows are one child, so the row the arrows reach is
    /// brought into view with what it is.
    #[test]
    fn a_title_travels_with_its_first_row_and_a_strip_is_one_child() {
        let row = |section, title: &str| {
            Row::Source(Box::new(Suggestion::new(
                section,
                Words::as_written(title.to_owned()),
            )))
        };
        let rows = vec![
            row(Section::Run, "Search"),
            row(Section::Complete, "alpine"),
            row(Section::Complete, "canyon"),
            row(Section::Go, "Music"),
            row(Section::SearchIn, "Home"),
            row(Section::SearchIn, "Disk"),
        ];
        let piece = |rows, title: Option<&str>, strip| Piece {
            rows,
            title: title.map(|t| gpui::SharedString::from(t.to_owned())),
            strip,
        };
        assert_eq!(
            pieces(&rows),
            vec![
                piece(0..1, None, false),
                piece(1..2, Some("Complete"), false),
                piece(2..3, None, false),
                piece(3..4, Some("Go to"), false),
                piece(4..6, Some("Search in"), true),
            ]
        );
        // A reference's groups (ADR-137): one section, each group titled
        // by its heading at its first row.
        let under = |heading: &str, title: &str| {
            Row::Source(Box::new(
                Suggestion::new(Section::Syntax, Words::as_written(title.to_owned()))
                    .heading(Words::as_written(heading.to_owned())),
            ))
        };
        let rows = vec![
            under("Terms", "kind:"),
            under("Terms", "size:"),
            under("Values", "size>10M"),
        ];
        assert_eq!(
            pieces(&rows),
            vec![
                piece(0..1, Some("Terms"), false),
                piece(1..2, None, false),
                piece(2..3, Some("Values"), false),
            ]
        );
    }

    /// The arrows pass over a row that only says something (a
    /// reference's note, ADR-137): a step goes round the ends to the next
    /// row that does, a page or an end turns back; nothing is lit where
    /// every row only says.
    #[test]
    fn the_arrows_pass_over_what_only_says() {
        use crate::modal::ListMove;
        let term = |title: &str| {
            let mut row = Suggestion::new(Section::Syntax, Words::as_written(title.to_owned()))
                .heading(Words::as_written("Terms"));
            row.completion = Some(title.to_owned());
            Row::Source(Box::new(row))
        };
        let note = |title: &str| {
            Row::Source(Box::new(
                Suggestion::new(Section::Syntax, Words::as_written(title.to_owned()))
                    .heading(Words::as_written("Terms")),
            ))
        };
        let rows = vec![
            term("kind:"),
            term("size:"),
            note("Terms go together as AND"),
            term("-"),
            note("A quote keeps a word as written"),
        ];
        assert!(rows[2].says_only() && rows[2].is_note());
        assert!(!rows[0].says_only());
        assert_eq!(landing(&rows, Some(1), ListMove::By(1)), Some(3));
        assert_eq!(landing(&rows, Some(3), ListMove::By(1)), Some(0));
        assert_eq!(landing(&rows, Some(0), ListMove::By(-1)), Some(3));
        assert_eq!(landing(&rows, Some(3), ListMove::By(-1)), Some(1));
        assert_eq!(landing(&rows, None, ListMove::By(1)), Some(0));
        assert_eq!(landing(&rows, None, ListMove::By(-1)), Some(3));
        assert_eq!(landing(&rows, Some(0), ListMove::Last), Some(3));
        assert_eq!(landing(&rows, Some(3), ListMove::Page(1)), Some(3));
        assert_eq!(landing(&rows, Some(3), ListMove::First), Some(0));
        let notes = vec![note("one"), note("two")];
        assert_eq!(landing(&notes, None, ListMove::By(1)), None);
    }
}
