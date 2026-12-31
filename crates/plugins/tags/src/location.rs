//! The `tags:` location (ADR-032): the tags of the files under a folder,
//! browsed as folders are. `tags:/Places/France` is the tag
//! `Places/France`: its tags are places (`EntryId::place`), listed as
//! folders, each counting the files within it; its own files are those
//! tagged with it exactly, or everything within it with `deep` ("Include
//! Sub-Tags"). What else narrows what it shows (another tag, a kind of
//! file, a year) is the pane's lens (ADR-107), never its own: it is of a
//! folder (`in`, the home folder when omitted),
//! whose tagged files the index knows (`index.rs`): shown at once where a
//! count covered the folder, then checked; a first visit counts it, the
//! listing complete once it is counted.
//!
//! It holds references: files dropped or pasted on a tag are given it,
//! and moved from another tag lose that one (`tags.drop`); Delete takes
//! its tag off them (`tags.untag`); New Folder makes a tag in it, kept
//! while skwir runs until a file is given it (`tags.new`: nothing on disk
//! can hold a tag no file has); F2 on a tag renames it everywhere.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use crossbeam_channel::Receiver;
use parking_lot::Mutex;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::Invocation;
use skwir_core::entry::{Entry, EntryId, EntryKind, Provenance, Value, keys};
use skwir_core::fs::{Newest, Read, Reading, Tickets, reach};
use skwir_core::location::{
    Completion, Completions, Crumb, EmptyState, EventSink, ListingEvent, Location,
    LocationProvider, OpenContext, OpenLocation, QuickFilters, Toggle, Trail, Verb, Verbs, escape,
    unescape,
};
use skwir_core::metadata::{
    TagRef, clean_tag, same_tag, tag_leaf, tag_parent, tag_under, tag_within,
};
use skwir_core::os_path::PathArg;
use skwir_core::scheduler::Priority;
use skwir_core::words;
use skwir_core::words::{Name, Tag, Words};
use skwir_platform::mime::Kind;

use crate::index::{Covered, TagIndex, stable_hash};

pub const SCHEME: &str = "tags";

/// What the place of every tag is called: its tab, its crumb.
fn tags_title() -> Words {
    words!(
        tags_title = "Tags",
        note = "The place of every tag of a folder's files: its tab, its step of the trail."
    )
}

/// A tag location, as its text says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Address {
    /// The tag shown; the top, every tag, when `None`.
    pub tag: Option<String>,
    /// The folder whose tags these are; the home folder when `None`.
    pub scope: Option<PathBuf>,
    /// Every file within the tag, not only those tagged with it exactly.
    /// What else narrows it (other tags, kinds, years) is the pane's lens
    /// (ADR-107), never its own.
    pub deep: bool,
}

impl Address {
    pub fn parse(rest: &str) -> Address {
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let text = |s: &str| String::from_utf8_lossy(&unescape(s)).into_owned();
        let tag = clean_tag(&path.split('/').map(text).collect::<Vec<_>>().join("/"));
        let mut address = Address {
            tag: (!tag.is_empty()).then_some(tag),
            ..Address::default()
        };
        for pair in query.split('&').filter(|p| !p.is_empty()) {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            match key {
                "in" => {
                    let path = PathBuf::from(skwir_core::os_path::from_bytes(unescape(value)));
                    address.scope = scope_of(path);
                }
                "deep" => address.deep = true,
                _ => {}
            }
        }
        address
    }

    /// The tags it says of every file it lists
    /// (`LocationProvider::tags_shown`): its own. A file has it, or a tag
    /// within it.
    pub fn tags_shown(&self) -> Vec<String> {
        self.tag.iter().cloned().collect()
    }

    /// What follows `tags:`.
    pub fn text(&self) -> String {
        let mut out = String::from("/");
        if let Some(tag) = &self.tag {
            let parts: Vec<String> = tag.split('/').map(|p| escape(p.as_bytes())).collect();
            out.push_str(&parts.join("/"));
        }
        let mut params: Vec<String> = Vec::new();
        if let Some(scope) = &self.scope {
            params.push(format!(
                "in={}",
                escape(scope.as_os_str().as_encoded_bytes())
            ));
        }
        if self.deep {
            params.push("deep".into());
        }
        if !params.is_empty() {
            out.push('?');
            out.push_str(&params.join("&"));
        }
        out
    }

    pub fn location(&self) -> Location {
        Location::new(SCHEME, self.text())
    }

    /// Every tag of `folder`: the top of its tags (`tags:/?in=folder`,
    /// `tags:/` for the home folder).
    pub fn of_folder(folder: &Path) -> Address {
        Address {
            scope: scope_of(folder.to_path_buf()),
            ..Address::default()
        }
    }

    /// The tag `tag` (the top when `None`) of the same folder, as deep:
    /// where a step along the trail goes.
    pub fn at(&self, tag: Option<String>) -> Address {
        Address {
            tag,
            ..self.clone()
        }
    }

    /// The folder whose tags these are.
    pub fn root(&self) -> Option<PathBuf> {
        self.scope.clone().or_else(std::env::home_dir)
    }

    /// Its trail: the folder it is of, Tags, the categories and the tag,
    /// then whether it holds the files of the tags within, a pill leading
    /// where it does not.
    pub fn trail(&self) -> Trail {
        let mut crumbs = vec![Crumb::new(tags_title(), self.at(None).location())];
        if let Some(tag) = &self.tag {
            let mut prefix = String::new();
            for part in tag.split('/') {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(part);
                // A tag's name is as the user wrote it, its entry's in the
                // tag before it.
                crumbs.push(
                    Crumb::entry(part, self.at(Some(prefix.clone())).location())
                        .of_tag(TagRef::of(&prefix)),
                );
            }
        }
        let mut filters = Vec::new();
        let switched = Address {
            deep: !self.deep,
            ..self.clone()
        };
        if self.deep {
            filters.push(Crumb::new(
                words!(
                    tags_with_sub_tags = "With sub-tags",
                    note = "A pill of a tag's trail while it lists the files of the tags within it too."
                ),
                switched.location(),
            ));
        }
        Trail {
            base: self.root(),
            crumbs,
            filters,
            toggles: vec![Toggle {
                label: words!(
                    tags_include_sub_tags = "Include Sub-Tags",
                    note =
                        "A switch of a tag's place: it lists the files of the tags within it too."
                ),
                on: self.deep,
                location: switched.location(),
            }],
            // A tag holds the tags within it, the top of a folder's tags
            // every tag.
            holds_places: true,
            one_folder: false,
            matches: false,
        }
    }

    /// What it says when it lists nothing: the top of a folder's tags,
    /// that no file there has one; a tag, how to give it.
    pub fn empty_state(&self) -> EmptyState {
        if self.tag.is_none() {
            EmptyState::new(
                words!(tags_empty_top = "No file here has a tag"),
                words!(
                    tags_empty_top_detail = "Give files tags with Tags… in their menu, or drop them on a tag in the sidebar."
                ),
            )
        } else {
            EmptyState::new(
                words!(tags_empty_tag = "No file here has this tag"),
                words!(tags_empty_tag_detail = "Drop files here to give them the tag."),
            )
        }
    }

    /// What gestures mean here (ADR-032).
    pub fn verbs(&self) -> Verbs {
        let location = self.location().to_string();
        let here = self.tag.as_deref();
        // A question's words go as data: the window says them.
        let ask = |title: Words,
                   accept: Words,
                   placeholder: Words,
                   text: &str,
                   command: &str,
                   args,
                   field| {
            Invocation::with_args(
                "ui.ask",
                &serde_json::json!({
                    "title": title.to_data(),
                    "accept": accept.to_data(),
                    "placeholder": placeholder.to_data(),
                    "text": text,
                    "command": command,
                    "args": args,
                    "field": field,
                }),
            )
        };
        Verbs {
            open: None,
            // At the top, tags dropped come out of their categories.
            drop: Some(Invocation::with_args(
                "tags.drop",
                &serde_json::json!({ "location": location }),
            )),
            remove: Some(Verb::new(
                match here {
                    Some(tag) => words!(
                        tags_remove_from_verb = "Remove from { $tag }",
                        tag = Tag::quoted(tag),
                        note = "An item of the files' menu in a tag's place: takes the tag off them. tag: its name."
                    ),
                    None => words!(
                        tags_remove_all_verb = "Remove All Tags",
                        note = "An item of the files' menu in the place of every tag."
                    ),
                },
                Invocation::with_args("tags.untag", &serde_json::json!({ "location": location })),
            )),
            create: Some(Verb::new(
                words!(
                    tags_new_verb = "New Tag…",
                    note = "An item of a tag's place's menu, where a folder's says New Folder…."
                ),
                ask(
                    match here {
                        Some(tag) => words!(
                            tags_new_in_ask = "New tag in { $tag }",
                            tag = Tag::quoted(tag),
                            note = "The title of the question for a new tag's name. tag: the tag it goes in."
                        ),
                        None => words!(
                            tags_new_ask = "New tag",
                            note = "The title of the question for a new tag's name."
                        ),
                    },
                    words!(
                        tags_new_accept = "Create",
                        note = "The button that makes the tag named."
                    ),
                    words!(
                        tags_new_placeholder = "Name",
                        note = "What the empty field asks for: a new tag's name."
                    ),
                    "",
                    "tags.new",
                    serde_json::json!({ "location": location }),
                    "name",
                ),
            )),
            rename: here.map(|tag| {
                Verb::new(
                    words!(
                        tags_rename_verb = "Rename Tag…",
                        note = "An item of a tag's menu in its place: it asks for its new name on every file."
                    ),
                    ask(
                        words!(
                            tags_rename_ask = "Rename the tag { $tag } on every file",
                            tag = Name(tag.to_owned()),
                            note = "The title of the question that asks for a tag's new name."
                        ),
                        words!(
                            tags_rename_accept = "Rename",
                            note = "The button that renames a tag on every file."
                        ),
                        words!(
                            tags_rename_placeholder = "New name (an existing tag's merges them)"
                        ),
                        tag,
                        "tags.rename",
                        serde_json::json!({
                            "tag": tag,
                            "root": self.root().map(PathArg::from),
                        }),
                        "to",
                    ),
                )
            }),
            quick_filters: Some(QuickFilters {
                tags: here.map(str::to_owned).into_iter().collect(),
            }),
            // A tag copied into a folder: a folder of its files there.
            export: here.map(|_| {
                Invocation::with_args("tags.export", &serde_json::json!({ "location": location }))
            }),
            restore: None,
            tools: Vec::new(),
        }
    }
}

