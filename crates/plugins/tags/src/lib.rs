//! skwir plugin: tags and the other notes a file carries in its extended
//! attributes, so they travel with the file and need no database: tags in
//! `user.xdg.tags` (comma-separated, the freedesktop convention), a rating
//! in `user.baloo.rating` and a comment in `user.xdg.comment`, as Dolphin
//! writes them, and where a download came from in `user.xdg.origin.url`
//! and `user.xdg.referrer.url`, as browsers and download tools record it.
//!
//! A metadata provider surfaces them as fields during hydration (one
//! `listxattr` per file); operations write the first three with proper
//! inverses. The tags the user has are remembered as suggestions in the
//! cache (`vocabulary`), and the color a user chose for a tag is a setting
//! (`tags.colors`); every other tag wears the color its name gives it.

// Tests run from a console: no console window to keep away.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

#[cfg(test)]
mod any_input;
mod appledouble;
mod attrs;
mod browse;
mod count;
mod everywhere;
mod fields;
pub mod finder;
mod follow;
mod hints;
pub mod index;
mod labels;
pub mod location;
mod ready;
mod sidebar;
mod vocabulary;
pub mod xdg;
#[cfg(any(windows, test))]
mod zone;

use std::collections::BTreeMap;
use std::sync::Arc;

use parking_lot::Mutex;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::{Form, Invocation, Outcome, Topic};
use skwir_core::entry::keys;
use skwir_core::fs::reach;
use skwir_core::metadata::{TAG_COLOR_SETTING, TAG_COLORS, same_tag};
use skwir_core::op::{EntryRef, Plan};
use skwir_core::os_path::PathArg;
use skwir_core::plugin::Plugin;
use skwir_core::registry::{ChoiceLook, KeyBinding, MenuItem, MenuSource};
use skwir_core::scheduler::Priority;
use skwir_core::settings::SettingSpec;
use skwir_core::words;
use skwir_core::words::{List, Tag, Words};
use skwir_core::workspace::PaneId;

pub(crate) use attrs::each_tag;
pub use attrs::tags_of;
pub use skwir_core::notes::parse_tags;
use skwir_core::notes::{NoteStores, Notes};

use vocabulary::Vocabulary;

pub(crate) const ID: &str = "tags";
/// The metadata field key.
pub const FIELD: &str = keys::TAGS;

/// What a command that acts on a tag says when given none.
pub(crate) fn which_tag() -> Words {
    words!(
        tags_which_tag = "which tag?",
        note = "An error: a command about a tag was given no tag."
    )
}

/// The plugin's stores (ADR-027), the desktop's first: it is this
/// platform's own.
fn stores() -> Vec<Arc<dyn skwir_core::notes::NotesStore>> {
    vec![
        Arc::new(xdg::XdgStore),
        Arc::new(finder::FinderStore),
        Arc::new(appledouble::AppleDoubleStore::default()),
    ]
}

fn register_stores(registry: &NoteStores) {
    for store in stores() {
        registry.register(ID, store);
    }
}

/// A file's notes as the plugin's stores keep them by default, read
/// without an app (tools and tests). Blocking.
pub fn read_notes(path: &std::path::Path) -> Notes {
    let stores = NoteStores::default();
    register_stores(&stores);
    stores.read_path(path, &stores.policy())
}

/// A file's tags, from every store. Blocking.
pub fn read_tags(path: &std::path::Path) -> Vec<String> {
    read_notes(path).tag_names()
}

pub fn read_rating(path: &std::path::Path) -> Option<u64> {
    read_notes(path).rating
}

pub fn read_comment(path: &std::path::Path) -> Option<String> {
    read_notes(path).comment
}

/// Write `tags` as the file's desktop tags (`user.xdg.tags`) alone, an
/// empty list removing them: fixtures and tools, not edits, which go
/// through the stores.
///
/// # Errors
/// When the attribute cannot be written.
pub fn write_tags(path: &std::path::Path, tags: &[String]) -> std::io::Result<()> {
    let joined = tags.join(",");
    xdg::write(
        path,
        xdg::TAGS,
        (!tags.is_empty()).then_some(joined.as_str()),
    )
}

/// A file's notes, as the app's stores keep them now. Blocking.
fn notes_of(app: &App, path: &std::path::Path) -> Notes {
    app.notes.read_path(path, &app.notes.policy())
}

/// At most this many files are read by `tags.list { read }`: enough for
/// the tags a search found, bounded for one that found a disk.
const READ_AT_MOST: usize = 20_000;

#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct ListArgs {
    #[serde(default)]
    pane: Option<PaneId>,
    /// Also read the tags of entries whose tags were not read yet.
    #[serde(default)]
    read: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct TagsArgs {
    #[serde(default)]
    tags: Vec<String>,
    /// The entries to act on, by absolute path; the pane's selection when
    /// omitted.
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct ExclusiveArgs {
    /// The category (`Status`).
    tag: String,
    /// One tag of it at a time; several again when false.
    on: bool,
    /// Set by the toast's Undo, so the next toast offers Redo.
    #[serde(default)]
    undo: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct ToggleArgs {
    /// The tag to give or take.
    tag: String,
    /// Give it (`true`) or take it (`false`), whatever the entries have:
    /// what a check pressed in a menu then shows (`tags.files_menu`).
    /// Omitted, it is taken when every entry has it, else given.
    #[serde(default)]
    on: Option<bool>,
    /// The entries to act on, by absolute path; the pane's selection when
    /// omitted.
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct EditArgs {
    /// Tags to give every selected entry that lacks them.
    #[serde(default)]
    add: Vec<String>,
    /// Tags to take from every selected entry that has them.
    #[serde(default)]
    remove: Vec<String>,
    /// The entries to act on, by absolute path; the pane's selection when
    /// omitted.
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct PaneArgs {
    /// The entries to act on, by absolute path; the pane's selection when
    /// omitted.
    #[serde(default)]
    entries: Vec<skwir_core::op::EntryArg>,
    #[serde(default)]
    pane: Option<PaneId>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct RenameArgs {
    /// The tag to rename.
    #[serde(default)]
    tag: String,
    /// More tags to rename with it: all merge into `to`.
    #[serde(default)]
    tags: Vec<String>,
    /// Its new name; a tag of that name already on a file merges with it.
    to: String,
    /// Where the files are; the home folder when omitted.
    #[serde(default)]
    root: Option<PathArg>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct MoveArgs {
    /// The tag to move.
    #[serde(default)]
    tag: String,
    /// More tags to move with it.
    #[serde(default)]
    tags: Vec<String>,
    /// The category they go into (`Places/France`); out of their category,
    /// to the top, when omitted.
    #[serde(default)]
    into: Option<String>,
    /// Where the files are; the home folder when omitted.
    #[serde(default)]
    root: Option<PathArg>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct DeleteArgs {
    /// The tag to take from every file.
    #[serde(default)]
    tag: String,
    /// More tags to take with it.
    #[serde(default)]
    tags: Vec<String>,
    /// Where the files are; the home folder when omitted.
    #[serde(default)]
    root: Option<PathArg>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct PinArgs {
    #[serde(default)]
    tag: String,
    #[serde(default)]
    tags: Vec<String>,
    /// The pinned tag it goes before; last when omitted.
    #[serde(default)]
    before: Option<String>,
    /// Set by the toast's Undo, so the next toast offers Redo.
    #[serde(default)]
    undo: bool,
    /// The filter the tag's place was shown with, which nothing keeps
    /// (`tags.keep` from the core `keep`, ADR-109): its toast says so.
    #[serde(default)]
    unkept: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct ColorArgs {
    tag: String,
    /// One of `red`, `orange`, `yellow`, `green`, `teal`, `blue`, `purple`,
    /// `pink`; omitted, the tag wears the color its name gives it.
    #[serde(default)]
    color: Option<String>,
}

/// A plan of one step per target entry, built from what each entry holds
/// now (read from the file: the listing's field can be stale), leaving out
/// the entries it would not change.
fn per_entry<T: skwir_core::op::Operation + 'static>(
    refs: Vec<EntryRef>,
    title: Words,
    step: impl Fn(EntryRef) -> Option<T>,
) -> anyhow::Result<Outcome> {
    if refs.is_empty() {
        return Err(skwir_core::command::NothingSelected.into());
    }
    let mut plan = Plan::new(title);
    for r in refs {
        if let Some(op) = step(r) {
            plan.push(op);
        }
    }
    Ok(Outcome::Plan(plan))
}

/// `tags` with `add` given and `remove` taken, as spelled where they were
/// already (tags ignore case); one given in a category holding one tag at
/// a time (`exclusive`) takes the place of the one there was.
#[cfg(test)]
fn edited(
    current: &[String],
    add: &[String],
    remove: &[String],
    exclusive: &[String],
) -> Vec<String> {
    skwir_core::metadata::edited_tags(current, add, remove, exclusive)
}

/// Whether a listed entry's notes hold `tag` (`keys::TAGS`).
fn has_tag(e: &skwir_core::Entry, tag: &str) -> bool {
    match e.metadata.value(keys::TAGS) {
        Some(skwir_core::Value::List(items)) => items
            .iter()
            .filter_map(skwir_core::Value::as_str)
            .any(|t| same_tag(t, tag)),
        Some(skwir_core::Value::Text(t)) => same_tag(t, tag),
        _ => false,
    }
}

/// Tags named in a sentence: each its name, all of them a list (“a”, “b”
/// and “c”).
pub(crate) fn tag_list(tags: &[String]) -> List {
    List::and(tags.iter().map(|tag| Tag::quoted(tag.as_str()).in_full()))
}

/// "add tag “work”", "remove tags “a” and “b”", "add tag “x” and remove
/// tag “y”".
fn edit_title(add: &[String], remove: &[String]) -> Words {
    match (add.is_empty(), remove.is_empty()) {
        (false, true) => words!(
            tags_add_plan = "add { $count ->
                    [1] tag
                   *[other] tags
                } { $tags }",
            count = add.len(),
            tags = tag_list(add),
            note = "A plan's title. tags: the tags' names, a list; count: how many."
        ),
        (true, false) => words!(
            tags_remove_plan = "remove { $count ->
                    [1] tag
                   *[other] tags
                } { $tags }",
            count = remove.len(),
            tags = tag_list(remove),
            note = "A plan's title. tags: the tags' names, a list; count: how many."
        ),
        (false, false) => words!(
            tags_add_remove_plan = "add { $added ->
                    [1] tag
                   *[other] tags
                } { $add } and remove { $removed ->
                    [1] tag
                   *[other] tags
                } { $remove }",
            added = add.len(),
            add = tag_list(add),
            removed = remove.len(),
            remove = tag_list(remove),
            note = "A plan's title. add, remove: the tags' names, each a list; added, removed: how many."
        ),
        (true, true) => words!(tags_change_plan = "change tags", note = "A plan's title."),
    }
}

/// The user gave `tags` to `refs`: offered again first, but written
/// nowhere where every file is on an encrypted volume (ADR-172, 15).
fn gave(app: &App, vocabulary: &Arc<Vocabulary>, tags: &[String], refs: &[EntryRef]) {
    let points = app.cache.keeper().private_points();
    let apart = |r: &EntryRef| points.iter().any(|point| r.path.starts_with(point));
    if !points.is_empty() && refs.iter().all(apart) {
        vocabulary.met_apart(tags, true);
    } else {
        vocabulary.used(tags);
    }
}

fn edit_plan(app: &App, vocabulary: &Arc<Vocabulary>, a: EditArgs) -> anyhow::Result<Outcome> {
    let add = parse_tags(&a.add.join(","));
    let remove = parse_tags(&a.remove.join(","));
    let exclusive = fields::exclusive(app);
    let refs = app.targets(a.pane, a.entries)?;
    gave(app, vocabulary, &add, &refs);
    // What each file holds is read when the plan is applied, where a file
    // that would not change is skipped: nothing is read here, on the
    // thread that dispatched it.
    let change = skwir_core::notes::TagChange {
        add: add.clone(),
        remove: remove.clone(),
        exclusive,
        ..Default::default()
    };
    per_entry(refs, edit_title(&add, &remove), |r| {
        Some(app.notes.edit(r).change_tags(change.clone()))
    })
}

/// `tags.selected`: what the tag editor starts from.
fn selected(app: &App, vocabulary: &Vocabulary, a: PaneArgs) -> anyhow::Result<serde_json::Value> {
    // Nothing selected is no tags; an entry named that is not, an error.
    let refs = match app.targets(a.pane, a.entries) {
        Err(error) if skwir_core::command::is_nothing_selected(&error) => Vec::new(),
        refs => refs?,
    };
    // Keyed by the lowercase form, in the order first met, with the color
    // a file gives the tag (a Finder tag's), if one does.
    let mut counts: Vec<(String, usize, Option<String>)> = Vec::new();
    for r in &refs {
        for tag in notes_of(app, &r.path).tags {
            match counts.iter_mut().find(|(t, _, _)| same_tag(t, &tag.name)) {
                Some((_, n, color)) => {
                    *n += 1;
                    if color.is_none() {
                        *color = tag.color;
                    }
                }
                None => counts.push((tag.name, 1, tag.color)),
            }
        }
    }
    let tags: Vec<serde_json::Value> = counts
        .into_iter()
        .map(|(name, count, color)| {
            let mut tag = serde_json::json!({ "name": name, "count": count });
            if let Some(color) = color {
                tag["color"] = color.into();
            }
            tag
        })
        .collect();
    Ok(serde_json::json!({
        "items": refs.len(),
        "tags": tags,
        "known": offered(app, vocabulary),
    }))
}

/// What the address field offers of the tags: those whose names go with
/// the words, pinned ones first, then the most recently used.
struct TagSuggestions {
    vocabulary: Arc<Vocabulary>,
}

/// How many tags the address field shows.
const FIELD_TAGS: usize = 3;

impl skwir_core::suggest::SuggestSource for TagSuggestions {
    fn id(&self) -> &'static str {
        ID
    }

    /// Two letters of a tag's name, or `#` and what follows (`#` alone:
    /// the tags pinned first).
    fn answers(&self, ask: &skwir_core::suggest::Ask) -> bool {
        let words = ask.words();
        ask.typed == skwir_core::suggest::Typed::Words
            && (words.starts_with('#') || words.chars().count() >= 2)
    }

    fn suggest(
        &self,
        app: &App,
        ask: &skwir_core::suggest::Ask,
        _: &CancelToken,
    ) -> skwir_core::suggest::Answer {
        use skwir_core::suggest::{Answer, Section, Suggestion};
        // `#print` is how a tag is written in a search.
        let words = ask.words().trim_start_matches('#').to_lowercase();
        let mut found: Vec<(i32, String)> = known(sidebar::pinned(app), self.vocabulary.known())
            .into_iter()
            .filter_map(|tag| {
                let leaf = skwir_core::metadata::tag_leaf(&tag).to_lowercase();
                let label = skwir_core::tag_labels::label(&tag).map(|l| l.to_lowercase());
                let called = |by: fn(&str, &str) -> bool| {
                    label.as_deref().is_some_and(|label| by(label, &words))
                };
                let rank = if leaf.starts_with(&words) || called(|l, w| l.starts_with(w)) {
                    0
                } else if tag.to_lowercase().contains(&words) || called(|l, w| l.contains(w)) {
                    1
                } else {
                    return None;
                };
                Some((rank, tag))
            })
            .collect();
        found.sort_by_key(|(rank, _)| *rank);
        let rows = found
            .into_iter()
            .take(FIELD_TAGS)
            .enumerate()
            .map(|(i, (rank, tag))| {
                let location = skwir_core::location::Location::parse(&sidebar_location(&tag));
                let mut row = Suggestion::new(Section::Go, Words::tag(tag.as_str()))
                    .detail(words!(
                        tags_suggestion_detail = "Tag · { $tag }",
                        tag = tag.as_str(),
                        note = "Beside a tag the address field offers: tag is its whole name, its categories included (Places/France/Paris)."
                    ))
                    .rank(rank * 10 + i32::try_from(i).unwrap_or(0) + 5)
                    .runs(Invocation::with_args(
                        "navigate",
                        &serde_json::json!({ "location": location.arg(), "pane": ask.pane }),
                    ));
                row.tag = Some(skwir_core::metadata::TagRef::of(&tag));
                row.scope = Some(location);
                row
            })
            .collect();
        Answer {
            rows,
            spans: Vec::new(),
        }
    }
}

/// Where a tag leads in the sidebar: its folder of tagged files.
fn sidebar_location(tag: &str) -> String {
    sidebar::location_of(tag)
}

/// The tags to offer: those pinned first, in their order, then the rest
/// known, the most recently used first. The vocabulary names each tag
/// once already: only the pinned are looked up, folded as `same_tag`
/// compares them, where each tag offered was compared with all those
/// before it at every key typed.
fn known(pinned: Vec<String>, known: Vec<String>) -> Vec<String> {
    let pinned_here: std::collections::HashSet<String> =
        pinned.iter().map(|tag| folded(tag)).collect();
    let mut out = pinned;
    out.extend(
        known
            .into_iter()
            .filter(|tag| !pinned_here.contains(&folded(tag))),
    );
    out
}

/// The tags to give, as the tag editor offers them: [`known`], then those
/// ready in the files' menu no file has yet, so that one typed as it is
/// said ("Rouge") is found, and no second tag made of it. A search and the
/// address field are not told of these: they look for files, and none is
/// known to have one, while "red" there is a word like another.
fn offered(app: &App, vocabulary: &Vocabulary) -> Vec<String> {
    let mut out = known(sidebar::pinned(app), vocabulary.known());
    let named: std::collections::HashSet<String> = out.iter().map(|tag| folded(tag)).collect();
    out.extend(
        ready::tags(app, vocabulary)
            .into_iter()
            .filter(|tag| !named.contains(&folded(tag))),
    );
    out
}

/// A tag as `same_tag` compares it.
fn folded(tag: &str) -> String {
    tag.chars().flat_map(char::to_lowercase).collect()
}

/// Every tag the user has, as [`known`] offers them, then those the index
/// counted under the home folder that the vocabulary forgot or never saw
/// (a tag place walked folders no listing showed), on the most files
/// first. From memory, but for the index's pieces of the network mounts
/// below the home folder, read once from the cache.
fn every_tag(
    pinned: Vec<String>,
    vocabulary: &Vocabulary,
    index: &index::TagIndex,
    home: Option<&std::path::Path>,
) -> Vec<String> {
    let mut out = known(pinned, vocabulary.known());
    let mut named: std::collections::HashSet<String> = out.iter().map(|t| folded(t)).collect();
    if let Some(home) = home {
        for (tag, _) in index.top(usize::MAX, home) {
            if named.insert(folded(&tag)) {
                out.push(tag);
            }
        }
    }
    out
}

/// What [`every_tag`] is made of: while none of it moved, the tags it
/// made are its answer.
#[derive(Clone, Debug, PartialEq, Eq)]
struct EveryTagMadeOf {
    pinned: Vec<String>,
    vocabulary: u64,
    index: u64,
    mounts: Vec<std::path::PathBuf>,
}

/// `tags.known`'s answer, kept until what it is made of moves, each made
/// numbered (`generation`): a caller that holds the current one is not
/// sent every tag again, a key typed after another costing what a number
/// does however many tags the user has.
#[derive(Default)]
struct EveryTag {
    kept: Mutex<KeptTags>,
}

/// The tags last made, numbered: every making a new number, so a number
/// a caller holds names those tags alone.
#[derive(Default)]
struct KeptTags {
    /// What they were made of; `None` when it moved while they were made.
    made_of: Option<EveryTagMadeOf>,
    generation: u64,
    tags: Arc<Vec<String>>,
}

/// What `tags.known` is asked.
#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct KnownArgs {
    /// The `generation` of the tags the caller holds: while it is the
    /// current one, the answer names it alone.
    #[serde(default)]
    generation: Option<u64>,
}

impl EveryTag {
    /// The current tags and their number, made again only when what they
    /// are made of moved.
    fn current(
        &self,
        app: &App,
        vocabulary: &Vocabulary,
        index: &index::TagIndex,
    ) -> (u64, Arc<Vec<String>>) {
        let home = std::env::home_dir();
        let made_of = || EveryTagMadeOf {
            pinned: sidebar::pinned(app),
            vocabulary: vocabulary.generation(),
            index: index.generation(),
            mounts: home.as_deref().map(index::mounts_below).unwrap_or_default(),
        };
        let before = made_of();
        {
            let kept = self.kept.lock();
            if kept.made_of.as_ref() == Some(&before) {
                return (kept.generation, Arc::clone(&kept.tags));
            }
        }
        let tags = Arc::new(every_tag(
            before.pinned.clone(),
            vocabulary,
            index,
            home.as_deref(),
        ));
        // What moved while they were made is made again at the next call.
        let still = made_of() == before;
        let mut kept = self.kept.lock();
        kept.generation += 1;
        kept.made_of = still.then_some(before);
        kept.tags = Arc::clone(&tags);
        (kept.generation, tags)
    }

    /// The answer to `args`: `{ generation, tags }`, `tags` left out when
    /// the caller holds them.
    fn answer(
        &self,
        args: &KnownArgs,
        app: &App,
        vocabulary: &Vocabulary,
        index: &index::TagIndex,
    ) -> serde_json::Value {
        let (generation, tags) = self.current(app, vocabulary, index);
        if args.generation == Some(generation) {
            serde_json::json!({ "generation": generation })
        } else {
            serde_json::json!({ "generation": generation, "tags": tags.as_slice() })
        }
    }
}

/// The comment of the pane's one selected entry, from what hydration read.
fn remembered_comment(app: &App, pane: PaneId) -> Option<String> {
    let ws = app.workspace.read();
    let p = ws.pane(pane)?;
    let mut ids = p.selection.iter();
    let id = ids.next()?;
    if ids.next().is_some() {
        return None;
    }
    let comment = p.entry(id)?.metadata.value(keys::COMMENT)?;
    comment.as_str().map(str::to_owned)
}

/// The rating every selected entry has (none counted as 0), from what the
/// pane holds; `None` when they differ or nothing is selected.
fn remembered_rating(app: &App, pane: PaneId) -> Option<u8> {
    let ws = app.workspace.read();
    let p = ws.pane(pane)?;
    let mut shared = None;
    for id in p.selection.iter() {
        let stars = p
            .entry(id)?
            .metadata
            .value(keys::RATING)
            .and_then(skwir_core::Value::as_u64)
            .unwrap_or(0);
        let stars = u8::try_from(stars).ok().filter(|s| *s <= 5)?;
        if shared.is_some_and(|s| s != stars) {
            return None;
        }
        shared = Some(stars);
    }
    shared
}

/// The rating's values, from five stars to none: one choice, drawn as
/// stars, `chosen` the one set.
fn rating_items(chosen: Option<u8>) -> Vec<MenuItem> {
    (0..=5u8)
        .rev()
        .map(|stars| {
            let title = match stars {
                0 => words!(
                    tags_no_rating = "No rating",
                    note = "The rating's value of none, in the files' menu."
                ),
                n => words!(
                    tags_stars = "{ $stars ->
                            [one] { $stars } star
                           *[other] { $stars } stars
                        }",
                    stars = n,
                    note = "A rating's value in the files' menu: stars, 1 to 5."
                ),
            };
            menu_item(
                title,
                Invocation::with_args("notes.rate", &serde_json::json!({ "stars": stars })),
                520 + i32::from(5 - stars),
                if stars == 0 { "minus" } else { "star" },
            )
            // Its values meet by its id, its row saying its name.
            .value_of(
                "tags.rating",
                words!(
                    tags_rating_choice = "Rating",
                    note = "The name of the files' menu's row of stars."
                ),
                ChoiceLook::Stars,
                chosen == Some(stars),
            )
        })
        .collect()
}

/// The files' menu's item that edits their comment.
fn comment_item() -> Words {
    words!(
        tags_comment_item = "Comment…",
        note = "An item of the files' menu: it asks for the selection's comment."
    )
}

/// What a command that falls back on the home folder says without one.
pub(crate) fn no_home() -> Words {
    words!(
        tags_no_home = "no home folder",
        note = "An error: the system names no home folder."
    )
}

fn ask_comment(text: Option<&str>) -> Invocation {
    let mut args = serde_json::json!({
        "title": words!(
            tags_comment_title = "Comment",
            note = "The title of the question that edits the selection's comment."
        )
        .to_data(),
        "accept": words!(
            tags_comment_accept = "Save",
            note = "The button that keeps a comment typed."
        )
        .to_data(),
        "placeholder": words!(
            tags_comment_placeholder = "A comment on the selection (empty removes it)"
        )
        .to_data(),
        "command": "notes.comment",
        "field": "text",
    });
    if let Some(text) = text {
        args["text"] = text.into();
    }
    Invocation::with_args("ui.ask", &args)
}

/// An item of the files' menu: a file's notes; a place (a tag's) has its
/// own menu.
fn menu_item(title: Words, command: Invocation, order: i32, icon: &str) -> MenuItem {
    MenuItem::new("context", title, icon, order, command).when("selection !place")
}

/// Record a tag's color (`None`: the one its name gives it) in the
/// settings: on a worker from the window's thread, else before answering
/// (a script's, an agent's or a `skwir cmd` without a window, which ends
/// once answered).
fn set_color(app: &App, lifetime: &CancelToken, sidebar: &Sidebar, tag: &str, color: Option<&str>) {
    let (tag, color, weak) = (tag.to_lowercase(), color.map(str::to_owned), app.weak());
    let sidebar = sidebar.clone();
    let save = move || {
        let Some(app) = weak.upgrade() else { return };
        let mut colors: toml::Table = app.settings.get(TAG_COLOR_SETTING).unwrap_or_default();
        match color {
            Some(color) => colors.insert(tag, toml::Value::String(color)),
            None => colors.remove(&tag),
        };
        app.settings
            .set(TAG_COLOR_SETTING, toml::Value::Table(colors));
        if let Err(error) = app.settings.save() {
            app.notify(
                skwir_core::app::NotifyLevel::Error,
                words!(
                    tags_color_not_saved = "The tag's color was not saved: { $error }",
                    error = error
                ),
            );
        }
        // The sidebar's pill wears it at once.
        sidebar.publish(&app);
        app.wake();
    };
    if skwir_core::scheduler::on_window_thread() {
        app.scheduler
            .spawn(Priority::Normal, "tags.color", lifetime.child(), save);
    } else {
        save();
    }
}

/// The tags plugin.
#[derive(Default)]
pub struct TagsPlugin {
    /// Ends with the plugin's registration: the vocabulary's reads and
    /// writes, a color being saved.
    lifetime: Mutex<Option<CancelToken>>,
    /// What the sidebar shows is made of, while registered.
    sidebar: Mutex<Option<Sidebar>>,
    /// What the user's dictionaries call their tags.
    dictionaries: labels::Followed,
    /// What the files' menu read of a selection.
    unread: ready::Unread,
}

impl std::fmt::Debug for TagsPlugin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TagsPlugin").finish_non_exhaustive()
    }
}

