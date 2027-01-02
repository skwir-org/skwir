//! skwir plugin: query as location.
//!
//! A query (`*.pdf modified<7d size>10M in:~/docs`) is a location. Results
//! stream in as a virtual listing, so every view, selection, and operation
//! works on them unchanged. Saved searches sit in the sidebar under their
//! own heading and are kept like bookmarks: the pane's keep button and
//! Ctrl+D save the search shown, and each is renamed, edited, removed and
//! put in order with Undo (`saved`). The plan's `search` item (walker,
//! content search, plocate) lives here too.

#[cfg(test)]
mod any_input;
pub mod assist;
pub mod facets;
pub mod field;
pub mod groups;
pub mod lang;
pub mod lens;
pub mod plocate;
pub mod provider;
pub mod reference;
pub mod saved;
pub mod similar;
#[cfg(any(windows, target_os = "macos"))]
pub mod system_index;
pub mod within;

use std::sync::Arc;

use anyhow::Context as _;
use parking_lot::Mutex;
use skwir_core::app::{App, NotifyLevel};
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Invocation, NoArgs, Outcome, Topic};
use skwir_core::location::Location;
use skwir_core::os_path::PathArg;
use skwir_core::plugin::Plugin;
use skwir_core::registry::{Keeper, KeyBinding, MenuItem, Opens, Place, Reorder};
use skwir_core::scheduler::Priority;
use skwir_core::settings::SettingSpec;
use skwir_core::words;
use skwir_core::words::{Folder, Name, Words};
use skwir_core::workspace::PaneId;

pub use provider::{QueryProvider, SCHEME};
pub use saved::SavedQuery;
use saved::{Edit, Key, KeyArg};

const ID: &str = "query";

const SAVED_KEY: &str = "query.saved";
/// The sidebar section of saved searches and saved places, "Saved".
const GROUP: &str = skwir_core::registry::groups::SEARCHES.id;