/// What a tag exported into a folder makes (`tags.export`): a folder of
/// its own files, named as the tag, and one inside it for each tag within
/// it, as deep as they go: each file copied where it is listed, under a
/// new name when one there has its name already.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Export {
    /// The folders to make, outermost first.
    pub folders: Vec<PathBuf>,
    /// Each file and the folder and name it is copied to.
    pub copies: Vec<(PathBuf, PathBuf, std::ffi::OsString)>,
}

/// The name of the folder a tag is exported as: its leaf, one name in
/// its folder, whatever it holds, made a name this system takes with `_`
/// (`op::name_from`): a path's separator in it is `_`, a leaf of dots
/// alone (`.`, `..`), which would name the folder it is in or the one
/// above, starts with `_`, and on Windows what it refuses besides (a
/// time's `:`, a device's name, an ending dot) is made what it takes.
fn folder_named(leaf: &str) -> String {
    skwir_core::op::name_from(leaf, '_')
}

/// The export of `address`'s tag (narrowed as it is) into `dest`, from
/// the tagged files under its folder; `taken` says whether a name is
/// taken in `dest` already (the folder made gets another).
pub fn export(
    address: &Address,
    files: &[Tagged],
    dest: &Path,
    taken: impl Fn(&Path) -> bool,
) -> Option<Export> {
    let tag = address.tag.as_deref()?;
    let mut out = Export::default();
    let name = folder_named(tag_leaf(tag));
    let mut top = dest.join(&name);
    let mut n = 2;
    while taken(&top) {
        top = dest.join(format!("{name} ({n})"));
        n += 1;
    }
    let mut stack: Vec<(String, PathBuf)> = vec![(tag.to_owned(), top)];
    while let Some((tag, folder)) = stack.pop() {
        let here = Address {
            tag: Some(tag),
            deep: false,
            ..address.clone()
        };
        let contents = contents(&here, files, &[]);
        out.folders.push(folder.clone());
        let mut names: HashSet<std::ffi::OsString> = HashSet::new();
        for file in contents.files {
            let Some(name) = file.file_name() else {
                continue;
            };
            let mut unique = name.to_owned();
            let mut n = 2;
            while !names.insert(unique.clone()) {
                let path = Path::new(name);
                let stem = path.file_stem().unwrap_or(name).to_string_lossy();
                unique = match path.extension() {
                    Some(ext) => format!("{stem} ({n}).{}", ext.to_string_lossy()).into(),
                    None => format!("{stem} ({n})").into(),
                };
                n += 1;
            }
            out.copies.push((file, folder.clone(), unique));
        }
        for (child, _) in contents.places.into_iter().rev() {
            let name = folder_named(tag_leaf(&child));
            stack.push((child, folder.join(name)));
        }
    }
    Some(out)
}

/// `path` as a scope: none for the home folder, which is the default.
fn scope_of(path: PathBuf) -> Option<PathBuf> {
    let home = std::env::home_dir();
    let path = match path.strip_prefix("~") {
        Ok(rest) => home.as_ref()?.join(rest),
        Err(_) => path,
    };
    (path.is_absolute() && Some(&path) != home.as_ref()).then_some(path)
}

/// A tagged file as a tag location counts it.
pub struct Tagged {
    pub path: PathBuf,
    pub tags: Vec<String>,
}

/// What a tag location lists.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Contents {
    /// The tags in it, each with how many of its files are within it.
    pub places: Vec<(String, usize)>,
    /// Beside each place, a few of the pictures within it, by their names
    /// the last first (a camera's numbers: the newest): its tile's mosaic.
    pub pictures: Vec<Vec<PathBuf>>,
    pub files: Vec<PathBuf>,
}

/// How many pictures a place's tile shows.
pub const MOSAIC: usize = 4;

/// The types names say, asked once per suffix for all the files of a
/// listing: a tag on a hundred thousand files asked each name at every
/// relist. A name is typed by the longest compound suffix the database
/// knows that it ends with (`tar.gz`), else by its last extension, as
/// written (a few globs heed case: `*.C`); one without any is asked as it
/// is (`Makefile`).
#[derive(Default)]
struct Types {
    types: HashMap<String, Option<skwir_platform::mime::Mime>>,
    /// The compound suffixes ending in each last extension, lowercase.
    compounds: HashMap<String, Vec<String>>,
}

impl Types {
    fn of(&mut self, path: &Path) -> Option<skwir_platform::mime::Mime> {
        let name = path.file_name()?;
        let text = name.to_string_lossy();
        let start = text.len() - text.trim_start_matches('.').len();
        let Some((_, last)) = text[start..].rsplit_once('.') else {
            return skwir_platform::mime::by_name(name);
        };
        let compounds = self
            .compounds
            .entry(last.to_lowercase())
            .or_insert_with_key(|last| skwir_platform::mime::compound_suffixes(last));
        let bytes = text.as_bytes();
        let suffix = compounds
            .iter()
            .filter(|c| {
                let c = c.as_bytes();
                bytes.len() > c.len()
                    && bytes[bytes.len() - c.len() - 1] == b'.'
                    && bytes[bytes.len() - c.len()..].eq_ignore_ascii_case(c)
            })
            .max_by_key(|c| c.len())
            .map_or(last, String::as_str);
        if let Some(known) = self.types.get(suffix) {
            return known.clone();
        }
        let found = skwir_platform::mime::by_name(std::ffi::OsStr::new(&format!("file.{suffix}")));
        self.types.insert(suffix.to_owned(), found.clone());
        found
    }

    /// Whether `path`'s name says it is a picture.
    fn is_picture(&mut self, path: &Path) -> bool {
        self.of(path)
            .is_some_and(|m| skwir_platform::mime::is_kind(&m, Kind::Image))
    }
}

/// What `address` lists of `files` (each with a tag within its tag, or
/// any tag at the top), and `drafts`, tags made and not given yet.
pub fn contents(address: &Address, files: &[Tagged], drafts: &[String]) -> Contents {
    // The tags inside, by their names ignoring case: the spelling met
    // first, and the files within each, once.
    let mut places: Vec<(String, usize)> = Vec::new();
    let mut pictures: Vec<Vec<PathBuf>> = Vec::new();
    let mut by_name: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::new();
    let mut types = Types::default();
    let inside = |file: &&Tagged| match &address.tag {
        Some(category) => file.tags.iter().any(|t| tag_within(t, category)),
        None => !file.tags.is_empty(),
    };
    for file in files.iter().filter(inside) {
        let mut seen: Vec<String> = Vec::new();
        let mut here = false;
        for tag in &file.tags {
            let child = match &address.tag {
                Some(category) => {
                    let Some(rest) = tag_under(tag, category) else {
                        continue;
                    };
                    // The tag within the category, by its first name: the
                    // category as the tag spells it, then that name. None
                    // (the category itself): a file of its own.
                    let Some(next) = rest.split('/').find(|name| !name.is_empty()) else {
                        here = true;
                        continue;
                    };
                    format!("{}/{next}", &tag[..tag.len() - rest.len()])
                }
                None => tag.split('/').next().unwrap_or(tag).to_owned(),
            };
            if !seen.iter().any(|s| same_tag(s, &child)) {
                seen.push(child);
            }
        }
        let picture = !seen.is_empty() && types.is_picture(&file.path);
        for child in seen {
            let at = *by_name.entry(child.to_lowercase()).or_insert_with(|| {
                places.push((child, 0));
                pictures.push(Vec::new());
                places.len() - 1
            });
            places[at].1 += 1;
            if picture {
                // The last names first, as many as a tile shows.
                let list = &mut pictures[at];
                let name = file.path.file_name();
                let after = list.partition_point(|p| p.file_name() > name);
                if after < MOSAIC {
                    list.insert(after, file.path.clone());
                    list.truncate(MOSAIC);
                }
            }
        }
        if here || address.deep {
            out.push(file.path.clone());
        }
    }
    for draft in drafts {
        let inside = match &address.tag {
            Some(category) => tag_parent(draft).is_some_and(|p| same_tag(p, category)),
            None => tag_parent(draft).is_none(),
        };
        if inside && !by_name.contains_key(&draft.to_lowercase()) {
            places.push((draft.clone(), 0));
            pictures.push(Vec::new());
        }
    }
    Contents {
        places,
        pictures,
        files: out,
    }
}