/// The index, the vocabulary and what the sidebar shows of them.
#[derive(Clone)]
pub(crate) struct Sidebar {
    index: Arc<index::TagIndex>,
    vocabulary: Arc<Vocabulary>,
    shown: Arc<sidebar::Shown>,
    /// One edit of the pins at a time.
    pub(crate) saving: Arc<Mutex<()>>,
    /// The tag locations open, which list what the index knows.
    places: Arc<location::Places>,
}

impl Sidebar {
    pub(crate) fn publish(&self, app: &App) {
        sidebar::publish(app, &self.index, &self.vocabulary, &self.shown);
        self.places.touch();
    }
}

/// A command's root, as a path.
fn root_of(root: Option<PathArg>) -> Option<std::path::PathBuf> {
    root.map(std::path::PathBuf::from)
}

impl Plugin for TagsPlugin {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(tags_plugin_title = "Tags")
    }
    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            tags_plugin_description = "Tags, ratings and comments kept in the files' extended attributes, no database; where downloads came from"
        )
    }
    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::TagsNotes)
    }
    fn on_disable(&self, _app: &App) {
        if let Some(lifetime) = self.lifetime.lock().take() {
            lifetime.cancel();
        }
        if let Some(state) = self.sidebar.lock().take() {
            state.shown.forget();
        }
        self.dictionaries.close();
        self.unread.forget();
    }
    fn follows_settings(&self) -> &'static [&'static str] {
        // The tags named after colors are shown in it (`ready::said`).
        &[skwir_core::locale::LANGUAGE_KEY]
    }
    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys.iter().any(|k| labels::SETTINGS.contains(&k.as_str()))
            && let Some(lifetime) = self.lifetime.lock().clone()
        {
            self.dictionaries.follow(app, &lifetime);
        }
        if keys.iter().any(|k| k == ready::SETTING) {
            let state = self.sidebar.lock().clone();
            if let Some(state) = state {
                ready::offer(app, &state.vocabulary);
            }
        }
        if keys.iter().any(|k| k == index::LIMIT_SETTING) {
            let state = self.sidebar.lock().clone();
            if let Some(state) = state {
                state.index.set_limit(
                    app.settings
                        .get::<i64>(index::LIMIT_SETTING)
                        .unwrap_or(index::LIMIT_DEFAULT),
                );
                state.publish(app);
            }
        }
        if !keys
            .iter()
            .any(|k| k == sidebar::SETTING || k == sidebar::PINNED || k == TAG_COLOR_SETTING)
        {
            return;
        }
        let state = self.sidebar.lock().clone();
        if let Some(state) = state {
            state.publish(app);
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "one registration, read top to bottom"
    )]
    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[
            Capability::Read,
            Capability::Write,
            Capability::Programs,
        ])
    }
    fn register(&self, app: &App) {
        let lifetime = app.lifetime().child();
        if let Some(previous) = self.lifetime.lock().replace(lifetime.clone()) {
            previous.cancel();
        }
        let vocabulary = Vocabulary::new(Some(app.cache.namespace(ID)), app, lifetime.clone());
        labels::declare(app);
        ready::declare(app);
        // Where a download came from, on Windows: read when Properties
        // asks (`zone`).
        #[cfg(windows)]
        app.fields.register(ID, Arc::new(zone::Downloaded));
        app.settings.declare(
            SettingSpec::integer(
                index::LIMIT_SETTING,
                words!(tags_limit_title = "Room for tagged files"),
                (
                    words!(
                        tags_limit_description = "How much memory Skwir may give what it knows of tagged files, about sixteen thousand files a megabyte, for tags browsed as folders, the sidebar's suggestions and quicker tag searches."
                    ),
                    words!(
                        tags_limit_description_more = "Past it, new tagged files are left out of the tags' folders, and Skwir says so.",
                        note = "What a setting's description says after its first sentence, in its tooltip."
                    ),
                ),
                index::LIMIT_DEFAULT,
                (8, 4096),
            )
            .unit(skwir_core::settings::unit::megabytes)
            .page(skwir_core::settings::page::NOTES)
            .section(skwir_core::settings::section::TAGS),
        );
        let index = index::TagIndex::new(Some(app.cache.namespace(ID)), app, lifetime.clone());
        {
            let vocabulary = Arc::clone(&vocabulary);
            index.on_gone(move || vocabulary.forget_apart());
        }
        {
            let vocabulary = Arc::clone(&vocabulary);
            index.on_left(move |tags| vocabulary.forget(tags));
        }
        // The tags whose names go with words typed in the address field,
        // each going to its folder of tagged files (ADR-098).
        app.registry.suggesters.add(
            ID,
            skwir_core::suggest::Suggester::new(TagSuggestions {
                vocabulary: Arc::clone(&vocabulary),
            }),
        );
        app.metadata.register(
            ID,
            Arc::new(attrs::AttributesProvider {
                names: attrs::shared::Names::default(),
                stores: Arc::clone(&app.notes),
                vocabulary: Arc::clone(&vocabulary),
                index: Some(Arc::clone(&index)),
                unread: self.unread.clone(),
            }),
        );
        for store in stores() {
            app.register_notes_store(ID, store);
        }
        app.companions
            .register(ID, Arc::new(appledouble::AsideCompanion));
        // The tags as places to browse (ADR-032): `tags:` locations.
        let places = location::Places::new(Arc::clone(&index), app, lifetime.clone());
        app.register_provider(
            ID,
            Arc::new(location::Provider {
                places: Arc::clone(&places),
            }),
        );
        // A folder's tags, a button at the end of its address: lit while
        // they are shown, it goes back to the folder, as Alt+G does.
        app.registry.aspects.add(
            ID,
            skwir_core::registry::Aspect {
                scheme: location::SCHEME.into(),
                icon: "tag".into(),
                command: Invocation::with_args(
                    "tags.browse",
                    &serde_json::json!({ "toggle": true }),
                ),
                open_title: words!(
                    tags_aspect_open = "Tags of this folder",
                    note = "The tooltip of the button at the end of a folder's address that shows its tags."
                ),
                close_title: words!(
                    tags_aspect_close = "Back to the folder",
                    note = "The same button's tooltip while the folder's tags are shown."
                ),
            },
        );
        app.registry.keepers.add(
            ID,
            skwir_core::registry::Keeper {
                scheme: location::SCHEME.into(),
                filtered: false,
                save: Invocation::new("tags.keep"),
                save_title: words!(tags_keep_save = "Pin this tag to the sidebar"),
                forget_title: words!(tags_keep_forget = "Unpin this tag from the sidebar"),
                keeps: Some(browse::keepable),
            },
        );
        app.registry.menu_sources.add(
            ID,
            skwir_core::registry::MenuSource::new(
                "context",
                Some("place"),
                Invocation::new("tags.place_menu"),
                Vec::new(),
            ),
        );
        // A tag's one menu wherever else it is shown: its pill in the
        // sidebar (asked with the place's location), its chip in Properties
        // (with its name).
        for menu in ["place", "tag"] {
            app.registry.menu_sources.add(
                ID,
                skwir_core::registry::MenuSource::new(
                    menu,
                    None,
                    Invocation::new("tags.tag_menu"),
                    Vec::new(),
                ),
            );
        }
        // An edit applied is learned by the index at once: a file edited
        // while no pane shows it (a tag renamed everywhere) is not read
        // again soon; a file moved, renamed or trashed takes its tags along
        // in it. The tag locations follow the index.
        {
            let (weak, index, lifetime) = (app.weak(), Arc::clone(&index), lifetime.clone());
            let places = Arc::clone(&places);
            let unread = self.unread.clone();
            app.executor.observe(
                ID,
                Arc::new(move |changes| {
                    use skwir_core::op::Change;
                    // What the files' menu says of them is read again.
                    if let Some(app) = weak.upgrade() {
                        unread.changed(&app, changes);
                    }
                    // Files to read again (their tags changed, or they came
                    // back or were copied), and files that moved.
                    let mut paths: Vec<std::path::PathBuf> = Vec::new();
                    let mut moves: Vec<(std::path::PathBuf, Option<std::path::PathBuf>)> =
                        Vec::new();
                    for c in changes {
                        match c {
                            Change::Metadata { path, field, .. } if field == keys::TAGS => {
                                paths.push(path.clone());
                            }
                            Change::Restore { path } | Change::Copy { to: path, .. } => {
                                paths.push(path.clone());
                            }
                            Change::Rename { from, to } | Change::Move { from, to } => {
                                moves.push((from.clone(), Some(to.clone())));
                            }
                            Change::Trash { path }
                            | Change::Delete { path }
                            | Change::Remove { path } => moves.push((path.clone(), None)),
                            Change::Swap { a, b } => paths.extend([a.clone(), b.clone()]),
                            _ => {}
                        }
                    }
                    // Read where each is now: a file whose name holds its
                    // tags was renamed after its edit.
                    if !moves.is_empty() {
                        let follow = skwir_core::op::Follow::new(changes);
                        paths = paths.iter().filter_map(|p| follow.through(p).at).collect();
                    }
                    // What moved in from where no count covered is read
                    // (counted, a folder) as what is copied: the index
                    // carries along only the files it knew. The paths
                    // queued are asked of a set, made once one moved in: a
                    // move of ten thousand files compared each with all.
                    let mut queued: Option<std::collections::HashSet<std::path::PathBuf>> = None;
                    for (from, to) in &moves {
                        if let Some(to) = to
                            && index.covering(from).is_none()
                            && index.covering(to).is_some()
                            && queued
                                .get_or_insert_with(|| paths.iter().cloned().collect())
                                .insert(to.clone())
                        {
                            paths.push(to.clone());
                        }
                    }
                    places.changed(
                        &paths
                            .iter()
                            .chain(
                                moves.iter().flat_map(|(from, to)| {
                                    std::iter::once(from).chain(to.as_ref())
                                }),
                            )
                            .map(std::path::PathBuf::as_path)
                            .collect::<Vec<_>>(),
                    );
                    if !moves.is_empty() {
                        index.moved(&moves);
                        // The tag locations shown follow at once, not when
                        // the index is next written.
                        places.touch();
                    }
                    let Some(app) = weak.upgrade().filter(|_| !paths.is_empty()) else {
                        return;
                    };
                    // Each remote's files are read in its lane, a link on
                    // the way followed: a plan's files may be on several
                    // (ADR-077).
                    let (scheduler, jobs) = (app.scheduler.clone(), lifetime.clone());
                    let (index, weak, places) =
                        (Arc::clone(&index), weak.clone(), Arc::clone(&places));
                    let lanes = lifetime.child();
                    app.scheduler.split_reading(
                        paths,
                        |p| (p.as_path(), None),
                        lanes,
                        move |lane, paths| {
                            let (index, weak, places) =
                                (Arc::clone(&index), weak.clone(), Arc::clone(&places));
                            let job = jobs.child();
                            scheduler.spawn_in(
                                lane,
                                Priority::Background,
                                "tags.learn",
                                job.clone(),
                                move || {
                                    let Some(app) = weak.upgrade() else { return };
                                    let learned = paths
                                        .iter()
                                        .map(|p| {
                                            let tags = notes_of(&app, p).tag_names();
                                            (p.clone(), tags)
                                        })
                                        .collect();
                                    index.learn(learned);
                                    // A folder restored, copied or moved in brings
                                    // its files: the trash made the index forget
                                    // them, and their change times did not move,
                                    // so no check would read them again. They are
                                    // counted.
                                    for folder in paths.iter().filter(|p| {
                                        std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
                                    }) {
                                        if let Err(error) =
                                            crate::count::run(&app, &index, folder, None, &job)
                                        {
                                            tracing::debug!(
                                                "tags: a folder brought back: {error:#}"
                                            );
                                        }
                                    }
                                    places.touch();
                                },
                            );
                        },
                    );
                }),
            );
        }
        // The sidebar's tags, from the index: again whenever it changes,
        // and first on a worker, which reads it from the cache.
        let state = Sidebar {
            index: Arc::clone(&index),
            vocabulary: Arc::clone(&vocabulary),
            shown: Arc::new(sidebar::Shown::default()),
            saving: Arc::new(Mutex::new(())),
            places: Arc::clone(&places),
        };
        {
            let (weak, state) = (app.weak(), state.clone());
            index.on_change(Box::new(move |_| {
                if let Some(app) = weak.upgrade() {
                    state.publish(&app);
                }
            }));
        }
        {
            let (weak, state) = (app.weak(), state.clone());
            app.scheduler.spawn(
                Priority::Background,
                "tags.sidebar",
                lifetime.child(),
                move || {
                    if let Some(app) = weak.upgrade() {
                        state.publish(&app);
                    }
                },
            );
        }
        *self.sidebar.lock() = Some(state.clone());
        self.dictionaries.lists(&state.places);
        self.dictionaries.follow(app, &lifetime);
        let sidebar = state;
        app.settings.declare(
            SettingSpec::integer(
                sidebar::SETTING,
                words!(tags_suggested_title = "Tags suggested in the sidebar"),
                words!(
                    tags_suggested_description = "Until a tag is pinned, how many the sidebar suggests, those on the most files first; 0 suggests none."
                ),
                sidebar::DEFAULT,
                (0, 50),
            )
            .slider()
            .page(skwir_core::settings::page::NOTES)
            .section(skwir_core::settings::section::TAGS),
        );
        app.settings.declare(SettingSpec::data(
            sidebar::PINNED,
            words!(tags_pinned_data = "The tags pinned to the sidebar, in their order"),
            toml::Value::Array(Vec::new()),
        ));
        app.settings.declare(SettingSpec::data(
            skwir_core::metadata::TAG_EXCLUSIVE_SETTING,
            words!(
                tags_exclusive_data = "The categories a file has one tag of at a time: fields, whose values are the tags within them"
            ),
            toml::Value::Array(Vec::new()),
        ));
        {
            let fields = sidebar.clone();
            app.commands.register::<ExclusiveArgs, _>(
                ID, Topic::Notes,
                "tags.exclusive",
                words!(tags_exclusive = "One tag of a category at a time"),
                words!(
                    tags_exclusive_description = "Make a category (`tag`) hold one tag per file at a time, a field whose values are its tags (`on`), or several again"
                ),
                move |a, app| {
                    let tag = skwir_core::metadata::clean_tag(&a.tag);
                    anyhow::ensure!(!tag.is_empty(), words!(tags_which_category = "which category?"));
                    fields::set(app, &fields.saving, &tag, a.on, a.undo);
                    Ok(Outcome::Done)
                },
            );
        }
        for (name, title, description) in [
            (
                "tags.pin",
                words!(tags_pin = "Pin tags"),
                words!(
                    tags_pin_description = "Keep tags (`tag`, `tags`) in the sidebar, before the pinned tag `before` or last; moves those pinned"
                ),
            ),
            (
                "tags.unpin",
                words!(tags_unpin = "Unpin tags"),
                words!(
                    tags_unpin_description =
                        "Take tags (`tag`, `tags`) out of the sidebar; their files keep them"
                ),
            ),
            (
                "tags.pins",
                words!(tags_pins = "Set pinned tags"),
                words!(
                    tags_pins_description =
                        "Pin exactly `tags`, in their order: what an Undo of a pin runs"
                ),
            ),
        ] {
            let (pins, lifetime) = (sidebar.clone(), lifetime.clone());
            app.commands.register::<PinArgs, _>(
                ID,
                Topic::Notes,
                name,
                title,
                description,
                move |a, app| {
                    let tags = everywhere::named(a.tag, a.tags);
                    let edit = match name {
                        "tags.pins" => sidebar::Pin::Set(tags),
                        _ if tags.is_empty() => anyhow::bail!(which_tag()),
                        "tags.unpin" => sidebar::Pin::Unpin { tags },
                        _ => sidebar::Pin::Put {
                            tags,
                            before: a.before,
                        },
                    };
                    let publish = pins.clone();
                    sidebar::edit(
                        app,
                        &pins.saving,
                        edit,
                        a.undo,
                        a.unkept,
                        &lifetime,
                        move |app| {
                            publish.publish(app);
                        },
                    );
                    Ok(Outcome::Done)
                },
            );
        }
        // What a `tag:` search asks first (ADR-026).
        app.hints.register(ID, Arc::new(hints::Baloo::default()));
        #[cfg(target_os = "macos")]
        app.hints.register(ID, Arc::new(hints::Spotlight));
        app.hints
            .register(ID, Arc::new(hints::Learned(Arc::clone(&index))));
        app.settings.declare(SettingSpec::data(
            TAG_COLOR_SETTING,
            words!(
                tags_colors_data = r#"Colors the user chose for tags, by tag in lowercase: {"{"} tag = color {"}"}"#
            ),
            toml::Value::Table(toml::Table::new()),
        ));

        let v = Arc::clone(&vocabulary);
        app.commands
            .register::<TagsArgs, _>(
                ID,
                Topic::Notes,
                "tags.set",
                words!(tags_set = "Set tags"),
                words!(
                    tags_set_description = "Replace the tags of the entries given, or the selection's (plan)"
                ),
                move |a, app| {
                    let tags = parse_tags(&a.tags.join(","));
                    let refs = app.targets(a.pane, a.entries)?;
                    gave(app, &v, &tags, &refs);
                    let title = if tags.is_empty() {
                        words!(tags_remove_all_plan = "remove tags", note = "A plan's title.")
                    } else {
                        words!(
                            tags_set_plan = "set { $count ->
                                    [1] tag
                                   *[other] tags
                                } { $tags }",
                            count = tags.len(),
                            tags = tag_list(&tags),
                            note = "A plan's title: the files' tags replaced by these. tags: the tags' names, a list; count: how many."
                        )
                    };
                    // A file that has them already is skipped when applied.
                    per_entry(refs, title, |r| {
                        Some(app.notes.edit(r).tags(tags.clone()))
                    })
                },
            )
            // A file's tags, which a window answering another program's dialog
            // offers as it offers every note (ADR-144, 1): the ones the files
            // are given, never a tag renamed or taken from every file.
            .in_dialogs()
            .plans();
        let v = Arc::clone(&vocabulary);
        app.commands
            .register::<TagsArgs, _>(
                ID,
                Topic::Notes,
                "tags.add",
                words!(tags_add = "Add tags"),
                words!(
                    tags_add_description = "Add tags to the entries given, or the selection (plan)"
                ),
                move |a, app| {
                    edit_plan(
                        app,
                        &v,
                        EditArgs {
                            add: a.tags,
                            remove: Vec::new(),
                            entries: a.entries,
                            pane: a.pane,
                        },
                    )
                },
            )
            .in_dialogs()
            .plans();
        let v = Arc::clone(&vocabulary);
        app.commands
            .register::<TagsArgs, _>(
                ID,
                Topic::Notes,
                "tags.remove",
                words!(tags_remove = "Remove tags"),
                words!(
                    tags_remove_description =
                        "Remove tags from the entries given, or the selection (plan)"
                ),
                move |a, app| {
                    edit_plan(
                        app,
                        &v,
                        EditArgs {
                            add: Vec::new(),
                            remove: a.tags,
                            entries: a.entries,
                            pane: a.pane,
                        },
                    )
                },
            )
            .in_dialogs()
            .plans();
        let v = Arc::clone(&vocabulary);
        app.commands.register::<EditArgs, _>(
            ID, Topic::Notes,
            "tags.edit",
            words!(tags_edit = "Edit tags"),
            words!(
                tags_edit_description = "Add some tags to the entries given, or the selection, and remove others, as one plan: each entry keeps its other tags"
            ),
            move |a, app| edit_plan(app, &v, a),
        )
        .in_dialogs()
        .plans();
        let (v, jobs) = (Arc::clone(&vocabulary), lifetime.clone());
        app.commands.register::<ToggleArgs, _>(
            ID, Topic::Notes,
            "tags.toggle",
            words!(tags_toggle = "Toggle a tag"),
            words!(
                tags_toggle_description = "Give the entries given, or the selection, a tag, or take it from every entry when all of them have it: a command to bind to a key; with `on`, give it (true) or take it (false) whatever they have (plan)"
            ),
            move |a, app| {
                let Some(tag) = parse_tags(&a.tag).pop() else {
                    anyhow::bail!(which_tag());
                };
                if let Some(on) = a.on {
                    let (add, remove) = if on {
                        (vec![tag], Vec::new())
                    } else {
                        (Vec::new(), vec![tag])
                    };
                    return edit_plan(
                        app,
                        &v,
                        EditArgs {
                            add,
                            remove,
                            entries: a.entries,
                            pane: a.pane,
                        },
                    );
                }
                let refs = app.targets(a.pane, a.entries)?;
                // What reads them all in one job runs in the first one's
                // lane: a selection's files lie together (ADR-077), at its
                // path, a link followed (a reference names a link as itself).
                let reads = reach::Reads::first(refs.iter().map(|r| &r.path));
                // What the pane knows of each first: a key's toggle reads
                // a file only where its listing has not.
                let pane = app.pane_or_active(a.pane);
                let known: Vec<Option<bool>> = {
                    let ws = app.workspace.read();
                    refs.iter()
                        .map(|r| {
                            let e = ws.pane(pane)?.entry_at(r.id, &r.path)?;
                            e.metadata.is_filled().then(|| has_tag(e, &tag))
                        })
                        .collect()
                };
                let unread = known.iter().any(Option::is_none);
                let v = Arc::clone(&v);
                let toggle = move |app: &App| {
                    let all = refs.iter().zip(known).all(|(r, known)| {
                        known.unwrap_or_else(|| notes_of(app, &r.path).tag(&tag).is_some())
                    });
                    let (add, remove) = if all {
                        (Vec::new(), vec![tag])
                    } else {
                        (vec![tag], Vec::new())
                    };
                    edit_plan(
                        app,
                        &v,
                        EditArgs {
                            add,
                            remove,
                            entries: refs.into_iter().map(Into::into).collect(),
                            pane: a.pane,
                        },
                    )
                };
                if !unread || !skwir_core::scheduler::on_window_thread() {
                    return toggle(app);
                }
                // Files to read, from the window's thread: on a worker in
                // their lane, the plan then applied as the window applies
                // a user's own.
                let weak = app.weak();
                app.scheduler.spawn_reading(
                    reads,
                    Priority::Visible,
                    "tags.toggle",
                    // Cancelled with the plugin: disabled meanwhile, it
                    // applies nothing.
                    jobs.child(),
                    move || {
                        let Some(app) = weak.upgrade() else { return };
                        match toggle(&app) {
                            Ok(Outcome::Plan(plan)) => app.apply_whole(plan),
                            Ok(_) => {}
                            Err(error) => app.notify(
                                skwir_core::app::NotifyLevel::Error,
                                Words::of_error(error),
                            ),
                        }
                    },
                );
                Ok(Outcome::Done)
            },
        )
        .in_dialogs()
        .plans();
        // Its forms, one per tag pinned or used of those ready: set here as they stand,
        // since the sidebar's first publish, on a worker, may run before
        // the command is registered.
        ready::offer(app, &vocabulary);
        let v = Arc::clone(&vocabulary);
        app.commands.register::<PaneArgs, _>(
            ID, Topic::Notes,
            "tags.selected",
            words!(tags_selected = "Tags of the selection"),
            words!(
                tags_selected_description = r#"`{"{"} items, tags: [{"{"} name, count, color? {"}"}], known {"}"}`: the selection's tags, read from its files, with how many carry each and the color a file gives one (a Finder tag's), and the tags known, those pinned first, then the most recently used"#
            ),
            move |a, app| Ok(Outcome::Value(selected(app, &v, a)?)),
        )
        .data();
        // A tag's pin and color follow it renamed on every file.
        let follows = follow::Ctx::new(app, sidebar.clone());
        follow::register(app, &follows);
        let (v, everywhere, f) = (Arc::clone(&vocabulary), lifetime.clone(), follows.clone());
        app.commands.register::<RenameArgs, _>(
            ID, Topic::Notes,
            "tags.rename",
            words!(tags_rename = "Rename tag everywhere"),
            words!(
                tags_rename_description = "Rename a tag (or merge `tags`) on every file under the home folder (or `root`) that has it, merging it with a tag of the new name where a file has both: the files are searched on a worker and the plan proposed for review"
            ),
            move |a, app| {
                let from = everywhere::named(a.tag, a.tags);
                everywhere::start(app, &everywhere, &f, from, Some(&a.to), root_of(a.root))?;
                v.used(&parse_tags(&a.to));
                Ok(Outcome::Done)
            },
        )
        .plans();
        let (everywhere, f) = (lifetime.clone(), follows.clone());
        app.commands.register::<MoveArgs, _>(
            ID, Topic::Notes,
            "tags.move",
            words!(tags_move = "Move tag into category"),
            words!(
                tags_move_description = "Put a tag (or `tags`) into the category `into`, keeping its own name (`Paris` into `Places/France` is `Places/France/Paris`), or out of its category without `into`, on every file under the home folder (or `root`): the files are searched on a worker and the plan proposed for review"
            ),
            move |a, app| {
                let tags = everywhere::named(a.tag, a.tags);
                everywhere::move_into(
                    app,
                    &everywhere,
                    &f,
                    tags,
                    a.into.as_deref(),
                    root_of(a.root),
                )?;
                Ok(Outcome::Done)
            },
        )
        .plans();
        let (everywhere, f) = (lifetime.clone(), follows.clone());
        app.commands.register::<DeleteArgs, _>(
            ID, Topic::Notes,
            "tags.delete",
            words!(tags_delete = "Remove tag everywhere"),
            words!(
                tags_delete_description = "Take a tag (or `tags`) from every file under the home folder (or `root`) that has it: the files are searched on a worker and the plan proposed for review"
            ),
            move |a, app| {
                let from = everywhere::named(a.tag, a.tags);
                everywhere::start(app, &everywhere, &f, from, None, root_of(a.root))?;
                Ok(Outcome::Done)
            },
        )
        .plans();
        // What gestures do in a tag location (`browse.rs`).
        let (everywhere, f) = (lifetime.clone(), follows.clone());
        app.commands.register::<browse::DropArgs, _>(
            ID, Topic::Notes,
            "tags.drop",
            words!(tags_drop = "Drop on a tag"),
            words!(
                tags_drop_description = "Give files dropped or pasted on a tag location (`location`) its tag: a pane's selection (`pane`) or `entries`; with `move`, out of the tag location they come from (the pane's, or `from`). Tags dropped go into it, a plan to review"
            ),
            move |a, app| browse::drop(app, &everywhere, &f, a),
        )
        .plans();
        let (everywhere, f) = (lifetime.clone(), follows);
        app.commands.register::<browse::UntagArgs, _>(
            ID, Topic::Notes,
            "tags.untag",
            words!(tags_untag = "Remove from tag"),
            words!(
                tags_untag_description = "Take the tag a tag location shows (the pane's, or `location`) off the selected files; tags selected there are taken off every file, a plan to review. What Delete does in a tag location"
            ),
            move |a, app| browse::untag(app, &everywhere, &f, &a),
        )
        .plans();
        {
            let places = Arc::clone(&places);
            app.commands.register::<browse::NewArgs, _>(
                ID, Topic::Notes,
                "tags.new",
                words!(tags_new = "New tag"),
                words!(
                    tags_new_description = "Make a tag `name` in the tag a tag location shows (`location`): shown there until a file is given it"
                ),
                move |a, app| browse::new(app, &places, &a),
            );
        }
        app.commands.register::<browse::NarrowArgs, _>(
            ID, Topic::Notes,
            "tags.narrow",
            words!(tags_narrow = "Narrow a tag location"),
            words!(
                tags_narrow_description = "Show, in the tag location the pane shows, every file within the tag (`facet` `deep`), not only those tagged with it exactly; `on` false takes it back, omitted it switches. Other tags, kinds and years are the pane's lens (`query.narrow`)"
            ),
            |a, app| browse::narrow(app, &a),
        )
        .shows();
        app.commands.register::<browse::OpenArgs, _>(
            ID, Topic::Notes,
            "tags.open",
            words!(tags_open = "Open a tag"),
            words!(
                tags_open_description = "Show the files of the home folder that have a tag, and a place for each tag within it, as its pinned pill does, in the pane given or the active one"
            ),
            |a, app| browse::open(app, &a),
        )
        .shows();
        app.commands.register::<browse::PillArgs, _>(
            ID, Topic::Notes,
            "tags.pill",
            words!(tags_pill = "A tag, here"),
            words!(
                tags_pill_description = "A tag of the sidebar clicked with Shift (`how` `also`: the files shown that have it too) or Alt (`here`: its files in the folder shown)"
            ),
            |a, app| browse::pill(app, &a),
        )
        .shows();
        let browsing = app.commands.register::<browse::BrowseArgs, _>(
            ID, Topic::Notes,
            "tags.browse",
            words!(tags_browse = "Tags of a folder"),
            words!(
                tags_browse_description = "Show every tag of the files under a folder (`in`, an absolute path) as places to browse, each a folder of its files: the folder the pane shows when omitted, or the one a tag location or a search there is of; with `toggle` and no folder, a tag location goes back to its folder instead"
            ),
            |a, app| browse::browse(app, &a),
        );
        browsing.forms([Form::new(
            serde_json::json!({ "toggle": true }),
            words!(
                tags_browse_toggle = "Tags of this folder, or back to it",
                note = "A way to run Tags of a folder, in F1's list of actions."
            ),
        )]);
        browsing.shows();
        app.commands.register::<browse::KeepArgs, _>(
            ID,
            Topic::Notes,
            "tags.keep",
            words!(tags_keep = "Pin the tag shown"),
            words!(
                tags_keep_description = "Pin the tag a pane's tag location shows: one tag of the home folder, not narrowed"
            ),
            |a, app| browse::keep(app, &a),
        );
        {
            let places = Arc::clone(&places);
            app.commands.register::<browse::ExportArgs, _>(
                ID, Topic::Notes,
                "tags.export",
                words!(tags_export = "Copy a tag into a folder"),
                words!(
                    tags_export_description = "Make in `dest` a folder of the files a tag location (`location`) lists, named as its tag, with a folder inside for each tag within it: a plan proposed for review. What a tag dropped or pasted in a folder does"
                ),
                move |a, app| browse::export(app, &places, a),
            )
        .plans();
        }
        {
            let places = Arc::clone(&places);
            app.commands.register::<browse::CountedArgs, _>(
                ID, Topic::Notes,
                "tags.counted",
                words!(tags_counted = "Tags counted"),
                words!(
                    tags_counted_description = r#"`{"{"} root, counting, counted, partial {"}"}`: whether the tags of the files under `root` (the home folder when omitted) are being counted for its tag locations, as of when a count covers them (`counted`, in seconds since the epoch), and whether some are left out for want of room (`partial`). Answers from memory"#
                ),
                move |a, _| {
                    let root = a
                        .root
                        .map(PathArg::into_inner)
                        .or_else(std::env::home_dir)
                        .ok_or_else(|| anyhow::Error::from(no_home()))?;
                    Ok(Outcome::Value(places.counted(&root)))
                },
            )
        .data();
        }
        let v = Arc::clone(&vocabulary);
        app.commands.register::<browse::TagMenuArgs, _>(
            ID, Topic::Notes,
            "tags.tag_menu",
            words!(tags_tag_menu = "A tag's menu"),
            words!(
                tags_tag_menu_description = "The items of a tag's menu where it is shown: its chip in Properties (tags), its pill in the sidebar (location). Answers from memory"
            ),
            move |a, app| {
                let known = known(sidebar::pinned(app), v.known());
                Ok(browse::tag_menu(app, &known, a))
            },
        )
        .data();
        app.commands
            .register::<browse::PaneOnly, _>(
                ID, Topic::Notes,
                "tags.files_menu",
                words!(tags_files_menu = "Tags of the selection's menu"),
                words!(
                    tags_files_menu_description = "The context menu's row of the tags ready to give, and its Tags submenu: the tags the selected files have, then the pinned ones. Each is checked when they all have it, partly when some do, unknown when none known does and some are not read; pressing it toggles it on them all"
                ),
                {
                    let (vocabulary, unread) = (Arc::clone(&vocabulary), self.unread.clone());
                    let lifetime = lifetime.clone();
                    move |a, app| {
                        Ok(browse::files_menu(app, &vocabulary, &unread, &lifetime, a))
                    }
                },
            )
            .data();
        app.commands.register::<browse::PaneOnly, _>(
            ID, Topic::Notes,
            "tags.place_menu",
            words!(tags_place_menu = "Tags' menu"),
            words!(
                tags_place_menu_description = "The context menu's items for the tags selected in a tag location. Answers from memory"
            ),
            {
                let v = Arc::clone(&vocabulary);
                move |a, app| {
                    let known = known(sidebar::pinned(app), v.known());
                    Ok(browse::place_menu(app, &known, a))
                }
            },
        )
        .data();
        let (colors, color_sidebar) = (lifetime.clone(), sidebar.clone());
        app.commands.register::<ColorArgs, _>(
            ID,
            Topic::Notes,
            "tags.color",
            words!(tags_color = "Tag color"),
            words!(
                tags_color_description = "Choose the color a tag wears everywhere, or give it back the one its name gives it"
            ),
            move |a, app| {
                let tag = a.tag.trim();
                anyhow::ensure!(!tag.is_empty(), which_tag());
                let color = a.color.as_deref().filter(|c| !c.is_empty());
                if let Some(color) = color {
                    anyhow::ensure!(
                        TAG_COLORS.contains(&color),
                        words!(
                            tags_color_one_of = "a tag's color is one of { $colors }",
                            colors = List::or(TAG_COLORS),
                            note = "An error. colors: the colors' names as a command takes them (red, orange…), a list."
                        )
                    );
                }
                set_color(app, &colors, &color_sidebar, tag, color);
                Ok(Outcome::Done)
            },
        );
        app.commands
            .register::<PaneArgs, _>(
                ID,
                Topic::Notes,
                "tags.menu",
                words!(tags_comment_menu = "Comment menu"),
                words!(
                    tags_comment_menu_description =
                        "The context menu's Comment…, holding the selected entry's comment"
                ),
                |a, app| {
                    let pane = app.pane_or_active(a.pane);
                    let comment = remembered_comment(app, pane);
                    let mut items = rating_items(remembered_rating(app, pane));
                    items.push(menu_item(
                        comment_item(),
                        ask_comment(comment.as_deref()),
                        530,
                        "comment",
                    ));
                    Ok(Outcome::Value(skwir_core::registry::menu_answer(&items)))
                },
            )
            .data();
        let (v, i, every) = (
            Arc::clone(&vocabulary),
            Arc::clone(&index),
            EveryTag::default(),
        );
        app.commands.register::<KnownArgs, _>(
            ID, Topic::Notes,
            "tags.known",
            words!(tags_known = "Tags known"),
            words!(
                tags_known_description = r#"`{"{"} generation, tags? {"}"}`: every tag the user has, each once, from memory: those pinned, in their order; then the most recently given; then those seen on files; then those counted under the home folder, on the most files first. `generation` numbers them: asked with the one held, `tags` is left out while it is current"#
            ),
            move |a, app| Ok(Outcome::Value(every.answer(&a, app, &v, &i))),
        )
        .data();
        app.commands.register::<ListArgs, _>(
            ID, Topic::Notes,
            "tags.list",
            words!(tags_list = "List tags"),
            words!(
                tags_list_description = "Tags used in the pane's listing, with counts (tags that differ only in case count as one); with `read`, read from the files whose tags the listing has not read yet too"
            ),
            |a, app| {
                let pane = app.pane_or_active(a.pane);
                // Keyed by the lowercase form, shown as first spelled.
                let mut counts: BTreeMap<String, (String, usize)> = BTreeMap::new();
                let mut count = |tags: Vec<String>| {
                    for t in tags {
                        counts.entry(t.to_lowercase()).or_insert((t, 0)).1 += 1;
                    }
                };
                // What the listing read, and the files it has not, taken
                // under the lock and read after it.
                let mut unread = Vec::new();
                let withheld = app.withheld(pane);
                let open = {
                    let ws = app.workspace.read();
                    let Some(p) = ws.pane(pane) else {
                        anyhow::bail!(words!(
                            tags_no_such_pane = "no such pane",
                            note = "An error: the pane a command named is not there."
                        ));
                    };
                    for e in p.listing.iter().filter(|e| !withheld.contains(&e.id)) {
                        match tags_of(&e.metadata) {
                            Some(tags) => count(tags),
                            None if a.read && unread.len() < READ_AT_MOST => unread.push(e.id),
                            None => {}
                        }
                    }
                    p.open.clone()
                };
                if let Some(open) = open {
                    for id in unread {
                        if let Some(path) = open.path_of(id) {
                            count(notes_of(app, &path).tag_names());
                        }
                    }
                }
                let counts: BTreeMap<String, usize> = counts.into_values().collect();
                Ok(Outcome::Value(serde_json::to_value(counts)?))
            },
        )
        .data();
        app.registry.keymap.add(
            ID,
            KeyBinding {
                // Ctrl+Shift+T reopens a closed tab, as in file managers.
                keys: "ctrl-shift-g".into(),
                command: Invocation::new("ui.tags_prompt"),
                when: Some("pane selection !place".into()),
            },
        );
        app.registry.keymap.add(
            ID,
            KeyBinding {
                // From a folder or a search there: its tags; from its tags,
                // back to it, as the address's Tags button does.
                keys: "alt-g".into(),
                command: Invocation::with_args(
                    "tags.browse",
                    &serde_json::json!({ "toggle": true }),
                ),
                when: Some("pane".into()),
            },
        );
        // The editor first in the context menu's Tags submenu, the tags of
        // the selection as checks after it (`tags.files_menu`).
        app.registry.menus.add(
            ID,
            MenuItem {
                submenu: Some(skwir_core::registry::submenus::tags()),
                ..menu_item(
                    words!(
                        tags_edit_item = "Edit Tags…",
                        note = "The first item of the files' menu's Tags submenu: it opens the tag editor."
                    ),
                    Invocation::new("ui.tags_prompt"),
                    // Under the row of the tags ready (`ready::row`).
                    501,
                    "tag",
                )
            },
        );
        // The folder's own menu, beside Search here and the Usage view.
        app.registry.menus.add(
            ID,
            MenuItem::new(
                "context",
                words!(
                    tags_browse_here = "Browse tags here",
                    note =
                        "An item of a folder's menu, on its background: its files' tags as places."
                ),
                "tag",
                425,
                Invocation::new("tags.browse"),
            )
            .when("empty folder"),
        );
        // One choice, drawn as stars; `tags.menu` answers the one set.
        for item in rating_items(None) {
            app.registry.menus.add(ID, item);
        }
        app.registry.menus.add(
            ID,
            menu_item(comment_item(), ask_comment(None), 530, "comment"),
        );
        // The selected files' tags, and the pinned ones, checked in the
        // Tags submenu.
        app.registry.menu_sources.add(
            ID,
            MenuSource::new(
                "context",
                Some("selection !place"),
                Invocation::new("tags.files_menu"),
                Vec::new(),
            )
            .moved_by(self.unread.revision())
            .held_by(self.unread.menus()),
        );
        // The comment already there, to edit rather than retype.
        app.registry.menu_sources.add(
            ID,
            MenuSource::new(
                "context",
                Some("selection !place"),
                Invocation::new("tags.menu"),
                rating_items(None)
                    .into_iter()
                    .map(|item| item.command)
                    .chain([ask_comment(None)])
                    .collect(),
            ),
        );
    }
}