/// The query plugin.
#[derive(Debug, Default)]
pub struct QueryPlugin {
    /// Cancelled on disable: every walk and stat the provider started ends,
    /// and no saved-search edit still queued runs.
    lifetime: Mutex<Option<CancelToken>>,
    /// Held across a read-modify-write of the saved searches, so two edits
    /// never drop each other's change.
    saving: Arc<Mutex<()>>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct SearchArgs {
    /// The query expression, e.g. `*.pdf modified<7d`.
    expr: String,
    /// Subtree to search; the pane's current directory when omitted.
    #[serde(default)]
    root: Option<PathArg>,
    #[serde(default)]
    pane: Option<PaneId>,
    /// Remember it among the recent searches the address field offers
    /// (what the field runs says so); never for an agent's call.
    #[serde(default)]
    remember: bool,
    /// Show it in place of the step the pane shows, with no step of its
    /// own: a search shown as its words are typed (ADR-098).
    #[serde(default)]
    in_place: bool,
    /// Its words say the whole lens (ADR-107): the pane's is not added to
    /// them, as it is to a search run from anywhere else (what the
    /// address field runs from the words typed).
    #[serde(default)]
    as_is: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct ForgetRecentArgs {
    /// The search's words, as remembered.
    expr: String,
    /// Where it looked, as remembered.
    #[serde(default)]
    root: Option<PathArg>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct SaveArgs {
    /// The search, or with `at` what filters the place; what the pane
    /// shows when omitted (ADR-109): its search, or its location with its
    /// filter.
    #[serde(default)]
    expr: Option<String>,
    /// Where a saved place is (a path or `scheme:rest`), shown filtered by
    /// `expr` alone; a search is saved when omitted.
    #[serde(default)]
    at: Option<PathArg>,
    /// Its name in the sidebar; made from the search when omitted.
    #[serde(default)]
    name: Option<String>,
    /// The saved entry it goes before (a search's `expr`, or
    /// `{"expr", "at"}` for a place); last when omitted.
    #[serde(default)]
    before: Option<KeyArg>,
    /// The groups it opens with folded; those of the pane when omitted,
    /// where it shows that search.
    #[serde(default)]
    folded: Option<skwir_core::grouping::FoldedGroups>,
    #[serde(default)]
    pane: Option<PaneId>,
    /// Set by a toast's Undo: the result offers Redo instead.
    #[serde(default)]
    undo: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct ForgetArgs {
    /// The saved search, or a saved place's filter.
    #[serde(default)]
    expr: Option<String>,
    /// Where the saved place is; a search when omitted.
    #[serde(default)]
    at: Option<PathArg>,
    /// Or its name, when `expr` is omitted.
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    undo: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct RenameArgs {
    /// The saved search, or a saved place's filter.
    expr: String,
    /// Where the saved place is; a search when omitted.
    #[serde(default)]
    at: Option<PathArg>,
    /// Its new name; empty for one made from the search.
    name: String,
    #[serde(default)]
    undo: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct MoveArgs {
    /// The saved search, or a saved place's filter.
    expr: String,
    /// Where the saved place is; a search when omitted.
    #[serde(default)]
    at: Option<PathArg>,
    /// The saved entry it goes before (a search's `expr`, or
    /// `{"expr", "at"}` for a place); last when omitted.
    #[serde(default)]
    before: Option<KeyArg>,
    #[serde(default)]
    undo: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct PaneOnly {
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct TagChoicesArgs {
    #[serde(default)]
    pane: Option<PaneId>,
    /// What a tag picked changes: `search` (the pane's, the default) or
    /// `filter` (`query.filter`).
    #[serde(default)]
    refines: facets::Refines,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct NarrowArgs {
    /// A facet as `query.refine` takes it (`kind`, `modified`, `created`,
    /// `accessed`, `size`, `also_tag`, `not_tag`, `drop_tag`…); omitted,
    /// the lens is taken off.
    #[serde(default)]
    facet: Option<String>,
    /// What to set it to, as `query.refine` takes it; omitted, the facet
    /// is cleared.
    #[serde(default)]
    value: Option<String>,
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct SimilarArgs {
    /// What the files found share with the selected one.
    by: similar::By,
    /// The file to find others like, by absolute path; the pane's
    /// selection when omitted.
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct DescribeArgs {
    /// The search; the one the pane shows when omitted.
    #[serde(default)]
    expr: Option<String>,
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct LocationArgs {
    /// A facet, as `query.refine` names them (`tag`, `kind`, `size`, …).
    facet: String,
    /// Its value (`work` for `tag`); omitted for `tag`, any tag.
    #[serde(default)]
    value: Option<String>,
    /// Where it searches; the home folder when omitted.
    #[serde(default)]
    root: Option<PathArg>,
    /// Hidden files too, and what hidden folders hold (`hidden:yes`).
    #[serde(default)]
    hidden: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct RefineArgs {
    /// A chip's id: `words`, `kind`, `modified`, `created`, `accessed`,
    /// `taken`, `size`, `tag`, `content`, `where` or `advanced`; or `also`,
    /// a query term kept besides the rest (a group's heading's).
    facet: String,
    /// What to set it to (a kind toggles, `where` takes `subtree`, `here`,
    /// `hidden` or `excluded`, `advanced` the index of the part to remove,
    /// `also` the term); omitted, the facet is cleared.
    #[serde(default)]
    value: Option<String>,
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct EditArgs {
    /// The saved search, or a saved place's filter.
    expr: String,
    /// Where the saved place is; a search when omitted.
    #[serde(default)]
    at: Option<PathArg>,
    /// What it searches for (or filters by) from now on; its name and
    /// place stay.
    to: String,
    #[serde(default)]
    undo: bool,
}

/// An error in a search's text (`lang::ParseError`, or what a facet
/// refused), said as the search's.
pub(crate) fn query_error(error: impl Into<anyhow::Error>) -> anyhow::Error {
    let error: anyhow::Error = error.into();
    words!(
        query_error = "query: { $error }",
        error = error,
        note = "An error in a search's text; error says what is wrong in it (kind: expects …)."
    )
    .into()
}

/// The location string for `expr` rooted at `root` (unless `expr` names a
/// root with `in:`, as the parser reads it).
pub fn location_for(expr: &str, root: Option<&std::path::Path>) -> Location {
    let has_root = lang::parse(expr).is_ok_and(|q| q.root_given || q.within.is_some());
    let rest = match root {
        Some(r) if !has_root => format!("{expr} in:{}", lang::quote_os(r.as_os_str())),
        _ => expr.to_owned(),
    };
    // An empty search is every entry below the root: ` in:/x` reads the
    // same as `in:/x`, but only one of them is the text a person expects.
    let rest = rest.trim().to_owned();
    Location::new(SCHEME, rest)
}

/// Where a search refined from `before` to `after` is shown: the search,
/// unless the change took its last term away, which leaves the place it
/// looked in (its trail's: the folder, or what it lists), as Escape goes
/// there. A search asked with nothing to look for (`in:/x`) stays one
/// while it is refined (how deep, hidden files).
fn refined_location(before: &str, after: &str) -> Location {
    let looks_for = |expr: &str| lang::parse(expr).is_ok_and(|q| q.expr.is_some());
    match lang::parse(after) {
        Ok(q) if q.expr.is_none() && looks_for(before) => {
            q.within.unwrap_or_else(|| Location::from_path(&q.root))
        }
        _ => Location::new(SCHEME, after),
    }
}

/// A name for a search saved without one: what it looks for and where
/// (`*.pdf modified<7d in Documents`), as `suggested_words` says it. Said
/// plainly (`Words::say_plain`): it is a name, kept as a saved search's,
/// where a mark isolating its place would be a character of it.
pub fn suggested_name(app: Option<&App>, expr: &str) -> String {
    suggested_words(app, expr).say_plain()
}

/// What a search looks for and where, as words: what it looks for as the
/// search writes it (`*.pdf modified<7d`), the place it looks in named as
/// `place_words` says. A search's title and its own crumb, said where they
/// are drawn, in the window's language, and in English for agents
/// (`App::location_title`); a saved search's name is them said plainly
/// (`suggested_name`).
pub fn suggested_words(app: Option<&App>, expr: &str) -> Words {
    let Ok(query) = lang::parse(expr) else {
        return Words::as_written(expr.to_owned());
    };
    let what = query.expr.as_ref().map_or_else(
        || {
            words!(
                query_everything = "Everything",
                note = "What a saved search of every file is named, made from its terms: Everything in Documents."
            )
        },
        |expr| Words::as_written(expr.label()),
    );
    if !query.root_given {
        return what;
    }
    words!(
        query_named_in = "{ $what } in { $place }",
        what = what,
        place = place_words(app, &query.root),
        note = "A search's title, and the name made for a saved search: what it looks for, as the search writes it (*.pdf modified<7d) or Everything, and the place or folder it looks in."
    )
}

/// A search's root as its name and its chip say it, an argument of the
/// words naming the search: as the sidebar names the place it is
/// (`Registry::place_title`), its words where they are Skwir's (a noun,
/// whose gender and forms the sentence takes: words.md, "Nouns"), a folder
/// where they are written (Papers for a Documents the user renamed); else
/// Home for the home folder, else the folder's name.
pub fn place_words(app: Option<&App>, root: &std::path::Path) -> words::Arg {
    if let Some(title) = app.and_then(|app| app.registry.place_title(&Location::from_path(root))) {
        return if title.is_message() {
            words::Arg::Words(Box::new(title))
        } else {
            Folder(title.english()).into()
        };
    }
    let home = skwir_core::os_path::home();
    if home.as_deref() == Some(root) {
        words::Arg::Words(Box::new(words!(
            query_home = "Home",
            noun,
            note = "The home folder, as a search's chip and a saved search's name say it."
        )))
    } else {
        Folder(root.file_name().map_or_else(
            || root.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        ))
        .into()
    }
}

/// The search a pane shows, or for a folder, an empty one rooted there
/// (every entry below it), which a first chip then narrows.
fn pane_search(app: &App, pane: PaneId) -> anyhow::Result<String> {
    if let Some(location) = app.pane_location(pane).filter(|l| &*l.scheme == SCHEME) {
        return Ok(location.rest);
    }
    let dir = app.pane_dir(pane).map_err(|_| {
        anyhow::anyhow!(words!(
            query_no_search_no_folder = "the pane shows no search and no folder"
        ))
    })?;
    Ok(location_for("", Some(&dir)).rest)
}

/// Change one facet of the pane's search, or start one in its folder with
/// its lens, and show it (`show_refined`).
fn refine_search(app: &App, pane: PaneId, facet: &str, value: Option<&str>) -> anyhow::Result<()> {
    let shown = app
        .pane_location(pane)
        .is_some_and(|l| &*l.scheme == SCHEME);
    let expr = pane_search(app, pane)?;
    let refined = facets::refine(&expr, facet, value).map_err(query_error)?;
    if !shown {
        return app.navigate(pane, &refined_location(&expr, &refined));
    }
    show_refined(app, pane, &expr, &refined)
}

/// Show the pane's search `expr` as `refined`: a change of its lens alone
/// in place of it, as a folder's filter changes, any other as a step Back
/// undoes; its last term taken away, the place it searched, filtered by
/// nothing. The search says its lens whole: the pane's is the one it has
/// changed.
fn show_refined(app: &App, pane: PaneId, expr: &str, refined: &str) -> anyhow::Result<()> {
    let to = refined_location(expr, refined);
    let in_place = &*to.scheme == SCHEME
        && lens::without_lens(expr).is_some_and(|rest| Some(rest) == lens::without_lens(refined));
    app.navigate_as_is(pane, &to, in_place)
}

/// Change one facet of what filters the pane (its lens, the words typed
/// over it): the location stays shown.
fn refine_filter(app: &App, pane: PaneId, facet: &str, value: Option<&str>) -> anyhow::Result<()> {
    let typed = app
        .workspace
        .read()
        .pane(pane)
        .and_then(|p| p.filter().map(str::to_owned))
        .unwrap_or_default();
    // What it applies: a part that does not read is no facet.
    let applied = lens::applied(&typed).unwrap_or_default();
    let refined = facets::refine(&applied, facet, value).map_err(query_error)?;
    set_filter(app, pane, &refined)
}

/// Filter the pane by `text` (empty: show everything), through the core.
fn set_filter(app: &App, pane: PaneId, text: &str) -> anyhow::Result<()> {
    let text = text.trim();
    app.dispatch(&Invocation::with_args(
        "filter",
        &serde_json::json!({ "text": (!text.is_empty()).then_some(text), "pane": pane }),
    ))?;
    Ok(())
}

/// Saved searches and saved places from settings, read one by one: one
/// that does not read (a hand edit) is left out and logged, the others
/// shown ([`Stored`]).
pub fn saved(app: &App) -> Vec<SavedQuery> {
    stored(app).list
}

/// The saved list as the settings file holds it.
#[derive(Default)]
struct Stored {
    /// The entries that read, in order.
    list: Vec<SavedQuery>,
    /// Those that do not, as written: kept when the list is written again.
    unread: Vec<toml::Value>,
    /// The setting holds no list at all: nothing is written over it.
    unreadable: bool,
}

/// Read the saved list one entry at a time ([`Stored`]).
fn stored(app: &App) -> Stored {
    let Some(value) = app.settings.get::<toml::Value>(SAVED_KEY) else {
        return Stored::default();
    };
    let toml::Value::Array(entries) = value else {
        tracing::warn!("{SAVED_KEY} is not a list: the saved searches are not shown");
        return Stored {
            unreadable: true,
            ..Stored::default()
        };
    };
    let mut stored = Stored::default();
    for (at, entry) in entries.into_iter().enumerate() {
        if let Ok(saved) = entry.clone().try_into::<SavedQuery>() {
            stored.list.push(saved);
        } else {
            tracing::warn!(
                entry = at,
                "a saved search does not read: left out, kept as written"
            );
            stored.unread.push(entry);
        }
    }
    stored
}

fn check(expr: &str) -> anyhow::Result<()> {
    lang::parse(expr).map(drop).map_err(query_error)
}

/// What a saved entry holds reads: a search as a search ([`check`]); a
/// saved place's filter as the `filter` command took it, its reader
/// reading what it can of any text (`lens::read_filter`), so only an
/// empty one is refused (ADR-109).
fn check_kept(expr: &str, at: Option<&Location>) -> anyhow::Result<()> {
    match at {
        None => check(expr),
        Some(_) if expr.trim().is_empty() => {
            anyhow::bail!(words!(
                query_place_needs_filter = "a saved place needs a filter"
            ))
        }
        Some(_) => Ok(()),
    }
}

/// The name a new name means: the one made from the search, or the
/// place and its filter, when empty.
fn name_or_suggested(app: &App, name: &str, key: &Key) -> String {
    let name = name.trim();
    if name.is_empty() {
        kept_name(app, key)
    } else {
        name.to_owned()
    }
}

/// A saved entry as a command names it: its `expr`, and `at` for a place.
fn key_of(expr: String, at: Option<&PathArg>) -> Key {
    Key::new(expr, at.map(saved::at_location))
}

/// What `pane` shows, as it is kept (ADR-109): its search, else its
/// location with what filters it, a remote folder by its address
/// (`App::kept_location`, ADR-077), which connects again once its mount
/// is gone.
fn shown_key(app: &App, pane: PaneId) -> anyhow::Result<Key> {
    let (location, filter) = {
        let ws = app.workspace.read();
        let p = ws
            .pane(pane)
            .ok_or_else(|| anyhow::anyhow!(words!(query_no_pane = "no such pane")))?;
        let location = p.location().cloned().ok_or_else(|| {
            anyhow::anyhow!(words!(
                query_nothing_to_save = "the pane shows nothing to save"
            ))
        })?;
        (location, p.filter().map(str::to_owned))
    };
    if &*location.scheme == SCHEME {
        return Ok(Key::from(location.rest.as_str()));
    }
    let filter = filter.ok_or_else(|| {
        anyhow::anyhow!(words!(
            query_no_search_no_filter = "the pane shows neither a search nor a filter"
        ))
    })?;
    Ok(Key::new(filter, Some(app.kept_location(&location))))
}

/// Apply `edit` to the saved searches and persist them: the edit that
/// reverts it, `None` when it changed nothing. One edit at a time.
fn apply_edit(app: &App, saving: &Mutex<()>, edit: &Edit) -> anyhow::Result<Option<Edit>> {
    let _saving = saving.lock();
    let Stored {
        mut list,
        unread,
        unreadable,
    } = stored(app);
    // A list that did not read is never written over: it is the user's.
    anyhow::ensure!(
        !unreadable,
        words!(
            query_saved_unreadable =
                "the saved searches in the settings file do not read; nothing was written"
        )
    );
    let Some(inverse) = edit.apply(&mut list)? else {
        return Ok(None);
    };
    // Each whole, as it is declared: nothing of one is left out.
    let arr = list
        .iter()
        .map(toml::Value::try_from)
        .chain(unread.into_iter().map(Ok))
        .collect::<Result<_, toml::ser::Error>>()
        .with_context(not_written)?;
    app.settings.set(SAVED_KEY, toml::Value::Array(arr));
    app.settings.save().with_context(not_written)?;
    register_places(app);
    Ok(Some(inverse))
}

/// The groups `pane` folds, where it shows the search saved under `key`:
/// not another place's, nor those of a search in an encrypted volume,
/// named after what its files say (ADR-172, 4).
fn folded_in(app: &App, pane: PaneId, key: &Key) -> Option<skwir_core::grouping::FoldedGroups> {
    let (at, folded) = {
        let ws = app.workspace.read();
        let pane = ws.pane(pane)?;
        (pane.location()?.clone(), pane.folded_groups()?)
    };
    let shown = key.at.is_none() && *at.scheme == *SCHEME && at.rest == key.expr;
    (shown && !app.is_unrecorded(&at)).then_some(folded)
}

/// Why an edit of the saved searches did nothing: they were not written,
/// the cause after it.
fn not_written() -> Words {
    words!(query_saved_not_written = "the saved searches were not written")
}

/// The command that applies `edit`, from a toast's button.
fn invocation(edit: &Edit, undo: bool) -> Invocation {
    let key = edit.key();
    let (name, mut args) = match edit {
        Edit::Add {
            name,
            before,
            folded,
            ..
        } => (
            "query.save",
            serde_json::json!({
                "name": name,
                "before": before.as_ref().map(Key::json),
                "folded": folded,
            }),
        ),
        Edit::Remove { .. } => ("query.forget", serde_json::json!({})),
        Edit::Rename { name, .. } => ("query.rename", serde_json::json!({ "name": name })),
        Edit::Move { before, .. } => (
            "query.move",
            serde_json::json!({ "before": before.as_ref().map(Key::json) }),
        ),
        Edit::Change { to, .. } => ("query.edit", serde_json::json!({ "to": to })),
    };
    args["expr"] = serde_json::json!(key.expr);
    if let Some(at) = &key.at {
        args["at"] = serde_json::json!(at.arg());
    }
    args["undo"] = serde_json::json!(undo);
    Invocation::with_args(name, &args)
}

/// The name a saved entry is given when none is: a search's from what it
/// looks for and where (`suggested_name`), a saved place's from where it
/// is and what filters it ("Pictures · kind:image", ADR-109).
fn kept_name(app: &App, key: &Key) -> String {
    match &key.at {
        None => suggested_name(Some(app), &key.expr),
        Some(at) => {
            // Said as the window says it, plainly: a name, as
            // `suggested_name` says a root.
            words!(
                query_place_named = "{ $place } · { $filter }",
                place = app.location_title(at),
                filter = suggested_words(Some(app), &key.expr),
                note = "The name made for a saved place (ADR-109): the place, then what filters it (Pictures · kind:image)."
            )
            .say_plain()
        }
    }
}

/// What an edit did, in a sentence, or what it found when it did nothing.
/// `shown` is the entry's name before the edit, when it was saved.
fn describe(app: &App, edit: &Edit, shown: Option<&str>, done: bool) -> Option<Words> {
    let name = || Name(shown.map_or_else(|| kept_name(app, edit.key()), str::to_owned));
    if edit.key().at.is_some() {
        return describe_place(edit, &name, done);
    }
    Some(match (edit, done) {
        (Edit::Add { name: new, .. }, true) => words!(
            query_search_saved = "Saved search { $name }",
            name = Name(new.clone())
        ),
        (Edit::Add { .. }, false) => words!(
            query_search_saved_already = "This search is already saved as { $name }",
            name = name()
        ),
        (Edit::Remove { .. }, true) => words!(
            query_search_removed = "Removed saved search { $name }",
            name = name()
        ),
        (Edit::Remove { .. }, false) => {
            words!(query_search_not_saved = "This search is not saved")
        }
        (Edit::Rename { name: new, .. }, true) => words!(
            query_search_renamed = "Renamed saved search { $name } to { $new }",
            name = name(),
            new = Name(new.clone())
        ),
        (Edit::Move { .. }, true) => words!(
            query_search_moved = "Moved saved search { $name }",
            name = name(),
            note = "Said once a saved search was put elsewhere in the sidebar's list."
        ),
        (Edit::Change { .. }, true) => words!(
            query_search_changed = "Changed saved search { $name }",
            name = name(),
            note = "Said once what a saved search looks for was edited."
        ),
        // Renamed to its own name, dropped where it was, edited to the same
        // search, or no longer saved: nothing to say.
        (Edit::Rename { .. } | Edit::Move { .. } | Edit::Change { .. }, false) => return None,
    })
}

/// `describe` for a saved place (ADR-109).
fn describe_place(edit: &Edit, name: &dyn Fn() -> Name, done: bool) -> Option<Words> {
    Some(match (edit, done) {
        (Edit::Add { name: new, .. }, true) => words!(
            query_place_saved = "Saved { $name }",
            name = Name(new.clone()),
            note = "Said once a place was kept with what filters it in the sidebar's Saved."
        ),
        (Edit::Add { .. }, false) => words!(
            query_place_saved_already = "This is already saved as { $name }",
            name = name(),
            note = "A place with what filters it, kept already in the sidebar's Saved."
        ),
        (Edit::Remove { .. }, true) => words!(
            query_place_removed = "Removed { $name } from Saved",
            name = name(),
            note = "Saved: the sidebar's section of saved searches and places."
        ),
        (Edit::Remove { .. }, false) => words!(
            query_place_not_saved = "This is not saved",
            note = "A place with what filters it, not kept in the sidebar's Saved."
        ),
        (Edit::Rename { name: new, .. }, true) => words!(
            query_place_renamed = "Renamed { $name } to { $new }",
            name = name(),
            new = Name(new.clone()),
            note = "A saved place renamed in the sidebar's Saved."
        ),
        (Edit::Move { .. }, true) => words!(
            query_place_moved = "Moved { $name }",
            name = name(),
            note = "A saved place put elsewhere in the sidebar's Saved."
        ),
        (Edit::Change { .. }, true) => words!(
            query_place_changed = "Changed the filter of { $name }",
            name = name()
        ),
        (Edit::Rename { .. } | Edit::Move { .. } | Edit::Change { .. }, false) => return None,
    })
}

/// Edits the saved searches (the settings file is written) and says what
/// happened with the way back: Undo, or Redo after an undo. On a worker
/// from the window's thread, else before answering: a script's, an
/// agent's or a `skwir cmd` without a window, which ends once answered.
#[derive(Clone)]
struct Editor {
    saving: Arc<Mutex<()>>,
    lifetime: CancelToken,
}

impl Editor {
    fn run(&self, app: &App, edit: Edit, undo: bool) {
        let (saving, weak) = (Arc::clone(&self.saving), app.weak());
        let save = move || {
            let Some(app) = weak.upgrade() else { return };
            let shown = saved(&app)
                .into_iter()
                .find(|s| s.key() == *edit.key())
                .map(|s| s.name);
            match apply_edit(&app, &saving, &edit) {
                Ok(Some(inverse)) => {
                    if let Some(text) = describe(&app, &edit, shown.as_deref(), true) {
                        app.notify_undoable(text, undo, invocation(&inverse, !undo));
                    }
                }
                Ok(None) => {
                    if let Some(text) = describe(&app, &edit, shown.as_deref(), false) {
                        app.notify(NotifyLevel::Info, text);
                    }
                }
                Err(error) => app.notify(
                    NotifyLevel::Error,
                    words!(
                        query_saved_not_changed = "The saved searches were not changed: { $error }",
                        error = error
                    ),
                ),
            }
            app.wake();
        };
        if skwir_core::scheduler::on_window_thread() {
            app.scheduler
                .spawn(Priority::Normal, "query-saved", self.lifetime.child(), save);
        } else {
            save();
        }
    }
}

/// An item of a saved search's own menu.
fn menu_item(title: Words, command: Invocation, order: i32, icon: &str) -> MenuItem {
    MenuItem::new("place", title, icon, order, command)
}

/// A saved search or saved place as the sidebar's Saved section shows it:
/// opened as it was kept (ADR-109), a search as its terms say, a place
/// filtered by its filter alone.
fn place(search: SavedQuery) -> Place {
    let key = search.key();
    let mut named = serde_json::json!({ "expr": search.expr });
    if let Some(at) = &search.at {
        named["at"] = serde_json::json!(at.arg());
    }
    // What its dialogs say, as data: the window says them.
    let (item, title, placeholder, rename_title, name_placeholder) = match &search.at {
        None => (
            words!(query_edit_search_menu = "Edit Search…"),
            words!(query_edit_search_title = "Edit saved search"),
            words!(
                query_edit_search_placeholder = "{ $example }  ({ $key } picks the root)",
                example = "kind:document modified:this-week *.pdf",
                key = "in:",
                note = "The example of a search in the field where a saved search is edited. example: a search, as written; key: the term that says where it looks."
            ),
            words!(query_rename_search_title = "Rename saved search"),
            words!(
                query_rename_search_placeholder = "Name (empty: made from the search)",
                note = "The field where a saved search is renamed, while empty."
            ),
        ),
        Some(_) => (
            words!(
                query_edit_filter_menu = "Edit Filter…",
                note = "A saved place's menu item: edits what filters it."
            ),
            words!(query_edit_filter_title = "Edit filter"),
            // A filter as written: no words of Skwir's.
            Words::as_written("kind:image modified:this-year report"),
            words!(
                query_rename_place_title = "Rename",
                note = "The title of the dialog renaming a saved place."
            ),
            words!(
                query_rename_place_placeholder = "Name (empty: made from the filter)",
                note = "The field where a saved place is renamed, while empty."
            ),
        ),
    };
    let rename = Invocation::with_args(
        "ui.ask",
        &serde_json::json!({
            "title": rename_title.to_data(),
            "accept": words!(query_rename_accept = "Rename", note = "The button that renames a saved search or place.").to_data(),
            "placeholder": name_placeholder.to_data(),
            "text": search.name,
            "command": "query.rename",
            "args": named,
            "field": "name",
        }),
    );
    // Rename… and the item that removes it are the sidebar's, from
    // `rename` and `forget`.
    let menu = vec![menu_item(
        item,
        Invocation::with_args(
            "ui.ask",
            &serde_json::json!({
                "title": title.to_data(),
                "accept": words!(query_edit_accept = "Save", note = "The button that keeps a saved search or filter as edited.").to_data(),
                "placeholder": placeholder.to_data(),
                "text": search.expr,
                "command": "query.edit",
                "args": named,
                "field": "to",
            }),
        ),
        // Beside Rename…, among what changes it (ADR-099).
        210,
        "search",
    )];
    let (location, opens) = match search.at {
        None => (Location::new(SCHEME, search.expr), Opens::AsKept(None)),
        Some(at) => (at, Opens::AsKept(Some(search.expr))),
    };
    Place {
        menu,
        forget: Some(Invocation::with_args("query.forget", &named)),
        reorder: Some(Reorder {
            command: Invocation::with_args("query.move", &named),
            before: key.json(),
        }),
        rename: Some(rename),
        opens,
        // A folder may be both bookmarked and saved with a filter: each is
        // a place of its own in the user's arrangement.
        key: key
            .at
            .is_some()
            .then(|| format!("{}\u{1f}{}", location, key.expr)),
        // The name the user gave it, as written.
        ..Place::new(
            GROUP,
            skwir_core::words::Words::as_written(search.name),
            "folder-saved-search",
            location,
        )
    }
}

fn register_places(app: &App) {
    app.registry
        .places
        .replace_owner(ID, saved(app).into_iter().map(place));
}

impl Plugin for QueryPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(query_plugin_title = "Search")
    }

    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            query_plugin_description = "Search as a location: name, size, date, tag, MIME, and content queries; saved searches in the sidebar"
        )
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Essentials)
    }

    fn requirements(&self) -> Vec<skwir_core::plugin::Requirement> {
        vec![skwir_core::plugin::Requirement::program(
            "plocate",
            words!(
                query_requirement_plocate =
                    "Instant name searches over whole disks (a directory walk is used otherwise)",
                note = "What stops working without plocate, on the Plugins page."
            ),
        )]
    }

    fn on_disable(&self, app: &App) {
        if let Some(lifetime) = self.lifetime.lock().take() {
            lifetime.cancel();
        }
        // A pane's lens goes with the reader the core asks
        // (`App::read_filters_again`, once the reader is withdrawn).
        app.wake();
    }

    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys.iter().any(|k| k == field::REMEMBER_KEY)
            && !app
                .settings
                .get::<bool>(field::REMEMBER_KEY)
                .unwrap_or(true)
        {
            field::forget_all(app);
        }
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Read, Capability::Programs])
    }
    fn register(&self, app: &App) {
        let lifetime = app.lifetime().child();
        if let Some(previous) = self.lifetime.lock().replace(lifetime.clone()) {
            previous.cancel();
        }
        let searches = provider::Searches::default();
        // plocate's database, a names index of `/` (ADR-150, 4).
        app.names.register(ID, Arc::new(plocate::Index::default()));
        // The system's own index, a hint for names where none answers.
        #[cfg(any(windows, target_os = "macos"))]
        app.hints.register(ID, Arc::new(system_index::Hint));
        app.register_provider(
            ID,
            Arc::new(QueryProvider::new(
                lifetime.clone(),
                searches.clone(),
                app.weak(),
            )),
        );
        // What skwir changed, an open search sees at once.
        let open_searches = searches.clone();
        app.executor
            .observe(ID, Arc::new(move |changes| searches.changed(changes)));
        // The locale's first weekday is a process away: asked once, on a
        // worker, before anyone reads a week.
        app.scheduler.spawn(
            Priority::Background,
            "calendar.week",
            lifetime.child(),
            skwir_platform::calendar::prewarm,
        );

        app.settings.declare(SettingSpec::data(
            SAVED_KEY,
            words!(
                query_saved_setting = "Saved searches shown in the sidebar, in order: { $shape }",
                shape = "[{ name, expr }]",
                note = "Read by agents: the setting holding the saved searches. shape: how each is written, as written."
            ),
            toml::Value::Array(Vec::new()),
        ));
        register_places(app);

        app.commands.register::<SearchArgs, _>(
            ID, Topic::Find,
            "query.search",
            words!(query_search = "Search"),
            words!(
                query_search_description = "Search, shown in the pane, the pane's lens added unless `as_is` (ADR-107: the terms of a filter or a search the listing can decide, kept as the pane goes elsewhere until taken off; then `entries` lists what it found; a search the pane shows already is left as it is, `refresh` lists it again): words match names; `name:`, `ext:pdf,md`, `kind:image,video` (document, text, audio, archive…), `type:dir`, `tag:x`, `content:words` or `content:/regex/`, `page:#x` (archives by the tags of a page), `comment:`, `size>10M`, `modified<7d` (also `today`, `this-week`, `2026-05`; `created`, `accessed`, and `taken` for a picture's camera clock), `rating>=4`, `near:lat,lon~5km`; `OR`, `NOT` or `-`, parentheses; `hidden:yes` looks in hidden folders, `excluded:yes` in the folders searches leave out (Settings › Exclusions: `node_modules`, caches; never a trash nor a network folder), `depth:2` bounds it. `root` (or `in:`) is where it looks",
                note = "Read by agents and in F1's list of actions. What is between backticks is written as a search writes it: keep it as it is."
            ),
            move |a, app| {
                let pane = app.pane_or_active(a.pane);
                lang::parse(&a.expr).map_err(query_error)?;
                let root = match a.root {
                    Some(r) => Some(
                        Location::parse_os(r.as_os_str())
                            .path()
                            .ok_or_else(|| anyhow::anyhow!(words!(query_root_not_path = "`root` must be a path", note = "An error of a command given a root that is no folder's path: root is the argument's name.")))?,
                    ),
                    // A pane showing another query searches from home.
                    None => app.pane_dir(pane).ok(),
                };
                let location = location_for(&a.expr, root.as_deref());
                if a.in_place {
                    // Shown as its words are typed: answered as the field
                    // decided it would be, at once (ADR-150, 13).
                    provider::as_typed(|| {
                        if a.as_is {
                            app.navigate_as_is(pane, &location, true)
                        } else {
                            app.navigate_in_place(pane, &location)
                        }
                    })?;
                } else {
                    if a.as_is {
                        app.navigate_as_is(pane, &location, false)?;
                    } else if !app.shows(pane, &location) {
                        app.navigate(pane, &location)?;
                    }
                    // Enter on what its typing showed: searched as any is.
                    if let Some(shown) = app.pane_location(pane) {
                        open_searches.searched(&shown);
                    }
                }
                if a.remember && skwir_core::permissions::agent_call().is_none() {
                    field::remember(app, &a.expr, root.as_deref());
                }
                Ok(Outcome::Done)
            },
        )
        .shows();

        app.commands.register::<ForgetRecentArgs, _>(
            ID,
            Topic::Find,
            "query.forget_recent",
            words!(query_forget_recent = "Forget a recent search"),
            words!(
                query_forget_recent_description =
                    "Take a search out of those the address field offers as run lately"
            ),
            |a, app| {
                let root = a.root.map(|r| std::path::PathBuf::from(r.as_os_str()));
                field::forget(app, &a.expr, root.as_deref());
                Ok(Outcome::Done)
            },
        );
        app.settings.declare(
            SettingSpec::toggle(
                field::REMEMBER_KEY,
                words!(query_remember_setting = "Remember recent searches"),
                words!(
                    query_remember_setting_description = "The address field offers the searches run from it lately, kept in the cache; turned off, they are forgotten."
                ),
                true,
            )
            .page(skwir_core::settings::page::GENERAL)
            .section(skwir_core::settings::section::ADDRESS),
        );
        // What the address field offers as it is typed in, and how words
        // typed over a folder filter it (ADR-098). The tags it offers are
        // kept between keys, shared with `query.complete`.
        let tag_offers = Arc::new(assist::TagOffers::default());
        app.registry.suggesters.add(
            ID,
            skwir_core::suggest::Suggester::new(field::Field {
                tags: Arc::clone(&tag_offers),
            }),
        );
        app.registry.filter_readers.add(
            ID,
            skwir_core::registry::FilterReader {
                read: Arc::new(lens::read_filter),
                leads: Some(provider::leads_of(app.weak(), lifetime.clone())),
            },
        );
        // What a sort or a grouping needs that core cannot read (ADR-130).
        let weak = app.weak();
        app.registry.sorters.add(
            ID,
            skwir_core::registry::Sorter {
                keys: Arc::new(move |sort, group| groups::keys(&weak, sort, group)),
            },
        );
        // What a sort by Dimensions or Duration reads of a file (ADR-131).
        app.fields.register(ID, Arc::new(groups::Facts));

        let editor = Editor {
            saving: Arc::clone(&self.saving),
            lifetime: lifetime.clone(),
        };
        let edits = editor.clone();
        app.commands.register::<SaveArgs, _>(
            ID,
            Topic::Find,
            "query.save",
            words!(query_save = "Save search"),
            words!(
                query_save_description = "Keep a search in the sidebar's Saved, or with `at` a place and what filters it there, shown so when opened (ADR-109); what the pane shows when `expr` is omitted"
            ),
            move |a, app| {
                let pane = app.pane_or_active(a.pane);
                let key = match a.expr {
                    Some(expr) => key_of(expr, a.at.as_ref()),
                    None => shown_key(app, pane)?,
                };
                check_kept(&key.expr, key.at.as_ref())?;
                let folded = a.folded.or_else(|| folded_in(app, pane, &key));
                let name = name_or_suggested(app, a.name.as_deref().unwrap_or_default(), &key);
                let edit = Edit::Add {
                    name,
                    key,
                    before: a.before.map(Key::from),
                    folded,
                };
                edits.run(app, edit, a.undo);
                Ok(Outcome::Done)
            },
        );

        let edits = editor.clone();
        app.commands.register::<ForgetArgs, _>(
            ID,
            Topic::Find,
            "query.forget",
            words!(query_forget = "Remove saved search"),
            words!(
                query_forget_description = "Take a saved search out of the sidebar, named by its search (a saved place by its filter and `at`) or its name"
            ),
            move |a, app| {
                let key = match (a.expr, a.name) {
                    (Some(expr), _) => key_of(expr, a.at.as_ref()),
                    (None, Some(name)) => saved(app)
                        .into_iter()
                        .find(|s| s.name == name)
                        .map(|s| s.key())
                        .ok_or_else(|| {
                            anyhow::anyhow!(words!(
                                query_no_saved_named = "no saved search named { $name }",
                                name = Name(name)
                            ))
                        })?,
                    (None, None) => anyhow::bail!(words!(
                        query_which_saved = "which saved search? Pass its `expr` or its `name`",
                        note = "An error of a command: expr and name are its arguments' names, never translated."
                    )),
                };
                edits.run(app, Edit::Remove { key }, a.undo);
                Ok(Outcome::Done)
            },
        );

        let edits = editor.clone();
        app.commands.register::<RenameArgs, _>(
            ID,
            Topic::Find,
            "query.rename",
            words!(query_rename = "Rename saved search"),
            words!(
                query_rename_description = "Change the name a saved search shows in the sidebar"
            ),
            move |a, app| {
                let key = key_of(a.expr, a.at.as_ref());
                let name = name_or_suggested(app, &a.name, &key);
                edits.run(app, Edit::Rename { key, name }, a.undo);
                Ok(Outcome::Done)
            },
        );

        let edits = editor.clone();
        app.commands.register::<MoveArgs, _>(
            ID,
            Topic::Find,
            "query.move",
            words!(query_move = "Move saved search"),
            words!(
                query_move_description =
                    "Put a saved search before another in the sidebar, or last"
            ),
            move |a, app| {
                let edit = Edit::Move {
                    key: key_of(a.expr, a.at.as_ref()),
                    before: a.before.map(Key::from),
                };
                edits.run(app, edit, a.undo);
                Ok(Outcome::Done)
            },
        );

        let edits = editor;
        app.commands.register::<EditArgs, _>(
            ID,
            Topic::Find,
            "query.edit",
            words!(query_edit = "Edit saved search"),
            words!(
                query_edit_description = "Change what a saved search looks for, or what filters a saved place; its name and place in the sidebar stay"
            ),
            move |a, app| {
                let to = a.to.trim().to_owned();
                let key = key_of(a.expr, a.at.as_ref());
                check_kept(&to, key.at.as_ref())?;
                edits.run(app, Edit::Change { key, to }, a.undo);
                Ok(Outcome::Done)
            },
        );

        app.commands
            .register::<NoArgs, _>(
                ID,
                Topic::Find,
                "query.list",
                words!(query_list = "List saved searches"),
                words!(query_list_description = "Return the saved searches, in sidebar order"),
                |_, app| Ok(Outcome::Value(serde_json::to_value(saved(app))?)),
            )
            .data();
        app.commands.register::<DescribeArgs, _>(
            ID, Topic::Find,
            "query.describe",
            words!(query_describe = "Describe search"),
            words!(
                query_describe_description = "The search's chips, as the address field draws them for a pane that shows a search: each facet (words, kind, modified, taken, size, tag, content, where; created and accessed once set) with its value and the invocation each of its choices runs, then the parts no facet holds"
            ),
            |a, app| {
                let expr = match a.expr {
                    Some(expr) => expr,
                    None => pane_search(app, app.pane_or_active(a.pane))?,
                };
                let tags_known = app.commands.get("tags.list").is_some();
                let description =
                    facets::describe(&expr, tags_known, Some(app)).map_err(query_error)?;
                Ok(Outcome::Value(serde_json::to_value(description)?))
            },
        )
        .data();
        app.commands.register::<TagChoicesArgs, _>(
            ID, Topic::Find,
            "query.tag_choices",
            words!(query_tag_choices = "Tags to refine by"),
            words!(
                query_tag_choices_description = "The Tag chip's picker: the tags on the pane's files, read from them, each refining the search (or what `refines` names: the folder's `narrowing` or `filter`)"
            ),
            |a, app| {
                // The tags plugin reads tags; without it, only a tag to type.
                let counts = app
                    .commands
                    .get("tags.list")
                    .and_then(|_| {
                        let list = Invocation::with_args(
                            "tags.list",
                            &serde_json::json!({ "pane": a.pane, "read": true }),
                        );
                        match app.dispatch(&list) {
                            Ok(Outcome::Value(v)) => serde_json::from_value(v).ok(),
                            _ => None,
                        }
                    })
                    .unwrap_or_default();
                Ok(Outcome::Value(facets::tag_choices(&counts, a.refines)))
            },
        )
        .data();
        // What the address field asks while it is typed in (`assist`).
        app.commands
            .register::<NoArgs, _>(
                ID,
                Topic::Find,
                "query.reference",
                words!(query_reference = "Say what a search takes"),
                words!(
                    query_reference_description = "What a search's text takes (ADR-137): its terms and options with what each means and examples, how terms go together, values, names' wildcards and what `content:` reads, regex signs included; each item as written, what it says and what choosing it writes"
                ),
                |_, _| Ok(Outcome::Value(serde_json::to_value(reference::reference())?)),
            )
            .data();
        app.commands
            .register::<assist::TokensArgs, _>(
                ID, Topic::Find,
                "query.tokens",
                words!(query_tokens = "Pieces of a search"),
                words!(
                    query_tokens_description = "{ $shape }: the pieces of a search's text as the parser reads them (word, key, value, option, operator, or an error with the parser's message), byte ranges; a term still being typed at `caret` is not an error yet",
                    shape = "`[{ range, kind, facet?, message? }]`",
                    note = "shape: what it answers, written as JSON."
                ),
                |a, _| {
                    let caret = a.caret.unwrap_or(a.text.len()).min(a.text.len());
                    Ok(Outcome::Value(serde_json::to_value(assist::tokens_at(
                        &a.text, caret,
                    ))?))
                },
            )
            .data();
        app.commands
            .register::<assist::CompleteArgs, _>(
                ID, Topic::Find,
                "query.complete",
                words!(query_complete = "Complete a search"),
                words!(
                    query_complete_description = "{ $shape }: what the term ending at `caret` (bytes; the end when omitted) can go on with, each item's `text` written in place of `range`: the keys a word starts, a key's values (kinds, the tags of the pane's files then the user's others, at most 200 of them, `more` counting those left out, periods, sizes, stars); `typing` when that term is still incomplete",
                    shape = "`{ range, items: [{ label, text, detail?, icon, tag? }], typing, more? }`",
                    note = "shape: what it answers, written as JSON."
                ),
                move |a, app| {
                    let caret = a.caret.unwrap_or(a.text.len());
                    let tags = tag_offers.offered(app, a.pane);
                    Ok(Outcome::Value(serde_json::to_value(assist::complete_in(
                        &a.text, caret, &tags.all,
                    ))?))
                },
            )
            .data();
        app.commands
            .register::<assist::InterpretArgs, _>(
                ID, Topic::Find,
                "query.interpret",
                words!(query_interpret = "Read words as a search"),
                words!(
                    query_interpret_description = "{ $shape } or null: plain words read as terms by rules (periods and years, kinds, extensions, sizes, the pane's tags), the rest kept as names; never applied by itself",
                    shape = "`{ label, expr }`",
                    note = "shape: what it answers, written as JSON."
                ),
                |a, app| {
                    let tags = assist::pane_tags(app, a.pane);
                    Ok(Outcome::Value(serde_json::to_value(assist::interpret(
                        &a.text, &tags,
                    ))?))
                },
            )
            .data();
        let similar_lifetime = lifetime.clone();
        app.commands.register::<SimilarArgs, _>(
            ID, Topic::Find,
            "query.similar",
            words!(query_similar = "Find similar"),
            words!(
                query_similar_description = "Search for files like the selected one: of the same kind, modified the same day, of a similar size, sharing a tag, or nearest in meaning (an index of meaning ranks them), in the folder searched or shown"
            ),
            move |a, app| {
                similar::start(app, a.pane, a.entries, a.by, &similar_lifetime)?;
                Ok(Outcome::Done)
            },
        )
        .shows();
        // By meaning is the index of meaning's item, in the same submenu,
        // withdrawn with it.
        for (title, by, when, order) in [
            // A file's likes: a place (a tag's) has none.
            // Found from the file, among what is made from it (ADR-099).
            (
                words!(
                    query_similar_kind = "Same Kind",
                    note = "An item of the context menu's Find Similar: files of the same kind."
                ),
                similar::By::Kind,
                "single !place",
                330,
            ),
            (
                words!(
                    query_similar_day = "Same Day",
                    note =
                        "An item of the context menu's Find Similar: files modified the same day."
                ),
                similar::By::Day,
                "single !place",
                331,
            ),
            (
                words!(
                    query_similar_size = "Similar Size",
                    note = "An item of the context menu's Find Similar."
                ),
                similar::By::Size,
                "single file !place",
                332,
            ),
            (
                words!(
                    query_similar_tags = "Same Tags",
                    note = "An item of the context menu's Find Similar: files sharing a tag."
                ),
                similar::By::Tags,
                "single !place",
                333,
            ),
        ] {
            app.registry.menus.add(
                ID,
                MenuItem::new(
                    "context",
                    title,
                    "search",
                    order,
                    Invocation::with_args("query.similar", &serde_json::json!({ "by": by })),
                )
                .when(when)
                .submenu(skwir_core::registry::submenus::find_similar()),
            );
        }
        app.commands.register::<RefineArgs, _>(
            ID, Topic::Find,
            "query.refine",
            words!(query_refine = "Refine search"),
            words!(
                query_refine_description = "Change one facet of the pane's search (or start one in its folder, its lens added) and show the result: a change of its lens alone in place of it, any other as a step Back undoes; its last term taken away, the pane shows the place it searched"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                refine_search(app, pane, &a.facet, a.value.as_deref())?;
                Ok(Outcome::Done)
            },
        )
        .shows();
        app.commands.register::<PaneOnly, _>(
            ID, Topic::Find,
            "query.here",
            words!(query_here = "This folder only"),
            words!(
                query_here_description = "Show the pane's search as the folder it looks in, filtered by its words, when the folder alone can tell them; else search that folder alone. A folder stays as it is"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let Some(search) = app.pane_location(pane).filter(|l| &*l.scheme == SCHEME) else {
                    return Ok(Outcome::Done);
                };
                let q = lang::parse(&search.rest).map_err(query_error)?;
                if q.within.is_some() {
                    anyhow::bail!(words!(
                        query_place_not_below = "a place is searched as it lists, never below it"
                    ));
                }
                if let Some(words) = facets::as_filter(&search.rest) {
                    app.navigate(pane, &Location::from_path(&q.root))?;
                    let words = words.trim();
                    app.dispatch(&Invocation::with_args(
                        "filter",
                        &serde_json::json!({ "text": (!words.is_empty()).then_some(words), "pane": pane }),
                    ))?;
                } else {
                    let refined = facets::refine(&search.rest, "where", Some("here"))
                        .map_err(query_error)?;
                    app.navigate(pane, &Location::new(SCHEME, refined))?;
                }
                Ok(Outcome::Done)
            },
        )
        .shows();
        app.commands.register::<PaneOnly, _>(
            ID, Topic::Find,
            "query.below",
            words!(query_below = "This folder and its subfolders"),
            words!(
                query_below_description = "Search the pane's folder and its subfolders for what filters it: its lens and the words typed over it"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let (folder, typed) = {
                    let ws = app.workspace.read();
                    let p = ws
                        .pane(pane)
                        .ok_or_else(|| anyhow::anyhow!(words!(query_no_pane_numbered = "no pane { $pane }", pane = pane.0.to_string(), note = "pane: a pane's number, as agents name it.")))?;
                    let folder = p.location().and_then(Location::path).ok_or_else(|| {
                        anyhow::anyhow!(words!(
                            query_only_folders_below = "the pane shows no folder: only a folder's subfolders can be searched"
                        ))
                    })?;
                    (folder, p.filter().map(str::to_owned).unwrap_or_default())
                };
                // Its lens is in its words: they say it whole.
                let applied = lens::applied(&typed).unwrap_or_default();
                app.navigate_as_is(pane, &location_for(applied.trim(), Some(&folder)), false)?;
                Ok(Outcome::Done)
            },
        )
        .shows();
        app.commands.register::<NarrowArgs, _>(
            ID, Topic::Find,
            "query.narrow",
            words!(query_narrow = "Change the lens"),
            words!(
                query_narrow_description = "Change one facet of the pane's lens (ADR-107: what of its filter or its search the listing can decide, its files of a kind, a year, with or without a tag), kept as the pane shows other locations until taken off: a search's in place of it, anything else's filter; without `facet`, take the lens off"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                let search = app
                    .pane_location(pane)
                    .is_some_and(|l| &*l.scheme == SCHEME);
                if let Some(facet) = a.facet.as_deref()
                    && matches!(facet, "content" | "taken" | "words")
                {
                    anyhow::bail!(words!(
                        query_not_a_lens = "a lens is what is known of the files: `{ $facet }` is a search's (what they contain, when a picture was taken, the names)",
                        facet = facet,
                        note = "An error of Change the lens. facet: the facet asked, as a command names it (content, taken, words)."
                    ));
                }
                match (a.facet, search) {
                    (Some(facet), true) => refine_search(app, pane, &facet, a.value.as_deref())?,
                    (Some(facet), false) => refine_filter(app, pane, &facet, a.value.as_deref())?,
                    (None, true) => {
                        let expr = pane_search(app, pane)?;
                        let rest = lens::without_lens(&expr).unwrap_or_else(|| expr.clone());
                        show_refined(app, pane, &expr, &rest)?;
                    }
                    (None, false) => {
                        let typed = app
                            .workspace
                            .read()
                            .pane(pane)
                            .and_then(|p| p.filter().map(str::to_owned))
                            .unwrap_or_default();
                        let applied = lens::applied(&typed).unwrap_or_default();
                        let rest = lens::without_lens(&applied).unwrap_or_default();
                        set_filter(app, pane, &rest)?;
                    }
                }
                Ok(Outcome::Done)
            },
        )
        .shows();
        app.commands.register::<RefineArgs, _>(
            ID, Topic::Find,
            "query.filter",
            words!(query_filter = "Filter folder"),
            words!(
                query_filter_description = "Change one facet of what filters the pane (the words typed over it in the address field, its lens), as `query.refine` changes a search's; the location stays shown"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                refine_filter(app, pane, &a.facet, a.value.as_deref())?;
                Ok(Outcome::Done)
            },
        )
        .shows();
        app.commands
            .register::<PaneOnly, _>(
                ID, Topic::Find,
                "query.describe_filter",
                words!(query_describe_filter = "Describe filter"),
                words!(
                    query_describe_filter_description = "{ $shape }: what filters the pane (its lens and the words typed over it, ADR-107) as a search's chips (`query.describe`), each choice changing it (`query.filter`): how deep it looks (a folder's: this folder only, or its subfolders searched, `query.below`), then each facet, set and not",
                    shape = "`{ depth, filter }`",
                    note = "shape: what it answers, written as JSON."
                ),
                |a, app| {
                    let pane = app.pane_or_active(a.pane);
                    let (typed, folder) = {
                        let ws = app.workspace.read();
                        let p = ws
                            .pane(pane)
                            .ok_or_else(|| anyhow::anyhow!(words!(query_no_pane_numbered = "no pane { $pane }", pane = pane.0.to_string(), note = "pane: a pane's number, as agents name it.")))?;
                        (
                            p.filter().map(str::to_owned).unwrap_or_default(),
                            p.location().is_some_and(Location::is_path),
                        )
                    };
                    let tags_known = app.commands.get("tags.list").is_some();
                    let applied = lens::applied(&typed).unwrap_or_default();
                    let filter = facets::describe_for(facets::Refines::Filter, &applied, tags_known, Some(app))
                        .map(|d| d.chips)
                        .map_err(query_error)?;
                    // How deep the words look: a folder's alone, its
                    // subfolders searched for them (ADR-098).
                    let depth = folder.then(|| facets::Chip {
                        id: "where".into(),
                        title: words!(
                            query_depth_chip = "This folder only",
                            note = "A filter's chip: how deep its words look, a folder's own files alone."
                        ),
                        value: None,
                        written: None,
                        icon: "filter".into(),
                        choices: vec![
                            facets::Choice {
                                label: words!(
                                    query_depth_here = "This folder only",
                                    note = "A choice of a filter's chip: the folder's own files alone."
                                ),
                                command: Invocation::new("query.here"),
                                active: true,
                            },
                            facets::Choice {
                                label: words!(
                                    query_depth_below = "This folder and its subfolders",
                                    note = "A choice of a filter's chip: the folder searched with its subfolders."
                                ),
                                command: Invocation::new("query.below"),
                                active: false,
                            },
                        ],
                        clear: None,
                        segments: Vec::new(),
                        lens: false,
                    });
                    Ok(Outcome::Value(serde_json::json!({
                        "depth": depth,
                        "filter": filter,
                    })))
                },
            )
            .data();
        app.commands.register::<LocationArgs, _>(
            ID, Topic::Find,
            "query.location",
            words!(query_location = "Search location"),
            words!(
                query_location_description = "{ $shape }: the search for one facet's value (`tag` `work`, or `tag` alone for any tag) from `root` or the home folder, for whoever shows or runs a search without writing its syntax",
                shape = "`{ location }`",
                note = "shape: what it answers, written as JSON."
            ),
            |a, _| {
                let expr = match (a.facet.as_str(), a.value) {
                    ("tag", None) => lang::Term::AnyTag.to_string(),
                    (_, None) => {
                        return Err(query_error(words!(
                            query_needs_value = "`{ $facet }` needs a value",
                            facet = a.facet.as_str(),
                            note = "facet: the facet asked, as a command names it (tag, kind)."
                        )));
                    }
                    (facet, Some(value)) => {
                        facets::refine("", facet, Some(&value)).map_err(query_error)?
                    }
                };
                let expr = if a.hidden {
                    facets::refine(&expr, "where", Some("hidden")).map_err(query_error)?
                } else {
                    expr
                };
                let root = match a.root {
                    Some(r) => Some(
                        Location::parse_os(r.as_os_str())
                            .path()
                            .ok_or_else(|| anyhow::anyhow!(words!(query_root_not_path = "`root` must be a path", note = "An error of a command given a root that is no folder's path: root is the argument's name.")))?,
                    ),
                    None => None,
                };
                let location = location_for(&expr, root.as_deref());
                Ok(Outcome::Value(
                    serde_json::json!({ "location": location.to_string() }),
                ))
            },
        )
        .data();
        app.registry.keepers.add(
            ID,
            Keeper {
                scheme: SCHEME.into(),
                filtered: false,
                save: Invocation::new("query.save"),
                save_title: words!(
                    query_keep_search = "Save this search",
                    note = "The pane's keep button over a search: keeps it in the sidebar's Saved."
                ),
                forget_title: words!(
                    query_unkeep_search = "Remove saved search",
                    note = "The pane's keep button over a saved search: takes it out of the sidebar's Saved."
                ),
                keeps: None,
            },
        );
        // Anything shown filtered is kept with its filter, beside the
        // saved searches (ADR-109): the filter is this plugin's to read.
        app.registry.keepers.add(
            ID,
            Keeper {
                scheme: SCHEME.into(),
                filtered: true,
                save: Invocation::new("query.save"),
                save_title: words!(
                    query_keep_place = "Save with this filter",
                    note = "The pane's keep button over a filtered place: keeps it with its filter in the sidebar's Saved."
                ),
                forget_title: words!(
                    query_unkeep_place = "Remove from Saved",
                    note = "The pane's keep button over a saved place: takes it out of the sidebar's Saved."
                ),
                keeps: None,
            },
        );

        app.registry.keymap.add(
            ID,
            KeyBinding {
                keys: "ctrl-f".into(),
                command: Invocation::new("ui.search"),
                when: None,
            },
        );
        app.registry.menus.add(
            ID,
            MenuItem::new(
                "context",
                words!(
                    query_search_here = "Search here…",
                    note = "A context menu's item over a folder's background: opens the search in the address field."
                ),
                "search",
                420,
                Invocation::new("ui.search"),
            )
            .when("empty folder"),
        );
    }
}

#[cfg(test)]
// Helpers of the tests that run on Unix alone (ADR-035).
#[cfg_attr(not(unix), allow(dead_code, unused_imports))]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;
    use skwir_core::location::ListingEvent;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    /// Words carried as data (or text) in JSON, read back in English.
    fn english(value: &serde_json::Value) -> String {
        serde_json::from_value::<Words>(value.clone())
            .map(|words| words.english())
            .unwrap_or_default()
    }

    #[test]
    fn generated_locations_preserve_literal_roots() {
        for root in [
            "/images/2026-08 Trip d'Example - Summit",
            "/images/d'Example",
            "/images/two words",
            "/images/(trip)",
            "/images/\"trip\"",
            "/images/back\\slash",
            "/images/back\\slash with space\\",
            "/images/tab\there",
            "/images/new\nline",
            "/images/unicode\u{2003}space",
        ] {
            let location = location_for("type:file", Some(Path::new(root)));
            let parsed = lang::parse(&location.rest).unwrap();
            assert_eq!(parsed.root, Path::new(root));
            // The canonical query printer must preserve the same root too.
            assert_eq!(lang::parse(&parsed.to_string()).unwrap().root, parsed.root);
        }
    }

    /// A tree with varied names, sizes, mtimes, contents, and a hidden dir.
    #[allow(
        clippy::duration_suboptimal_units,
        reason = "thirty days, as a Duration has no days"
    )]
    fn tree(root: &Path) {
        std::fs::create_dir_all(root.join("docs/deep/deeper")).unwrap();
        std::fs::create_dir_all(root.join(".hidden")).unwrap();
        std::fs::create_dir_all(root.join("pics")).unwrap();
        std::fs::write(root.join("docs/report.pdf"), vec![0u8; 3000]).unwrap();
        std::fs::write(root.join("docs/notes.txt"), "hello world\nneedle here\n").unwrap();
        std::fs::write(root.join("docs/deep/old.txt"), "ancient").unwrap();
        std::fs::write(root.join("docs/deep/deeper/bottom.md"), "x").unwrap();
        std::fs::write(root.join("pics/cat.png"), vec![1u8; 20_000]).unwrap();
        std::fs::write(root.join("pics/dog.JPG"), vec![1u8; 10]).unwrap();
        std::fs::write(root.join(".hidden/secret.txt"), "needle").unwrap();
        std::fs::write(root.join("binary.dat"), b"nee\x00dle").unwrap();
        let old = SystemTime::now() - Duration::from_secs(30 * 86_400);
        std::fs::File::options()
            .write(true)
            .open(root.join("docs/deep/old.txt"))
            .unwrap()
            .set_modified(old)
            .unwrap();
    }

    fn run(app: &App, expr: &str, root: &Path) -> BTreeSet<String> {
        let loc = location_for(expr, Some(root));
        let open = app
            .open_location(&loc)
            .unwrap_or_else(|e| panic!("{expr}: {e:#}"));
        let mut names = BTreeSet::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            match open
                .events()
                .recv_deadline(deadline)
                .expect("query completes")
            {
                ListingEvent::Added(batch) | ListingEvent::Updated(batch) => {
                    for e in batch {
                        let p = open.path_of(e.id).expect("path_of");
                        // Written with `/` on every system.
                        let relative: Vec<String> = p
                            .strip_prefix(root)
                            .unwrap()
                            .components()
                            .map(|c| c.as_os_str().to_string_lossy().into_owned())
                            .collect();
                        names.insert(relative.join("/"));
                    }
                }
                ListingEvent::Complete => break,
                ListingEvent::Error(e) => panic!("{expr}: {e}"),
                ListingEvent::Removed(_)
                | ListingEvent::Unreadable(_)
                | ListingEvent::Renamed(_)
                | ListingEvent::Changed
                | ListingEvent::RestsOn(_)
                | ListingEvent::WalkedWithout(_)
                | ListingEvent::LeftOut(_)
                | ListingEvent::SaysMatches
                | ListingEvent::Redirect(_)
                | ListingEvent::Moved(_) => {}
            }
        }
        names
    }

    fn set(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    /// A file found under several names is a result under each, the same
    /// name in two folders too (as pnpm links `node_modules`, ADR-049).
    #[cfg(unix)]
    #[test]
    fn a_file_found_under_several_names_is_a_result_under_each() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("t");
        std::fs::create_dir_all(root.join("one")).unwrap();
        std::fs::create_dir_all(root.join("two")).unwrap();
        std::fs::write(root.join("one/LICENSE"), "MIT licence").unwrap();
        std::fs::hard_link(root.join("one/LICENSE"), root.join("two/LICENSE")).unwrap();
        std::fs::hard_link(root.join("one/LICENSE"), root.join("one/COPYING")).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        assert_eq!(
            run(&app, "content:MIT", &root),
            set(&["one/COPYING", "one/LICENSE", "two/LICENSE"])
        );
    }

    #[test]
    fn queries_over_a_tree() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("t");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);

        assert_eq!(
            run(&app, "*.txt", &root),
            set(&["docs/notes.txt", "docs/deep/old.txt"])
        );
        assert_eq!(
            run(&app, "*.txt hidden:true", &root),
            set(&["docs/notes.txt", "docs/deep/old.txt", ".hidden/secret.txt"])
        );
        assert_eq!(
            run(&app, "ext:png,jpg", &root),
            set(&["pics/cat.png", "pics/dog.JPG"])
        );
        assert_eq!(
            run(&app, "type:dir", &root),
            set(&["docs", "docs/deep", "docs/deep/deeper", "pics"])
        );
        assert_eq!(run(&app, "type:dir depth:1", &root), set(&["docs", "pics"]));
        assert_eq!(
            run(&app, "size>1k", &root),
            set(&["docs/report.pdf", "pics/cat.png"])
        );
        assert_eq!(
            run(&app, "size<100 type:file", &root),
            set(&[
                "docs/notes.txt",
                "docs/deep/old.txt",
                "docs/deep/deeper/bottom.md",
                "pics/dog.JPG",
                "binary.dat"
            ])
        );
        assert_eq!(run(&app, "modified>7d", &root), set(&["docs/deep/old.txt"]));
        assert_eq!(
            run(&app, "*.txt modified<7d", &root),
            set(&["docs/notes.txt"])
        );
        assert_eq!(run(&app, "content:needle", &root), set(&["docs/notes.txt"]));
        assert_eq!(
            run(&app, "content:/^hello/", &root),
            set(&["docs/notes.txt"])
        );
        assert_eq!(
            run(&app, "NOT type:dir -ext:txt depth:2", &root),
            set(&[
                "docs/report.pdf",
                "pics/cat.png",
                "pics/dog.JPG",
                "binary.dat"
            ])
        );
        assert_eq!(
            run(&app, "cat OR dog", &root),
            set(&["pics/cat.png", "pics/dog.JPG"])
        );
        // Types from the free desktops' database (step E, ADR-035).
        if cfg!(target_os = "linux") {
            assert_eq!(
                run(&app, "mime:image/*", &root),
                set(&["pics/cat.png", "pics/dog.JPG"])
            );
            assert_eq!(
                run(&app, "kind:image", &root),
                set(&["pics/cat.png", "pics/dog.JPG"])
            );
            assert_eq!(
                run(&app, "kind:documents,folders depth:1", &root),
                set(&["docs", "pics"])
            );
            assert_eq!(
                run(&app, "kind:document", &root),
                set(&["docs/report.pdf", "docs/deep/deeper/bottom.md"])
            );
            // Whatever the time of day: last week began at least seven days
            // ago, and old.txt was modified thirty days ago.
            assert_eq!(
                run(&app, "kind:text modified>=last-week", &root),
                set(&["docs/notes.txt", "docs/deep/deeper/bottom.md"])
            );
        }
        assert_eq!(
            run(&app, "(report OR notes) ext:txt", &root),
            set(&["docs/notes.txt"])
        );
        // `in:` inside the expression wins over the root argument; a relative
        // one cannot be resolved and the location refuses to open.
        assert!(
            app.open_location(&location_for("in:docs/deep", Some(&root)))
                .is_err()
        );
        assert_eq!(
            run(
                &app,
                &format!("in:{} ext:md", root.join("docs").display()),
                &root
            ),
            set(&["docs/deep/deeper/bottom.md"])
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_found_as_what_it_leads_to() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("t");
        tree(&root);
        let link = |target: &str, name: &str| {
            std::os::unix::fs::symlink(target, root.join(name)).unwrap();
        };
        // No link's own name says what it leads to.
        link("pics/cat.png", "a cat's link");
        link("docs", "docs link");
        link("docs/notes.txt", "notes link");
        link("nowhere.png", "broken.png");
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);

        // Type terms match what a link opens; a broken link is of no kind.
        assert_eq!(
            run(&app, "kind:image", &root),
            set(&["pics/cat.png", "pics/dog.JPG", "a cat's link"])
        );
        assert_eq!(
            run(&app, "mime:image/png", &root),
            set(&["pics/cat.png", "a cat's link"])
        );
        assert_eq!(run(&app, "mime:inode/symlink", &root), set(&["broken.png"]));
        // A link to a folder is one, and a link still; the search does
        // not go down into it (no loops, no file found twice).
        assert_eq!(
            run(&app, "type:dir depth:1", &root),
            set(&["docs", "pics", "docs link"])
        );
        assert_eq!(
            run(&app, "type:symlink", &root),
            set(&["a cat's link", "docs link", "notes link", "broken.png"])
        );
        // What reads a file reads it through the link.
        assert_eq!(
            run(&app, "content:needle", &root),
            set(&["docs/notes.txt", "notes link"])
        );
        // Name terms keep the link's own name.
        assert_eq!(
            run(&app, "ext:png", &root),
            set(&["pics/cat.png", "broken.png"])
        );
    }