/// The entry a file is listed as, before it is stat-ed in full
/// (hydration reads the rest): its identity and what it is. `None` when
/// it is gone.
fn entry_at(path: &Path) -> Option<Entry> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    let kind = if meta.is_dir() {
        EntryKind::Directory
    } else if meta.is_symlink() {
        EntryKind::Symlink
    } else {
        EntryKind::File
    };
    // A tag's files are from many folders: told apart by their paths.
    let id = EntryId::at_path(skwir_core::fs::stat::identity(path, &meta)?, path);
    Some(Entry::new(id, path.file_name()?.to_owned(), kind))
}

/// A place's pictures as its tile draws them (`keys::PLACE_PICTURES`):
/// each its path, identity and modification time, for a thumbnail. Stats
/// them: on a worker.
fn tile_of(pictures: &[PathBuf]) -> Value {
    Value::List(
        pictures
            .iter()
            .filter_map(|path| {
                let meta = std::fs::metadata(path).ok()?;
                let id = skwir_core::fs::stat::identity(path, &meta)?;
                Some(Value::List(vec![
                    Value::Text(path.to_string_lossy().as_ref().into()),
                    Value::UInt(id.dev),
                    Value::UInt(id.ino),
                    Value::Time(meta.modified().ok()?),
                ]))
            })
            .collect(),
    )
}

/// A place's identity: its tag, whatever its case.
pub fn place_id(tag: &str) -> EntryId {
    EntryId::place(stable_hash(&[tag.to_lowercase().as_bytes()]))
}

/// What a scope's count stands at.
#[derive(Clone, Debug, Default)]
struct Scope {
    /// A count or a check of it runs.
    running: bool,
    /// Counted or checked since skwir started, under what walks left out
    /// and what notes were read then (`index::Under`): what the index says
    /// of it holds while they are the same.
    done: Option<crate::index::Under>,
    /// A plan changed something under it while its count ran: what the
    /// count read before may be older than what the index learned from
    /// the plan, so it is checked again once the count ends (cheaply: by
    /// change times).
    touched: bool,
}

/// What every open tag location shares: the index, the counts under way,
/// and the tags made that no file has yet.
pub struct Places {
    index: Arc<TagIndex>,
    app: Weak<App>,
    lifetime: CancelToken,
    open: Mutex<Vec<Weak<Open>>>,
    scopes: Mutex<HashMap<PathBuf, Scope>>,
    /// Tags made here (`tags.new`), with the folder they were made in.
    drafts: Mutex<Vec<(PathBuf, String)>>,
    /// The index was found full once: said once.
    told_full: std::sync::atomic::AtomicBool,
}

impl Places {
    pub fn new(index: Arc<TagIndex>, app: &App, lifetime: CancelToken) -> Arc<Self> {
        Arc::new(Places {
            index,
            app: app.weak(),
            lifetime,
            open: Mutex::new(Vec::new()),
            scopes: Mutex::new(HashMap::new()),
            drafts: Mutex::new(Vec::new()),
            told_full: std::sync::atomic::AtomicBool::new(false),
        })
    }

    /// The index changed: every open tag location lists again.
    pub fn touch(self: &Arc<Self>) {
        self.relist(None);
    }

    /// A plan changed `paths`: a count running over one of them is checked
    /// again once it ends (`Scope::touched`).
    pub fn changed(&self, paths: &[&Path]) {
        for (root, scope) in self.scopes.lock().iter_mut() {
            if scope.running && paths.iter().any(|p| p.starts_with(root)) {
                scope.touched = true;
            }
        }
    }

    /// List again the open tag locations of `root` (all with `None`), each
    /// on a worker, once for changes close together.
    fn relist(self: &Arc<Self>, root: Option<&Path>) {
        let open: Vec<Arc<Open>> = {
            let mut open = self.open.lock();
            open.retain(|o| o.strong_count() > 0);
            open.iter().filter_map(Weak::upgrade).collect()
        };
        for location in open {
            if root.is_none_or(|r| location.root == r) {
                location.relist_soon();
            }
        }
    }

    /// Count `root`'s tags unless counted since skwir started, or checked
    /// what changed when a count covers it; `again` checks anew.
    fn ensure(self: &Arc<Self>, root: &Path, again: bool) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        // Another list of folders left out, or other stores read: counted
        // again.
        let now = self.index.under();
        {
            let mut scopes = self.scopes.lock();
            let scope = scopes.entry(root.to_path_buf()).or_default();
            if scope.running || (scope.done == Some(now) && !again) {
                return;
            }
            scope.running = true;
        }
        let (this, root) = (Arc::clone(self), root.to_path_buf());
        // Its folder may be a remote's: its count reads there, in its lane.
        app.scheduler.spawn_reading(
            reach::Reads::path(&root),
            Priority::Normal,
            "tags.count",
            self.lifetime.child(),
            move || {
                let Some(app) = this.app.upgrade() else {
                    return;
                };
                // What walks leave out and what notes are read, taken once
                // before the coverage (which the index drops when either
                // changed): the count is of them.
                let rule = app.left_out();
                let under = this.index.under();
                let last = this.index.covering(&root);
                let covered = last.as_ref().map(Covered::since);
                // What a names index's journal says changed since the last
                // count, where it is every change: read instead of a walk
                // (ADR-150, D4). Its mark, taken now, is the next count's.
                let followed =
                    crate::count::follow(&app, &root, last.as_ref(), &this.lifetime);
                let result = match (&last, followed.as_ref().and_then(|f| f.journal.as_ref())) {
                    (Some(last), Some(journal)) => crate::count::run_followed(
                        &app,
                        &this.index,
                        &root,
                        &rule,
                        last,
                        journal,
                        &this.lifetime,
                    ),
                    _ => crate::count::run_ruled(
                        &app,
                        &this.index,
                        &root,
                        &rule,
                        covered,
                        &this.lifetime,
                    ),
                };
                // What walks leave out changed while it counted: what it read
                // is not what they leave out now (a folder no longer left
                // out was never entered, and a journal from its mark would
                // never name it), so it covers nothing and is counted again.
                let mut ruled = app.left_out().fingerprint() == rule.fingerprint();
                // `None`: cancelled, nothing ended.
                let ended = match result {
                    Ok(Some((since, dirs, counted))) => {
                        tracing::debug!(
                            checked = covered.is_some(),
                            journal = followed.as_ref().is_some_and(|f| f.journal.is_some()),
                            folders = counted.folders,
                            read = counted.read,
                            left_out = counted.left_out,
                            ruled,
                            root = %root.display(),
                            "tags: counted for a tag location"
                        );
                        if ruled {
                            ruled = this.index.cover(
                                &root,
                                since,
                                &dirs,
                                followed.map(|f| f.mark),
                                under,
                            );
                        }
                        true
                    }
                    Ok(None) => false,
                    Err(error) => {
                        tracing::debug!("tags: a tag location's count: {error:#}");
                        true
                    }
                };
                // Whatever the end, the scope no longer counts: one left
                // `running` would never be counted again this run.
                let again = this.scopes.lock().get_mut(&root).is_some_and(|scope| {
                    scope.running = false;
                    if ended {
                        scope.done = Some(under);
                    }
                    std::mem::take(&mut scope.touched) || !ruled
                });
                if !ended {
                    return;
                }
                if again {
                    this.ensure(&root, true);
                }
                if this.index.is_full()
                    && !this
                        .told_full
                        .swap(true, std::sync::atomic::Ordering::Relaxed)
                {
                    app.notify_about_setting(
                        skwir_core::app::NotifyLevel::Warning,
                        words!(
                            tags_index_full = "Some tagged files are left out of the tags: the room Skwir gives them is full",
                            note = "A notice with a button to the setting Room for tagged files."
                        ),
                        crate::index::LIMIT_SETTING,
                    );
                }
                this.relist(Some(&root));
                app.wake();
            },
        );
    }

    /// Whether `root`'s tags were counted or checked since skwir
    /// started: what the index says of them holds. A tag location of it
    /// is complete then; until, it shows what the index knew, checking.
    fn done(&self, root: &Path) -> bool {
        let under = self.index.under();
        self.scopes
            .lock()
            .get(root)
            .is_some_and(|s| s.done == Some(under))
    }

    /// `tags.counted`: whether `root`'s tags are being counted, and as of
    /// when a count covers them.
    pub fn counted(&self, root: &Path) -> serde_json::Value {
        let scope = self.scopes.lock().get(root).cloned().unwrap_or_default();
        let since = self
            .index
            .covering(root)
            .and_then(|c| c.since().duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        serde_json::json!({
            "root": PathArg::from(root),
            "counting": scope.running,
            "counted": since,
            "partial": self.index.is_full(),
        })
    }

    /// A tag made in `root`'s tags (`tags.new`), shown until a file has it.
    pub fn draft(self: &Arc<Self>, root: &Path, tag: &str) {
        {
            let mut drafts = self.drafts.lock();
            if !drafts
                .iter()
                .any(|(r, t)| r.as_path() == root && same_tag(t, tag))
            {
                drafts.push((root.to_path_buf(), tag.to_owned()));
            }
        }
        self.relist(Some(root));
    }

    /// The tagged files under `root` within `address`'s tag (every one
    /// at the top). Reads the index: on a worker.
    pub fn tagged(&self, address: &Address, root: &Path) -> Vec<Tagged> {
        self.index
            .files_under(root, address.tag.as_deref())
            .into_iter()
            .map(|(path, tags)| Tagged { path, tags })
            .collect()
    }

    fn drafts_of(&self, root: &Path) -> Vec<String> {
        self.drafts
            .lock()
            .iter()
            .filter(|(r, _)| r.as_path() == root)
            .map(|(_, t)| t.clone())
            .collect()
    }

    /// Drafts that a file now has are tags: no longer drafts.
    fn forget_given(&self, root: &Path, given: &[(String, usize)]) {
        self.drafts.lock().retain(|(r, t)| {
            r.as_path() != root || !given.iter().any(|(g, n)| *n > 0 && same_tag(g, t))
        });
    }
}