#[cfg(test)]
// Helpers of the tests that run on Unix alone (ADR-035).
#[cfg_attr(not(unix), allow(dead_code, unused_imports))]
mod tests {
    use super::*;
    use skwir_core::Value;
    use skwir_core::app::AppConfig;
    use skwir_core::location::Location;
    use skwir_core::registry::Check;
    use std::path::Path;
    use std::time::Duration;

    /// The address field's tags: `#` and what follows is a tag's name, as
    /// a search writes it; `#` alone offers the tags.
    #[test]
    fn a_hash_typed_offers_the_tags() {
        use skwir_core::suggest::{Ask, SuggestSource, Typed};
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let vocabulary = Vocabulary::new(None, &app, app.lifetime().child());
        vocabulary.saw(&["print".to_owned(), "Places/France".to_owned()]);
        let source = TagSuggestions { vocabulary };
        let ask = |text: &str| Ask {
            text: text.to_owned(),
            caret: text.len(),
            typed: Typed::Words,
            scope: None,
            shown: None,
            dir: None,
            pane: None,
            lens: None,
        };
        let titles = |text: &str| {
            let ask = ask(text);
            assert!(source.answers(&ask), "{text}");
            let rows = source.suggest(&app, &ask, &CancelToken::new()).rows;
            rows.into_iter()
                .map(|r| r.title.english())
                .collect::<Vec<_>>()
        };
        assert_eq!(titles("#pr"), ["print"]);
        assert_eq!(titles("#").len(), 2);
        assert!(!source.answers(&ask("p")));
    }