    // Pipes are made with mknodat, Linux's alone here (ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_pipe_is_found_as_what_it_is_and_never_read() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("t");
        tree(&root);
        // Named as a picture: the name says nothing of what it is.
        rustix::fs::mknodat(
            rustix::fs::CWD,
            root.join("stream.png"),
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::from_raw_mode(0o600),
            0,
        )
        .unwrap();
        std::os::unix::fs::symlink("stream.png", root.join("a pipe's link")).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);

        assert_eq!(
            run(&app, "kind:image", &root),
            set(&["pics/cat.png", "pics/dog.JPG"])
        );
        assert_eq!(
            run(&app, "mime:inode/fifo", &root),
            set(&["stream.png", "a pipe's link"])
        );
        assert!(!run(&app, "type:file", &root).contains("stream.png"));
        // A search that reads files skips it rather than wait for a writer.
        assert_eq!(run(&app, "content:needle", &root), set(&["docs/notes.txt"]));
        // Name terms keep its own name.
        assert!(run(&app, "ext:png", &root).contains("stream.png"));
    }

    #[test]
    fn hydrate_updates_and_removed_on_vanish() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("t");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let open = app
            .open_location(&location_for("*.png", Some(&root)))
            .unwrap();
        let mut listing = skwir_core::Listing::default();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while !listing.is_complete() {
            listing.apply(open.events().recv_deadline(deadline).unwrap());
        }
        assert_eq!(listing.len(), 1);
        let id = listing.ids().next().unwrap();
        assert!(
            listing.get(id).unwrap().metadata.is_hydrated(),
            "matches are stat-ed for identity"
        );
        std::fs::remove_file(root.join("pics/cat.png")).unwrap();
        open.hydrate(&[id], skwir_core::scheduler::Priority::Visible);
        loop {
            let ev = open.events().recv_deadline(deadline).unwrap();
            let removed = matches!(ev, ListingEvent::Removed(_));
            listing.apply(ev);
            if removed {
                break;
            }
        }
        assert!(listing.is_empty());
    }

    /// The notification the last edit ended with: edits run on a worker,
    /// so each test step waits for it before the next.
    fn note(app: &App) -> skwir_core::app::Notification {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let mut notes = app.take_notifications();
            if let Some(last) = notes.pop() {
                assert!(notes.is_empty(), "one edit, one notification: {notes:?}");
                return last;
            }
            assert!(std::time::Instant::now() < deadline, "no notification");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Run `name` and return its notification's action (Undo or Redo).
    fn edit(app: &App, name: &str, args: serde_json::Value) -> Invocation {
        let invocation = Invocation {
            name: name.into(),
            args,
        };
        app.dispatch(&invocation).unwrap();
        let note = note(app);
        note.actions
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{name}: {}", note.text))
            .command
    }

    fn exprs(app: &App) -> Vec<String> {
        saved(app).into_iter().map(|s| s.expr).collect()
    }

    // A name holding `"`, which Windows refuses.
    #[cfg(unix)]
    #[test]
    fn saved_searches_are_kept_edited_and_undone() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("it's a \"root\"");
        std::fs::create_dir(&root).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        assert!(app.provider(SCHEME).is_some());

        // The pane's search, kept through the core command the button and
        // Ctrl+D run, named after what it looks for and where.
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        app.dispatch(&Invocation::with_args(
            "query.search",
            &serde_json::json!({ "expr": "ext:pdf" }),
        ))
        .unwrap();
        let shown = app.pane_location(pane).unwrap();
        let first = shown.rest.clone();
        let undo = edit(&app, "keep", serde_json::json!({}));
        assert_eq!(exprs(&app), [first.as_str()]);
        assert_eq!(saved(&app)[0].name, "ext:pdf in it's a \"root\"");
        let places = app.registry.places.all();
        assert_eq!(places.len(), 1);
        assert_eq!(places[0].group, GROUP);
        assert_eq!(
            places[0].location, shown,
            "the place is what the pane shows"
        );
        assert!(places[0].forget.is_some() && places[0].reorder.is_some());
        // Keeping it again says so and changes nothing.
        app.dispatch(&Invocation::new("keep")).unwrap();
        let again = note(&app);
        assert!(again.actions.is_empty() && again.text.english().contains("already saved"));
        // Undo, then Redo, from the notifications' buttons.
        let redo = edit(&app, &undo.name, undo.args.clone());
        assert!(exprs(&app).is_empty());
        assert_eq!(redo.args["undo"], serde_json::json!(false));
        edit(&app, &redo.name, redo.args.clone());
        assert_eq!(exprs(&app), [first.as_str()]);

        // An invalid search is refused before anything is written.
        let save = |name: &str, expr: &str| serde_json::json!({ "name": name, "expr": expr });
        assert!(
            app.dispatch(&Invocation::with_args("query.save", &save("bad", "(x")))
                .is_err()
        );
        edit(&app, "query.save", save("Big PDFs", "ext:pdf size>10M"));
        edit(&app, "query.save", save("Recent", "modified<7d"));
        let all = [first.as_str(), "ext:pdf size>10M", "modified<7d"];
        assert_eq!(exprs(&app), all);

        // Put in order by dragging: before another, or last; and back.
        let undo = edit(
            &app,
            "query.move",
            serde_json::json!({ "expr": "modified<7d", "before": first }),
        );
        assert_eq!(exprs(&app), [all[2], all[0], all[1]]);
        edit(&app, &undo.name, undo.args.clone());
        assert_eq!(exprs(&app), all);

        // Renamed; an empty name is the one made from the search.
        let undo = edit(
            &app,
            "query.rename",
            serde_json::json!({ "expr": "modified<7d", "name": "  " }),
        );
        assert_eq!(saved(&app)[2].name, "modified<7d");
        edit(&app, &undo.name, undo.args.clone());
        assert_eq!(saved(&app)[2].name, "Recent");

        // Edited: the search changes, its name and place stay.
        let change = |to: &str| serde_json::json!({ "expr": "ext:pdf size>10M", "to": to });
        assert!(
            app.dispatch(&Invocation::with_args("query.edit", &change("size>")))
                .is_err()
        );
        edit(&app, "query.edit", change(" ext:pdf size>1G "));
        assert_eq!(exprs(&app), [all[0], "ext:pdf size>1G", all[2]]);
        assert_eq!(saved(&app)[1].name, "Big PDFs");

        // Removed by its name, as before, or by the place's own command.
        edit(
            &app,
            "query.forget",
            serde_json::json!({ "name": "Recent" }),
        );
        assert!(
            app.dispatch(&Invocation::with_args(
                "query.forget",
                &serde_json::json!({ "name": "Recent" })
            ))
            .is_err()
        );
        let forget = app.registry.places.all()[0].forget.clone().unwrap();
        edit(&app, &forget.name, forget.args.clone());
        assert_eq!(exprs(&app), ["ext:pdf size>1G"]);

        assert!(app.registry.keymap.all().iter().any(|b| b.keys == "ctrl-f"));
        assert!(app.plugins.set_enabled(ID, false, &app));
        assert!(app.provider(SCHEME).is_none());
        assert!(app.commands.get("query.search").is_none());
        assert!(app.registry.places.all().is_empty());
        assert!(app.registry.keepers.all().is_empty());
        assert!(app.registry.keymap.all().is_empty());
        assert!(app.registry.menus.all().is_empty());
        assert!(
            app.settings
                .schema()
                .iter()
                .all(|s| !s.key.starts_with("query."))
        );
        // Nothing keeps searches any more.
        assert!(app.dispatch(&Invocation::new("keep")).is_err());
    }

    /// Find Similar's items are in the submenu core owns, where an index
    /// of meaning adds its own (By Meaning): one submenu, whoever fills it.
    #[test]
    fn find_similar_is_the_submenu_core_owns() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let items = app.registry.menus.all();
        let similar: Vec<Option<&str>> = items
            .iter()
            .filter(|item| &*item.command.name == "query.similar")
            .map(skwir_core::registry::MenuItem::submenu_id)
            .collect();
        assert_eq!(similar, [Some("find_similar"); 4]);
    }

    /// An index of meaning standing in: ranks these files (real paths)
    /// whatever the words or the file, as of no time it says.
    struct Ranking(Vec<(PathBuf, f32)>);

    impl skwir_core::hints::HintProvider for Ranking {
        fn id(&self) -> &'static str {
            "ranking"
        }
        fn candidates(&self, _: &str, _: &str, _: &Path, _: &CancelToken) -> Option<Vec<PathBuf>> {
            None
        }
        fn scored(
            &self,
            key: &str,
            _: &str,
            _: &Path,
            limit: usize,
            _: &CancelToken,
        ) -> Option<Vec<(PathBuf, f32)>> {
            [skwir_core::hints::MEANING, skwir_core::hints::LIKE]
                .contains(&key)
                .then(|| self.0.iter().take(limit).cloned().collect())
        }
    }

    /// A search by meaning run as the address field runs it (`about:`, or
    /// `like:` a file, never shown itself): shown best first, whatever the
    /// pane was sorted by, its other terms filtering the ranking, never
    /// what was not ranked; the pane's own order back once it shows a
    /// folder. Refused within a place that is no folder.
    #[test]
    fn a_search_by_meaning_is_shown_best_first() {
        let tmp = tempfile::tempdir().unwrap();
        // Windows refuses a double quote in a name (os error 123).
        let root = tmp.path().join(if cfg!(windows) {
            "it's 'bills' é"
        } else {
            "it's \"bills\" é"
        });
        std::fs::create_dir(&root).unwrap();
        let files = [
            ("l'été bills.pdf", Some(0.6)),
            ("it's a bill.txt", Some(0.9)),
            ("near é.pdf", Some(0.8)),
            ("far ü.pdf", Some(0.1)),
            ("unranked bills.pdf", None),
        ];
        for (name, _) in files {
            std::fs::write(root.join(name), "x").unwrap();
        }
        let real = skwir_core::os_path::canonical(&root).unwrap();
        let ranked = files
            .iter()
            .filter_map(|(name, score)| Some((real.join(name), (*score)?)))
            .collect();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        app.hints.register("test", Arc::new(Ranking(ranked)));
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        let own = app.workspace.read().pane(pane).unwrap().sort;
        assert_eq!(own.key, skwir_core::location::SortKey::Name);
        let shown = || -> Vec<String> {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            p.order()
                .iter()
                .filter_map(|id| p.entry(*id))
                .map(|e| e.name_str().into_owned())
                .collect()
        };
        let search = |expr: &str| {
            app.dispatch(&Invocation::with_args(
                "query.search",
                &serde_json::json!({ "expr": expr, "root": root }),
            ))
            .unwrap();
            assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        };

        // Like a file, never itself. First, before `ext:pdf` below is kept
        // as the pane's lens.
        search("like:\"near é.pdf\"");
        assert_eq!(shown(), ["it's a bill.txt", "l'été bills.pdf", "far ü.pdf"]);
        let sort = app.workspace.read().pane(pane).unwrap().sort;
        assert_eq!(
            (sort.key, sort.ascending),
            (skwir_core::location::SortKey::Score, false)
        );
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        assert_eq!(app.workspace.read().pane(pane).unwrap().sort, own);

        search("about:bills");
        assert_eq!(
            shown(),
            [
                "it's a bill.txt",
                "near é.pdf",
                "l'été bills.pdf",
                "far ü.pdf"
            ]
        );
        let sort = app.workspace.read().pane(pane).unwrap().sort;
        assert_eq!(
            (sort.key, sort.ascending),
            (skwir_core::location::SortKey::Score, false)
        );
        // Said to agents: the index it rests on, which says nothing of the
        // folder searched (the stand-in), so outside of what it covers.
        let Outcome::Value(answer) = app
            .dispatch(&Invocation::with_args("entries", &serde_json::json!({})))
            .unwrap()
        else {
            panic!("entries answers a value");
        };
        assert_eq!(
            answer["index"],
            serde_json::json!({
                "by": "the index of meaning",
                "proof": "not_covered",
                "at": null,
                "why": "outside",
            })
        );
        search("about:\"what bills say\" ext:pdf");
        assert_eq!(shown(), ["near é.pdf", "l'été bills.pdf", "far ü.pdf"]);

        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        assert_eq!(app.workspace.read().pane(pane).unwrap().sort, own);

        let within = location_for("about:bills in:recent:", None);
        let refused = app.open_location(&within).err().expect("refused");
        assert!(
            format!("{refused:#}").contains("about: searches folders, not recent:"),
            "{refused:#}"
        );
        let within = location_for("like:a.pdf in:recent:", None);
        let refused = app.open_location(&within).err().expect("refused");
        assert!(
            format!("{refused:#}").contains("like: searches folders, not recent:"),
            "{refused:#}"
        );
    }

    /// A search by meaning that asked its index no deeper while the index
    /// may rank more says so to agents: `entries`' `index` says how many of
    /// the files nearest by meaning it looked at (`nearest`), more may pass
    /// (ADR-094, amended 2026-12-09).
    #[test]
    fn a_search_by_meaning_asked_no_deeper_says_so_to_agents() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("l'été ü");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("bill é.pdf"), "x").unwrap();
        let real = skwir_core::os_path::canonical(&root).unwrap();
        // The one file there ranked first, then hidden files the search
        // leaves out: none of those passes, every round asks for more.
        let hidden =
            (0..provider::MEANING_DEEPEST).map(|i| (real.join(format!(".{i} ü.pdf")), 0.5));
        let ranked = std::iter::once((real.join("bill é.pdf"), 1.0))
            .chain(hidden)
            .collect();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        app.hints.register("test", Arc::new(Ranking(ranked)));
        let pane = app.workspace.read().active_id();
        app.dispatch(&Invocation::with_args(
            "query.search",
            &serde_json::json!({ "expr": "about:bills", "root": root }),
        ))
        .unwrap();
        // Tens of thousands of paths ranked: seconds in a debug build, more
        // under Wine.
        assert!(app.pump_until_complete(pane, Duration::from_secs(120)));
        let Outcome::Value(answer) = app
            .dispatch(&Invocation::with_args("entries", &serde_json::json!({})))
            .unwrap()
        else {
            panic!("entries answers a value");
        };
        assert_eq!(answer["total"], 1);
        assert_eq!(
            answer["index"],
            serde_json::json!({
                "by": "the index of meaning",
                "proof": "not_covered",
                "at": null,
                "why": "outside",
                "nearest": 51_200,
            })
        );
    }

    /// A terminal or a command run from a search works in the folder that
    /// holds the selection: the search itself is no folder.
    #[test]
    fn a_search_works_in_the_folder_of_its_selection() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("t");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &location_for("*.txt", Some(&root)))
            .unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        assert!(app.pane_dir(pane).is_err());
        assert!(app.work_dir(pane).is_err(), "nothing selected, no folder");
        let select = |names: &[&str]| {
            app.dispatch(&Invocation::with_args(
                "select",
                &serde_json::json!({ "names": names }),
            ))
            .unwrap();
        };
        select(&["old.txt"]);
        assert_eq!(app.work_dir(pane).unwrap(), root.join("docs/deep"));
        select(&["old.txt", "notes.txt"]);
        assert_eq!(app.work_dir(pane).unwrap(), root.join("docs"));
    }

    /// How deep words look switches both ways (ADR-098): a folder's words
    /// searched below it, a search shown as its folder filtered by its
    /// words, or that folder alone searched when it cannot tell them; and
    /// a search shown again is no step of its own.
    #[test]
    fn words_switch_between_the_folder_alone_and_its_subfolders() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("it's here");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let docs = root.join("docs");
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        let names = || -> BTreeSet<String> {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            p.order()
                .iter()
                .filter_map(|id| p.entry(*id))
                .map(|e| e.name_str().into_owned())
                .collect()
        };
        let value = |name: &str| match app.dispatch(&Invocation::new(name)).unwrap() {
            Outcome::Value(v) => v,
            other => panic!("{other:?}"),
        };
        let run = |command: &serde_json::Value| {
            let command: Invocation = serde_json::from_value(command.clone()).unwrap();
            app.dispatch(&command).unwrap();
            assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        };
        app.navigate(pane, &Location::from_path(&docs)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        app.dispatch(&Invocation::with_args(
            "filter",
            &serde_json::json!({ "text": "txt" }),
        ))
        .unwrap();
        assert_eq!(names(), set(&["notes.txt"]));
        // The folder's words, searched below it.
        let depth = value("query.describe_filter")["depth"].clone();
        assert_eq!(english(&depth["title"]), "This folder only");
        assert_eq!(depth["choices"][0]["active"], true);
        run(&depth["choices"][1]["command"]);
        assert!(app.is_search(&app.pane_location(pane).unwrap()));
        assert_eq!(names(), set(&["notes.txt", "old.txt"]));
        // The search, as its folder filtered by its words.
        let chips = value("query.describe")["chips"].clone();
        let place = chips
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == "where")
            .unwrap()
            .clone();
        assert_eq!(english(&place["title"]), "And subfolders");
        run(&place["choices"][0]["command"]);
        assert_eq!(app.pane_location(pane), Some(Location::from_path(&docs)));
        let filter = app
            .workspace
            .read()
            .pane(pane)
            .unwrap()
            .filter()
            .map(str::to_owned);
        assert_eq!(filter.as_deref(), Some("txt"));
        assert_eq!(names(), set(&["notes.txt"]));
        // What the folder alone cannot tell is searched there alone.
        app.navigate(pane, &location_for("content:needle", Some(&docs)))
            .unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        run(&serde_json::json!({ "name": "query.here" }));
        let shown = app.pane_location(pane).unwrap();
        assert_eq!(lang::parse(&shown.rest).unwrap().depth, Some(1));
        assert_eq!(names(), set(&["notes.txt"]));
        // Shown already, a search stays as it is.
        let steps = || app.workspace.read().pane(pane).unwrap().history.len();
        let before = steps();
        app.dispatch(&Invocation::with_args(
            "query.search",
            &serde_json::json!({ "expr": shown.rest }),
        ))
        .unwrap();
        assert_eq!(steps(), before);
    }

    /// A group's heading's Show only these (ADR-130, 12) keeps its term
    /// besides what the filter keeps, both holding: over `list OR dog`, the
    /// pictures among those two, never every list besides.
    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_groups_term_narrows_the_filter_as_it_is() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("it's here");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let pics = root.join("pics");
        std::fs::write(pics.join("list.txt"), "a list").unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&pics)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        let shown = || -> BTreeSet<String> {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            p.order()
                .iter()
                .filter_map(|id| p.entry(*id))
                .map(|e| e.name_str().into_owned())
                .collect()
        };
        let comes_to = |want: &[&str]| {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            while shown() != set(want) {
                assert!(std::time::Instant::now() < deadline, "{:?}", shown());
                app.pump();
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        app.dispatch(&Invocation::with_args(
            "filter",
            &serde_json::json!({ "text": "list OR dog", "pane": pane }),
        ))
        .unwrap();
        comes_to(&["dog.JPG", "list.txt"]);
        app.dispatch(&Invocation::with_args(
            "query.filter",
            &serde_json::json!({ "facet": "also", "value": "kind:image", "pane": pane }),
        ))
        .unwrap();
        comes_to(&["dog.JPG"]);
        let filter = app
            .workspace
            .read()
            .pane(pane)
            .unwrap()
            .filter()
            .map(str::to_owned);
        assert_eq!(
            filter.as_deref(),
            Some("kind:image (name:list OR name:dog)"),
            "the OR whole, beside the group's term"
        );
    }

    /// A lens (ADR-107) shows a folder's folders and the files it keeps,
    /// stays wherever the pane goes until it is taken off (below the
    /// folder it was set in, above it, into a search, which holds it in
    /// its terms, back out of it, a tab opened from the pane), while the
    /// words that find names go with the folder; it waits for what a
    /// file's metadata says before showing it, and goes with the plugin.
    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    #[allow(
        clippy::duration_suboptimal_units,
        reason = "a time since 1970 is written as the seconds or days it is"
    )]
    fn a_lens_stays_wherever_the_pane_goes_until_taken_off() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("it's here");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let pics = root.join("pics");
        let year_2001 = SystemTime::UNIX_EPOCH + Duration::from_secs(11_474 * 86_400);
        std::fs::write(pics.join("list.txt"), "a list").unwrap();
        for name in ["dog.JPG", "list.txt"] {
            std::fs::File::options()
                .write(true)
                .open(pics.join(name))
                .unwrap()
                .set_modified(year_2001)
                .unwrap();
        }
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        let go = |path: &Path| {
            app.navigate(pane, &Location::from_path(path)).unwrap();
            assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        };
        let shown = || -> BTreeSet<String> {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            p.order()
                .iter()
                .filter_map(|id| p.entry(*id))
                .map(|e| e.name_str().into_owned())
                .collect()
        };
        let lens = |pane| {
            let ws = app.workspace.read();
            ws.pane(pane).unwrap().lens().map(|l| l.words.to_string())
        };
        let filter = || {
            let ws = app.workspace.read();
            ws.pane(pane).unwrap().filter().map(str::to_owned)
        };
        let narrow = |facet: &str, value: &str| {
            app.dispatch(&Invocation::with_args(
                "query.narrow",
                &serde_json::json!({ "facet": facet, "value": value }),
            ))
        };
        let typed = |text: &str| {
            app.dispatch(&Invocation::with_args(
                "filter",
                &serde_json::json!({ "text": text }),
            ))
            .unwrap();
        };
        // Its pills, as the address draws them: the search's chips.
        let chips = || -> Vec<serde_json::Value> {
            match app
                .dispatch(&Invocation::new("query.describe_filter"))
                .unwrap()
            {
                Outcome::Value(v) => v["filter"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|c| !c["value"].is_null())
                    .cloned()
                    .collect(),
                _ => unreachable!(),
            }
        };
        let pills = || -> Vec<String> {
            chips()
                .iter()
                .map(|c| format!("{}: {}", english(&c["title"]), english(&c["value"])))
                .collect()
        };

        // Once the folders are looked into, as they are after a moment.
        let comes_to = |want: &[&str]| {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            while shown() != set(want) {
                assert!(std::time::Instant::now() < deadline, "{:?}", shown());
                app.pump();
                std::thread::sleep(Duration::from_millis(5));
            }
        };

        go(&root);
        narrow("kind", "image").unwrap();
        // The way to a picture alone: no file here is one, nor below docs.
        comes_to(&["pics"]);
        assert_eq!(pills(), ["Kind: Images"]);
        assert!(chips()[0]["lens"].as_bool().unwrap(), "said to stay");
        go(&pics);
        assert_eq!(shown(), set(&["cat.png", "dog.JPG"]), "kept below");
        go(tmp.path());
        assert_eq!(pills(), ["Kind: Images"], "and above where it was set");

        // Words typed find names here, and go with the folder.
        go(&pics);
        typed("kind:image dog");
        assert_eq!(shown(), set(&["dog.JPG"]));
        go(&root.join("docs"));
        assert_eq!(filter().as_deref(), Some("kind:image"), "the word went");
        comes_to(&[]);

        // A search holds the lens in its terms; a folder opened from its
        // results keeps the lens, not the search's words.
        app.dispatch(&Invocation::with_args(
            "query.search",
            &serde_json::json!({ "expr": "cat", "root": PathArg::from(root.as_path()) }),
        ))
        .unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        let searched = app.pane_location(pane).unwrap();
        assert!(searched.rest.starts_with("cat kind:image"), "{searched}");
        assert_eq!(lens(pane).as_deref(), Some("kind:image"));
        assert_eq!(
            filter(),
            None,
            "the search holds it, the pane filters nothing"
        );
        go(&pics);
        assert_eq!(filter().as_deref(), Some("kind:image"));
        // Searched as typed, the words say the whole lens.
        app.dispatch(&Invocation::with_args(
            "query.search",
            &serde_json::json!({
                "expr": "cat", "root": PathArg::from(root.as_path()), "as_is": true,
            }),
        ))
        .unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        assert_eq!(lens(pane), None, "its words had none");
        go(&pics);
        assert_eq!(shown(), set(&["cat.png", "dog.JPG", "list.txt"]));

        // A tab opened from the pane takes its lens.
        narrow("kind", "image").unwrap();
        let (_, other) = app.new_tab(Some(pane), None, true).unwrap();
        assert_eq!(lens(other).as_deref(), Some("kind:image"));
        app.dispatch(&Invocation::with_args(
            "tab.select",
            &serde_json::json!({ "index": 0 }),
        ))
        .ok();

        // What a file's metadata says is waited for.
        app.dispatch(&Invocation::with_args(
            "query.narrow",
            &serde_json::json!({ "pane": pane }),
        ))
        .unwrap();
        go(&pics);
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["list.txt"], "pane": pane }),
        ))
        .unwrap();
        app.dispatch(&Invocation::with_args(
            "query.narrow",
            &serde_json::json!({ "facet": "modified", "value": "2001", "pane": pane }),
        ))
        .unwrap();
        assert!(
            app.workspace
                .read()
                .pane(pane)
                .unwrap()
                .selection
                .is_empty(),
            "what is no longer shown is no longer selected"
        );
        // Not stat-ed yet: when they were modified is not known.
        assert_eq!(shown(), BTreeSet::new());
        let ids: Vec<skwir_core::EntryId> = {
            let ws = app.workspace.read();
            ws.pane(pane)
                .unwrap()
                .listing
                .iter()
                .map(|e| e.id)
                .collect()
        };
        app.dispatch(&Invocation::with_args(
            "hydrate",
            &serde_json::json!({ "ids": ids, "pane": pane }),
        ))
        .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while shown() != set(&["dog.JPG", "list.txt"]) {
            assert!(std::time::Instant::now() < deadline, "{:?}", shown());
            app.pump();
            std::thread::sleep(Duration::from_millis(5));
        }
        let narrow = |facet: &str, value: &str| {
            app.dispatch(&Invocation::with_args(
                "query.narrow",
                &serde_json::json!({ "facet": facet, "value": value, "pane": pane }),
            ))
        };
        narrow("kind", "image").unwrap();
        assert_eq!(shown(), set(&["dog.JPG"]));
        assert_eq!(pills(), ["Kind: Images", "Modified: 2001"]);
        // A pill's own command takes it off.
        let remove: Invocation = serde_json::from_value(chips()[0]["clear"].clone()).unwrap();
        app.dispatch(&remove.with("pane", pane)).unwrap();
        assert_eq!(shown(), set(&["dog.JPG", "list.txt"]));
        assert!(
            narrow("content", "needle").is_err(),
            "what a file contains is a search's"
        );
        assert!(
            narrow("taken", "2001").is_err(),
            "so is when a picture was taken"
        );
        app.dispatch(&Invocation::with_args(
            "query.narrow",
            &serde_json::json!({ "pane": pane }),
        ))
        .unwrap();
        assert_eq!(shown(), set(&["cat.png", "dog.JPG", "list.txt"]));
        assert_eq!(lens(pane), None, "taken off");

        // The lens goes with the plugin.
        narrow("kind", "image").unwrap();
        assert!(app.plugins.set_enabled(ID, false, &app));
        assert_eq!((lens(pane), filter()), (None, None));
        assert_eq!(shown(), set(&["cat.png", "dog.JPG", "list.txt"]));
    }

    /// What words typed over a folder keep is cut in two (ADR-107): a lens
    /// of what the listing can decide of a file, kept as the pane goes on;
    /// words that find names, and what only a search can tell, go.
    #[test]
    fn typed_words_split_into_a_lens_and_what_goes() {
        let lens_of = |text: &str| {
            lens::read_filter(text)
                .and_then(|r| r.lens)
                .map(|l| l.words.to_string())
        };
        assert_eq!(lens_of("dunes kind:image").as_deref(), Some("kind:image"));
        assert_eq!(
            lens_of("report ext:pdf size>1M -tag:draft").as_deref(),
            Some("ext:pdf size>1M NOT tag:draft")
        );
        assert_eq!(lens_of("dunes name:x*"), None, "names alone");
        assert_eq!(lens_of(r#"content:"water" taken:2001"#), None, "a search's");
        // An OR of a name and a kind finds names too: it goes.
        assert_eq!(lens_of("dunes OR kind:image"), None);
        assert_eq!(
            lens_of("(kind:image OR kind:video) dunes").as_deref(),
            Some("(kind:image OR kind:video)")
        );
        // A search's own facet replaces the lens's; tags add up.
        assert_eq!(
            facets::with_lens("cat modified:2024 in:/x", "kind:image modified:2001 tag:a").unwrap(),
            "cat kind:image modified:2024 tag:a in:/x"
        );
        // Without its lens, its words as typed.
        assert_eq!(
            lens::without_lens("cat kind:image in:/x").as_deref(),
            Some("cat in:/x")
        );
    }

    /// The designer's path: a chip on a folder starts a search there, each
    /// further chip narrows it, and the pane's search describes itself.
    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn chips_start_and_narrow_a_search() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("it's here");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        let refine = |facet: &str, value: &str| {
            app.dispatch(&Invocation::with_args(
                "query.refine",
                &serde_json::json!({ "facet": facet, "value": value }),
            ))
            .unwrap();
            assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        };
        let names = || -> BTreeSet<String> {
            let ws = app.workspace.read();
            ws.pane(pane)
                .unwrap()
                .listing
                .iter()
                .map(|e| e.name_str().into_owned())
                .collect()
        };
        refine("kind", "image");
        assert_eq!(names(), set(&["cat.png", "dog.JPG"]));
        refine("size", ">1k");
        assert_eq!(names(), set(&["cat.png"]));
        let location = app.pane_location(pane).unwrap();
        assert_eq!(lang::parse(&location.rest).unwrap().root, root);
        let described = match app.dispatch(&Invocation::new("query.describe")).unwrap() {
            Outcome::Value(v) => v,
            other => panic!("{other:?}"),
        };
        let chip = |id: &str| {
            described["chips"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["id"] == id)
                .unwrap()
                .clone()
        };
        assert_eq!(english(&chip("kind")["value"]), "Images");
        assert_eq!(english(&chip("size")["value"]), ">1k");
        assert_eq!(english(&chip("where")["title"]), "And subfolders");
        // A choice's command is what the UI runs: clearing the size.
        let clear: Invocation = serde_json::from_value(chip("size")["clear"].clone()).unwrap();
        app.dispatch(&clear).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        assert_eq!(names(), set(&["cat.png", "dog.JPG"]));
        // The last term taken away, the folder is shown, as Escape shows
        // it; Back brings the search back.
        let clear: Invocation = serde_json::from_value(chip("kind")["clear"].clone()).unwrap();
        app.dispatch(&clear).unwrap();
        assert_eq!(app.pane_location(pane), Some(Location::from_path(&root)));
        app.dispatch(&Invocation::new("back")).unwrap();
        let search = lang::parse(&app.pane_location(pane).unwrap().rest).unwrap();
        assert_eq!(search.expr.unwrap().to_string(), "kind:image");
    }

    /// A search the pane shows already is left as it is (ADR-098), asked
    /// as it is and as a step of its own: Enter over the search shown as
    /// it was typed takes no step and lists nothing again.
    #[test]
    fn a_search_asked_again_as_it_is_is_left_as_it_is() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("it's here");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        let search = |in_place: bool| {
            app.dispatch(&Invocation::with_args(
                "query.search",
                &serde_json::json!({
                    "expr": "cat", "root": PathArg::from(root.as_path()),
                    "as_is": true, "in_place": in_place, "pane": pane,
                }),
            ))
            .unwrap();
            assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        };
        let state = || {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            (p.history.clone(), p.history_pos, p.listing.id())
        };
        // The field's step, the search as typed shown in its place.
        app.step_here(pane).unwrap();
        search(true);
        let typed = state();
        assert_eq!((typed.0.len(), typed.1), (2, 1));
        // Enter: the same search asked as a step of its own.
        search(false);
        assert_eq!(state(), typed, "left as it is");
    }

    /// A pill's × on a search's last term shows the place it searched,
    /// filtered by nothing (ADR-107): the lens that term was goes with it.
    #[test]
    fn a_search_s_last_term_taken_off_shows_its_folder_whole() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("it's here");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        let filtered = || {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            (
                p.filter().map(str::to_owned),
                p.lens().map(|l| l.words.to_string()),
            )
        };
        app.dispatch(&Invocation::with_args(
            "query.refine",
            &serde_json::json!({ "facet": "kind", "value": "image", "pane": pane }),
        ))
        .unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        assert_eq!(filtered(), (None, Some("kind:image".to_owned())));
        let chips = match app
            .dispatch(&Invocation::with_args(
                "query.describe",
                &serde_json::json!({ "pane": pane }),
            ))
            .unwrap()
        {
            Outcome::Value(v) => v["chips"].as_array().unwrap().clone(),
            other => panic!("{other:?}"),
        };
        let kind = chips.iter().find(|c| c["id"] == "kind").unwrap();
        let clear: Invocation = serde_json::from_value(kind["clear"].clone()).unwrap();
        app.dispatch(&clear.with("pane", pane)).unwrap();
        assert_eq!(app.pane_location(pane), Some(Location::from_path(&root)));
        assert_eq!(filtered(), (None, None), "nothing filters the folder");

        // The lens taken off a search of the lens alone: its folder, whole,
        // never an empty search of everything below it.
        app.dispatch(&Invocation::new("back")).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        assert_eq!(filtered(), (None, Some("kind:image".to_owned())));
        app.dispatch(&Invocation::with_args(
            "query.narrow",
            &serde_json::json!({ "pane": pane }),
        ))
        .unwrap();
        assert_eq!(app.pane_location(pane), Some(Location::from_path(&root)));
        assert_eq!(filtered(), (None, None));
    }

    /// Back and Forward show each step as it was last shown (ADR-109): a
    /// search with the terms it had, lens included, whatever the pane's
    /// lens became since; a folder filtered as it was when left.
    #[test]
    fn back_and_forward_show_each_step_as_it_was() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("it's here");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        let run = |name: &str, args: serde_json::Value| {
            app.dispatch(&Invocation::with_args(name, &args)).unwrap();
            assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        };
        let lens = || {
            let ws = app.workspace.read();
            ws.pane(pane).unwrap().lens().map(|l| l.words.to_string())
        };
        let names = || -> BTreeSet<String> {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            p.order()
                .iter()
                .filter_map(|id| p.entry(*id))
                .map(|e| e.name_str().into_owned())
                .collect()
        };
        let pics = Location::from_path(root.join("pics"));
        app.navigate(pane, &pics).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        run(
            "query.narrow",
            serde_json::json!({ "facet": "kind", "value": "image", "pane": pane }),
        );
        let root_arg = PathArg::from(root.as_path());
        run(
            "query.search",
            serde_json::json!({ "expr": "cat OR notes", "root": root_arg, "pane": pane }),
        );
        assert_eq!(names(), set(&["cat.png"]), "the lens brought in");
        let search = app.pane_location(pane).unwrap();
        run("back", serde_json::json!({ "pane": pane }));
        assert_eq!(app.pane_location(pane), Some(pics.clone()));
        assert_eq!(lens().as_deref(), Some("kind:image"), "as it was left");
        // Taken off; Forward shows the search as it was, its lens with it.
        run("query.narrow", serde_json::json!({ "pane": pane }));
        assert_eq!(lens(), None);
        run("forward", serde_json::json!({ "pane": pane }));
        assert_eq!(app.pane_location(pane), Some(search.clone()));
        assert_eq!(lens().as_deref(), Some("kind:image"));
        assert_eq!(names(), set(&["cat.png"]));
        // The folder as it was last left, filtered by nothing now; another
        // lens put on there stays its own.
        run("back", serde_json::json!({ "pane": pane }));
        assert_eq!(lens(), None);
        run(
            "query.narrow",
            serde_json::json!({ "facet": "kind", "value": "text", "pane": pane }),
        );
        run("forward", serde_json::json!({ "pane": pane }));
        assert_eq!(lens().as_deref(), Some("kind:image"));
        assert_eq!(names(), set(&["cat.png"]));
        run("back", serde_json::json!({ "pane": pane }));
        assert_eq!(lens().as_deref(), Some("kind:text"));
        let history = app.workspace.read().pane(pane).unwrap().history.clone();
        assert_eq!(history.len(), 2, "{history:?}");
    }

    /// What a pane shows filtered is kept with its filter (ADR-109): Keep
    /// saves the place beside the saved searches, its button filled only
    /// for it as filtered so, and opening it shows it filtered by its
    /// filter alone, as a saved search opens with its own terms alone,
    /// whatever lens the pane has.
    #[test]
    fn a_place_is_kept_with_its_filter_and_opened_as_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("it's here");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        let run = |inv: Invocation| {
            app.dispatch(&inv.with("pane", pane)).unwrap();
            assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        };
        let narrow = |kind: Option<&str>| {
            let args = match kind {
                Some(kind) => serde_json::json!({ "facet": "kind", "value": kind }),
                None => serde_json::json!({}),
            };
            run(Invocation::with_args("query.narrow", &args));
        };
        let shown = || {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            (
                p.location().cloned(),
                p.filter().map(str::to_owned),
                p.lens().map(|l| l.words.to_string()),
            )
        };
        let names = || -> BTreeSet<String> {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            p.order()
                .iter()
                .filter_map(|id| p.entry(*id))
                .filter(|e| !e.is_dir())
                .map(|e| e.name_str().into_owned())
                .collect()
        };
        let docs = Location::from_path(root.join("docs"));
        app.navigate(pane, &docs).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        narrow(Some("text"));
        run(Invocation::new("keep"));
        let kept = saved(&app);
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(kept[0].expr, "kind:text");
        assert_eq!(kept[0].at.as_ref(), Some(&docs));
        assert!(kept[0].name.starts_with("docs · "), "{}", kept[0].name);
        let place = app
            .registry
            .places
            .find(|p| p.is_kept_as(&docs, Some("kind:text")))
            .expect("the place kept as shown");
        assert!(
            app.registry
                .places
                .find(|p| p.is_kept_as(&docs, None))
                .is_none(),
            "the folder filtered by nothing is not it"
        );
        // A search saved too, its lens its own terms.
        let search = location_for("cat OR notes", Some(&root));
        run(Invocation::with_args(
            "query.save",
            &serde_json::json!({ "expr": search.rest }),
        ));
        assert_eq!(saved(&app).len(), 2);
        let saved_search = app
            .registry
            .places
            .find(|p| p.location == search)
            .expect("the saved search");

        // Elsewhere, with another lens: each opens as it was kept.
        app.navigate(pane, &Location::from_path(root.join("pics")))
            .unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        narrow(Some("image"));
        run(place.open());
        assert_eq!(
            shown(),
            (
                Some(docs.clone()),
                Some("kind:text".to_owned()),
                Some("kind:text".to_owned())
            )
        );
        assert_eq!(names(), set(&["notes.txt"]));
        narrow(Some("image"));
        run(saved_search.open());
        assert_eq!(shown().0, Some(search.clone()));
        assert_eq!(shown().2, None, "the pane's lens left out");
        assert_eq!(names(), set(&["cat.png", "notes.txt"]));
        // A bookmark-like place, kept with no filter, takes the lens.
        narrow(Some("image"));
        run(Invocation::navigate(&docs));
        assert_eq!(shown().2.as_deref(), Some("kind:image"));

        app.dispatch(&Invocation::with_args(
            "query.forget",
            &serde_json::json!({ "expr": "kind:text", "at": docs.arg() }),
        ))
        .unwrap();
        assert_eq!(saved(&app).len(), 1);
        assert!(
            app.registry
                .places
                .find(|p| p.is_kept_as(&docs, Some("kind:text")))
                .is_none()
        );
    }

    /// Answers `taken` from a text file holding the clock's digits.
    struct Clocked;
    impl skwir_core::fields::FieldProvider for Clocked {
        fn id(&self) -> &'static str {
            "clocked"
        }
        fn keys(&self) -> &'static [&'static str] {
            &[skwir_core::entry::keys::TAKEN]
        }
        fn accepts(&self, _: &str, _: &std::ffi::OsStr) -> bool {
            true
        }
        fn read(
            &self,
            _: &str,
            path: &Path,
            _: &skwir_core::CancelToken,
        ) -> anyhow::Result<Option<skwir_core::entry::Value>> {
            let text = std::fs::read_to_string(path)?;
            Ok(text.trim().parse().ok().map(skwir_core::entry::Value::UInt))
        }
    }

    /// The timeline's path: a month, then a day of it, refine a search
    /// started on a folder by when its pictures were taken, read from
    /// them as the search walks.
    #[test]
    fn a_search_refined_by_when_pictures_were_taken() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("it's taken");
        std::fs::create_dir(&root).unwrap();
        for (name, clock) in [
            ("a morning's.jpg", "20230415083000"),
            ("the day after.jpg", "20230416090000"),
            ("may day.mp4", "20230501000000"),
            ("no clock.txt", ""),
        ] {
            std::fs::write(root.join(name), clock).unwrap();
        }
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        app.fields.register("test", Arc::new(Clocked));
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        let refine = |value: &str| {
            app.dispatch(&Invocation::with_args(
                "query.refine",
                &serde_json::json!({ "facet": "taken", "value": value }),
            ))
            .unwrap();
            assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        };
        let names = || -> BTreeSet<String> {
            let ws = app.workspace.read();
            ws.pane(pane)
                .unwrap()
                .listing
                .iter()
                .map(|e| e.name_str().into_owned())
                .collect()
        };
        refine("2023-04");
        assert_eq!(names(), set(&["a morning's.jpg", "the day after.jpg"]));
        refine("2023-04-15");
        assert_eq!(names(), set(&["a morning's.jpg"]));
        let search = lang::parse(&app.pane_location(pane).unwrap().rest).unwrap();
        assert_eq!(search.root, root);
        assert_eq!(
            search.expr.unwrap().to_string(),
            "taken:2023-04-15",
            "the day took the month's place"
        );
        refine("2023-05");
        assert_eq!(names(), set(&["may day.mp4"]));
    }

    /// A search's folder is named as the sidebar names it: its title says
    /// the name the user gave the place there, and its trail is that
    /// folder's, its pill saying how deep it looks.
    #[test]
    fn a_search_names_its_folder_as_the_sidebar_does() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let docs = Location::from_path(Path::new("/data/Documents"));
        let place = skwir_core::registry::Place::new(
            "places",
            Words::as_written("Documents"),
            "folder",
            docs,
        );
        app.registry.places.add("test", place.clone());
        let expr = "ext:pdf in:/data/Documents";
        let search = location_for(expr, None);
        assert_eq!(
            app.location_title(&search).english(),
            "ext:pdf in Documents"
        );
        app.registry
            .set_place_titles([((place.group.clone(), place.key()), "Papers".to_owned())].into());
        assert_eq!(app.location_title(&search).english(), "ext:pdf in Papers");
        // Words, said where they are read (PA-4): an agent reads English
        // while the window speaks another language, which the window says
        // them in.
        skwir_core::locale::set_chosen(Some(words::PSEUDO.to_owned()));
        let title = app.location_title(&search);
        assert_eq!(title.english(), "ext:pdf in Papers");
        assert_ne!(title.say_plain(), title.english());
        skwir_core::locale::set_chosen(None);
        // A place Skwir names is given as its words, whose grammar the
        // sentence takes; a name the user wrote, as a folder.
        assert_eq!(
            place_words(Some(&app), Path::new("/data/Documents")),
            Folder("Papers".to_owned()).into()
        );
        app.registry
            .set_place_titles(std::collections::HashMap::new());
        let home = skwir_core::os_path::home().unwrap();
        assert!(matches!(
            place_words(Some(&app), &home),
            words::Arg::Words(words) if words.is_message()
        ));
        let d = facets::describe(expr, false, Some(&app)).unwrap();
        assert!(
            d.chips
                .iter()
                .any(|c| c.id == "where" && c.title.english() == "And subfolders")
        );
    }

    #[test]
    fn a_suggested_name_says_what_and_where() {
        assert_eq!(
            suggested_name(None, "*.pdf modified<7d"),
            "*.pdf modified<7d"
        );
        assert_eq!(
            suggested_name(None, r#"ext:png in:"/pics/two words" depth:2"#),
            "ext:png in two words"
        );
        assert_eq!(suggested_name(None, "in:/srv"), "Everything in srv");
        assert_eq!(suggested_name(None, "in:/"), "Everything in /");
        assert_eq!(
            suggested_name(None, r#""two words" OR -draft type:file"#),
            "two words OR NOT draft type:file"
        );
    }

    /// The home folder named by this plugin, where no place names it (the
    /// Places plugin off), is a noun as its place's title is: a search's
    /// name takes its form in each language that declares one.
    #[test]
    fn the_home_folder_is_a_noun_in_a_search_s_name() {
        let home = skwir_core::os_path::home().unwrap();
        let at_home = suggested_words(None, &location_for("", Some(&home)).rest);
        let elsewhere = suggested_words(None, "in:/srv");
        assert_eq!(at_home.english(), "Everything in Home");
        for (language, source, home, folder) in [
            (
                "fr",
                include_str!("../l10n/fr.ftl"),
                "Tout dans le Dossier personnel",
                "Tout dans srv",
            ),
            (
                "it",
                include_str!("../l10n/it.ftl"),
                "Tutto nella Cartella personale",
                "Tutto in srv",
            ),
            (
                "pt-BR",
                include_str!("../l10n/pt-BR.ftl"),
                "Tudo no Início",
                "Tudo em srv",
            ),
            (
                "ru",
                include_str!("../l10n/ru.ftl"),
                "Все файлы в Домашней папке",
                "Все файлы в srv",
            ),
        ] {
            words::register(
                "test",
                env!("CARGO_PKG_NAME"),
                words::Catalog::new(language, source),
            );
            let language = [language.to_owned()];
            assert_eq!(at_home.say_in(&language), home);
            assert_eq!(elsewhere.say_in(&language), folder);
        }
    }

    #[test]
    fn search_command_navigates_the_pane() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("t");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        app.dispatch(&Invocation::with_args(
            "query.search",
            &serde_json::json!({"expr": "ext:pdf"}),
        ))
        .unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert_eq!(p.location().unwrap().scheme.as_ref(), SCHEME);
        assert_eq!(p.listing.len(), 1);
        assert_eq!(p.listing.iter().next().unwrap().name_str(), "report.pdf");
    }

    #[cfg(unix)]
    #[test]
    fn plocate_is_used_for_name_only_queries_over_root() {
        use skwir_core::coverage::Proof;
        use skwir_core::names::NameIndex as _;
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let hit = tmp.path().join("hit-report.txt");
        std::fs::write(&hit, "x").unwrap();
        let script = format!(
            "#!/bin/sh\nprintf '%s\\0%s\\0' '{}' '/nonexistent/report.txt'\n",
            hit.display()
        );
        std::fs::write(bin.join("plocate"), script).unwrap();
        std::fs::set_permissions(bin.join("plocate"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        let never = skwir_core::cancel::CancelToken::new();
        let answered = vec![
            hit.clone(),
            std::path::PathBuf::from("/nonexistent/report.txt"),
        ];
        let paths =
            plocate::locate_with(&bin.join("plocate"), &["report".into()], false, &never).unwrap();
        assert_eq!(paths, answered);
        // A names index of `/` (ADR-150, 4), answering what it did before
        // the seam: a search all of whose terms are name substrings.
        let index = plocate::Index::at(bin.join("plocate"));
        assert!(
            index.open(Path::new("/tmp"), &never).is_none(),
            "only over /"
        );
        let mut opened = index.open(Path::new("/"), &never).expect("over /");
        assert_eq!(
            opened.coverage.names,
            Proof::AsOf { at: None },
            "as of a time read once it answered"
        );
        let named = |s: &str| lang::parse(s).unwrap().named("/".into()).unwrap();
        let mut found = Vec::new();
        let answer = opened
            .session
            .query(&named("report in:/"), &mut |paths| {
                found.extend(paths);
                true
            })
            .expect("name-only");
        assert_eq!(found, answered);
        assert!(!answer.truncated);
        for s in [
            "report size>1k in:/",
            "report type:file in:/",
            "report *.txt in:/",
            "a[b in:/",
        ] {
            assert!(
                opened.session.query(&named(s), &mut |_| true).is_none(),
                "only name substrings: {s}"
            );
        }
        assert!(opened.session.sync().is_none(), "it cannot be synced");
        // A database that cannot answer (it says why) is not "no matches".
        std::fs::write(
            bin.join("broken"),
            "#!/bin/sh\necho 'no database' >&2\nexit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(bin.join("broken"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        assert!(plocate::locate_with(&bin.join("broken"), &["x".into()], false, &never).is_none());
        std::fs::write(bin.join("empty"), "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(bin.join("empty"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        assert_eq!(
            plocate::locate_with(&bin.join("empty"), &["x".into()], false, &never),
            Some(Vec::new())
        );
    }

    /// plocate matches bytes: a term whose forms differ is asked in each,
    /// composed and decomposed, what both name named once; an ASCII term
    /// once. It says so, and is taken as covering such a search.
    #[cfg(unix)]
    #[test]
    fn plocate_is_asked_a_term_in_both_forms() {
        use skwir_core::names::NameIndex as _;
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("asked");
        // Each run said on a line; what every run names, and its own.
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nfor a; do last=$a; done\nprintf '/both\\0/found %s\\0' \"$last\"\n",
            log.display()
        );
        let bin = tmp.path().join("plocate");
        std::fs::write(&bin, script).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let index = plocate::Index::at(bin);
        let never = skwir_core::cancel::CancelToken::new();
        let mut opened = index.open(Path::new("/"), &never).expect("over /");
        assert!(opened.session.both_forms());
        let ask = |opened: &mut skwir_core::names::Opened, s: &str| {
            let q = lang::parse(s).unwrap().named("/".into()).unwrap();
            assert!(q.answered_by(&*opened.session), "{s}: taken");
            let mut found = Vec::new();
            opened
                .session
                .query(&q, &mut |paths| {
                    found.extend(paths);
                    true
                })
                .expect("name-only");
            // Its help, asked for its databases' age, aside.
            let asked: String = std::fs::read_to_string(&log)
                .unwrap()
                .lines()
                .filter(|run| *run != "--help")
                .flat_map(|run| [run, "\n"])
                .collect();
            std::fs::write(&log, "").unwrap();
            (found, asked)
        };
        let (found, asked) = ask(&mut opened, "caf\u{e9} in:/");
        assert_eq!(
            asked,
            "--basename --null --ignore-case -- caf\u{e9}\n\
             --basename --null --ignore-case -- cafe\u{301}\n"
        );
        assert_eq!(
            found,
            ["/both", "/found caf\u{e9}", "/found cafe\u{301}"].map(std::path::PathBuf::from),
            "each once"
        );
        let (_, asked) = ask(&mut opened, "CAF\u{c9} case:sensitive in:/");
        assert_eq!(
            asked, "--basename --null -- CAF\u{c9}\n--basename --null -- CAFE\u{301}\n",
            "as typed where case counts"
        );
        let (found, asked) = ask(&mut opened, "report in:/");
        assert_eq!(asked, "--basename --null --ignore-case -- report\n");
        assert_eq!(
            found,
            ["/both", "/found report"].map(std::path::PathBuf::from)
        );
    }

    /// A search of `/` that plocate answers is as of its database's last
    /// update, in the listing and to whoever asks `entries`; a search that
    /// walks says nothing (ADR-050).
    #[cfg(unix)]
    #[test]
    #[allow(unsafe_code)]
    fn a_search_plocate_answers_is_as_of_its_database() {
        use skwir_core::coverage::Proof;
        use skwir_core::location::RestsOn;
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        // Named as plocate's database names a file, resolved: a hit
        // through a link (a Mac's `/var`) is none the walk would find.
        let base = skwir_core::os_path::canonical(tmp.path()).unwrap();
        let bin = base.join("bin");
        std::fs::create_dir(&bin).unwrap();
        let db = base.join("plocate db");
        let updated = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_007);
        std::fs::File::create(&db)
            .unwrap()
            .set_modified(updated)
            .unwrap();
        let hit = base.join("q3 report.txt");
        std::fs::write(&hit, "x").unwrap();
        // Its help as plocate's says it, on standard output.
        let script = format!(
            "#!/bin/sh\nif [ \"$1\" = --help ]; then\n  echo '  -d, --database DBPATH  search for files in DBPATH'\n  echo '                         (default is {db})'\n  exit 0\nfi\nprintf '%s\\0' '{hit}'\n",
            db = db.display(),
            hit = hit.display(),
        );
        std::fs::write(bin.join("plocate"), script).unwrap();
        std::fs::set_permissions(bin.join("plocate"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![bin.clone()];
        paths.extend(std::env::split_paths(&path));
        // SAFETY: one test per process under nextest, set before the app
        // starts any thread.
        unsafe {
            std::env::set_var("PATH", std::env::join_paths(paths).unwrap());
            std::env::remove_var("LOCATE_PATH");
        }
        let app = App::new(AppConfig::ephemeral(base.join("state"))).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        let search = |root: &Path| {
            app.dispatch(&Invocation::with_args(
                "query.search",
                // The temporary folder may be under a hidden one.
                &serde_json::json!({"expr": "report hidden:yes", "root": root}),
            ))
            .unwrap();
            assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
            let Outcome::Value(answer) = app
                .dispatch(&Invocation::with_args("entries", &serde_json::json!({})))
                .unwrap()
            else {
                panic!("entries answers a value");
            };
            let rests_on = app
                .workspace
                .read()
                .pane(pane)
                .unwrap()
                .listing
                .rests_on()
                .cloned();
            (rests_on, answer)
        };

        let (rests_on, answer) = search(Path::new("/"));
        assert_eq!(
            rests_on,
            Some(RestsOn {
                by: plocate::by(),
                proof: Proof::AsOf { at: Some(updated) },
                unread: 0,
                nearest: None,
            })
        );
        assert_eq!(
            answer["as_of"],
            serde_json::json!({"by": "plocate's database", "updated": 1_800_000_007}),
            "said as it always was"
        );
        assert_eq!(
            answer["index"],
            serde_json::json!({"by": "plocate's database", "proof": "as_of", "at": 1_800_000_007})
        );
        assert_eq!(answer["total"], 1);
        assert_eq!(answer["entries"][0]["path"], hit.to_str().unwrap());

        let (rests_on, answer) = search(&base);
        assert_eq!(rests_on, None, "a walk is the files as they are");
        assert!(answer.get("as_of").is_none(), "{answer}");
        assert!(answer.get("index").is_none(), "{answer}");
        assert_eq!(answer["entries"][0]["path"], hit.to_str().unwrap());
    }

    #[test]
    fn a_facet_search_is_a_location_whoever_asks_needs_no_syntax() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let location = |args: serde_json::Value| {
            let Outcome::Value(v) = app
                .dispatch(&Invocation::with_args("query.location", &args))
                .unwrap()
            else {
                panic!("a value")
            };
            Location::parse(v["location"].as_str().unwrap())
        };
        let home = location(serde_json::json!({ "facet": "tag", "value": "it's \"done\" now" }));
        assert_eq!(&*home.scheme, SCHEME);
        let q = lang::parse(&home.rest).unwrap();
        assert_eq!(q.required_tag(), Some("it's \"done\" now"));
        assert!(!q.root_given, "the home folder: {}", home.rest);
        let root = Path::new("/two words/in:x");
        let there = location(serde_json::json!({
            "facet": "tag", "value": "work", "root": PathArg::from(root),
        }));
        let q = lang::parse(&there.rest).unwrap();
        assert_eq!((q.required_tag(), q.root.as_path()), (Some("work"), root));
        let any = location(serde_json::json!({ "facet": "tag", "root": PathArg::from(root) }));
        let q = lang::parse(&any.rest).unwrap();
        assert_eq!(q.expr.unwrap().to_string(), "tag:*");
        for args in [
            serde_json::json!({ "facet": "nothing", "value": "x" }),
            serde_json::json!({ "facet": "kind" }),
        ] {
            assert!(
                app.dispatch(&Invocation::with_args("query.location", &args))
                    .is_err()
            );
        }
    }

    #[cfg(unix)]
    #[test]
    #[cfg_attr(target_os = "macos", ignore = "APFS refuses a name that is not UTF-8")]
    fn a_folder_whose_name_is_not_utf8_can_be_searched() {
        use std::os::unix::ffi::OsStrExt;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join(std::ffi::OsStr::from_bytes(b"caf\xe9 (x)"));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("a.pdf"), b"x").unwrap();
        std::fs::write(root.join("b.txt"), b"x").unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.dispatch(&Invocation::with_args(
            "query.search",
            &serde_json::json!({"expr": "ext:pdf", "root": PathArg::from(root.as_path())}),
        ))
        .unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
        let ws = app.workspace.read();
        let p = ws.pane(pane).unwrap();
        assert_eq!(lang::parse(&p.location().unwrap().rest).unwrap().root, root);
        assert_eq!(p.listing.len(), 1);
        assert_eq!(p.listing.iter().next().unwrap().name_str(), "a.pdf");
    }

    #[test]
    fn a_root_that_is_not_a_folder_is_a_listing_error() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let open = app
            .open_location(&location_for("x", Some(&tmp.path().join("missing"))))
            .expect("opening does no I/O");
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        match open.events().recv_deadline(deadline).unwrap() {
            ListingEvent::Error(e) => assert!(e.message.english().contains("not a folder"), "{e}"),
            other => panic!("{other:?}"),
        }
    }

    /// A search left with nothing to look for is the place it looked in;
    /// one asked with nothing stays a search while it is refined.
    #[test]
    fn a_search_without_terms_left_is_its_place() {
        let shown = |before: &str, after: &str| refined_location(before, after);
        assert_eq!(
            shown("cat in:/r", "in:/r"),
            Location::from_path(Path::new("/r"))
        );
        let recent = shown("cat in:recent:", "in:recent:");
        assert_eq!(&*recent.scheme, "recent");
        assert_eq!(&*shown("in:/r", "in:/r depth:1").scheme, SCHEME);
        assert_eq!(
            shown("cat kind:image in:/r", "kind:image in:/r"),
            Location::new(SCHEME, "kind:image in:/r")
        );
    }

    #[test]
    fn location_for_reads_in_like_the_parser() {
        let root = Path::new("/r");
        // A quoted `in:` is part of a name: the root is still added.
        let l = location_for("name:\"a in:b\"", Some(root));
        assert_eq!(lang::parse(&l.rest).unwrap().root, root);
        let l = location_for("x in:/other", Some(root));
        assert_eq!(lang::parse(&l.rest).unwrap().root, Path::new("/other"));
    }

    #[test]
    fn tags_are_matched_in_batches_per_folder() {
        use skwir_core::entry::{Entry, Provenance, Value, keys};
        use skwir_core::metadata::MetadataProvider;
        /// Tags every `*.tagged` file, counting calls and entries.
        #[derive(Default)]
        struct Fake(parking_lot::Mutex<(usize, usize)>);
        impl MetadataProvider for Fake {
            fn id(&self) -> &'static str {
                "fake"
            }
            fn fill(&self, _: &Path, entries: &mut [Entry]) {
                let mut n = self.0.lock();
                n.0 += 1;
                n.1 += entries.len();
                for e in entries {
                    if e.name_str().ends_with(".tagged") {
                        e.metadata.set(
                            keys::TAGS,
                            Value::List(vec![Value::Text("Work".into())]),
                            Provenance::User,
                        );
                    }
                }
            }
        }
        // Each stat opens a file under Wine: slow enough that the walk's
        // threads share a folder's files and batch them apart. Whether
        // Windows does too is for 5b (docs/PORTING.md).
        if skwir_core::system::under_wine("stats as fast as Windows'") {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("t");
        std::fs::create_dir(&root).unwrap();
        for i in 0..100 {
            let ext = if i % 10 == 0 { "tagged" } else { "plain" };
            std::fs::write(root.join(format!("f{i}.{ext}")), b"x").unwrap();
        }
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        let fake = Arc::new(Fake::default());
        app.metadata.register("fake", fake.clone());
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        assert_eq!(run(&app, "tag:work", &root).len(), 10);
        let (calls, entries) = *fake.0.lock();
        assert_eq!(entries, 100);
        assert!(calls <= 10, "{calls} provider calls for 100 files");
    }

    #[test]
    fn disabling_the_plugin_stops_its_walks() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("t");
        std::fs::create_dir(&root).unwrap();
        tree(&root);
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let open = app
            .open_location(&location_for("txt", Some(&root)))
            .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while !matches!(
            open.events().recv_deadline(deadline).unwrap(),
            ListingEvent::Complete
        ) {}
        assert!(app.plugins.set_enabled(ID, false, &app));
        // A location that outlives the plugin walks no more.
        open.refresh();
        let deadline = std::time::Instant::now() + Duration::from_millis(300);
        while let Ok(ev) = open.events().recv_deadline(deadline) {
            assert!(
                !matches!(ev, ListingEvent::Complete | ListingEvent::Added(_)),
                "walked after disable: {ev:?}"
            );
        }
    }

    /// The plugin turned off leaves nothing of its reading of a pane's
    /// filter: names are filtered by its text; turned on, it reads it.
    #[test]
    fn a_filter_is_read_again_as_the_plugin_is_turned_off_and_on() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("t");
        std::fs::create_dir(&root).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&root)).unwrap();
        app.dispatch(&Invocation::with_args(
            "filter",
            &serde_json::json!({ "text": "kind:image", "pane": pane }),
        ))
        .unwrap();
        let read = || {
            let ws = app.workspace.read();
            let p = ws.pane(pane).unwrap();
            (p.filter().map(str::to_owned), p.read_filter().is_some())
        };
        // A lens only its reader could tell goes with it (ADR-107).
        assert_eq!(read(), (Some("kind:image".to_owned()), true));
        assert!(app.plugins.set_enabled(ID, false, &app));
        assert_eq!(read(), (None, false));
        assert!(app.plugins.set_enabled(ID, true, &app));
        // Words that find names are names without it, read again with it.
        app.dispatch(&Invocation::with_args(
            "filter",
            &serde_json::json!({ "text": "dunes", "pane": pane }),
        ))
        .unwrap();
        assert_eq!(read(), (Some("dunes".to_owned()), true));
        assert!(app.plugins.set_enabled(ID, false, &app));
        assert_eq!(read(), (Some("dunes".to_owned()), false));
        assert!(app.plugins.set_enabled(ID, true, &app));
        assert_eq!(read(), (Some("dunes".to_owned()), true));
    }

    /// An agent's search never looks in a private folder, however its
    /// `in:` writes it: from the home folder, as a folder's location, or
    /// through `..`; the user's does.
    #[test]
    fn an_agent_searches_no_private_folder() {
        use skwir_core::permissions::{Privacy, as_agent};
        let tmp = tempfile::tempdir().unwrap();
        let keys = tmp.path().join("it's keys");
        let open = tmp.path().join("open");
        std::fs::create_dir_all(&keys).unwrap();
        std::fs::create_dir_all(&open).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        app.plugins.add(Arc::new(QueryPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&open)).unwrap();
        let privacy = Privacy::folders([keys.clone()]);
        let search = |expr: String| {
            let call = Invocation::with_args(
                "query.search",
                &serde_json::json!({ "expr": expr, "pane": pane }),
            );
            as_agent(privacy.clone(), || app.dispatch(&call))
        };
        let quoted = |path: &Path| lang::quote_os(path.as_os_str());
        for expr in [
            format!("x in:{}", quoted(&keys)),
            format!("x in:{}", quoted(&open.join("..").join("it's keys"))),
            format!("x in:{}", lang::quote(&format!("path:{}", keys.display()))),
        ] {
            assert!(search(expr.clone()).is_err(), "{expr}");
        }
        assert_eq!(app.pane_dir(pane).unwrap(), open, "the pane stays");
        search(format!("x in:{}", quoted(&open))).unwrap();
        let user = Invocation::with_args(
            "query.search",
            &serde_json::json!({ "expr": format!("x in:{}", quoted(&keys)), "pane": pane }),
        );
        app.dispatch(&user).unwrap();
    }
}