/// A tag's place as it was sent: its tag, what it is drawn as where that is
/// not its own name, its files and its pictures.
type Listed = (String, Option<String>, usize, Vec<PathBuf>);

/// What an open tag location sent: its places and files, by identity,
/// each file with the tags the index knew it by.
#[derive(Default)]
struct Sent {
    /// Each place's tag, what it is drawn as, files and pictures, as sent.
    places: HashMap<EntryId, Listed>,
    /// Each place's tile, as sent (`keys::PLACE_PICTURES`).
    tiles: HashMap<EntryId, Value>,
    files: HashMap<EntryId, PathBuf>,
    tags: HashMap<EntryId, Vec<String>>,
    /// Every file it ever sent: one sent again (its tag given back) is
    /// read at once, as views may have asked already. So a hydration's
    /// answer left out behind the relist's stat of a file it sends again
    /// (`newest`), which reads no more than its identity, is read again.
    ever: HashSet<EntryId>,
    /// Of two reads of a file (a hydration's, a relist's stat of a file
    /// it sends), the one begun later stands, whichever is told last: a
    /// hydration held while a plan renamed its file and the undo named it
    /// back never takes out its row, nor shows tags older than a later
    /// hydration's (AGENTS.md, "Watchers act on changes").
    newest: Newest<EntryId>,
    complete: bool,
}

impl Sent {
    /// Whether what a hydration's read of `id`, asked `at` its path, found
    /// is applied, its ticket `ticket`: the file is listed there still (a
    /// file its tag was taken off since is not told again), and no read of
    /// it begun later was applied.
    fn stands(&mut self, id: EntryId, at: Option<&Path>, ticket: u64) -> bool {
        at.is_some_and(|at| self.files.get(&id).is_some_and(|p| p == at))
            && self.newest.applies(&id, ticket)
    }
}

/// What a hydration sends at least at a time as it reads folders (as
/// `fs::hydrate_paths` does): a tag's files are from many folders, a few
/// each.
const SENT_EVERY: usize = 256;

/// Its relisting: one at a time, again once if asked meanwhile.
#[derive(Default)]
struct Relisting {
    running: bool,
    again: bool,
}

/// One open tag location.
pub struct Open {
    location: Location,
    address: Address,
    root: PathBuf,
    rx: Receiver<ListingEvent>,
    sink: EventSink,
    ctx: OpenContext,
    places: Arc<Places>,
    sent: Mutex<Sent>,
    /// The tickets of its reads (`Sent::newest`).
    tickets: Tickets,
    relisting: Mutex<Relisting>,
    me: Weak<Open>,
}

impl Open {
    /// List again on a worker, unless a relisting runs: then once more
    /// after it.
    fn relist_soon(&self) {
        {
            let mut r = self.relisting.lock();
            if r.running {
                r.again = true;
                return;
            }
            r.running = true;
        }
        let Some(me) = self.me.upgrade() else { return };
        // It stats what it lists, in its folder's lane: the index answers
        // nothing of a network mount below it (`TagIndex::files_under`).
        self.ctx.scheduler.spawn_reading(
            reach::Reads::path(&self.root),
            Priority::Visible,
            "tags.location",
            self.ctx.cancel.child(),
            move || {
                // However the relisting ends, a panic included, it ends:
                // else the location would never list again.
                struct Ended<'a>(&'a Open);
                impl Drop for Ended<'_> {
                    fn drop(&mut self) {
                        self.0.relisting.lock().running = false;
                    }
                }
                let _ended = Ended(&me);
                loop {
                    me.relist();
                    let mut r = me.relisting.lock();
                    if !r.again || me.ctx.cancel.is_cancelled() {
                        return;
                    }
                    r.again = false;
                }
            },
        );
    }

    /// What the index says it holds now, sent as what changed since the
    /// last time. Reads the index: on a worker.
    fn relist(&self) {
        let index = &self.places.index;
        // Asked before the index is read: a relisting that read it before
        // the count ended never says the listing complete with what it
        // read, which the next one, the count's, completes (a Mac's run,
        // 2026-12-03: complete without its places).
        let counted = self.places.done(&self.root);
        let tagged = self.places.tagged(&self.address, &self.root);
        let drafts = self.places.drafts_of(&self.root);
        let contents = contents(&self.address, &tagged, &drafts);
        self.places.forget_given(&self.root, &contents.places);
        if self.ctx.cancel.is_cancelled() {
            return;
        }
        // Its stats are a read, counted until what they found is applied
        // (`Sent::newest`): what a hydration begun before them read of a
        // file is left out once they sent it again. Dropped last, the lock
        // free.
        let reading = Reading::begin(&self.sent, |sent| &mut sent.newest, &self.tickets);
        // The files not sent yet, identified by a stat outside the lock,
        // each with its stat's ticket.
        let known: HashSet<PathBuf> = self.sent.lock().files.values().cloned().collect();
        let mut new_files: Vec<(PathBuf, Entry, u64)> = Vec::new();
        let mut gone_paths: Vec<PathBuf> = Vec::new();
        // Each folder asked once whether it is hidden (Windows' mark).
        let mut marked = HashMap::new();
        for path in contents.files.iter().filter(|p| !known.contains(*p)) {
            let ticket = self.tickets.take();
            match entry_at(path) {
                Some(mut entry) => {
                    // Hidden as the folder it is in, below the place's
                    // own: shown as a search without hidden files finds it.
                    entry.in_hidden_folder =
                        skwir_core::fs::hidden::below(path, &self.root, &mut marked);
                    new_files.push((path.clone(), entry, ticket));
                }
                None => gone_paths.push(path.clone()),
            }
        }
        if !gone_paths.is_empty() {
            // Gone since the index learned them.
            index.learn(gone_paths.into_iter().map(|p| (p, Vec::new())).collect());
        }
        let provenance = Provenance::Plugin {
            name: crate::ID.into(),
        };
        // A category holding one tag at a time is a field.
        let fields = self
            .places
            .app
            .upgrade()
            .map(|app| crate::fields::exclusive(&app))
            .unwrap_or_default();
        // The places whose pictures changed: those stat-ed for their tiles,
        // outside the lock.
        let tiles: HashMap<EntryId, Value> = {
            let before: HashMap<EntryId, Vec<PathBuf>> = self
                .sent
                .lock()
                .places
                .iter()
                .map(|(id, (.., pictures))| (*id, pictures.clone()))
                .collect();
            contents
                .places
                .iter()
                .zip(&contents.pictures)
                .filter(|((tag, _), pictures)| {
                    !pictures.is_empty() && before.get(&place_id(tag)) != Some(*pictures)
                })
                .map(|((tag, _), pictures)| (place_id(tag), tile_of(pictures)))
                .collect()
        };
        let wanted: HashSet<&PathBuf> = contents.files.iter().collect();
        let mut sent = self.sent.lock();
        let mut added: Vec<Entry> = Vec::new();
        let mut removed: Vec<EntryId> = Vec::new();
        // Places: new, gone, or counting another number of files, or
        // showing other pictures.
        let mut places_now: HashMap<EntryId, Listed> = HashMap::new();
        let names: Vec<&str> = contents.places.iter().map(|(t, _)| t.as_str()).collect();
        let labels = skwir_core::tag_labels::drawn_among(&names);
        for (((tag, files), pictures), drawn) in
            contents.places.iter().zip(&contents.pictures).zip(labels)
        {
            let id = place_id(tag);
            // By its label (ADR-175), where it is not by its own name.
            let label = Some(drawn.in_line()).filter(|label| label != tag_leaf(tag));
            let now = (tag.clone(), label.clone(), *files, pictures.clone());
            let same = sent.places.get(&id) == Some(&now);
            places_now.insert(id, now);
            if same {
                continue;
            }
            let mut entry = Entry::new(id, tag_leaf(tag), EntryKind::Directory);
            entry
                .metadata
                .set(keys::FILES, Value::UInt(*files as u64), provenance.clone());
            entry.metadata.set(
                keys::PLACE_TAG,
                Value::Text(tag.as_str().into()),
                provenance.clone(),
            );
            if let Some(label) = label {
                entry.metadata.set(
                    keys::PLACE_LABEL,
                    Value::Text(label.into()),
                    provenance.clone(),
                );
            }
            // A value of the row, said as it is listed.
            let kind = if fields.iter().any(|f| same_tag(f, tag)) {
                words!(
                    tags_kind_field = "Field",
                    note = "What a category of tags holding one tag at a time is, in the Type column of a tag's place."
                )
            } else {
                words!(
                    tags_kind_tag = "Tag",
                    note = "What a tag is, in the Type column of a tag's place."
                )
            };
            entry.metadata.set(
                keys::PLACE_KIND,
                Value::Text(kind.say_plain().into()),
                provenance.clone(),
            );
            // Pictures unchanged: the tile sent with them.
            let tile = tiles.get(&id).or_else(|| sent.tiles.get(&id)).cloned();
            if let Some(tile) = tile.filter(|_| !pictures.is_empty()) {
                entry
                    .metadata
                    .set(keys::PLACE_PICTURES, tile, provenance.clone());
            }
            added.push(entry);
        }
        removed.extend(
            sent.places
                .keys()
                .filter(|id| !places_now.contains_key(id))
                .copied(),
        );
        sent.tiles.retain(|id, _| places_now.contains_key(id));
        sent.tiles.extend(tiles);
        sent.places = places_now;
        // Files: those no longer listed go, the new ones come.
        let gone: Vec<EntryId> = sent
            .files
            .iter()
            .filter(|(_, path)| !wanted.contains(path))
            .map(|(id, _)| *id)
            .collect();
        for id in &gone {
            sent.files.remove(id);
            sent.tags.remove(id);
        }
        removed.extend(gone);
        let mut again: Vec<EntryId> = Vec::new();
        for (path, entry, ticket) in new_files {
            // Sent already, or a read of it begun later was applied: that
            // stands.
            if sent.files.contains_key(&entry.id) || !sent.newest.applies(&entry.id, ticket) {
                continue;
            }
            if !sent.ever.insert(entry.id) {
                again.push(entry.id);
            }
            sent.files.insert(entry.id, path);
            added.push(entry);
        }
        // Files listed whose tags changed since: read again, so their rows
        // show what they have now.
        let tags_of: HashMap<&PathBuf, &Vec<String>> =
            tagged.iter().map(|t| (&t.path, &t.tags)).collect();
        let mut changed: Vec<EntryId> = Vec::new();
        let files: Vec<(EntryId, PathBuf)> = sent
            .files
            .iter()
            .map(|(id, path)| (*id, path.clone()))
            .collect();
        for (id, path) in files {
            let Some(now) = tags_of.get(&path) else {
                continue;
            };
            match sent.tags.insert(id, (*now).clone()) {
                Some(before) if before != **now => changed.push(id),
                _ => {}
            }
        }
        if !removed.is_empty() {
            self.sink.send(ListingEvent::Removed(removed));
        }
        if !added.is_empty() {
            self.sink.send(ListingEvent::Added(added));
        }
        if !sent.complete && counted {
            sent.complete = true;
            self.sink.send(ListingEvent::Complete);
        }
        drop(sent);
        drop(reading);
        // Sent again, a file is read again: its stat said no more than its
        // identity, and a hydration's answer left out behind it said more.
        changed.extend(again);
        if !changed.is_empty() {
            self.hydrate(&changed, Priority::Visible);
        }
    }

    /// A hydration's job: `items` stat-ed and filled by the metadata
    /// providers, each stat taking a ticket just before it reads, what
    /// they found applied as it comes, some folders at a time (`apply`).
    /// Counted as a read until its last answer is applied. Worker-only:
    /// this is I/O, in the lane of the items' paths.
    fn hydrate_job(&self, items: &[(EntryId, PathBuf)], cancel: &CancelToken) {
        // The path each id was asked at, which its answer is of.
        let asked: HashMap<EntryId, &Path> = items
            .iter()
            .map(|(id, path)| (*id, path.as_path()))
            .collect();
        // Dropped last, after what it sends, the lock free.
        let _reading = Reading::begin(&self.sent, |sent| &mut sent.newest, &self.tickets);
        // What a stat does not say: the folder it is in hidden below the
        // place's own, each folder asked once.
        let mut marked = HashMap::new();
        let mut read = Read::default();
        let whole = skwir_core::fs::read_paths_newest(
            items,
            &self.ctx.metadata,
            cancel,
            &self.tickets,
            |mut folder| {
                // One folder's at a time.
                let dir = folder
                    .found
                    .first()
                    .and_then(|(e, _)| asked.get(&e.id))
                    .and_then(|path| path.parent());
                if let Some(dir) = dir {
                    let hidden = dir != self.root
                        && skwir_core::fs::hidden::within(dir, &self.root, &mut marked);
                    for (entry, _) in &mut folder.found {
                        entry.in_hidden_folder = hidden;
                    }
                }
                read.found.append(&mut folder.found);
                read.gone.append(&mut folder.gone);
                read.unread.append(&mut folder.unread);
                if read.found.len() >= SENT_EVERY && !cancel.is_cancelled() {
                    self.apply(std::mem::take(&mut read), &asked);
                }
            },
        );
        // Cancelled: nothing more is sent.
        if whole {
            self.apply(read, &asked);
        }
    }

    /// What a hydration read (`asked`: the path each id was read at),
    /// applied under the lock relists send under and sent there, so events
    /// leave in the order decided: only what stands (`Sent::stands`). What
    /// is gone is forgotten, so a relist that finds it again sends it
    /// again: kept, the file named back after a rename would be known, and
    /// never listed again.
    fn apply(&self, read: Read, asked: &HashMap<EntryId, &Path>) {
        let mut sent = self.sent.lock();
        let updated: Vec<Entry> = read
            .found
            .into_iter()
            .filter_map(|(e, ticket)| {
                sent.stands(e.id, asked.get(&e.id).copied(), ticket)
                    .then_some(e)
            })
            .collect();
        let gone: Vec<EntryId> = read
            .gone
            .into_iter()
            .filter_map(|(id, ticket)| {
                sent.stands(id, asked.get(&id).copied(), ticket)
                    .then_some(id)
            })
            .collect();
        for id in &gone {
            sent.files.remove(id);
            sent.tags.remove(id);
        }
        let unread: Vec<EntryId> = read
            .unread
            .into_iter()
            .filter_map(|(id, ticket)| {
                sent.stands(id, asked.get(&id).copied(), ticket)
                    .then_some(id)
            })
            .collect();
        if !updated.is_empty() {
            self.sink.send(ListingEvent::Updated(updated));
        }
        if !gone.is_empty() {
            self.sink.send(ListingEvent::Removed(gone));
        }
        if !unread.is_empty() {
            self.sink.send(ListingEvent::Unreadable(unread));
        }
    }
}