    fn home_tempdir() -> tempfile::TempDir {
        let base = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        tempfile::Builder::new()
            .prefix("tags-")
            .tempdir_in(base)
            .unwrap()
    }

    fn hydrate_all(app: &App, pane: PaneId) {
        let ids: Vec<_> = app
            .workspace
            .read()
            .pane(pane)
            .unwrap()
            .listing
            .ids()
            .collect();
        app.dispatch(&Invocation::with_args(
            "hydrate",
            &serde_json::json!({ "ids": ids, "pane": pane }),
        ))
        .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            app.pump();
            if app
                .workspace
                .read()
                .pane(pane)
                .unwrap()
                .listing
                .iter()
                .all(|e| e.metadata.is_filled())
            {
                return;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// `tags.known`'s answer is made again only when what it is made of
    /// moves (the vocabulary, the index), each making numbered anew; a
    /// caller holding the current number is sent the number alone.
    #[test]
    fn every_tag_is_made_again_only_when_what_it_is_made_of_moves() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let vocabulary = vocabulary::Vocabulary::empty();
        let index = index::TagIndex::new(None, &app, CancelToken::new());
        index.set_limit(1);
        let every = EveryTag::default();
        let (first, made) = every.current(&app, &vocabulary, &index);
        let (again, kept) = every.current(&app, &vocabulary, &index);
        assert_eq!(first, again);
        assert!(Arc::ptr_eq(&made, &kept), "kept, not made again");
        vocabulary.used(&["urgent".to_owned()]);
        let (given, made) = every.current(&app, &vocabulary, &index);
        assert!(given > first);
        assert_eq!(made.as_slice(), ["urgent"]);
        if let Some(home) = std::env::home_dir() {
            // In memory alone: nothing is read or written there.
            let file = home.join("skwir-known-test").join("notes.txt");
            index.learn(vec![(file, vec!["filed".to_owned()])]);
            let (learned, made) = every.current(&app, &vocabulary, &index);
            assert!(learned > given);
            assert_eq!(made.as_slice(), ["urgent", "filed"]);
        }
        let (now, _) = every.current(&app, &vocabulary, &index);
        let held = every.answer(
            &KnownArgs {
                generation: Some(now),
            },
            &app,
            &vocabulary,
            &index,
        );
        assert_eq!(held, serde_json::json!({ "generation": now }));
        let stale = every.answer(
            &KnownArgs {
                generation: Some(first),
            },
            &app,
            &vocabulary,
            &index,
        );
        assert_eq!(stale["tags"][0], "urgent");
    }

    fn plan(app: &App, name: &str, args: &serde_json::Value) -> Plan {
        match app.dispatch(&Invocation::with_args(name, args)).unwrap() {
            Outcome::Plan(plan) => plan,
            _ => panic!("{name} gives a plan"),
        }
    }

    /// An app with the plugin, showing `dir`, every entry hydrated, and
    /// `names` selected.
    fn app_in(tmp: &Path, dir: &Path, names: &[&str]) -> (Arc<App>, PaneId) {
        let app = App::new(AppConfig::ephemeral(tmp)).unwrap();
        app.plugins.add(Arc::new(TagsPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(dir)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        hydrate_all(&app, pane);
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": names }),
        ))
        .unwrap();
        (app, pane)
    }

    /// A Mac's tags on `f` under the attribute `name`, framed as found.
    fn finder_tags(f: &Path, name: &str, framing: finder::Framing, tags: &[(&str, u8)]) {
        let tags: Vec<finder::Tag> = tags
            .iter()
            .map(|(name, color)| finder::Tag {
                name: (*name).into(),
                color: *color,
            })
            .collect();
        skwir_core::fs::xattr::set(f, name, &finder::encode(&tags, framing)).unwrap();
    }

    fn finder_of(f: &Path, name: &str, framing: finder::Framing) -> Vec<(String, u8)> {
        let bytes = skwir_core::fs::xattr::get(f, name)
            .unwrap()
            .expect("the Finder attribute");
        finder::parse(&bytes, framing)
            .unwrap()
            .into_iter()
            .map(|t| (t.name, t.color))
            .collect()
    }

    /// The items of `menu` (a source's answer) by submenu, their titles
    /// in order.
    fn submenus(answer: &serde_json::Value) -> Vec<(String, Vec<String>)> {
        let mut items: Vec<MenuItem> = serde_json::from_value(answer["items"].clone()).unwrap();
        items.sort_by_key(|item| item.order);
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for item in items {
            let submenu = item
                .submenu
                .map(|submenu| submenu.title.english())
                .unwrap_or_default();
            match out.iter_mut().find(|(name, _)| *name == submenu) {
                Some((_, titles)) => titles.push(item.title.english()),
                None => out.push((submenu, vec![item.title.english()])),
            }
        }
        out
    }

    #[test]
    fn each_pinned_tag_is_a_command_to_bind_to_a_key() {
        let tmp = home_tempdir();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(TagsPlugin::default()), &app);
        let forms = |app: &App| -> Vec<(String, serde_json::Value)> {
            app.commands
                .list()
                .into_iter()
                .find(|spec| &*spec.name == "tags.toggle")
                .expect("tags.toggle")
                .forms
                .into_iter()
                .map(|form| (form.title.english(), form.args))
                .collect()
        };
        assert!(
            forms(&app).is_empty(),
            "nothing pinned, and no file has a color ready in the menu"
        );
        app.dispatch(&Invocation::with_args(
            "tags.pins",
            &serde_json::json!({ "tags": ["print", "Places/Paris"] }),
        ))
        .unwrap();
        assert_eq!(
            forms(&app),
            [
                (
                    "Toggle tag “print”".to_owned(),
                    serde_json::json!({ "tag": "print" })
                ),
                (
                    "Toggle tag “Places/Paris”".to_owned(),
                    serde_json::json!({ "tag": "Places/Paris" })
                ),
            ]
        );
        app.dispatch(&Invocation::with_args(
            "tags.unpin",
            &serde_json::json!({ "tag": "print" }),
        ))
        .unwrap();
        assert_eq!(forms(&app).len(), 1, "an unpinned tag's goes");
    }

    /// A color ready in the menu is a command to bind to a key once a file
    /// has it, as the file spells it; not where none is ready.
    #[test]
    fn a_ready_color_is_a_command_once_a_file_has_it() {
        let tmp = home_tempdir();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        let vocabulary = Vocabulary::empty();
        app.plugins.add(Arc::new(TagsPlugin::default()), &app);
        vocabulary.saw(&["RED".to_owned(), "work".to_owned()]);
        let offered = || -> Vec<serde_json::Value> {
            ready::offer(&app, &vocabulary);
            let spec = app.commands.get("tags.toggle").expect("tags.toggle");
            spec.forms.iter().map(|form| form.args.clone()).collect()
        };
        assert_eq!(offered(), [serde_json::json!({ "tag": "RED" })]);
        ready_as(&app, "none");
        assert!(offered().is_empty());
    }

    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn the_context_menu_checks_the_tags_of_the_selection() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("it's tagged");
        std::fs::create_dir(&dir).unwrap();
        for (name, tags) in [
            ("a.txt", &["zeta", "alpha"][..]),
            ("b.txt", &["Places/Paris", "pinned"][..]),
            ("c.txt", &["Other/Paris", "beta"][..]),
        ] {
            std::fs::write(dir.join(name), b"x").unwrap();
            write_tags(
                &dir.join(name),
                &tags.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>(),
            )
            .unwrap();
        }
        let (app, pane) = app_in(tmp.path(), &dir, &["a.txt", "b.txt"]);
        app.settings.set(
            crate::sidebar::PINNED,
            toml::Value::Array(vec![
                toml::Value::String("pinned".into()),
                toml::Value::String("beta".into()),
            ]),
        );
        let files_menu = || -> Vec<MenuItem> {
            let Outcome::Value(v) = app
                .dispatch(&Invocation::with_args(
                    "tags.files_menu",
                    &serde_json::json!({ "pane": pane }),
                ))
                .unwrap()
            else {
                panic!("an answer")
            };
            // The submenu's: the row of those ready is `ready`'s tests'.
            let items: Vec<MenuItem> = serde_json::from_value(v["items"].clone()).unwrap();
            items
                .into_iter()
                .filter(|item| item.choice.is_none())
                .collect()
        };
        let items = files_menu();
        let titles: Vec<String> = items.iter().map(|item| item.title.english()).collect();
        let said: Vec<(&str, Option<Check>)> = items
            .iter()
            .zip(&titles)
            .map(|(item, title)| (title.as_str(), item.checked))
            .collect();
        assert_eq!(
            said,
            [
                ("pinned", Some(Check::Partly)),
                ("alpha", Some(Check::Partly)),
                ("Paris", Some(Check::Partly)),
                ("zeta", Some(Check::Partly)),
                ("beta", Some(Check::Off)),
            ],
            "the selection's (each on one of the two: partly), pinned first, \
             then by name; then a pinned one none has"
        );
        assert!(items.iter().all(|item| {
            item.submenu_id() == Some("tags")
                && &*item.command.name == "tags.toggle"
                && item.order / 100 == 5
        }));
        // Pressed, each sets what it then shows: a dash or off gives.
        assert!(items.iter().all(|item| item.command.args["on"] == true));
        // The editor is the submenu's first, the context menu's own.
        let editor = app
            .registry
            .menus
            .all()
            .into_iter()
            .find(|item| item.title.english() == "Edit Tags…")
            .unwrap();
        assert_eq!(editor.submenu_id(), Some("tags"));
        assert!(items.iter().all(|item| editor.order < item.order));
        // A chip's menu (its tag, with the files) edits them too.
        let Outcome::Value(chip) = app
            .dispatch(&Invocation::with_args(
                "tags.tag_menu",
                &serde_json::json!({ "tags": ["alpha"], "files": true, "pane": pane }),
            ))
            .unwrap()
        else {
            panic!("an answer")
        };
        let order = |title: &str| {
            let items: Vec<MenuItem> = serde_json::from_value(chip["items"].clone()).unwrap();
            items
                .iter()
                .find(|item| item.title.english() == title)
                .unwrap()
                .order
        };
        assert_eq!(
            order("Edit Tags…") / 100,
            order("Move to Category…") / 100,
            "with the other edits"
        );
        assert!(
            order("Edit Tags…") < order("Move to Category…"),
            "first of them"
        );
        let (_, chip) = &submenus(&chip)[0];
        assert_eq!(chip[..3], ["Show Its Files Here", "Open Tag", "Edit Tags…"]);
        // A tag with nothing under it holds no tags: no "One … at a Time".
        assert!(!chip.iter().any(|title| title.starts_with("One ")));
        // A chip's tag is a value: its categories may hold one at a time.
        let one_at_a_time = |tag: &str| -> Vec<String> {
            let Outcome::Value(menu) = app
                .dispatch(&Invocation::with_args(
                    "tags.tag_menu",
                    &serde_json::json!({ "tags": [tag], "files": true, "pane": pane }),
                ))
                .unwrap()
            else {
                panic!("an answer")
            };
            submenus(&menu)[0]
                .1
                .iter()
                .filter(|title| title.starts_with("One "))
                .cloned()
                .collect()
        };
        assert_eq!(
            one_at_a_time("Places/Paris"),
            ["One “Places” Tag at a Time"]
        );
        app.dispatch(&Invocation::with_args(
            "tags.exclusive",
            &serde_json::json!({ "tag": "Places", "on": true }),
        ))
        .unwrap();
        let Outcome::Value(held) = app
            .dispatch(&Invocation::with_args(
                "tags.tag_menu",
                &serde_json::json!({ "tags": ["Places/Paris"], "files": true, "pane": pane }),
            ))
            .unwrap()
        else {
            panic!("an answer")
        };
        let items: Vec<MenuItem> = serde_json::from_value(held["items"].clone()).unwrap();
        let held = items
            .iter()
            .find(|item| item.title.english() == "One “Places” Tag at a Time")
            .unwrap();
        assert!(held.is_on(), "checked while it holds one");
        assert_eq!(
            held.command.args["on"], false,
            "chosen again, it holds several"
        );
        app.dispatch(&Invocation::with_args(
            "tags.exclusive",
            &serde_json::json!({ "tag": "Places", "on": false }),
        ))
        .unwrap();
        // Two tags of one name in two categories say their categories.
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["b.txt", "c.txt"] }),
        ))
        .unwrap();
        let titles: Vec<String> = files_menu()
            .into_iter()
            .map(|item| item.title.english())
            .collect();
        assert_eq!(titles, ["pinned", "beta", "Other/Paris", "Places/Paris"]);
        // One file: its tags checked, the pinned ones it lacks not.
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["a.txt"] }),
        ))
        .unwrap();
        let items = files_menu();
        let titles: Vec<String> = items.iter().map(|item| item.title.english()).collect();
        let said: Vec<(&str, Option<Check>)> = items
            .iter()
            .zip(&titles)
            .map(|(item, title)| (title.as_str(), item.checked))
            .collect();
        assert_eq!(
            said,
            [
                ("alpha", Some(Check::On)),
                ("zeta", Some(Check::On)),
                ("pinned", Some(Check::Off)),
                ("beta", Some(Check::Off)),
            ]
        );
        // On, pressed it takes.
        assert!(
            items
                .iter()
                .all(|item| item.command.args["on"] == !item.is_on())
        );
    }

    /// Which tags are ready, set as the settings set it.
    fn ready_as(app: &App, which: &str) {
        app.dispatch(&Invocation::with_args(
            "settings.apply",
            &serde_json::json!({ "changes": { ready::SETTING: which } }),
        ))
        .unwrap();
    }

    /// What the files' menu of `pane` is answered, and whether more is
    /// being read.
    #[cfg(unix)]
    fn files_menu(app: &App, pane: PaneId) -> (Vec<MenuItem>, bool) {
        let Outcome::Value(v) = app
            .dispatch(&Invocation::with_args(
                "tags.files_menu",
                &serde_json::json!({ "pane": pane }),
            ))
            .unwrap()
        else {
            panic!("an answer")
        };
        let items = serde_json::from_value(v["items"].clone()).unwrap();
        (items, v["more"] == true)
    }

    /// The source of the files' menu, as a menu asks it.
    #[cfg(unix)]
    fn files_source(app: &App) -> MenuSource {
        app.registry
            .menu_sources
            .all()
            .into_iter()
            .find(|source| &*source.command.name == "tags.files_menu")
            .unwrap()
    }

    /// A files' menu opened by the window, whose thread this is from now
    /// on, until what this returns is dropped.
    #[cfg(unix)]
    fn open_menu(app: &App) -> skwir_core::registry::MenuOpen {
        skwir_core::scheduler::mark_window_thread(&app.scheduler);
        files_source(app)
            .open
            .expect("the source counts them")
            .hold()
    }

    /// The row of tags ready in the files' menu of `pane`: each by its
    /// title, its color and its state.
    #[cfg(unix)]
    fn ready_row(app: &App, pane: PaneId) -> Vec<(String, String, Check)> {
        files_menu(app, pane)
            .0
            .into_iter()
            .filter(|item| {
                item.choice
                    .as_ref()
                    .is_some_and(|choice| choice.look == ChoiceLook::Tags)
            })
            .map(|item| {
                assert!(item.submenu.is_none(), "in the menu itself");
                assert_eq!(item.order / 100, 5);
                assert_eq!(item.command.args["on"], !item.is_on());
                let (title, state) = (item.title.say_plain(), item.checked.unwrap());
                (title, item.color.unwrap(), state)
            })
            .collect()
    }

    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn the_files_menu_has_a_row_of_tags_ready() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        for (name, tags) in [
            ("a.txt", &["Red", "blue"][..]),
            ("b.txt", &["Red"][..]),
            ("c.txt", &[][..]),
        ] {
            std::fs::write(dir.join(name), b"x").unwrap();
            let tags: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
            write_tags(&dir.join(name), &tags).unwrap();
        }
        // The seven of a Mac, in its order, one a file has as it has it.
        let (app, pane) = app_in(tmp.path(), &dir, &["c.txt"]);
        let row = ready_row(&app, pane);
        let seen: Vec<(&str, &str)> = row.iter().map(|(t, c, _)| (&**t, &**c)).collect();
        assert_eq!(
            seen,
            [
                ("Red", "red"),
                ("Orange", "orange"),
                ("Yellow", "yellow"),
                ("Green", "green"),
                ("blue", "blue"),
                ("Purple", "purple"),
                ("Gray", "gray"),
            ]
        );
        assert!(row.iter().all(|(_, _, state)| *state == Check::Off));

        // All of them, some of them, none: a tag's case is no matter.
        let select = |names: &[&str]| {
            app.dispatch(&Invocation::with_args(
                "select",
                &serde_json::json!({ "names": names }),
            ))
            .unwrap();
        };
        let state = |tag: &str| {
            ready_row(&app, pane)
                .into_iter()
                .find(|(title, ..)| same_tag(title, tag))
                .unwrap()
                .2
        };
        select(&["a.txt", "b.txt"]);
        assert_eq!(state("Red"), Check::On);
        assert_eq!(state("Blue"), Check::Partly);
        assert_eq!(state("Green"), Check::Off);

        // A press gives it to them all, and is undone whole.
        let give = plan(
            &app,
            "tags.toggle",
            &serde_json::json!({ "tag": "Green", "pane": pane, "on": true }),
        );
        app.executor.execute_blocking(&give, app.lifetime());
        assert_eq!(read_tags(&dir.join("a.txt")), ["Red", "blue", "Green"]);
        assert_eq!(read_tags(&dir.join("b.txt")), ["Red", "Green"]);
        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert_eq!(read_tags(&dir.join("a.txt")), ["Red", "blue"]);

        // The user's own take a place, first and in their color; one of the
        // seven pinned is there once.
        app.dispatch(&Invocation::with_args(
            "tags.pins",
            &serde_json::json!({ "tags": ["to print", "Blue"] }),
        ))
        .unwrap();
        app.dispatch(&Invocation::with_args(
            "tags.color",
            &serde_json::json!({ "tag": "to print", "color": "pink" }),
        ))
        .unwrap();
        let titles = || -> Vec<String> {
            ready_row(&app, pane)
                .into_iter()
                .map(|(title, ..)| title)
                .collect()
        };
        assert_eq!(
            titles(),
            [
                "to print", "blue", "Red", "Orange", "Yellow", "Green", "Purple", "Gray"
            ]
        );
        assert_eq!(ready_row(&app, pane)[0].1, "pink");
        ready_as(&app, "pinned");
        assert_eq!(titles(), ["to print", "blue"]);
        select(&["b.txt"]);
        assert_eq!(titles(), ["to print", "Blue"], "none has it: as pinned");
        ready_as(&app, "colors");
        assert_eq!(titles().len(), 7);
        ready_as(&app, "none");
        assert!(titles().is_empty(), "no row");
        // Never wider than a menu.
        ready_as(&app, "both");
        let many: Vec<String> = (0..20).map(|n| format!("tag {n}")).collect();
        app.dispatch(&Invocation::with_args(
            "tags.pins",
            &serde_json::json!({ "tags": many }),
        ))
        .unwrap();
        assert_eq!(titles(), many[..10]);
    }

    /// Files whose rows were never drawn have no tags known: the row says
    /// so, never that they have none, has them read, and is asked again.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_row_of_tags_not_read_yet_says_so_and_fills_in() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        for name in ["a.txt", "b.txt"] {
            std::fs::write(dir.join(name), b"x").unwrap();
            write_tags(&dir.join(name), &["Red".into()]).unwrap();
        }
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(TagsPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&dir)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["a.txt", "b.txt"] }),
        ))
        .unwrap();
        let unknown = || {
            let (items, more) = files_menu(&app, pane);
            assert!(
                items
                    .iter()
                    .all(|item| item.checked == Some(Check::Unknown))
            );
            more
        };
        // Asked by no menu open, nothing is read.
        skwir_core::scheduler::mark_window_thread(&app.scheduler);
        assert!(!unknown());
        let was = moves(&app);
        let menu = open_menu(&app);
        assert!(unknown(), "being read, and said so");
        moved_past(&app, was);
        let (_, more) = files_menu(&app, pane);
        assert!(!more, "read");
        let row = ready_row(&app, pane);
        assert_eq!(row[0].2, Check::On, "Red, on both");
        assert!(row[1..].iter().all(|(_, _, state)| *state == Check::Off));
        // Closed, what it read is let go of.
        drop(menu);
        assert!(!unknown());
    }

    /// What moves the files' menu, as an open one follows it.
    #[cfg(unix)]
    fn moves(app: &App) -> u64 {
        files_source(app)
            .revision
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Wait for the menu to be moved past `was`, as an open one would be
    /// asked again.
    #[cfg(unix)]
    fn moved_past(app: &App, was: u64) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while moves(app) == was {
            assert!(std::time::Instant::now() < deadline, "never moved");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// `files` in a folder of their own, selected in a pane before anything
    /// read their tags.
    #[cfg(unix)]
    fn unread_in(tmp: &Path, files: &[(&str, &[&str])]) -> (Arc<App>, PaneId, std::path::PathBuf) {
        let dir = tmp.join("d");
        std::fs::create_dir(&dir).unwrap();
        for (name, tags) in files {
            std::fs::write(dir.join(name), b"x").unwrap();
            let tags: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
            write_tags(&dir.join(name), &tags).unwrap();
        }
        let app = App::new(AppConfig::ephemeral(tmp)).unwrap();
        app.plugins.add(Arc::new(TagsPlugin::default()), &app);
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&dir)).unwrap();
        assert!(app.pump_until_complete(pane, Duration::from_secs(5)));
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": files.iter().map(|(n, _)| n).collect::<Vec<_>>() }),
        ))
        .unwrap();
        (app, pane, dir)
    }

    /// `tag`'s state in the row of tags ready.
    #[cfg(unix)]
    fn dot(app: &App, pane: PaneId, tag: &str) -> Check {
        ready_row(app, pane)
            .into_iter()
            .find(|(title, _, _)| same_tag(title, tag))
            .unwrap_or_else(|| panic!("{tag} is ready"))
            .2
    }

    #[cfg(unix)]
    fn give(app: &App, pane: PaneId, tag: &str, on: bool) {
        let p = plan(
            app,
            "tags.toggle",
            &serde_json::json!({ "tag": tag, "pane": pane, "on": on }),
        );
        let r = app.executor.execute_blocking(&p, app.lifetime());
        assert!(r.error.is_none());
    }

    /// Another plan's end takes nothing of what was read; one that changed
    /// the files has them read again and the open menu asked again, though
    /// their listing never read them.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_plan_that_ends_leaves_the_row_saying_what_is_so() {
        let tmp = home_tempdir();
        let (app, pane, dir) = unread_in(tmp.path(), &[("a.txt", &["Red"]), ("b.txt", &["Red"])]);
        let _menu = open_menu(&app);
        let was = moves(&app);
        ready_row(&app, pane);
        moved_past(&app, was);
        assert_eq!(dot(&app, pane, "Red"), Check::On);

        // Another file's.
        std::fs::write(tmp.path().join("other"), b"x").unwrap();
        let p = plan(
            &app,
            "tags.add",
            &serde_json::json!({ "tags": ["Blue"], "entries": [tmp.path().join("other")] }),
        );
        let r = app.executor.execute_blocking(&p, app.lifetime());
        assert!(r.error.is_none());
        assert_eq!(dot(&app, pane, "Red"), Check::On, "still known");

        let was = moves(&app);
        give(&app, pane, "Green", true);
        moved_past(&app, was);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while dot(&app, pane, "Green") != Check::On {
            assert!(std::time::Instant::now() < deadline, "never read again");
            std::thread::sleep(Duration::from_millis(5));
        }
        // Edited elsewhere, then read by its listing: that is so.
        write_tags(&dir.join("a.txt"), &[]).unwrap();
        let mut read: Vec<_> = {
            let ws = app.workspace.read();
            ws.pane(pane).unwrap().listing.iter().cloned().collect()
        };
        let was = moves(&app);
        app.metadata.fill(&dir, &mut read);
        assert_ne!(moves(&app), was, "the menu is asked again");
        assert_eq!(dot(&app, pane, "Green"), Check::Partly);
    }

    /// Files whose listing read them before a plan: what the plan wrote is
    /// said, not what the listing last knew.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_plan_on_files_listed_is_said_before_their_listing_reads_it() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        let (app, pane) = app_in(tmp.path(), &dir, &["a.txt"]);
        let _menu = open_menu(&app);
        assert_eq!(dot(&app, pane, "Red"), Check::Off);
        let was = moves(&app);
        give(&app, pane, "Red", true);
        moved_past(&app, was);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while dot(&app, pane, "Red") != Check::On {
            assert!(std::time::Instant::now() < deadline, "never read again");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A file that cannot be read has no tags known: it is not one without.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_read_is_not_one_without_tags() {
        let tmp = home_tempdir();
        let (app, pane, dir) =
            unread_in(tmp.path(), &[("a.txt", &["Red"]), ("gone.txt", &["Red"])]);
        std::fs::remove_file(dir.join("gone.txt")).unwrap();
        let _menu = open_menu(&app);
        let was = moves(&app);
        ready_row(&app, pane);
        moved_past(&app, was);
        assert_eq!(dot(&app, pane, "Red"), Check::Partly, "the other's");
        assert_eq!(dot(&app, pane, "Blue"), Check::Unknown);
    }

    /// A file its listing asked for and could not read is not known either.
    // A folder's names read and nothing in it: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_file_its_listing_could_not_read_is_not_one_without_tags() {
        use std::os::unix::fs::PermissionsExt as _;
        let tmp = home_tempdir();
        let (app, pane, dir) = unread_in(tmp.path(), &[("a.txt", &["Red"])]);
        let mode = |mode| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode));
        mode(0o400).unwrap();
        let refused = std::fs::symlink_metadata(dir.join("a.txt")).is_err();
        hydrate_all(&app, pane);
        let red = dot(&app, pane, "Red");
        mode(0o700).unwrap();
        // The administrator is refused nothing.
        if refused {
            assert_eq!(red, Check::Unknown);
        }
    }

    /// Two windows' menus open over files not read each keep what was read
    /// of theirs.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn two_panes_do_not_take_each_others_read_away() {
        let tmp = home_tempdir();
        let (app, one, _) = unread_in(tmp.path(), &[("a.txt", &["Red"])]);
        let _menu = open_menu(&app);
        let other = tmp.path().join("e");
        std::fs::create_dir(&other).unwrap();
        std::fs::write(other.join("c.txt"), b"x").unwrap();
        write_tags(&other.join("c.txt"), &["Blue".into()]).unwrap();
        let two = app.workspace.write().add_pane();
        app.navigate(two, &Location::from_path(&other)).unwrap();
        assert!(app.pump_until_complete(two, Duration::from_secs(5)));
        app.dispatch(&Invocation::with_args(
            "select",
            &serde_json::json!({ "names": ["c.txt"], "pane": two }),
        ))
        .unwrap();
        for pane in [one, two] {
            let was = moves(&app);
            ready_row(&app, pane);
            moved_past(&app, was);
        }
        let was = moves(&app);
        assert_eq!(dot(&app, one, "Red"), Check::On, "still held");
        assert_eq!(dot(&app, two, "Blue"), Check::On);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(moves(&app), was, "nothing read again");
    }

    /// The dot and the check of a tag, in this order: what each writes.
    #[cfg(unix)]
    fn written(app: &App, pane: PaneId, tag: &str) -> Vec<String> {
        let (items, _) = files_menu(app, pane);
        let named = |item: &&MenuItem| same_tag(item.command.args["tag"].as_str().unwrap(), tag);
        let of: Vec<&MenuItem> = items.iter().filter(named).collect();
        for item in &of {
            assert_eq!(item.same, of[0].same, "one check, pressed as one");
            assert_eq!(item.command, of[0].command);
            assert_eq!(item.title.english(), item.command.args["tag"]);
        }
        of.iter().map(|item| item.title.english()).collect()
    }

    /// A tag ready the user already has is given as they spell it: as the
    /// files selected do, the first of them where they differ, else as it
    /// is pinned, else as it is known; and each file keeps its own.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_ready_tag_is_written_as_the_user_spells_it() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        for (name, tags) in [
            ("a.txt", &["blue", "red"][..]),
            ("b.txt", &["BLUE", "red"][..]),
            ("c.txt", &[][..]),
        ] {
            std::fs::write(dir.join(name), b"x").unwrap();
            let tags: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
            write_tags(&dir.join(name), &tags).unwrap();
        }
        let (app, pane) = app_in(tmp.path(), &dir, &["a.txt", "b.txt", "c.txt"]);
        assert_eq!(written(&app, pane, "Blue"), ["blue", "blue"]);
        let state = |tag: &str| dot(&app, pane, tag);
        assert_eq!(state("Blue"), Check::Partly, "two of the three");
        assert_eq!(written(&app, pane, "Red"), ["red", "red"]);
        assert_eq!(written(&app, pane, "Green"), ["Green"], "no one's yet");
        give(&app, pane, "blue", true);
        assert_eq!(read_tags(&dir.join("a.txt")), ["blue", "red"]);
        assert_eq!(read_tags(&dir.join("b.txt")), ["BLUE", "red"], "its own");
        assert_eq!(read_tags(&dir.join("c.txt")), ["blue"]);

        // None selected has it: as pinned, else as known.
        std::fs::write(dir.join("d.txt"), b"x").unwrap();
        let (app, pane) = app_in(tmp.path(), &dir, &["d.txt"]);
        assert_eq!(written(&app, pane, "Red"), ["red"], "as known");
        app.dispatch(&Invocation::with_args(
            "tags.pins",
            &serde_json::json!({ "tags": ["RED"] }),
        ))
        .unwrap();
        assert_eq!(written(&app, pane, "Red"), ["RED", "RED"], "as pinned");
        ready_as(&app, "colors");
        assert_eq!(written(&app, pane, "Red"), ["RED", "RED"]);
    }

    /// The spelling of a file not read as the menu opened is taken once it
    /// is, by the dot and the check alike, which stay the check they were.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_spelling_learned_while_the_menu_is_open_is_taken() {
        let tmp = home_tempdir();
        let (app, pane, _) = unread_in(tmp.path(), &[("a.txt", &["green"])]);
        let _menu = open_menu(&app);
        let was = moves(&app);
        let green = |items: &[MenuItem]| -> Vec<(String, Option<String>)> {
            items
                .iter()
                .filter(|item| same_tag(&item.title.english(), "green"))
                .map(|item| (item.title.english(), item.same.clone()))
                .collect()
        };
        let before = green(&files_menu(&app, pane).0);
        moved_past(&app, was);
        let after = green(&files_menu(&app, pane).0);
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].0, "Green");
        assert_eq!(after.len(), 2);
        for (title, same) in after {
            assert_eq!(title, "green");
            assert_eq!(same, before[0].1);
        }
    }

    /// On a Mac the seven are the Finder's own, by the names it shows them
    /// by: given with their color, shown with no label, and an English
    /// "Red" a file has there is another tag, the user's own.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn on_a_mac_the_seven_are_the_finders_own() {
        finder::named_as(["Gris", "Vert", "Violet", "Bleu", "Jaune", "Rouge", "Orange"]);
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        write_tags(&dir.join("a.txt"), &["Red".into()]).unwrap();
        let (app, pane) = app_in(tmp.path(), &dir, &["a.txt"]);
        let row = ready_row(&app, pane);
        let seen: Vec<(&str, &str)> = row.iter().map(|(t, c, _)| (&**t, &**c)).collect();
        assert_eq!(
            seen,
            [
                ("Rouge", "red"),
                ("Orange", "orange"),
                ("Jaune", "yellow"),
                ("Vert", "green"),
                ("Bleu", "blue"),
                ("Violet", "purple"),
                ("Gris", "gray"),
            ]
        );
        assert!(row.iter().all(|(_, _, state)| *state == Check::Off));
        assert_eq!(written(&app, pane, "Red"), ["Red"], "in the submenu alone");
        assert!(ready::said().is_empty(), "no label over them");
        let digit = |tag: &str| {
            let notes = Notes {
                tags: vec![skwir_core::notes::Tag {
                    name: tag.to_owned(),
                    color: None,
                }],
                ..Notes::default()
            };
            finder::from_notes(&notes, &[])[0].color
        };
        assert_eq!(digit("Rouge"), 6);
        assert_eq!(digit("gris"), 1);
        assert_eq!(digit("Red"), 6, "named after its color, as anywhere");
        assert_eq!(digit("Travail"), 0);
        give(&app, pane, "Rouge", true);
        assert_eq!(read_tags(&dir.join("a.txt")), ["Red", "Rouge"]);
    }

    /// A tag of a category that holds one at a time takes the place of the
    /// one a file had, given from the row, and the row says so.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_ready_tag_of_a_category_of_one_takes_the_place_of_the_other() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        for name in ["a.txt", "b.txt"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        write_tags(&dir.join("a.txt"), &["Status/To do".into(), "Keep".into()]).unwrap();
        let (app, pane) = app_in(tmp.path(), &dir, &["a.txt", "b.txt"]);
        for (command, args) in [
            (
                "tags.exclusive",
                serde_json::json!({ "tag": "Status", "on": true }),
            ),
            (
                "tags.pins",
                serde_json::json!({ "tags": ["Status/To do", "Status/Done"] }),
            ),
        ] {
            app.dispatch(&Invocation::with_args(command, &args))
                .unwrap();
        }
        let _menu = open_menu(&app);
        let states = || -> Vec<Check> {
            let row = ready_row(&app, pane);
            row[..2].iter().map(|(_, _, state)| *state).collect()
        };
        assert_eq!(states(), [Check::Partly, Check::Off]);
        let was = moves(&app);
        give(&app, pane, "Status/Done", true);
        moved_past(&app, was);
        assert_eq!(read_tags(&dir.join("a.txt")), ["Keep", "Status/Done"]);
        assert_eq!(read_tags(&dir.join("b.txt")), ["Status/Done"]);
        assert_eq!(states(), [Check::Off, Check::On]);
    }

    /// A file whose tags a Mac keeps in a `._` file beside it is read there
    /// for the row, and given its tag there, with the Finder's color.
    // The window's thread and its menus: as the other tests of the row.
    #[cfg(unix)]
    #[test]
    fn the_row_reads_and_gives_the_tags_beside_a_file_on_a_stick() {
        use crate::appledouble;
        appledouble::EVERYWHERE.store(true, std::sync::atomic::Ordering::Relaxed);
        let tmp = home_tempdir();
        let (app, pane, dir) = unread_in(tmp.path(), &[("it's a.txt", &[]), ("b.txt", &[])]);
        let red = finder::Tag {
            name: "Red".into(),
            color: 6,
        };
        let tags = finder::encode(std::slice::from_ref(&red), finder::Framing::Plain);
        std::fs::write(
            dir.join("._it's a.txt"),
            appledouble::tests::as_a_mac_writes(&[(finder::TAGS, &tags)]),
        )
        .unwrap();
        let _menu = open_menu(&app);
        let was = moves(&app);
        ready_row(&app, pane);
        moved_past(&app, was);
        assert_eq!(dot(&app, pane, "Red"), Check::Partly);
        assert_eq!(dot(&app, pane, "Green"), Check::Off);
        let was = moves(&app);
        give(&app, pane, "Green", true);
        moved_past(&app, was);
        assert_eq!(dot(&app, pane, "Green"), Check::On);
        let beside = appledouble::read(&dir.join("it's a.txt")).expect("still a Mac's");
        let tags = beside.get(finder::TAGS).expect("its tags");
        let green = finder::Tag {
            name: "Green".into(),
            color: 2,
        };
        assert_eq!(
            finder::parse(tags, finder::Framing::Plain).unwrap(),
            [red, green]
        );
    }

    /// Switched off while the menu's files are being read, the plugin holds
    /// nothing after, whatever the read brings; on again, it reads anew.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn switched_off_during_a_read_the_row_holds_nothing() {
        let tmp = home_tempdir();
        let (app, pane, _) = unread_in(tmp.path(), &[("a.txt", &["Red"])]);
        let menu = open_menu(&app);
        // Its workers kept busy, the read waits.
        let (busy, wait) = crossbeam_channel::bounded::<()>(0);
        for _ in 0..64 {
            let wait = wait.clone();
            app.scheduler.spawn(
                Priority::Visible,
                "test.busy",
                CancelToken::new(),
                move || {
                    let _ = wait.recv();
                },
            );
        }
        let was = moves(&app);
        let (_, more) = files_menu(&app, pane);
        assert!(more);
        let on = |on: bool| app.plugins.set_enabled(ID, on, &app);
        assert!(on(false));
        assert!(
            !app.registry
                .menu_sources
                .all()
                .iter()
                .any(|source| &*source.command.name == "tags.files_menu")
        );
        drop(busy);
        drop(menu);
        assert!(on(true));
        let _menu = open_menu(&app);
        assert!(files_menu(&app, pane).1, "nothing kept: read anew");
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while files_menu(&app, pane).1 {
            assert!(std::time::Instant::now() < deadline, "never read");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_ne!(moves(&app), was);
        assert_eq!(dot(&app, pane, "Red"), Check::On);
    }

    /// The tags ready are offered to give, though no file has one yet, and
    /// not where none is ready; a search is told of the tags files have.
    #[test]
    fn the_tags_ready_are_offered_to_give() {
        let tmp = home_tempdir();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(TagsPlugin::default()), &app);
        let known = |command: &str, key: &str| -> Vec<String> {
            let Outcome::Value(v) = app
                .dispatch(&Invocation::with_args(command, &serde_json::json!({})))
                .unwrap()
            else {
                panic!("an answer")
            };
            serde_json::from_value(v[key].clone()).unwrap()
        };
        ready_as(&app, "both");
        let given = known("tags.selected", "known");
        assert!(given.contains(&"Red".to_owned()), "{given:?}");
        let sought = known("tags.known", "tags");
        assert!(!sought.contains(&"Red".to_owned()), "{sought:?}");
        ready_as(&app, "none");
        let given = known("tags.selected", "known");
        assert!(!given.contains(&"Red".to_owned()), "{given:?}");
    }

    /// Past the first thousand files not read, a menu has none read: what
    /// is not known is never said to be. A press gives the tag to them all,
    /// and is then known of them all: the next takes it back. So many are
    /// counted on a worker.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_press_over_a_huge_selection_is_taken_back_by_the_next() {
        let tmp = home_tempdir();
        let names: Vec<String> = (0..ready::AT_HAND + 5).map(|i| format!("{i:05}")).collect();
        let files: Vec<(&str, &[&str])> =
            names.iter().map(|name| (&**name, &["Red"][..])).collect();
        let (app, pane, dir) = unread_in(tmp.path(), &files);
        let _menu = open_menu(&app);
        let settled = || {
            let deadline = std::time::Instant::now() + Duration::from_secs(60);
            loop {
                let (_, more) = files_menu(&app, pane);
                if !more {
                    break;
                }
                assert!(std::time::Instant::now() < deadline, "never read");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        settled();
        assert_eq!(dot(&app, pane, "Red"), Check::Partly, "most are not read");
        assert_eq!(dot(&app, pane, "Green"), Check::Unknown);
        for (on, state) in [(true, Check::On), (false, Check::Off)] {
            give(&app, pane, "Green", on);
            settled();
            assert_eq!(dot(&app, pane, "Green"), state);
        }
        assert_eq!(dot(&app, pane, "Red"), Check::On, "read by then");
        assert_eq!(read_tags(&dir.join("00000")), ["Red"]);
    }

    /// What a listing knows of a selection is counted whatever its size,
    /// and what it learns of the files past those the menu has read is
    /// taken: the menu is asked again once none is left.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn what_a_listing_knows_of_a_huge_selection_is_counted() {
        let tmp = home_tempdir();
        let names: Vec<String> = (0..ready::READ + 5).map(|i| format!("{i:05}")).collect();
        let files: Vec<(&str, &[&str])> =
            names.iter().map(|name| (&**name, &["Red"][..])).collect();
        let (app, pane, dir) = unread_in(tmp.path(), &files);
        let menu = open_menu(&app);
        let was = moves(&app);
        ready_row(&app, pane);
        moved_past(&app, was);
        assert_eq!(dot(&app, pane, "Red"), Check::Partly);
        let was = moves(&app);
        let mut read: Vec<_> = {
            let ws = app.workspace.read();
            ws.pane(pane).unwrap().listing.iter().cloned().collect()
        };
        app.metadata.fill(&dir, &mut read);
        assert_ne!(moves(&app), was, "the last ones known");
        assert_eq!(dot(&app, pane, "Red"), Check::On);
        drop(menu);
        hydrate_all(&app, pane);
        assert_eq!(dot(&app, pane, "Red"), Check::On, "from the listing alone");
        assert_eq!(dot(&app, pane, "Green"), Check::Off);
    }

    /// A check pressed in the Tags submenu sets what it then shows, never
    /// what the pane last knew of the files: pressed twice before the
    /// listing has read the first change, the second undoes the first.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_check_pressed_sets_what_it_shows() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let (a, b) = (dir.join("a.txt"), dir.join("it's b.txt"));
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"x").unwrap();
        write_tags(&a, &["Keep".into(), "todo".into()]).unwrap();
        let (app, pane) = app_in(tmp.path(), &dir, &["a.txt", "it's b.txt"]);
        let press = |on: bool| {
            let p = plan(
                &app,
                "tags.toggle",
                &serde_json::json!({ "tag": "todo", "pane": pane, "on": on }),
            );
            let r = app.executor.execute_blocking(&p, app.lifetime());
            assert!(r.error.is_none());
        };
        press(true);
        assert_eq!(read_tags(&a), ["Keep", "todo"]);
        assert_eq!(read_tags(&b), ["todo"]);
        press(false);
        assert_eq!(read_tags(&a), ["Keep"]);
        assert!(read_tags(&b).is_empty());
    }

    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn finder_tags_are_read_with_ours_and_edited_with_them() {
        const PLAIN: &str = "user.com.apple.metadata:_kMDItemUserTags";
        const SAMBA: &str = "user.DosStream.com.apple.metadata\u{F022}_kMDItemUserTags:$DATA";
        let tmp = home_tempdir();
        let dir = tmp.path().join("from a Mac");
        std::fs::create_dir(&dir).unwrap();
        let copied = dir.join("it's copied.txt");
        let shared = dir.join("shared.txt");
        std::fs::write(&copied, b"x").unwrap();
        std::fs::write(&shared, b"x").unwrap();
        write_tags(&copied, &["work".into(), "home".into()]).unwrap();
        finder_tags(
            &copied,
            PLAIN,
            finder::Framing::Plain,
            &[("Rouge", 6), ("WORK", 0), ("Projet", 4)],
        );
        finder_tags(&shared, SAMBA, finder::Framing::Stream, &[("Gris", 1)]);
        assert_eq!(read_tags(&copied), ["work", "home", "Rouge", "Projet"]);
        assert_eq!(read_tags(&shared), ["Gris"]);

        // The provider lists them as one, with the colors a Mac gave.
        let (app, pane) = app_in(tmp.path(), &dir, &["it's copied.txt", "shared.txt"]);
        {
            let ws = app.workspace.read();
            let listing = &ws.pane(pane).unwrap().listing;
            let e = listing.find_by_name("it's copied.txt".as_ref()).unwrap();
            assert_eq!(
                tags_of(&e.metadata).unwrap(),
                ["work", "home", "Rouge", "Projet"]
            );
            let text = |v: &Value| v.as_str().unwrap().to_owned();
            let Some(Value::List(colors)) = e.metadata.value(keys::TAG_COLORS) else {
                panic!("the Finder colors")
            };
            let colors: Vec<(String, String)> = colors
                .iter()
                .map(|pair| match pair {
                    Value::List(p) => (text(&p[0]), text(&p[1])),
                    _ => panic!(),
                })
                .collect();
            assert_eq!(
                colors,
                [
                    ("Rouge".into(), "red".into()),
                    ("Projet".into(), "blue".into())
                ]
            );
            let e = listing.find_by_name("shared.txt".as_ref()).unwrap();
            assert_eq!(tags_of(&e.metadata).unwrap(), ["Gris"]);
            let Some(Value::List(colors)) = e.metadata.value(keys::TAG_COLORS) else {
                panic!("the Finder's gray")
            };
            assert_eq!(
                colors[0],
                Value::List([Value::Text("Gris".into()), Value::Text("gray".into())].into())
            );
        }
        let Outcome::Value(v) = app.dispatch(&Invocation::new("tags.selected")).unwrap() else {
            panic!()
        };
        let rouge = v["tags"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == "Rouge")
            .unwrap();
        assert_eq!(rouge["color"], "red");

        // An edit holds on the Mac too: both attributes say the same, a
        // tag kept keeps its color, and Samba's framing is kept.
        let edit = plan(
            &app,
            "tags.edit",
            &serde_json::json!({ "add": ["new"], "remove": ["Rouge", "Gris"] }),
        );
        let r = app.executor.execute_blocking(&edit, app.lifetime());
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(read_tags(&copied), ["work", "home", "Projet", "new"]);
        assert_eq!(
            finder_of(&copied, PLAIN, finder::Framing::Plain),
            [
                ("work".into(), 0),
                ("home".into(), 0),
                ("Projet".into(), 4),
                ("new".into(), 0)
            ]
        );
        assert_eq!(read_tags(&shared), ["new"]);
        let raw = skwir_core::fs::xattr::get(&shared, SAMBA).unwrap().unwrap();
        assert_eq!(raw.last(), Some(&0), "Samba's NUL stays");
        assert_eq!(
            finder_of(&shared, SAMBA, finder::Framing::Stream),
            [("new".into(), 0)]
        );

        // Undo gives the removed tags back with their colors.
        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert_eq!(read_tags(&copied), ["work", "home", "Rouge", "Projet"]);
        let colors: Vec<(String, u8)> = finder_of(&copied, PLAIN, finder::Framing::Plain)
            .into_iter()
            .filter(|(_, c)| *c != 0)
            .collect();
        assert_eq!(colors, [("Rouge".into(), 6), ("Projet".into(), 4)]);
        assert_eq!(
            finder_of(&shared, SAMBA, finder::Framing::Stream),
            [("Gris".into(), 1)]
        );

        // Removing every tag removes the Mac's attribute too.
        let clear = plan(&app, "tags.set", &serde_json::json!({ "tags": [] }));
        app.executor.execute_blocking(&clear, app.lifetime());
        assert!(read_tags(&copied).is_empty() && read_tags(&shared).is_empty());
        assert!(
            skwir_core::fs::xattr::get(&copied, PLAIN)
                .unwrap()
                .is_none()
        );
        assert!(
            skwir_core::fs::xattr::get(&shared, SAMBA)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_macs_notes_beside_a_file_on_a_stick_are_read_and_edited_there() {
        use crate::appledouble::{self, AppleDouble};
        // The test's disk takes attributes: say it is a stick.
        appledouble::EVERYWHERE.store(true, std::sync::atomic::Ordering::Relaxed);
        let plist = |value: plist::Value| {
            let mut out = Vec::new();
            value.to_writer_binary(&mut out).unwrap();
            out
        };
        let tags = finder::encode(
            &[
                finder::Tag {
                    name: "Rouge".into(),
                    color: 6,
                },
                finder::Tag {
                    name: "Été".into(),
                    color: 0,
                },
            ],
            finder::Framing::Plain,
        );
        let comment = plist(plist::Value::String("For the report".into()));
        let froms = plist(plist::Value::Array(vec![
            plist::Value::String("https://example.org/it.pdf".into()),
            plist::Value::String("https://example.org/".into()),
        ]));
        let quarantine = b"0083;66e0f1a2;Safari;".as_slice();
        let tmp = home_tempdir();
        let dir = tmp.path().join("STICK");
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("it's on the stick.pdf");
        std::fs::write(&file, b"x").unwrap();
        std::fs::write(dir.join("plain.txt"), b"x").unwrap();
        std::fs::write(
            dir.join("._it's on the stick.pdf"),
            appledouble::tests::as_a_mac_writes(&[
                ("com.apple.quarantine", quarantine),
                (finder::TAGS, &tags),
                (finder::COMMENT, &comment),
                (finder::WHERE_FROMS, &froms),
            ]),
        )
        .unwrap();
        assert_eq!(read_tags(&file), ["Rouge", "Été"]);

        let (app, pane) = app_in(tmp.path(), &dir, &["it's on the stick.pdf"]);
        {
            let ws = app.workspace.read();
            let listing = &ws.pane(pane).unwrap().listing;
            let e = listing
                .find_by_name("it's on the stick.pdf".as_ref())
                .unwrap();
            assert_eq!(tags_of(&e.metadata).unwrap(), ["Rouge", "Été"]);
            let text = |key| {
                e.metadata
                    .value(key)
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            };
            assert_eq!(text(keys::COMMENT).as_deref(), Some("For the report"));
            assert_eq!(
                text(keys::ORIGIN).as_deref(),
                Some("https://example.org/it.pdf")
            );
            assert_eq!(
                text(keys::REFERRER).as_deref(),
                Some("https://example.org/")
            );
            assert!(e.metadata.value(keys::TAG_COLORS).is_some(), "Rouge is red");
            let plain = listing.find_by_name("plain.txt".as_ref()).unwrap();
            assert!(tags_of(&plain.metadata).is_none());
        }

        // An edit is written where the Mac will read it, beside every
        // other attribute, a kept tag keeping its color.
        #[cfg(unix)]
        let mode = |f: &Path| {
            use std::os::unix::fs::PermissionsExt;
            let aside = appledouble::sidecar(f).unwrap();
            std::fs::metadata(aside).unwrap().permissions().mode() & 0o777
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let aside = appledouble::sidecar(&file).unwrap();
            std::fs::set_permissions(aside, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        let aside = |f: &Path| {
            AppleDouble::parse(&std::fs::read(appledouble::sidecar(f).unwrap()).unwrap()).unwrap()
        };
        let edit = plan(
            &app,
            "tags.edit",
            &serde_json::json!({ "add": ["new"], "remove": ["Été"] }),
        );
        let r = app.executor.execute_blocking(&edit, app.lifetime());
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(read_tags(&file), ["Rouge", "new"]);
        let written = aside(&file);
        let theirs = finder::parse(written.get(finder::TAGS).unwrap(), finder::Framing::Plain);
        assert_eq!(
            theirs.unwrap(),
            [
                finder::Tag {
                    name: "Rouge".into(),
                    color: 6
                },
                finder::Tag {
                    name: "new".into(),
                    color: 0
                }
            ]
        );
        assert_eq!(written.get("com.apple.quarantine"), Some(quarantine));
        assert_eq!(written.get(finder::COMMENT), Some(comment.as_slice()));
        // The desktop's tags ride along, named as a Mac names attributes.
        assert_eq!(written.get("xdg.tags"), Some(b"Rouge,new".as_slice()));
        #[cfg(unix)]
        assert_eq!(mode(&file), 0o644, "the file replaced keeps its mode");

        // Undone, and every tag removed: the attribute goes, the rest stays.
        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert_eq!(read_tags(&file), ["Rouge", "Été"]);
        let clear = plan(&app, "tags.set", &serde_json::json!({ "tags": [] }));
        let r = app.executor.execute_blocking(&clear, app.lifetime());
        assert!(r.error.is_none(), "{:?}", r.error);
        assert!(read_tags(&file).is_empty());
        let cleared = aside(&file);
        assert_eq!(cleared.get(finder::TAGS), None);
        assert_eq!(cleared.get("com.apple.quarantine"), Some(quarantine));
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.unwrap().file_name().into_string().ok())
            .filter(|n| n.starts_with("._") && n != "._it's on the stick.pdf")
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_macs_edit_after_skwir_wrote_wins_and_the_stores_are_made_to_agree() {
        const FINDER: &str = "user.com.apple.metadata:_kMDItemUserTags";
        let tmp = home_tempdir();
        let dir = tmp.path().join("synced");
        std::fs::create_dir(&dir).unwrap();
        let f = dir.join("it's both.txt");
        std::fs::write(&f, b"x").unwrap();
        write_tags(&f, &["a".into(), "b".into()]).unwrap();
        finder_tags(&f, FINDER, finder::Framing::Plain, &[("a", 0), ("b", 6)]);
        let (app, pane) = app_in(tmp.path(), &dir, &["it's both.txt"]);
        let add = plan(&app, "tags.add", &serde_json::json!({ "tags": ["x"] }));
        assert!(
            app.executor
                .execute_blocking(&add, app.lifetime())
                .error
                .is_none()
        );
        let read = || app.notes.read_one(&f, &app.notes.policy());
        assert_eq!(read().notes.tag_names(), ["a", "b", "x"]);
        assert!(read().differ.is_empty());

        // On the Mac, `b` and `x` are taken away and `mac` is given.
        finder_tags(&f, FINDER, finder::Framing::Plain, &[("a", 0), ("mac", 4)]);
        let now = read();
        assert_eq!(now.notes.tag_names(), ["a", "mac"], "the Mac's edit wins");
        assert_eq!(now.differ, ["xdg"]);
        // Without what skwir wrote (another machine, a cache deleted): all.
        assert_eq!(read_tags(&f), ["a", "b", "x", "mac"]);
        // Properties says where they are, and where they differ.
        hydrate_all(&app, pane);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            app.pump();
            let differ = app
                .workspace
                .read()
                .pane(pane)
                .unwrap()
                .listing
                .find_by_name("it's both.txt".as_ref())
                .and_then(|e| e.metadata.value(keys::NOTES_DIFFER).cloned());
            if let Some(Value::List(ids)) = differ {
                let xdg = skwir_core::notes::NotesStore::id(&xdg::XdgStore);
                assert_eq!(ids[0].as_str(), Some(xdg), "the store, by its id");
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        }

        let agree = plan(&app, "notes.agree", &serde_json::json!({}));
        assert_eq!(agree.steps.len(), 1);
        assert!(
            app.executor
                .execute_blocking(&agree, app.lifetime())
                .error
                .is_none()
        );
        assert_eq!(
            skwir_core::fs::xattr::get(&f, xdg::TAGS)
                .unwrap()
                .as_deref(),
            Some(b"a,mac".as_slice())
        );
        assert!(read().differ.is_empty());
        let again = plan(&app, "notes.agree", &serde_json::json!({}));
        let r = app.executor.execute_blocking(&again, app.lifetime());
        assert_eq!((r.applied, r.skipped), (0, 1), "they agree already");
        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert_eq!(
            skwir_core::fs::xattr::get(&f, xdg::TAGS)
                .unwrap()
                .as_deref(),
            Some(b"a,b,x".as_slice())
        );
    }

    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_macs_file_keeps_its_notes_renamed_and_copied_to_a_disk() {
        use crate::appledouble;
        appledouble::EVERYWHERE.store(true, std::sync::atomic::Ordering::Relaxed);
        let tmp = home_tempdir();
        let stick = tmp.path().join("STICK");
        let disk = tmp.path().join("disk");
        std::fs::create_dir(&stick).unwrap();
        std::fs::create_dir(&disk).unwrap();
        let file = stick.join("it's a.pdf");
        std::fs::write(&file, b"x").unwrap();
        let tags = finder::encode(
            &[finder::Tag {
                name: "Rouge".into(),
                color: 6,
            }],
            finder::Framing::Plain,
        );
        std::fs::write(
            stick.join("._it's a.pdf"),
            appledouble::tests::as_a_mac_writes(&[(finder::TAGS, &tags)]),
        )
        .unwrap();
        let (app, _) = app_in(tmp.path(), &stick, &["it's a.pdf"]);
        let run = |op: Box<dyn skwir_core::op::Operation>| {
            let mut plan = Plan::new(Words::as_written("op"));
            plan.steps.push(op);
            let r = app.executor.execute_blocking(&plan, app.lifetime());
            assert!(r.error.is_none(), "{:?}", r.error);
        };
        run(Box::new(skwir_core::op::Rename {
            entry: EntryRef::from_path(&file).unwrap(),
            new_name: "b.pdf".into(),
        }));
        let renamed = stick.join("b.pdf");
        assert!(stick.join("._b.pdf").exists());
        assert_eq!(read_tags(&renamed), ["Rouge"]);
        // Copied to a disk, which keeps attributes: the Mac's become the
        // file's own, color and all, and no `._` file follows.
        run(Box::new(skwir_core::op::Copy {
            entry: EntryRef::from_path(&renamed).unwrap(),
            dest_dir: disk.clone(),
            new_name: None,
            preserve_attributes: true,
        }));
        let copy = disk.join("b.pdf");
        assert!(!disk.join("._b.pdf").exists());
        assert!(
            skwir_core::fs::xattr::get(&copy, "user.com.apple.metadata:_kMDItemUserTags")
                .unwrap()
                .is_some()
        );
        appledouble::EVERYWHERE.store(false, std::sync::atomic::Ordering::Relaxed);
        let notes = read_notes(&copy);
        assert_eq!(notes.tag_names(), ["Rouge"]);
        assert_eq!(notes.tag("Rouge").unwrap().color.as_deref(), Some("red"));
    }

    /// Against a folder whose volume refuses attributes (a FUSE mount made
    /// with `bindfs --xattr-none`, a FAT stick): a copy onto it keeps the
    /// file's notes in a `._` file, which a copy back makes attributes
    /// again, and an edit there starts one for a file that has none.
    /// `SKWIR_NO_XATTR_DIR=<folder> cargo nextest run -p skwir-plugin-tags
    /// --run-ignored only refusing`.
    #[test]
    #[ignore = "needs a folder on a volume without attributes"]
    fn onto_a_volume_refusing_attributes_notes_go_beside_and_come_back() {
        let refusing = std::path::PathBuf::from(
            std::env::var_os("SKWIR_NO_XATTR_DIR").expect("SKWIR_NO_XATTR_DIR"),
        );
        let tmp = home_tempdir();
        let home = tmp.path().join("home");
        std::fs::create_dir(&home).unwrap();
        let file = home.join("it's tagged.txt");
        std::fs::write(&file, b"x").unwrap();
        write_tags(&file, &["work".into(), "Été".into()]).unwrap();
        skwir_core::fs::xattr::set(&file, xdg::RATING, b"8").unwrap();
        let stick = refusing.join(format!("skwir-refusing-{}", std::process::id()));
        std::fs::create_dir(&stick).unwrap();
        assert!(
            skwir_core::fs::xattr::set(&stick, "user.test", b"x").is_err(),
            "attributes are refused"
        );
        let (app, _) = app_in(tmp.path(), &home, &["it's tagged.txt"]);
        let run = |op: Box<dyn skwir_core::op::Operation>| {
            let mut plan = Plan::new(Words::as_written("op"));
            plan.steps.push(op);
            let r = app.executor.execute_blocking(&plan, app.lifetime());
            assert!(r.error.is_none(), "{:?}", r.error);
        };
        run(Box::new(skwir_core::op::Copy {
            entry: EntryRef::from_path(&file).unwrap(),
            dest_dir: stick.clone(),
            new_name: None,
            preserve_attributes: true,
        }));
        let copied = stick.join("it's tagged.txt");
        assert!(stick.join("._it's tagged.txt").exists());
        let notes = read_notes(&copied);
        assert_eq!(
            (notes.tag_names(), notes.rating),
            (vec!["work".to_owned(), "Été".to_owned()], Some(8))
        );
        // Back to the disk: attributes again, no `._` file.
        let back = home.join("back");
        std::fs::create_dir(&back).unwrap();
        run(Box::new(skwir_core::op::Copy {
            entry: EntryRef::from_path(&copied).unwrap(),
            dest_dir: back.clone(),
            new_name: None,
            preserve_attributes: true,
        }));
        assert!(!back.join("._it's tagged.txt").exists());
        assert_eq!(
            skwir_core::fs::xattr::get(back.join("it's tagged.txt"), xdg::TAGS)
                .unwrap()
                .as_deref(),
            Some("work,Été".as_bytes())
        );
        // A file of the stick without notes: tagging it starts its `._`.
        let plain = stick.join("plain.txt");
        std::fs::write(&plain, b"x").unwrap();
        let edit = app
            .notes
            .edit(EntryRef::from_path(&plain).unwrap())
            .tags(vec!["new".into()]);
        run(Box::new(edit));
        assert!(stick.join("._plain.txt").exists());
        assert_eq!(read_tags(&plain), ["new"]);
        // Hidden where the volume keeps the mark (FAT, exFAT); a FUSE
        // mount keeps none.
        for aside in ["._plain.txt", "._it's tagged.txt"] {
            match skwir_core::fs::hidden::is_set(&stick.join(aside)) {
                Ok(hidden) => assert!(hidden, "{aside}"),
                Err(e) => assert_eq!(e.kind(), std::io::ErrorKind::Unsupported, "{e}"),
            }
        }
        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert!(!stick.join("._plain.txt").exists());
        std::fs::remove_dir_all(&stick).unwrap();
    }

    /// Windows keeps no attributes on any volume, and lists none of them
    /// where a Mac keeps `._` files: an edit starts one beside the file,
    /// hidden as its dot hides it elsewhere, read back as the file's notes,
    /// taken back by Undo and made again, hidden, by Redo; a copy keeps
    /// them beside the copy.
    #[cfg(windows)]
    #[test]
    fn on_windows_notes_are_kept_beside_the_file() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("it's plain.txt");
        std::fs::write(&file, b"x").unwrap();
        assert!(!skwir_core::fs::xattr::kept_in(&dir));
        let (app, _) = app_in(tmp.path(), &dir, &["it's plain.txt"]);
        let run = |op: Box<dyn skwir_core::op::Operation>| {
            let mut plan = Plan::new(skwir_core::words::Words::as_written("op"));
            plan.steps.push(op);
            let r = app.executor.execute_blocking(&plan, app.lifetime());
            assert!(r.error.is_none(), "{:?}", r.error);
        };
        let edit = app
            .notes
            .edit(EntryRef::from_path(&file).unwrap())
            .tags(vec!["work".into(), "Été".into()]);
        run(Box::new(edit));
        let aside = dir.join("._it's plain.txt");
        assert!(aside.exists());
        assert!(skwir_core::fs::hidden::is_set(&aside).unwrap());
        assert_eq!(read_tags(&file), ["work", "Été"]);
        // An edit of what is there keeps the file and its mark.
        let more = app
            .notes
            .edit(EntryRef::from_path(&file).unwrap())
            .tags(vec!["work".into(), "Été".into(), "more".into()]);
        run(Box::new(more));
        assert_eq!(read_tags(&file), ["work", "Été", "more"]);
        assert!(skwir_core::fs::hidden::is_set(&aside).unwrap());
        // Both edits undone: no `._` file is left. Redone: it is made
        // again, hidden.
        for undone in ["the second edit", "the first edit"] {
            let r = app.executor.undo_blocking(app.lifetime()).unwrap();
            assert!(r.error.is_none(), "{undone}: {:?}", r.error);
        }
        assert!(!aside.exists());
        assert!(read_tags(&file).is_empty());
        for redone in ["the first edit", "the second edit"] {
            let r = app.executor.redo_blocking(app.lifetime()).unwrap();
            assert!(r.error.is_none(), "{redone}: {:?}", r.error);
        }
        assert_eq!(read_tags(&file), ["work", "Été", "more"]);
        assert!(skwir_core::fs::hidden::is_set(&aside).unwrap());
        // Copied: the notes go beside the copy. (Not undone: a copy's undo
        // trashes it, and Wine has no shell's trash.)
        let other = tmp.path().join("other");
        std::fs::create_dir(&other).unwrap();
        run(Box::new(skwir_core::op::Copy {
            entry: EntryRef::from_path(&file).unwrap(),
            dest_dir: other.clone(),
            new_name: None,
            preserve_attributes: true,
        }));
        assert!(skwir_core::fs::hidden::is_set(&other.join("._it's plain.txt")).unwrap());
        assert_eq!(
            read_tags(&other.join("it's plain.txt")),
            ["work", "Été", "more"]
        );
    }

    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn the_notes_page_says_which_stores_are_read_and_written() {
        const FINDER: &str = "user.com.apple.metadata:_kMDItemUserTags";
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let f = dir.join("it's both.txt");
        std::fs::write(&f, b"x").unwrap();
        write_tags(&f, &["ours".into()]).unwrap();
        finder_tags(&f, FINDER, finder::Framing::Plain, &[("mac", 4)]);
        let (app, _) = app_in(tmp.path(), &dir, &["it's both.txt"]);
        let keys: Vec<String> = app
            .settings
            .schema()
            .into_iter()
            .map(|s| s.key)
            .filter(|k| k.starts_with("notes."))
            .collect();
        assert!(keys.contains(&"notes.xdg.write".to_owned()), "{keys:?}");
        assert!(keys.contains(&"notes.appledouble.write".to_owned()));
        let set = |key: &str, value: toml::Value| {
            app.settings.set(key, value);
            app.apply_notes_settings();
        };
        let read = || app.notes.read_path(&f, &app.notes.policy()).tag_names();
        assert_eq!(read(), ["ours", "mac"]);
        // Not read: the desktop's tags are left out.
        set("notes.xdg.read", toml::Value::Boolean(false));
        assert_eq!(read(), ["mac"]);
        set("notes.xdg.read", toml::Value::Boolean(true));
        // Not written: an edit leaves the desktop's attribute as it was and
        // goes to the Finder's.
        set("notes.xdg.write", toml::Value::String("off".into()));
        let add = plan(&app, "tags.add", &serde_json::json!({ "tags": ["new"] }));
        assert!(
            app.executor
                .execute_blocking(&add, app.lifetime())
                .error
                .is_none()
        );
        assert_eq!(
            skwir_core::fs::xattr::get(&f, xdg::TAGS)
                .unwrap()
                .as_deref(),
            Some(b"ours".as_slice())
        );
        assert_eq!(
            finder_of(&f, FINDER, finder::Framing::Plain),
            [("ours".into(), 0), ("mac".into(), 4), ("new".into(), 0)]
        );
        // Captured when the plan was made: a plan made now writes both.
        set("notes.xdg.write", toml::Value::String("create".into()));
        let add = plan(&app, "tags.add", &serde_json::json!({ "tags": ["more"] }));
        assert!(
            app.executor
                .execute_blocking(&add, app.lifetime())
                .error
                .is_none()
        );
        assert_eq!(
            skwir_core::fs::xattr::get(&f, xdg::TAGS)
                .unwrap()
                .as_deref(),
            Some(b"ours,mac,new,more".as_slice())
        );
        // Off with the plugin: no Tags and notes page.
        app.plugins.set_enabled("tags", false, &app);
        assert!(
            !app.settings
                .schema()
                .iter()
                .any(|s| s.key.starts_with("notes."))
        );
    }

    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn a_toggle_gives_a_tag_to_all_or_takes_it_from_all() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let (a, b) = (dir.join("a.txt"), dir.join("it's b.txt"));
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"x").unwrap();
        write_tags(&a, &["Keep".into(), "todo".into()]).unwrap();
        let (app, _) = app_in(tmp.path(), &dir, &["a.txt", "it's b.txt"]);
        // The toggle decides by what the pane knows of each file, which
        // its watcher brings up to date after each edit.
        let toggle = |then: fn(&std::path::Path) -> bool| {
            let p = plan(&app, "tags.toggle", &serde_json::json!({ "tag": "TODO" }));
            let r = app.executor.execute_blocking(&p, app.lifetime());
            assert!(r.error.is_none());
            let listed = |app: &App| {
                let ws = app.workspace.read();
                let p = ws.pane(ws.active_id()).unwrap();
                p.listing
                    .iter()
                    .find(|e| e.name == "it's b.txt")
                    .is_some_and(|e| has_tag(e, "todo"))
            };
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            while listed(&app) != then(&b) && std::time::Instant::now() < deadline {
                app.pump();
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        // One has it: both get it, in the spelling each already had.
        toggle(|_| true);
        assert_eq!(read_tags(&a), ["Keep", "todo"]);
        assert_eq!(read_tags(&b), ["TODO"]);
        // Both have it: both lose it, and nothing else.
        toggle(|_| false);
        assert_eq!(read_tags(&a), ["Keep"]);
        assert!(read_tags(&b).is_empty());
        assert!(
            app.dispatch(&Invocation::with_args(
                "tags.toggle",
                &serde_json::json!({ "tag": " , " })
            ))
            .is_err()
        );
    }

    /// From the window's thread, a toggle of files the pane has not read
    /// reads them on a worker, then applies its plan as the user's own.
    #[cfg(unix)]
    #[test]
    fn a_toggle_from_the_window_reads_off_its_thread() {
        let tmp = home_tempdir();
        let file = tmp.path().join("it's Été.txt");
        std::fs::write(&file, b"x").unwrap();
        write_tags(&file, &["Keep".into()]).unwrap();
        let app = App::new(AppConfig::ephemeral(tmp.path().join("state"))).unwrap();
        app.plugins.add(Arc::new(TagsPlugin::default()), &app);
        skwir_core::scheduler::mark_window_thread(&app.scheduler);
        let entries = serde_json::json!([EntryRef::from_path(&file).unwrap()]);
        let answered = app
            .dispatch(&Invocation::with_args(
                "tags.toggle",
                &serde_json::json!({ "tag": "todo", "entries": entries }),
            ))
            .unwrap();
        assert!(matches!(answered, Outcome::Done), "nothing read here");
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while read_tags(&file) != ["Keep", "todo"] {
            assert!(std::time::Instant::now() < deadline, "never tagged");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn write_read_and_clear() {
        let tmp = home_tempdir();
        let f = tmp.path().join("f");
        std::fs::write(&f, b"x").unwrap();
        assert!(read_tags(&f).is_empty());
        write_tags(&f, &["work".into(), "urgent".into()]).unwrap();
        assert_eq!(read_tags(&f), ["work", "urgent"]);
        write_tags(&f, &[]).unwrap();
        assert!(read_tags(&f).is_empty());
        write_tags(&f, &[]).unwrap();
    }

    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn provider_fills_tags_and_plans_apply_and_undo() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let f = dir.join("doc.txt");
        std::fs::write(&f, b"x").unwrap();
        write_tags(&f, &["old".into()]).unwrap();
        let (app, pane) = app_in(tmp.path(), &dir, &["doc.txt"]);
        assert!(app.metadata.ids().contains(&"tags"));
        {
            let ws = app.workspace.read();
            let e = ws
                .pane(pane)
                .unwrap()
                .listing
                .find_by_name("doc.txt".as_ref())
                .unwrap();
            assert_eq!(tags_of(&e.metadata).unwrap(), ["old"]);
            assert_eq!(
                e.metadata.get(FIELD).unwrap().provenance,
                skwir_core::entry::Provenance::User
            );
        }

        let add = plan(
            &app,
            "tags.add",
            &serde_json::json!({ "tags": ["new", "old"] }),
        );
        let r = app.executor.execute_blocking(&add, app.lifetime());
        assert!(r.error.is_none());
        assert_eq!(read_tags(&f), ["old", "new"]);
        // Re-apply is a no-op.
        let again = Plan::from_data(&add.to_data(), &app.ops).unwrap();
        let r2 = app.executor.execute_blocking(&again, app.lifetime());
        assert_eq!((r2.applied, r2.skipped), (0, 1));

        let remove = plan(&app, "tags.remove", &serde_json::json!({ "tags": ["old"] }));
        app.executor.execute_blocking(&remove, app.lifetime());
        assert_eq!(read_tags(&f), ["new"]);
        // Tags ignore case: adding "NEW" changes nothing, removing "NEW"
        // removes it.
        let add = plan(&app, "tags.add", &serde_json::json!({ "tags": ["NEW"] }));
        let r = app.executor.execute_blocking(&add, app.lifetime());
        assert_eq!((r.applied, r.skipped), (0, 1), "nothing to change");
        let remove = plan(&app, "tags.remove", &serde_json::json!({ "tags": ["NEW"] }));
        app.executor.execute_blocking(&remove, app.lifetime());
        assert!(read_tags(&f).is_empty());
        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert_eq!(read_tags(&f), ["new"]);
        let set = plan(&app, "tags.set", &serde_json::json!({ "tags": [] }));
        app.executor.execute_blocking(&set, app.lifetime());
        assert!(read_tags(&f).is_empty());

        // Undo walks back: set([]) -> ["new"], remove -> ["old","new"], add -> ["old"].
        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert_eq!(read_tags(&f), ["new"]);
        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert_eq!(read_tags(&f), ["old", "new"]);
        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert_eq!(read_tags(&f), ["old"]);

        // tags.list counts what the listing knows: once the folder's watcher
        // brought the undone tags (an entry already hydrated is not waited
        // for by hydrating again).
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            app.pump();
            let shown = app
                .workspace
                .read()
                .pane(pane)
                .unwrap()
                .listing
                .find_by_name("doc.txt".as_ref())
                .and_then(|e| tags_of(&e.metadata));
            if shown.as_deref() == Some(&["old".to_owned()][..]) {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "{shown:?}");
            std::thread::sleep(Duration::from_millis(2));
        }
        let Outcome::Value(v) = app.dispatch(&Invocation::new("tags.list")).unwrap() else {
            panic!()
        };
        assert_eq!(v["old"], 1);

        // Disabling withdraws the provider and the contributions.
        app.plugins.set_enabled("tags", false, &app);
        assert!(!app.metadata.ids().contains(&"tags"));
        assert!(app.commands.get("tags.set").is_none());
        assert!(
            app.registry
                .menus
                .all()
                .iter()
                .all(|m| m.title.english() != "Tags…")
        );
    }

    /// The tag editor's edit: two files with different tags keep what the
    /// other has to themselves; a tag on some of them stays on those.
    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn an_edit_adds_and_removes_without_spreading_the_others() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let (a, b) = (dir.join("it's a.txt"), dir.join("b é.txt"));
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        write_tags(&a, &["Work".into(), "draft".into()]).unwrap();
        write_tags(&b, &["home".into(), "draft".into()]).unwrap();
        let (app, _) = app_in(tmp.path(), &dir, &["it's a.txt", "b é.txt"]);

        let Outcome::Value(v) = app.dispatch(&Invocation::new("tags.selected")).unwrap() else {
            panic!()
        };
        assert_eq!(v["items"], 2);
        let count = |name: &str| {
            v["tags"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["name"] == name)
                .map(|t| t["count"].as_u64().unwrap())
        };
        assert_eq!(
            (count("Work"), count("draft"), count("home")),
            (Some(1), Some(2), Some(1))
        );

        let edit = plan(
            &app,
            "tags.edit",
            &serde_json::json!({ "add": ["urgent", "WORK"], "remove": ["Draft"] }),
        );
        assert_eq!(
            edit.title.english(),
            "add tags “urgent” and “WORK” and remove tag “Draft”"
        );
        app.executor.execute_blocking(&edit, app.lifetime());
        assert_eq!(read_tags(&a), ["Work", "urgent"], "spelling kept");
        assert_eq!(read_tags(&b), ["home", "urgent", "WORK"]);
        // One plan, one undo.
        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert_eq!(read_tags(&a), ["Work", "draft"]);
        assert_eq!(read_tags(&b), ["home", "draft"]);

        let Outcome::Value(v) = app.dispatch(&Invocation::new("tags.selected")).unwrap() else {
            panic!()
        };
        let known: Vec<&str> = v["known"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t.as_str())
            .collect();
        let mut used_last = known[..2].to_vec();
        used_last.sort_unstable();
        assert_eq!(used_last, ["Work", "urgent"], "used first: {known:?}");
        // Those pinned come before.
        assert_eq!(
            super::known(
                vec!["home".into(), "x".into()],
                known.iter().map(|t| (*t).to_owned()).collect()
            )[..3],
            ["home", "x", known[0]]
        );
    }

    /// The pinned tags first, in their order, then each known tag once, in
    /// the vocabulary's order, none a pinned one under another case.
    #[test]
    fn the_tags_offered_are_the_pinned_then_the_known_each_once() {
        let pinned: Vec<String> = vec!["Été".into(), "work".into(), "Places/Alps".into()];
        let mut vocabulary: Vec<String> = (0..2_000).map(|i| format!("tag {i}")).collect();
        for (at, variant) in [(10, "ÉTÉ"), (500, "Work"), (1_999, "places/alps")] {
            vocabulary.insert(at, variant.into());
        }
        let offered = super::known(pinned.clone(), vocabulary);
        let expected: Vec<String> = pinned
            .into_iter()
            .chain((0..2_000).map(|i| format!("tag {i}")))
            .collect();
        assert_eq!(offered, expected);
    }

    // Extended attributes: Unix's.
    #[cfg(unix)]
    #[test]
    fn ratings_and_comments_are_set_undone_and_read() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let f = dir.join("pic.jpg");
        std::fs::write(&f, b"x").unwrap();
        skwir_core::fs::xattr::set(&f, xdg::ORIGIN, b"https://example.org/pic.jpg").unwrap();
        let (app, pane) = app_in(tmp.path(), &dir, &["pic.jpg"]);

        let rate = plan(&app, "notes.rate", &serde_json::json!({ "stars": 4 }));
        let changes: Vec<String> = rate
            .steps
            .iter()
            .map(|s| s.describe().to_string())
            .collect();
        assert_eq!(changes, ["rate “pic.jpg” 4 stars"]);
        app.executor.execute_blocking(&rate, app.lifetime());
        assert_eq!(read_rating(&f), Some(8));
        assert_eq!(
            skwir_core::fs::xattr::get(&f, xdg::RATING)
                .unwrap()
                .unwrap(),
            b"8",
            "as Dolphin writes it"
        );
        let comment = plan(
            &app,
            "notes.comment",
            &serde_json::json!({ "text": "  from the “trip”, day 2  " }),
        );
        app.executor.execute_blocking(&comment, app.lifetime());
        assert_eq!(read_comment(&f).as_deref(), Some("from the “trip”, day 2"));

        // The watcher sees the attributes change, and the listing reads
        // them again.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            app.pump();
            let ws = app.workspace.read();
            let e = ws
                .pane(pane)
                .unwrap()
                .listing
                .find_by_name("pic.jpg".as_ref())
                .unwrap();
            let m = &e.metadata;
            if m.value(keys::COMMENT).is_none() {
                assert!(std::time::Instant::now() < deadline, "the listing followed");
                drop(ws);
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            assert_eq!(
                m.value(keys::RATING).and_then(skwir_core::Value::as_u64),
                Some(8)
            );
            assert_eq!(
                m.value(keys::COMMENT).and_then(skwir_core::Value::as_str),
                Some("from the “trip”, day 2")
            );
            assert_eq!(
                m.value(keys::ORIGIN).and_then(skwir_core::Value::as_str),
                Some("https://example.org/pic.jpg")
            );
            break;
        }
        // The menu offers the comment there to edit, beside the rating's
        // values (8 is no number of stars: none of them checked).
        let Outcome::Value(menu) = app.dispatch(&Invocation::new("tags.menu")).unwrap() else {
            panic!()
        };
        let items: Vec<MenuItem> = serde_json::from_value(menu["items"].clone()).unwrap();
        let comment = items
            .iter()
            .find(|item| item.title.english() == "Comment…")
            .unwrap();
        assert_eq!(comment.command.args["text"], "from the “trip”, day 2");
        assert!(
            items
                .iter()
                .filter(|item| item.choice.is_some())
                .all(|item| item.checked == Some(Check::Off))
        );

        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert_eq!(read_comment(&f), None);
        app.executor.undo_blocking(app.lifetime()).unwrap();
        assert_eq!(read_rating(&f), None);
        assert!(
            skwir_core::fs::xattr::get(&f, xdg::RATING)
                .unwrap()
                .is_none()
        );
        assert!(
            app.dispatch(&Invocation::with_args(
                "notes.rate",
                &serde_json::json!({ "stars": 6 })
            ))
            .is_err()
        );
    }

    /// A link carries what it leads to: the target's tags.
    #[cfg(unix)]
    #[test]
    fn a_link_is_tagged_through_to_what_it_leads_to() {
        let tmp = home_tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        let target = dir.join("target.txt");
        std::fs::write(&target, b"x").unwrap();
        std::os::unix::fs::symlink(&target, dir.join("link")).unwrap();
        let (app, _) = app_in(tmp.path(), &dir, &["link"]);
        let add = plan(&app, "tags.add", &serde_json::json!({ "tags": ["linked"] }));
        let r = app.executor.execute_blocking(&add, app.lifetime());
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(read_tags(&target), ["linked"]);
    }

    #[test]
    fn a_tag_color_is_one_of_the_palette() {
        let tmp = home_tempdir();
        let app = App::new(AppConfig::ephemeral(tmp.path())).unwrap();
        app.plugins.add(Arc::new(TagsPlugin::default()), &app);
        let color = |tag: &str, color: Option<&str>| {
            app.dispatch(&Invocation::with_args(
                "tags.color",
                &serde_json::json!({ "tag": tag, "color": color }),
            ))
        };
        assert!(color("Work", Some("mauve")).is_err());
        color("Work", Some("teal")).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let stored = || {
            app.settings
                .get::<toml::Table>(TAG_COLOR_SETTING)
                .and_then(|t| t.get("work").and_then(|c| c.as_str().map(str::to_owned)))
        };
        while stored().is_none() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(stored().as_deref(), Some("teal"));
    }

    #[test]
    fn edit_titles_say_what_changes() {
        let t = |s: &[&str]| s.iter().map(|&x| x.to_owned()).collect::<Vec<_>>();
        assert_eq!(edit_title(&t(&["a"]), &[]).english(), "add tag “a”");
        assert_eq!(
            edit_title(&[], &t(&["a", "b", "c"])).english(),
            "remove tags “a”, “b”, and “c”"
        );
        assert_eq!(
            edited(&t(&["A", "b"]), &t(&["a", "c"]), &t(&["B"]), &[]),
            t(&["A", "c"])
        );
        // One tag of a field at a time.
        assert_eq!(
            edited(
                &t(&["Status/Draft", "b"]),
                &t(&["status/Final"]),
                &[],
                &t(&["Status"])
            ),
            t(&["b", "status/Final"])
        );
    }
}