impl OpenLocation for Open {
    fn location(&self) -> &Location {
        &self.location
    }

    fn events(&self) -> &Receiver<ListingEvent> {
        &self.rx
    }

    fn hydrate(&self, ids: &[EntryId], priority: Priority) {
        let items: Vec<(EntryId, PathBuf)> = {
            let sent = self.sent.lock();
            ids.iter()
                .filter_map(|id| sent.files.get(id).map(|p| (*id, p.clone())))
                .collect()
        };
        if items.is_empty() {
            return;
        }
        let Some(me) = self.me.upgrade() else { return };
        // A job for each slice, side by side on the workers, each remote's
        // in its lane, a link on the way followed (a tag's files are from
        // anywhere under its folder), by its path: an id is the file's
        // own, a link's itself, never what reading it reaches.
        let (scheduler, lifetime) = (self.ctx.scheduler.clone(), self.ctx.cancel.clone());
        self.ctx.scheduler.split_reading(
            items,
            |(_, path)| (path.as_path(), None),
            lifetime.child(),
            move |lane, items| {
                for items in items.chunks(skwir_core::fs::HYDRATE_JOB) {
                    let items = items.to_vec();
                    let me = Arc::clone(&me);
                    let cancel = lifetime.child();
                    scheduler.spawn_in(
                        lane,
                        priority,
                        "tags.location.stat",
                        cancel.clone(),
                        move || me.hydrate_job(&items, &cancel),
                    );
                }
            },
        );
    }

    fn path_of(&self, id: EntryId) -> Option<PathBuf> {
        self.sent.lock().files.get(&id).cloned()
    }

    fn location_of(&self, id: EntryId) -> Option<Location> {
        let sent = self.sent.lock();
        let (tag, ..) = sent.places.get(&id)?;
        Some(self.address.at(Some(tag.clone())).location())
    }

    /// F5: what changed since the last count is read again.
    fn refresh(&self) {
        self.places.ensure(&self.root, true);
        self.relist_soon();
    }

    fn close(&self) {
        self.ctx.cancel.cancel();
    }
}

/// The provider of `tags:` locations.
pub struct Provider {
    pub places: Arc<Places>,
}

impl Provider {
    /// The tags within `location`'s, each by its own name (the last part
    /// of its full name) and where it leads, in the order of their names:
    /// what `places` lists and the address completes, the name as data.
    fn tags_within(&self, location: &Location) -> Vec<(String, Location)> {
        let address = Address::parse(&location.rest);
        let Some(root) = address.root() else {
            return Vec::new();
        };
        let found = self.places.index.files_under(&root, address.tag.as_deref());
        let tagged: Vec<Tagged> = found
            .into_iter()
            .map(|(path, tags)| Tagged { path, tags })
            .collect();
        let mut places = contents(&address, &tagged, &self.places.drafts_of(&root)).places;
        places.sort_by_cached_key(|(tag, _)| {
            skwir_core::collate::sort_key(std::ffi::OsStr::new(tag_leaf(tag)))
        });
        places
            .into_iter()
            .map(|(tag, _)| {
                let leaf = tag_leaf(&tag).to_owned();
                (leaf, address.at(Some(tag)).location())
            })
            .collect()
    }
}

impl LocationProvider for Provider {
    fn scheme(&self) -> &str {
        SCHEME
    }

    fn open(&self, location: &Location, ctx: OpenContext) -> anyhow::Result<Arc<dyn OpenLocation>> {
        let address = Address::parse(&location.rest);
        let root = address.root().ok_or_else(|| {
            anyhow::Error::from(words!(
                tags_no_home_to_find = "no home folder to find tags in"
            ))
        })?;
        let (sink, rx) = ctx.channel();
        let open = Arc::new_cyclic(|me| Open {
            location: location.clone(),
            address,
            root: root.clone(),
            rx,
            sink,
            ctx,
            places: Arc::clone(&self.places),
            sent: Mutex::new(Sent::default()),
            tickets: Tickets::default(),
            relisting: Mutex::new(Relisting::default()),
            me: me.clone(),
        });
        self.places.open.lock().push(Arc::downgrade(&open));
        open.relist_soon();
        self.places.ensure(&root, false);
        Ok(open)
    }

    fn title(&self, location: &Location) -> Option<Words> {
        let address = Address::parse(&location.rest);
        Some(match &address.tag {
            Some(tag) => Words::tag(tag.as_str()),
            None => tags_title(),
        })
    }

    fn trail(&self, location: &Location) -> Option<Trail> {
        Some(Address::parse(&location.rest).trail())
    }

    fn icon(&self, _location: &Location) -> Option<&'static str> {
        Some("tag")
    }

    fn empty_state(&self, location: &Location) -> Option<EmptyState> {
        Some(Address::parse(&location.rest).empty_state())
    }

    fn places(&self, location: &Location) -> Vec<Crumb> {
        self.tags_within(location)
            .into_iter()
            .map(|(leaf, location)| {
                let tag = Address::parse(&location.rest).tag.unwrap_or_default();
                Crumb::entry(leaf, location).of_tag(TagRef::of(&tag))
            })
            .collect()
    }

    fn verbs(&self, location: &Location) -> Verbs {
        Address::parse(&location.rest).verbs()
    }

    fn tags_shown(&self, location: &Location) -> Vec<String> {
        Address::parse(&location.rest).tags_shown()
    }

    /// Every tag's place is a scope, the top too (ADR-108): words filter
    /// what it lists, its tags and its files, or with its sub-tags every
    /// file within it (`depths`).
    fn searchable(&self, _location: &Location) -> bool {
        true
    }

    /// A tag's place holds the files tagged with it exactly and the tags
    /// within it; with its sub-tags (`deep`, Include Sub-Tags), every file
    /// within it too: the address field's two depths (ADR-108). The top
    /// holds the tags; with them, every tagged file. The location asked is
    /// one of them as it is written (`/Places/France/` too), the other as
    /// an address writes it: another spelling of the place shares one.
    fn depths(&self, location: &Location) -> Option<skwir_core::location::Depths> {
        let address = Address::parse(&location.rest);
        let (here_label, below_label) = if address.tag.is_some() {
            (
                words!(
                    tags_depth_here = "This tag",
                    note = "Of the address field's two depths in a tag's place: the files tagged with it exactly."
                ),
                words!(
                    tags_depth_below = "With sub-tags",
                    note = "Of the address field's two depths in a tag's place: every file within it, the tags within it included."
                ),
            )
        } else {
            (
                words!(
                    tags_depth_top_here = "These tags",
                    note = "Of the address field's two depths in the place of every tag: the tags."
                ),
                words!(
                    tags_depth_top_below = "Every tagged file",
                    note = "Of the address field's two depths in the place of every tag: every file that has one."
                ),
            )
        };
        let other = Address {
            deep: !address.deep,
            ..address.clone()
        }
        .location();
        let (here, below) = if address.deep {
            (other, location.clone())
        } else {
            (location.clone(), other)
        };
        Some(skwir_core::location::Depths {
            here,
            below,
            here_label,
            below_label,
        })
    }

    /// A folder's tags, first in its menu of what it holds, as its trail
    /// goes on into them (`Photos › Tags`): as deep as the trail shown has
    /// them, when it goes on into them.
    fn places_of(&self, folder: &Path, along: Option<&Location>) -> Vec<Crumb> {
        let plain = Address::of_folder(folder);
        let tags = along
            .filter(|along| &*along.scheme == SCHEME)
            .map(|along| Address::parse(&along.rest))
            .filter(|shown| shown.tag.is_none() && shown.scope == plain.scope)
            .unwrap_or(plain);
        vec![Crumb::new(tags_title(), tags.location())]
    }

    /// A tag's tags, for the name typed after it (`tags:/Places/Fr`): what
    /// `places` lists of the tag before it, in its folder as the text says.
    fn complete(&self, rest: &str) -> Option<Completions> {
        let (range, parent) = completing(rest);
        let items = self
            .tags_within(&Address::parse(&parent).location())
            .into_iter()
            .map(|(leaf, location)| Completion {
                text: escape(leaf.as_bytes()),
                label: leaf,
                location,
                inside: Some('/'),
            })
            .collect();
        Some(Completions {
            typed: String::from_utf8_lossy(&unescape(&rest[range.clone()])).into_owned(),
            range,
            items,
        })
    }
}

/// Where in a tag location's text the name being typed is (the last of
/// its tag's, before what narrows it), and the text of the tag it is in.
fn completing(rest: &str) -> (std::ops::Range<usize>, String) {
    let end = rest.find('?').unwrap_or(rest.len());
    let start = rest[..end].rfind('/').map_or(0, |slash| slash + 1);
    (start..end, format!("{}{}", &rest[..start], &rest[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, tags: &[&str]) -> Tagged {
        Tagged {
            path: PathBuf::from(path),
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        }
    }

    fn at(tag: Option<&str>) -> Address {
        Address {
            tag: tag.map(str::to_owned),
            ..Address::default()
        }
    }

    /// A name's type is asked once per suffix, as a name of it says: its
    /// last extension, or the compound suffix it ends with.
    #[test]
    fn types_are_asked_once_per_extension() {
        let mut types = Types::default();
        for i in 0..1_000 {
            assert!(types.is_picture(Path::new(&format!("/p/IMG_{i:04}.jpg"))));
        }
        assert!(!types.is_picture(Path::new("/p/notes.txt")));
        assert!(!types.is_picture(Path::new("/p/Makefile")), "asked whole");
        assert_eq!(types.types.len(), 2, "jpg and txt");
        // As a search's filter types it (the query plugin's `lang::Types`).
        #[cfg(target_os = "linux")]
        assert_eq!(
            types
                .of(Path::new("a.TAR.GZ"))
                .as_ref()
                .map(skwir_platform::mime::Mime::as_str),
            Some("application/x-compressed-tar")
        );
        for name in [
            "a.jpg", "b.png", "c.txt", "Makefile", "d.tar.gz", "e.gz", "f.TAR.XZ",
        ] {
            assert_eq!(
                types.of(Path::new(name)),
                skwir_platform::mime::by_name(std::ffi::OsStr::new(name)),
                "{name}"
            );
        }
    }

    #[test]
    fn a_tag_location_says_its_tag_of_every_file() {
        let address = Address::parse("/Places/France?with=family&without=old&deep");
        assert_eq!(
            address.tags_shown(),
            ["Places/France"],
            "another tag is the lens's"
        );
        assert!(Address::parse("/").tags_shown().is_empty(), "every tag");
    }

    // Unix's paths.
    #[cfg(unix)]
    #[test]
    fn the_name_completed_is_the_last_of_the_tag_and_what_narrows_it_stays() {
        assert_eq!(completing(""), (0..0, String::new()));
        assert_eq!(completing("/Pla"), (1..4, "/".to_owned()));
        assert_eq!(completing("/Places/Fr"), (8..10, "/Places/".to_owned()));
        assert_eq!(
            completing("/Places/Fr?in=/srv/photos&with=family"),
            (8..10, "/Places/?in=/srv/photos&with=family".to_owned())
        );
        let (_, parent) = completing("/Places/Fr?in=/srv/photos");
        let parent = Address::parse(&parent);
        assert_eq!(parent.tag.as_deref(), Some("Places"));
        assert_eq!(parent.scope, Some(PathBuf::from("/srv/photos")));
    }

    // Unix's paths.
    #[cfg(unix)]
    #[test]
    fn a_tag_exported_is_a_folder_of_its_files_and_one_per_tag_within() {
        let files = [
            file("/p/a/one.jpg", &["Places/France"]),
            file("/p/b/one.jpg", &["Places/France"]),
            file("/p/paris.jpg", &["Places/France/Paris"]),
            file("/p/tokyo.jpg", &["Places/Japan"]),
        ];
        let out = export(&at(Some("Places/France")), &files, Path::new("/out"), |p| {
            p == Path::new("/out/France")
        })
        .unwrap();
        assert_eq!(
            out.folders,
            [
                PathBuf::from("/out/France (2)"),
                PathBuf::from("/out/France (2)/Paris")
            ],
            "a name taken gets another"
        );
        let names: Vec<(String, String)> = out
            .copies
            .iter()
            .map(|(from, to, name)| {
                (
                    from.display().to_string(),
                    to.join(name).display().to_string(),
                )
            })
            .collect();
        assert_eq!(
            names,
            [
                (
                    "/p/a/one.jpg".to_owned(),
                    "/out/France (2)/one.jpg".to_owned()
                ),
                (
                    "/p/b/one.jpg".to_owned(),
                    "/out/France (2)/one (2).jpg".to_owned()
                ),
                (
                    "/p/paris.jpg".to_owned(),
                    "/out/France (2)/Paris/paris.jpg".to_owned()
                ),
            ]
        );
        assert!(export(&at(None), &files, Path::new("/out"), |_| false).is_none());

        // A tag of dots names no folder above, nor the one it is in.
        let files = [
            file("/p/up.jpg", &["Odd/.."]),
            file("/p/here.jpg", &["Odd/."]),
            file("/p/it's.jpg", &["Odd"]),
        ];
        let out = export(&at(Some("Odd")), &files, Path::new("/out"), |_| false).unwrap();
        let mut folders = out.folders.clone();
        folders.sort();
        assert_eq!(
            folders,
            [
                PathBuf::from("/out/Odd"),
                PathBuf::from("/out/Odd/_."),
                PathBuf::from("/out/Odd/_.."),
            ]
        );
        assert!(
            out.copies
                .iter()
                .all(|(_, to, _)| to.starts_with("/out/Odd")),
            "{:?}",
            out.copies
        );
        assert_eq!(folder_named("a/b"), "a_b");
    }

    /// On Windows a tag names a folder it takes: a time, a question, a
    /// device's name, a name ending in a dot.
    #[cfg(windows)]
    #[test]
    fn a_tag_names_a_folder_windows_takes() {
        for (leaf, named) in [
            ("10:30", "10_30"),
            ("a?b", "a_b"),
            ("CON", "_CON"),
            ("lpt1.log", "_lpt1.log"),
            ("ends.", "ends._"),
            ("ends ", "ends _"),
            ("été", "été"),
        ] {
            assert_eq!(folder_named(leaf), named, "{leaf}");
            assert!(skwir_core::op::valid_file_name(std::ffi::OsStr::new(named)).is_ok());
        }
    }

    /// Empty, the top of a folder's tags says no file there has one, a
    /// tag how to give it; what a lens hides, the pane says.
    #[test]
    fn an_empty_tag_location_says_why() {
        let said = |text: &str| Address::parse(text).empty_state().title.english();
        assert_eq!(said("/"), "No file here has a tag");
        assert_eq!(said("/Places/France"), "No file here has this tag");
        assert_eq!(said("/Places?with=family"), "No file here has this tag");
    }

    // Unix's paths.
    #[cfg(unix)]
    #[test]
    fn an_address_reads_back_what_it_wrote() {
        let address = Address {
            tag: Some("Places/Été & co?".into()),
            scope: Some("/media/stick/Photos 100%".into()),
            deep: true,
        };
        let text = address.text();
        assert!(text.starts_with("/Places/Été %26 co%3F?in=/media/stick/Photos 100%25"));
        assert_eq!(Address::parse(&text), address);
        assert_eq!(
            Address::parse("/ Places / France /?with=Family&kind=image&bogus"),
            Address {
                tag: Some("Places/France".into()),
                ..Address::default()
            },
            "a tag cleaned; what narrowed it once is the pane's lens"
        );
        assert_eq!(Address::parse("/").tag, None);
        if let Some(home) = std::env::home_dir() {
            let given = format!("/x?in={}", home.display());
            assert_eq!(
                Address::parse(&given).scope,
                None,
                "the home folder is the default"
            );
        }
    }

    #[test]
    fn a_tag_lists_its_tags_as_places_and_its_own_files() {
        let files = [
            file("/p/paris.jpg", &["Places/France/Paris", "family"]),
            file("/p/lyon.jpg", &["Places/France/Lyon"]),
            file("/p/france.jpg", &["Places/France", "Places/France/Paris"]),
            file("/p/tokyo.jpg", &["places/Japan"]),
            file("/p/work.txt", &["work"]),
        ];
        let top = contents(&at(None), &files, &[]);
        assert_eq!(
            top.places,
            [
                ("Places".into(), 4),
                ("family".into(), 1),
                ("work".into(), 1)
            ]
        );
        assert!(top.files.is_empty(), "the top lists tags only");

        let places = contents(&at(Some("Places")), &files, &[]);
        assert_eq!(
            places.places,
            [("Places/France".into(), 3), ("places/Japan".into(), 1)],
            "each file once per place, whatever the case"
        );
        assert!(places.files.is_empty(), "no file is tagged Places exactly");

        let france = contents(&at(Some("Places/France")), &files, &[]);
        assert_eq!(
            france.places,
            [
                ("Places/France/Paris".into(), 2),
                ("Places/France/Lyon".into(), 1)
            ]
        );
        assert_eq!(france.files, [PathBuf::from("/p/france.jpg")]);

        let deep = Address {
            deep: true,
            ..at(Some("Places/France"))
        };
        assert_eq!(
            contents(&deep, &files, &[]).files.len(),
            3,
            "everything within"
        );
    }

    /// A tag written by another application with an empty category or a
    /// trailing separator lists as the tag it means, and never cuts a
    /// name inside a character.
    #[test]
    fn a_tag_spelled_loosely_lists_as_the_tag_it_means() {
        let files = [
            file("/p/a.jpg", &["Lieux//Été"]),
            file("/p/b.jpg", &["Lieux/"]),
        ];
        let lieux = contents(&at(Some("Lieux")), &files, &[]);
        assert_eq!(lieux.places, [("Lieux/Été".into(), 1)]);
        assert_eq!(lieux.files, [PathBuf::from("/p/b.jpg")]);
    }

    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_place_shows_a_few_of_its_pictures_the_last_names_first() {
        let files: Vec<Tagged> = (1..=6)
            .map(|n| file(&format!("/p/IMG_{n:04}.jpg"), &["Places/France"]))
            .chain([file("/p/notes.txt", &["Places/France"])])
            .chain([file("/p/z.png", &["Places/Japan"])])
            .collect();
        let c = contents(&at(Some("Places")), &files, &[]);
        let france = c
            .places
            .iter()
            .position(|(t, _)| t == "Places/France")
            .unwrap();
        let names: Vec<String> = c.pictures[france]
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            [
                "IMG_0006.jpg",
                "IMG_0005.jpg",
                "IMG_0004.jpg",
                "IMG_0003.jpg"
            ],
            "four, the last names first, no text file"
        );
        let japan = c
            .places
            .iter()
            .position(|(t, _)| t == "Places/Japan")
            .unwrap();
        assert_eq!(c.pictures[japan].len(), 1);
    }

    #[test]
    fn a_tag_made_and_not_given_shows_where_it_was_made() {
        let files = [file("/p/a.jpg", &["Places/France"])];
        let drafts = vec!["Places/Spain".to_owned(), "Elsewhere".to_owned()];
        let places = contents(&at(Some("Places")), &files, &drafts).places;
        assert_eq!(
            places,
            [("Places/France".into(), 1), ("Places/Spain".into(), 0)]
        );
        let top = contents(&at(None), &files, &drafts).places;
        assert_eq!(top, [("Places".into(), 1), ("Elsewhere".into(), 0)]);
    }

    #[test]
    fn a_folder_s_tags_are_a_place_of_it() {
        let home = std::env::home_dir().unwrap();
        assert_eq!(
            Address::of_folder(&home).location(),
            Location::new(SCHEME, "/"),
            "the home folder's are every tag, as All Tags opens them"
        );
        let photos = home.join("Photos");
        let of = Address::of_folder(&photos);
        assert_eq!(Address::parse(&of.text()), of);
        assert_eq!(of.scope.as_deref(), Some(photos.as_path()));
        assert_eq!(of.tag, None);
        assert_eq!(of.trail().base.as_deref(), Some(photos.as_path()));
    }

    #[test]
    fn its_trail_keeps_how_deep_it_is_and_its_pill_leads_without_it() {
        let address = Address {
            deep: true,
            ..at(Some("Places/France"))
        };
        let trail = address.trail();
        let labels: Vec<String> = trail.crumbs.iter().map(|c| c.label.english()).collect();
        assert_eq!(labels, ["Tags", "Places", "France"]);
        let tags: Vec<Option<TagRef>> = trail.crumbs.iter().map(|c| c.tag.clone()).collect();
        assert_eq!(
            tags,
            [
                None,
                Some(TagRef::of("Places")),
                Some(TagRef::of("Places/France"))
            ],
            "each tag's crumb stands for it, by its full name; Tags for none"
        );
        assert_eq!(
            Address::parse(&trail.crumbs[1].location.rest),
            Address {
                tag: Some("Places".into()),
                ..address.clone()
            },
            "going up keeps how deep it is"
        );
        let pills: Vec<String> = trail.filters.iter().map(|c| c.label.english()).collect();
        assert_eq!(pills, ["With sub-tags"]);
        assert!(!Address::parse(&trail.filters[0].location.rest).deep);
        assert!(trail.toggles[0].on);
        assert_eq!(trail.parent(), Some(trail.crumbs[1].location.clone()));
    }

    /// A tag's place shown, its files read as a pane asks.
    #[cfg(unix)]
    mod reads {
        use super::*;
        use crossbeam_channel::Sender;
        use skwir_core::app::AppConfig;
        use skwir_core::command::Outcome;
        use skwir_core::op::{EntryRef, Plan};
        use skwir_core::workspace::PaneId;
        use std::ffi::{OsStr, OsString};
        use std::time::{Duration, Instant};

        /// A folder where extended attributes work: not `/tmp`, often a
        /// tmpfs.
        fn home_tempdir() -> tempfile::TempDir {
            let base = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
            std::fs::create_dir_all(&base).unwrap();
            tempfile::Builder::new()
                .prefix("tags-place-")
                .tempdir_in(base)
                .unwrap()
        }

        /// A metadata provider holding the batch that names every one of
        /// the names it is armed with (once), after the providers before
        /// it filled it, until let go: a hydration held between its read
        /// and its answer.
        struct Hold {
            armed: Mutex<Option<Vec<OsString>>>,
            held: (Sender<()>, Receiver<()>),
            go: (Sender<()>, Receiver<()>),
        }

        impl Hold {
            fn arm(&self, names: &[&str]) {
                *self.armed.lock() = Some(names.iter().map(OsString::from).collect());
            }

            /// Until a batch is held.
            fn wait(&self) {
                self.held
                    .1
                    .recv_timeout(Duration::from_secs(10))
                    .expect("a batch held");
            }

            fn go(&self) {
                self.go.0.send(()).unwrap();
            }
        }

        impl skwir_core::metadata::MetadataProvider for Hold {
            fn id(&self) -> &'static str {
                "test.hold"
            }

            fn fill(&self, _dir: &Path, entries: &mut [Entry]) {
                let names: HashSet<&OsStr> = entries.iter().map(|e| e.name.as_os_str()).collect();
                let holds = {
                    let mut armed = self.armed.lock();
                    let holds = armed
                        .as_ref()
                        .is_some_and(|want| want.iter().all(|n| names.contains(n.as_os_str())));
                    if holds {
                        *armed = None;
                    }
                    holds
                };
                if holds {
                    self.held.0.send(()).unwrap();
                    // Let go by the test, or by a test failing.
                    let _ = self.go.1.recv_timeout(Duration::from_secs(30));
                }
            }
        }

        /// Pump until `f` holds, for at most a while.
        fn until(app: &App, what: &str, mut f: impl FnMut() -> bool) {
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                app.pump();
                if f() {
                    return;
                }
                assert!(Instant::now() < deadline, "waited for {what}");
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        /// Every job done, and what they sent applied.
        fn settle(app: &App) {
            assert!(app.scheduler.wait_idle_here(Duration::from_secs(10)));
            app.pump();
        }

        fn row(app: &App, pane: PaneId, name: &str) -> Option<Entry> {
            app.workspace
                .read()
                .pane(pane)?
                .listing
                .find_by_name(OsStr::new(name))
                .cloned()
        }

        /// Its tags, in the order of their names.
        fn tags_shown(app: &App, pane: PaneId, name: &str) -> Option<Vec<String>> {
            let mut tags = crate::attrs::tags_of(&row(app, pane, name)?.metadata)?;
            tags.sort();
            Some(tags)
        }

        fn hydrate(app: &App, pane: PaneId, ids: &[EntryId]) {
            app.dispatch(&Invocation::with_args(
                "hydrate",
                &serde_json::json!({ "ids": ids, "pane": pane }),
            ))
            .unwrap();
        }

        /// `names` in `root`, each tagged `red`, and the place of `red`
        /// there shown in a pane, listed whole; the hold registered after
        /// the tags' provider, so it holds what that read.
        fn shown(tmp: &Path, root: &Path, names: &[&str]) -> (Arc<App>, PaneId, Arc<Hold>) {
            std::fs::create_dir_all(root).unwrap();
            for name in names {
                let path = root.join(name);
                std::fs::write(&path, b"x").unwrap();
                crate::write_tags(&path, &["red".to_owned()]).unwrap();
            }
            let app = App::new(AppConfig::ephemeral(tmp.join("state"))).unwrap();
            app.plugins
                .add(Arc::new(crate::TagsPlugin::default()), &app);
            let hold = Arc::new(Hold {
                armed: Mutex::new(None),
                held: crossbeam_channel::unbounded(),
                go: crossbeam_channel::unbounded(),
            });
            app.metadata.register("test", hold.clone());
            let pane = app.workspace.read().active_id();
            let place = Address {
                tag: Some("red".into()),
                scope: Some(root.to_path_buf()),
                deep: false,
            };
            app.navigate(pane, &place.location()).unwrap();
            assert!(app.pump_until_complete(pane, Duration::from_secs(10)));
            until(&app, "the files listed", || {
                names.iter().all(|name| row(&app, pane, name).is_some())
            });
            (app, pane, hold)
        }

        /// Of two hydrations of a file, the one begun later stands, told
        /// first: a batch held between its read and its answer, its tags
        /// read before another was given, never shows them over those the
        /// hydration begun after read (the place's, once the index learned
        /// the tag given).
        #[test]
        fn of_two_hydrations_of_a_file_the_later_begun_stands_told_first() {
            let tmp = home_tempdir();
            let root = tmp.path().join("it's tagged, été");
            let (x, z) = ("it's x, été.txt", "z's other one.txt");
            let (app, pane, hold) = shown(tmp.path(), &root, &[x, z]);
            let id = |name| row(&app, pane, name).unwrap().id;
            // Both read, held once the tags' provider read them.
            hold.arm(&[x, z]);
            hydrate(&app, pane, &[id(x), id(z)]);
            hold.wait();
            // Blue given to one: learned, the place reads it again.
            let entry = EntryRef::from_path(root.join(x)).unwrap();
            let Ok(Outcome::Plan(plan)) = app.dispatch(&Invocation::with_args(
                "tags.add",
                &serde_json::json!({ "tags": ["blue"], "entries": [entry] }),
            )) else {
                panic!("a plan")
            };
            assert!(
                app.executor
                    .execute_blocking(&plan, app.lifetime())
                    .error
                    .is_none()
            );
            let both = Some(vec!["blue".to_owned(), "red".to_owned()]);
            until(&app, "the later hydration told", || {
                tags_shown(&app, pane, x) == both
            });
            // The held one told after it, in one answer for both files.
            hold.go();
            until(&app, "the held hydration told", || {
                row(&app, pane, z).is_some_and(|e| e.metadata.is_filled())
            });
            settle(&app);
            assert_eq!(tags_shown(&app, pane, x), both, "the later read stands");
            assert_eq!(tags_shown(&app, pane, z), Some(vec!["red".to_owned()]));
        }

        /// A hydration's late answer that a file is gone never takes out
        /// the row the place sent again since: renamed away while it read,
        /// then named back by a plan undone, the file stays listed, and
        /// stays once the place lists again (F5).
        #[test]
        fn a_late_answer_that_a_file_is_gone_never_takes_out_its_row_sent_again() {
            let tmp = home_tempdir();
            let root = tmp.path().join("it's tagged, été");
            let (x, z) = ("it's x, été.txt", "z's other one.txt");
            let (app, pane, hold) = shown(tmp.path(), &root, &[x, z]);
            let id = |name| row(&app, pane, name).unwrap().id;
            let ids = [id(x), id(z)];
            // Away while a hydration reads it, held after.
            let away = root.join("away for a while.txt");
            std::fs::rename(root.join(x), &away).unwrap();
            hold.arm(&[z]);
            hydrate(&app, pane, &ids);
            hold.wait();
            std::fs::rename(&away, root.join(x)).unwrap();
            // Renamed by a plan, then undone: listed under its new name,
            // then under its own again.
            let renamed = "renamed, it's x été.txt";
            let mut plan = Plan::new(Words::as_written("rename"));
            plan.push(skwir_core::op::Rename {
                entry: EntryRef::from_path(root.join(x)).unwrap(),
                new_name: renamed.into(),
            });
            assert!(
                app.executor
                    .execute_blocking(&plan, app.lifetime())
                    .error
                    .is_none()
            );
            until(&app, "listed renamed", || {
                row(&app, pane, renamed).is_some() && row(&app, pane, x).is_none()
            });
            assert!(
                app.executor
                    .undo_blocking(app.lifetime())
                    .is_some_and(|r| r.error.is_none())
            );
            until(&app, "listed again", || {
                row(&app, pane, x).is_some() && row(&app, pane, renamed).is_none()
            });
            assert_eq!(id(x), ids[0], "the same file under its name: one entry");
            // The held hydration tells what it found.
            hold.go();
            until(&app, "the held hydration told", || {
                row(&app, pane, z).is_some_and(|e| e.metadata.is_filled())
            });
            settle(&app);
            assert!(row(&app, pane, x).is_some(), "listed still");
            app.dispatch(&Invocation::with_args(
                "refresh",
                &serde_json::json!({ "pane": pane }),
            ))
            .unwrap();
            settle(&app);
            assert!(row(&app, pane, x).is_some(), "listed still, listed again");
        }

        /// A file a hydration found gone is forgotten: put back where it
        /// was, the place lists it again (F5).
        #[test]
        fn a_file_found_gone_and_put_back_is_listed_again() {
            let tmp = home_tempdir();
            let root = tmp.path().join("it's tagged, été");
            let x = "it's x, été.txt";
            let (app, pane, _hold) = shown(tmp.path(), &root, &[x]);
            let away = root.join("away for a while.txt");
            std::fs::rename(root.join(x), &away).unwrap();
            hydrate(&app, pane, &[row(&app, pane, x).unwrap().id]);
            until(&app, "taken out", || row(&app, pane, x).is_none());
            std::fs::rename(&away, root.join(x)).unwrap();
            app.dispatch(&Invocation::with_args(
                "refresh",
                &serde_json::json!({ "pane": pane }),
            ))
            .unwrap();
            until(&app, "listed again", || row(&app, pane, x).is_some());
        }
    }
}
