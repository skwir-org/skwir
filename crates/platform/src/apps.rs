//! The desktop's applications: their desktop entries, which types each one
//! opens (`mimeapps.list` and the entries' own `MimeType`), and launching
//! one on files.
//!
//! Reading the catalog walks every applications directory: load it on a
//! worker, keep it, and ask [`Stamp::current`] (a few `stat`s) whether an
//! install or a changed default made it stale.
//!
//! A Mac keeps no desktop entries: its catalog is the bundles of its
//! applications folders, and which open a type, and its default, the
//! system's answer (Launch Services, `mac`), asked on a worker once a
//! type a catalog ([`Catalog::from_system`], issue #39). Windows lists
//! none ahead: which open a file, and its default, are its shell's answer
//! for the file's own extension, as Explorer asks
//! ([`Catalog::from_system_by_names`], `windows`).

use crate::keyfile;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::mime::{self, Mime};

#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::Owner;
#[cfg(all(windows, test))]
pub(crate) use windows::dialog_held;

/// What is told when an application started to open files ends badly:
/// why, its name said ([`Application::launch`]).
pub type Ended = std::sync::Arc<dyn Fn(skwir_core::words::Words) + Send + Sync>;

/// One installed application, from its desktop entry.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a key of its desktop entry, independent of the others"
)]
pub struct Application {
    /// The desktop file ID: `org.gnome.Loupe.desktop`, a subdirectory
    /// joined with `-` (`kde4-okular.desktop`).
    pub id: String,
    /// `Name`, in the user's language when the entry has it.
    pub name: String,
    /// `GenericName` (`Image Viewer`), localized likewise.
    pub generic_name: Option<String>,
    /// A theme icon name, or an absolute path.
    pub icon: Option<String>,
    /// The command line, unescaped as a string value, still quoted.
    pub exec: String,
    /// Runs in a terminal.
    pub terminal: bool,
    /// `Path`: the working directory to start in.
    pub working_dir: Option<PathBuf>,
    /// The types it declares it opens.
    pub mime_types: Vec<String>,
    /// Listed among all applications: not `NoDisplay`, and not excluded
    /// from this desktop by `OnlyShowIn` / `NotShowIn`. An entry that is
    /// not shown still opens the types it declares.
    pub shown: bool,
    /// Where the entry was read, for `%k`; a Mac's application, the
    /// bundle itself.
    pub source: PathBuf,
    /// A Mac's application, a package (ADR-158) at `source` that the
    /// system's opener starts with the files (`open -a`), not a command
    /// line of its own.
    pub package: bool,
    /// `X-GIO-NoFuse`: its `%u` and `%U` are given `file://` addresses,
    /// not paths (`exec::Entry::addresses`).
    pub addresses: bool,
}

/// What `mimeapps.list` files say about one type.
#[derive(Clone, Debug, Default)]
struct Associations {
    /// `[Default Applications]`, the most important file's first.
    defaults: Vec<String>,
    /// `[Added Associations]` not removed by a more important file.
    added: Vec<String>,
    /// `[Removed Associations]`, from any file.
    removed: HashSet<String>,
}

/// The applications and what opens which type.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    apps: Vec<Application>,
    by_id: HashMap<String, usize>,
    /// Declared by the entries, in the order the entries were read.
    declared: HashMap<String, Vec<usize>>,
    lists: HashMap<String, Associations>,
    /// Where the system says what opens a type (a Mac's): what it
    /// answered, in place of the entries' and the lists'.
    system: Option<std::sync::Arc<System>>,
}

/// An application the system names: where it is, and its identifier
/// (a Mac's `com.apple.Preview`), which finds it where it is listed
/// under another path (a link to it). Where the system lists no
/// applications ahead (Windows names each with the types it opens), the
/// application itself, which the catalog keeps from then on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Handler {
    pub path: PathBuf,
    pub id: Option<String>,
    pub app: Option<Application>,
}

/// What the system answers for a type: the applications that open it,
/// and its default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Handlers {
    pub apps: Vec<Handler>,
    pub default: Option<Handler>,
}

/// What files are opened as: their type, and the extension they are
/// named with, which Windows goes by (Explorer lists what opens `.jpeg`
/// files, and a Rust source's own handlers, not plain text's). Elsewhere
/// the type alone counts.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FileType {
    /// By its canonical name (`mime::unalias`), as the catalog keeps types.
    pub mime: Mime,
    /// The name's extension as Windows reads it ([`extension_of_name`]).
    pub extension: Option<String>,
}

impl FileType {
    /// Files of type `mime` named `name` (a link's, what it leads to).
    pub fn named(mime: &Mime, name: &std::ffi::OsStr) -> Self {
        FileType {
            mime: mime::unalias(mime),
            extension: extension_of_name(name),
        }
    }

    /// What has no name to go by (a folder, the pane's own).
    pub fn of(mime: &Mime) -> Self {
        FileType {
            mime: mime::unalias(mime),
            extension: None,
        }
    }
}

/// The extension of `name` as Windows reads it (`PathFindExtension`, by
/// which Explorer finds what opens a file): from its last dot, lowercase,
/// with the dot; a name that starts with one has it all the same
/// (`.gitignore`), and a space after the dot ends it (`v1.2 final` has
/// none). None where nothing follows the dot.
pub fn extension_of_name(name: &std::ffi::OsStr) -> Option<String> {
    let name = name.to_string_lossy();
    let (_, extension) = name.rsplit_once('.')?;
    (!extension.is_empty() && !extension.contains(' '))
        .then(|| format!(".{}", extension.to_lowercase()))
}

/// The system's answers for a catalog ([`Catalog::from_system`]): asked
/// once a type, on a worker, and kept as the catalog's applications.
/// The window's thread never asks: a type not asked yet has none there
/// (the menu, which answers from memory, asks ahead: [`Catalog::knows`]).
#[derive(Debug)]
struct System {
    asks: Asks,
    by_path: HashMap<PathBuf, usize>,
    answers: parking_lot::Mutex<Answers>,
    /// The applications it named that the catalog did not list.
    late: Late,
    /// What reached each application, by its index, where the system
    /// goes by names: the extensions it was named for, first first.
    reached: parking_lot::Mutex<HashMap<usize, Vec<String>>>,
}

/// How the system is asked what opens files.
#[derive(Debug)]
enum Asks {
    /// By their type (a Mac's Launch Services).
    Types(fn(&str) -> Handlers),
    /// By the extension they are named with (Windows' shell): `ask` takes
    /// it with its dot (`.txt`); a type is asked by the extension its
    /// files are named by (`extension_of`, its own dot), where it has one.
    Names {
        ask: fn(&str) -> Handlers,
        extension_of: fn(&str) -> Option<String>,
    },
}

/// What the system was asked: a type, or the extension files are named
/// with ([`Asks::Names`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Asked {
    Type(String),
    Extension(String),
}

/// How many applications the system may name that the catalog did not
/// list, in chunks made as they fill: more than a desktop has.
const LATE_CHUNK: usize = 64;
const LATE_CHUNKS: usize = 32;

/// The applications a system names as it answers (Windows lists none
/// ahead), kept for the catalog's life, each where it was put: what
/// refers to one stays good while more come. Their indices follow the
/// catalog's own applications'.
#[derive(Debug, Default)]
struct Late {
    chunks: [std::sync::OnceLock<Box<[std::sync::OnceLock<Application>; LATE_CHUNK]>>; LATE_CHUNKS],
    /// How many are kept, and each one's index by its ID.
    named: parking_lot::Mutex<(usize, HashMap<String, usize>)>,
}

impl Late {
    fn get(&self, index: usize) -> Option<&Application> {
        self.chunks
            .get(index / LATE_CHUNK)?
            .get()?
            .get(index % LATE_CHUNK)?
            .get()
    }

    fn index_of(&self, id: &str) -> Option<usize> {
        self.named.lock().1.get(id).copied()
    }

    /// `app`'s index, kept now where it was not; none once they are as
    /// many as can be kept.
    fn keep(&self, app: &Application) -> Option<usize> {
        let mut named = self.named.lock();
        if let Some(&index) = named.1.get(&app.id) {
            return Some(index);
        }
        let index = named.0;
        let chunk = self
            .chunks
            .get(index / LATE_CHUNK)?
            .get_or_init(|| Box::new(std::array::from_fn(|_| std::sync::OnceLock::new())));
        chunk[index % LATE_CHUNK].set(app.clone()).ok()?;
        named.0 += 1;
        named.1.insert(app.id.clone(), index);
        Some(index)
    }
}

/// What the system answered, by what it was asked, since they were last
/// forgotten.
#[derive(Debug, Default)]
struct Answers {
    by_type: HashMap<Asked, Answer>,
    /// Moved each time they are forgotten ([`Catalog::forget_answers`]):
    /// an answer asked before is given, never kept.
    generation: u64,
}

/// What the system answered for a type, as the catalog's applications.
#[derive(Clone, Debug, Default)]
struct Answer {
    apps: Vec<usize>,
    default: Option<usize>,
}

impl System {
    /// What is asked of it for files of `file`'s type: their extension,
    /// where it goes by names and they have one; else their type.
    fn asked(&self, file: &FileType) -> Asked {
        match (&self.asks, &file.extension) {
            (Asks::Names { .. }, Some(extension)) => Asked::Extension(extension.clone()),
            _ => Asked::Type(file.mime.0.clone()),
        }
    }

    /// The answer for `asked`, asked now where it was not and this is no
    /// window's thread. `by_id` finds an application the system names by
    /// a path it is not listed at; one the catalog does not list at all
    /// is kept after its `listed` applications ([`Late`]).
    fn answer(
        &self,
        by_id: &HashMap<String, usize>,
        listed: usize,
        asked: &Asked,
    ) -> Option<Answer> {
        let generation = {
            let answers = self.answers.lock();
            if let Some(known) = answers.by_type.get(asked) {
                return Some(known.clone());
            }
            answers.generation
        };
        if skwir_core::scheduler::on_window_thread() {
            return None;
        }
        // Asked with no lock held: the system may take its time. Where it
        // goes by names, the extension asked reaches what it names.
        let (handlers, via) = match (&self.asks, asked) {
            (Asks::Types(ask), Asked::Type(mime)) => (ask(mime), None),
            (Asks::Names { ask, .. }, Asked::Extension(extension)) => {
                (ask(extension), Some(extension.clone()))
            }
            (Asks::Names { ask, extension_of }, Asked::Type(mime)) => match extension_of(mime) {
                Some(extension) => (ask(&extension), Some(extension)),
                None => (Handlers::default(), None),
            },
            // Never asked so (`System::asked`).
            (Asks::Types(_), Asked::Extension(_)) => (Handlers::default(), None),
        };
        let find = |handler: &Handler| {
            self.by_path
                .get(&handler.path)
                .or_else(|| handler.id.as_ref().and_then(|id| by_id.get(id)))
                .copied()
                .or_else(|| {
                    let app = handler.app.as_ref()?;
                    self.late.keep(app).map(|index| listed + index)
                })
        };
        let mut seen = HashSet::new();
        let answer = Answer {
            apps: handlers
                .apps
                .iter()
                .filter_map(find)
                .filter(|&index| seen.insert(index))
                .collect(),
            default: handlers.default.as_ref().and_then(find),
        };
        if let Some(via) = via {
            let mut reached = self.reached.lock();
            for &index in &answer.apps {
                let through = reached.entry(index).or_default();
                if !through.contains(&via) {
                    through.push(via.clone());
                }
            }
        }
        // Forgotten meanwhile (a default changed as it was asked): the
        // answer may say the old one, so the type is asked again.
        let mut answers = self.answers.lock();
        if answers.generation == generation {
            answers.by_type.insert(asked.clone(), answer.clone());
        }
        Some(answer)
    }
}

/// What [`Catalog::load`] reads the list of, as it stands: each
/// applications directory and the folders in it, and the `mimeapps.list`
/// files, by where they lead and when they changed. Installing or removing
/// an application changes its directory; changing a default rewrites a
/// list. Where they lead counts as much as the time: on NixOS a profile is
/// a link into the store, whose every folder is dated 1970, so switching
/// to another changes only where it leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp(Vec<(Option<PathBuf>, Option<SystemTime>)>, u64);

impl Stamp {
    /// Stats the directories and lists: call from a worker.
    pub fn current() -> Self {
        #[cfg(target_os = "macos")]
        {
            mac::stamp()
        }
        #[cfg(windows)]
        {
            windows::stamp()
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let paths = Sources::from_env();
            Self::of(&paths.app_dirs, &paths.lists)
        }
    }

    /// The stamp of explicit directories and lists, as
    /// [`Catalog::from_paths`] reads them.
    pub fn of(app_dirs: &[PathBuf], lists: &[PathBuf]) -> Self {
        let mut seen = Vec::new();
        let mut dirs = app_dirs.to_vec();
        // The folders inside, as `collect_entries` walks them (not through
        // links to folders).
        let mut at = 0;
        while let Some(dir) = dirs.get(at).cloned() {
            at += 1;
            if let Ok(read) = std::fs::read_dir(&dir) {
                dirs.extend(
                    read.flatten()
                        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                        .map(|e| e.path()),
                );
            }
            seen.push(dir);
        }
        Stamp(
            seen.iter()
                .chain(lists)
                .map(|p| {
                    (
                        std::fs::canonicalize(p).ok(),
                        std::fs::metadata(p).and_then(|m| m.modified()).ok(),
                    )
                })
                .collect(),
            // The names are read in the languages skwir speaks: another
            // language is another catalog (ADR-139, 6).
            skwir_core::locale::revision(),
        )
    }
}

#[cfg(target_os = "linux")]
/// Where the catalog is read from, most important first.
struct Sources {
    app_dirs: Vec<PathBuf>,
    lists: Vec<PathBuf>,
    /// The lists in `$XDG_CONFIG_HOME`, the user's own: where a default the
    /// user chooses is written.
    user_lists: Vec<PathBuf>,
}

#[cfg(target_os = "linux")]
impl Sources {
    fn from_env() -> Self {
        let data_home = crate::xdg::data_home();
        let data_dirs = crate::xdg::data_dirs();
        let config_home = crate::xdg::config_home();
        let config_dirs = crate::xdg::config_dirs();
        let data: Vec<PathBuf> = data_home
            .into_iter()
            .chain(data_dirs)
            .map(|d| d.join("applications"))
            .collect();
        let user_lists: Vec<PathBuf> = config_home
            .iter()
            .flat_map(|dir| {
                current_desktops()
                    .into_iter()
                    .map(|d| dir.join(format!("{}-mimeapps.list", d.to_lowercase())))
                    .chain([dir.join("mimeapps.list")])
            })
            .collect();
        let config: Vec<PathBuf> = config_home.into_iter().chain(config_dirs).collect();
        let mut app_dirs = data.clone();
        dedup(&mut app_dirs);
        // Per directory, the desktop's own list before the shared one.
        let mut lists = Vec::new();
        for dir in config.iter().chain(&data) {
            for desktop in current_desktops() {
                lists.push(dir.join(format!("{}-mimeapps.list", desktop.to_lowercase())));
            }
            lists.push(dir.join("mimeapps.list"));
        }
        dedup(&mut lists);
        Sources {
            app_dirs,
            lists,
            user_lists,
        }
    }
}

#[cfg(target_os = "linux")]
fn dedup(paths: &mut Vec<PathBuf>) {
    let mut seen = HashSet::new();
    paths.retain(|p| seen.insert(p.clone()));
}

/// `$XDG_CURRENT_DESKTOP`, split: `GNOME`, `Hyprland`.
pub fn current_desktops() -> Vec<String> {
    std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .filter(|d| !d.is_empty())
        .map(str::to_owned)
        .collect()
}

impl Catalog {
    /// Read the desktop's applications and associations (a Mac's
    /// applications, whose types the system answers). Walks every
    /// applications directory: call from a worker.
    pub fn load() -> Self {
        #[cfg(target_os = "macos")]
        {
            mac::load()
        }
        #[cfg(windows)]
        {
            windows::load()
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let sources = Sources::from_env();
            Self::read(
                &sources.app_dirs,
                &sources.lists,
                &Locale::from_languages(&skwir_core::locale::preferred()),
                &current_desktops(),
            )
        }
    }

    /// The catalog of `apps` where the system says which open a type, and
    /// its default (`ask`: a Mac's Launch Services), asked once a type on
    /// a worker. Of two applications with one ID, the first is listed.
    pub fn from_system(apps: Vec<Application>, ask: fn(&str) -> Handlers) -> Self {
        Self::asking(apps, Asks::Types(ask))
    }

    /// The catalog of `apps` where the system says what opens files by
    /// the extension they are named with (`ask`, given it with its dot:
    /// Windows' shell, as Explorer asks), a type by the extension its
    /// files are named by (`extension_of`), each asked once on a worker.
    pub fn from_system_by_names(
        apps: Vec<Application>,
        ask: fn(&str) -> Handlers,
        extension_of: fn(&str) -> Option<String>,
    ) -> Self {
        Self::asking(apps, Asks::Names { ask, extension_of })
    }

    fn asking(apps: Vec<Application>, asks: Asks) -> Self {
        let mut catalog = Catalog::default();
        let mut by_path = HashMap::new();
        for app in apps {
            if catalog.by_id.contains_key(&app.id) {
                continue;
            }
            let index = catalog.apps.len();
            by_path.insert(app.source.clone(), index);
            catalog.by_id.insert(app.id.clone(), index);
            catalog.apps.push(app);
        }
        catalog.system = Some(std::sync::Arc::new(System {
            asks,
            by_path,
            answers: parking_lot::Mutex::default(),
            late: Late::default(),
            reached: parking_lot::Mutex::default(),
        }));
        catalog
    }

    /// The application at `index` of an answer: the catalog's own, else
    /// one the system named late.
    fn at(&self, index: usize) -> Option<&Application> {
        self.apps.get(index).or_else(|| {
            self.system
                .as_ref()?
                .late
                .get(index.checked_sub(self.apps.len())?)
        })
    }

    /// Whether what opens `mime` is known without asking: always, but
    /// where the system answers and was not asked of it yet. What answers
    /// from memory (a menu) asks it ahead on a worker.
    pub fn knows(&self, mime: &str) -> bool {
        self.knows_file(&FileType::of(&Mime(mime.to_owned())))
    }

    /// Whether what opens files of `file`'s type is known without asking
    /// ([`Catalog::knows`]): where the system goes by names, by their
    /// extension.
    pub fn knows_file(&self, file: &FileType) -> bool {
        self.system.as_ref().is_none_or(|system| {
            system
                .answers
                .lock()
                .by_type
                .contains_key(&system.asked(file))
        })
    }

    /// The system's answer for files of `file`'s type: where it goes by
    /// names, for their extension. `None` where it answers nothing.
    fn answer_for(&self, file: &FileType) -> Option<Answer> {
        let system = self.system.as_ref()?;
        system.answer(&self.by_id, self.apps.len(), &system.asked(file))
    }

    /// Forget what the system answered, once a default changed, and
    /// what is being asked of it now.
    pub fn forget_answers(&self) {
        if let Some(system) = &self.system {
            let mut answers = system.answers.lock();
            answers.by_type.clear();
            answers.generation += 1;
        }
    }

    /// Read from explicit directories and lists, most important first.
    pub fn from_paths(app_dirs: &[PathBuf], lists: &[PathBuf]) -> Self {
        Self::read(app_dirs, lists, &Locale::default(), &[])
    }

    fn read(app_dirs: &[PathBuf], lists: &[PathBuf], locale: &Locale, desktops: &[String]) -> Self {
        let mut catalog = Catalog::default();
        // An ID seen once is taken, even by a `Hidden` entry: that is how a
        // user's own file deletes a system one.
        let mut seen = HashSet::new();
        for dir in app_dirs {
            let mut files = Vec::new();
            collect_entries(dir, dir, &mut files);
            files.sort();
            for (id, path) in files {
                if !seen.insert(id.clone()) {
                    continue;
                }
                let Ok(text) = crate::file::read_regular_text(&path, crate::file::DESKTOP_FILE)
                else {
                    continue;
                };
                let Some(app) = parse_entry(&id, &path, &text, locale, desktops) else {
                    continue;
                };
                let index = catalog.apps.len();
                for m in &app.mime_types {
                    let declaring = catalog.declared.entry(canonical(m)).or_default();
                    // A type named twice (by its name and an alias) is
                    // declared once.
                    if declaring.last() != Some(&index) {
                        declaring.push(index);
                    }
                }
                catalog.by_id.insert(app.id.clone(), index);
                catalog.apps.push(app);
            }
        }
        for list in lists {
            let Ok(text) = crate::file::read_regular_text(list, crate::file::DESKTOP_FILE) else {
                continue;
            };
            catalog.read_list(&text);
        }
        catalog
    }

    /// One `mimeapps.list`, less important than those read before it.
    fn read_list(&mut self, text: &str) {
        let mut removed_here: Vec<(String, String)> = Vec::new();
        for (group, key, value) in keyfile::entries(text) {
            let key = &canonical(key);
            let ids = value
                .split(';')
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned);
            let associations = self.lists.entry(key.to_owned()).or_default();
            match group {
                "Default Applications" => associations.defaults.extend(ids),
                "Added Associations" => {
                    for id in ids {
                        if !associations.removed.contains(&id) && !associations.added.contains(&id)
                        {
                            associations.added.push(id);
                        }
                    }
                }
                "Removed Associations" => {
                    removed_here.extend(ids.map(|id| (key.to_owned(), id)));
                }
                _ => {}
            }
        }
        // A file's removals apply to the files after it, not to its own
        // additions.
        for (key, id) in removed_here {
            self.lists.entry(key).or_default().removed.insert(id);
        }
    }

    /// Every application read, shown or not.
    pub fn all(&self) -> &[Application] {
        &self.apps
    }

    /// The application `id`: one read, or one the system named since.
    pub fn get(&self, id: &str) -> Option<&Application> {
        if let Some(&i) = self.by_id.get(id) {
            return self.apps.get(i);
        }
        let system = self.system.as_ref()?;
        system.late.get(system.late.index_of(id)?)
    }

    /// The application that opens `mime` itself, if the lists name one
    /// that is installed. Not inherited from a parent type: see
    /// [`Catalog::default_for_lineage`].
    pub fn default_for(&self, mime: &str) -> Option<&Application> {
        if self.system.is_some() {
            let default = self
                .answer_for(&FileType::of(&Mime(mime.to_owned())))?
                .default?;
            return self.at(default);
        }
        self.lists
            .get(mime)?
            .defaults
            .iter()
            .find_map(|id| self.get(id))
    }

    /// What opens a file of the first type of `lineage` (the type and those
    /// it descends from, nearest first: `mime::lineage`), as the desktop
    /// chooses it (the XDG MIME Applications specification, as gio and
    /// `xdg-open` read it): the default the lists name for the nearest type
    /// that has one, so a C source opens where plain text does unless it
    /// has its own; else, most lists naming no default for most types, the
    /// first application associated with the nearest type that has one,
    /// added by a list or declared by its entry, and not removed.
    ///
    /// Skwir's own viewer (`skwir view`, ADR-151), whose entry takes any
    /// stream of bytes, is never what opens a file by falling back to it
    /// (issue #29: a program nothing opens went to it, which shows none):
    /// it opens one where a list names it the default for the file's own
    /// type, the user's choice, and stays listed among the applications
    /// that open it (Open With).
    pub fn default_for_lineage(&self, lineage: &[Mime]) -> Option<&Application> {
        // The system's default already goes by what the type is a kind
        // of (a Mac's conformance).
        if self.system.is_some() {
            return self.default_for(lineage.first()?.as_str());
        }
        let chosen = |nearest: bool, app: &&Application| nearest || !is_own_viewer(app);
        lineage
            .iter()
            .enumerate()
            .find_map(|(i, m)| self.default_for(m.as_str()).filter(|a| chosen(i == 0, a)))
            .or_else(|| {
                lineage.iter().find_map(|m| {
                    self.for_type(m.as_str())
                        .into_iter()
                        .find(|a| !is_own_viewer(a))
                })
            })
    }

    /// The applications associated with `mime` itself: its default, then
    /// the lists' additions, then the entries that declare it, without the
    /// lists' removals. Each once.
    pub fn for_type(&self, mime: &str) -> Vec<&Application> {
        if self.system.is_some() {
            return self.for_file(&FileType::of(&Mime(mime.to_owned())));
        }
        let associations = self.lists.get(mime);
        let removed = |id: &str| associations.is_some_and(|a| a.removed.contains(id));
        let added = associations
            .iter()
            .flat_map(|a| &a.added)
            .filter_map(|id| self.get(id));
        let declared = self
            .declared
            .get(mime)
            .into_iter()
            .flatten()
            .map(|&i| &self.apps[i])
            .filter(|app| !removed(&app.id));
        let mut out: Vec<&Application> = Vec::new();
        for app in self
            .default_for(mime)
            .into_iter()
            .chain(added)
            .chain(declared)
        {
            if !out.iter().any(|a| a.id == app.id) {
                out.push(app);
            }
        }
        out
    }

    /// The applications that open files of `file`'s type as such: where
    /// the system goes by names (Windows'), those it names for their
    /// extension, as Explorer lists them; else [`Catalog::for_type`].
    pub fn for_file(&self, file: &FileType) -> Vec<&Application> {
        if self.system.is_none() {
            return self.for_type(file.mime.as_str());
        }
        self.answer_for(file)
            .map(|answer| answer.apps.iter().filter_map(|&i| self.at(i)).collect())
            .unwrap_or_default()
    }

    /// What opens files of `file`'s type: where the system goes by names
    /// (Windows'), the default of their extension, as Explorer opens
    /// them; else [`Catalog::default_for_lineage`] of their type.
    pub fn default_for_file(&self, file: &FileType) -> Option<&Application> {
        match &self.system {
            Some(system) if matches!(system.asked(file), Asked::Extension(_)) => {
                self.at(self.answer_for(file)?.default?)
            }
            _ => self.default_for_lineage(&mime::lineage(&file.mime)),
        }
    }

    /// Open `files` with `app`, as the system reaches it: one it named
    /// by an extension (Windows'), through its handler for the files' own
    /// extension, else for one it was named for (an application listed
    /// for a parent type: Notepad for a Rust source, by `.txt`), else its
    /// program. Elsewhere [`Application::launch`].
    ///
    /// # Errors
    /// As [`Application::launch`]; on Windows, when none of those reaches it.
    pub fn launch(
        &self,
        app: &Application,
        files: &[PathBuf],
        ended: &Ended,
    ) -> anyhow::Result<()> {
        #[cfg(windows)]
        if app.exec.is_empty() && !app.package {
            return windows::launch(app, files, &self.reached_by(app));
        }
        app.launch(files, ended)
    }

    /// The extensions whose handlers named `app`, the first first, where
    /// the system goes by names.
    #[cfg(any(windows, test))]
    fn reached_by(&self, app: &Application) -> Vec<String> {
        let Some(system) = &self.system else {
            return Vec::new();
        };
        let index = self.by_id.get(&app.id).copied().or_else(|| {
            system
                .late
                .index_of(&app.id)
                .map(|late| self.apps.len() + late)
        });
        index
            .and_then(|index| system.reached.lock().get(&index).cloned())
            .unwrap_or_default()
    }
}

/// The extensions an application named by an extension (Windows') is
/// looked for under to open files, in order: the files' own (`own`), then
/// those it was named for (`reached`), each once whatever its case.
#[cfg(any(windows, test))]
fn ways_in(own: Option<&str>, reached: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    own.into_iter()
        .chain(reached.iter().map(String::as_str))
        .filter(|extension| seen.insert(extension.to_lowercase()))
        .map(str::to_owned)
        .collect()
}

/// The program an application named by the system is, to start with the
/// files where no handler reaches it any more: its own path, where it is
/// one (a Store application is named by its identity, no path).
#[cfg(any(windows, test))]
fn program_of(app: &Application) -> Option<&Path> {
    app.source.is_absolute().then_some(app.source.as_path())
}

/// A type as the catalog keeps it: by its canonical name, as GIO keeps
/// it. An editor's entry, or a default the user saved, under a name that
/// became an alias (`application/x-shellscript`, since shared-mime-info
/// 2.5.1) still applies to its files, which are typed by the new one.
fn canonical(mime: &str) -> String {
    crate::mime::unalias(&crate::mime::Mime(mime.to_owned())).0
}

/// Every `*.desktop` under `dir`, with its desktop file ID.
fn collect_entries(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        // Follow links to entries (NixOS profiles are made of them), not to
        // directories, which could loop.
        if kind.is_dir() {
            collect_entries(root, &path, out);
        } else if path.extension().is_some_and(|e| e == "desktop")
            && let Ok(relative) = path.strip_prefix(root)
            && let Some(relative) = relative.to_str()
        {
            out.push((relative.replace('/', "-"), path));
        }
    }
}

/// The user's languages, as a desktop entry's translations are chosen for
/// them: of `Name[zh_TW]`, `Name[sr@latin]`, `Name[fr]`…, the one
/// `skwir_core::locale::matching` finds for the first of the languages
/// that has one, by script and region (`zh-HK` reaching `zh_TW`, `sr-Latn`
/// never the Cyrillic `sr`), else the untranslated value, English's.
#[derive(Clone, Debug, Default)]
pub(crate) struct Locale {
    ranker: std::sync::Arc<skwir_core::locale::Ranker>,
}

impl Locale {
    /// For the languages the user reads (`skwir_core::locale::preferred`:
    /// the user's choice, then the system's, English last).
    pub(crate) fn from_languages(languages: &[String]) -> Self {
        Locale {
            ranker: std::sync::Arc::new(skwir_core::locale::Ranker::new(languages)),
        }
    }

    /// Of a key's translations, each by the language its brackets name
    /// (`zh_TW`), the value to show: `None` for the untranslated one.
    fn chosen<'a>(&self, translations: &[(&str, &'a str)]) -> Option<&'a str> {
        self.ranker.closest(
            translations
                .iter()
                .filter_map(|(language, value)| Some((*value, language_tag(language)?))),
        )
    }
}

/// The user's languages, read once to choose many values' translations
/// with (`Translator::translated`): other file managers' actions, each
/// file of them read naming its actions so.
#[derive(Clone, Debug)]
pub struct Translator(Locale);

impl Translator {
    /// For the languages the user reads now
    /// (`skwir_core::locale::preferred`: the user's choice, then the
    /// system's, English last).
    #[must_use]
    pub fn for_reader() -> Self {
        Translator(Locale::from_languages(&skwir_core::locale::preferred()))
    }

    /// Of `translations`, each a value by the language a desktop entry's
    /// key (`Name[fr]`, `Name[zh_TW]`, `Name[sr@latin]`) or an `xml:lang`
    /// names, the one for the first of the user's languages that has one,
    /// by script and region as an application's name is chosen; `None`
    /// where none is theirs: the untranslated value, English's, is shown.
    #[must_use]
    pub fn translated<'a>(&self, translations: &[(&str, &'a str)]) -> Option<&'a str> {
        if translations.is_empty() {
            return None;
        }
        self.0.chosen(translations)
    }
}

/// The BCP 47 tag of a language as a desktop entry's key or the type
/// database's `xml:lang` names it: POSIX (`zh_TW` as `zh-TW`, `sr@latin`
/// as `sr-Latn`, `ca@valencia` as `ca-valencia`, `pt_BR` as `pt-BR`) or a
/// tag already (`zh-Hant-TW`). `None` for a modifier no tag holds (an
/// English in Shavian, `en@shaw`, is no English), and for what names no
/// language.
pub(crate) fn language_tag(key: &str) -> Option<String> {
    if !key.contains(['_', '@']) {
        return Some(key.to_owned());
    }
    if let Some((_, modifier)) = key.split_once('@')
        && !["latin", "cyrillic", "devanagari", "valencia"]
            .iter()
            .any(|kept| modifier.eq_ignore_ascii_case(kept))
    {
        return None;
    }
    crate::locale::bcp47(key)
}

/// The `[Desktop Entry]` group of an application. `None` for another type,
/// a `Hidden` entry, one without `Exec`, or one whose `TryExec` is not
/// installed.
pub(crate) fn parse_entry(
    id: &str,
    path: &Path,
    text: &str,
    locale: &Locale,
    desktops: &[String],
) -> Option<Application> {
    let mut values: HashMap<&str, &str> = HashMap::new();
    // Each key's translations, by the language its brackets name.
    let mut translated: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
    for (group, key, value) in keyfile::entries(text) {
        if group != "Desktop Entry" {
            continue;
        }
        if let Some((base, language)) = key.strip_suffix(']').and_then(|key| key.split_once('[')) {
            // A language given twice: the first is chosen, as for a key.
            translated.entry(base).or_default().push((language, value));
        } else {
            values.entry(key).or_insert(value);
        }
    }
    let localized = |key: &str| {
        translated
            .get(key)
            .and_then(|translations| locale.chosen(translations))
            .or_else(|| values.get(key).copied())
            .map(keyfile::unescape)
            .filter(|v| !v.is_empty())
    };
    if values.get("Type").copied() != Some("Application")
        || values.get("Hidden").is_some_and(|v| keyfile::is_true(v))
    {
        return None;
    }
    let exec = keyfile::unescape(values.get("Exec")?);
    if exec.trim().is_empty() {
        return None;
    }
    if let Some(try_exec) = values.get("TryExec").map(|v| keyfile::unescape(v))
        && !try_exec.is_empty()
        && skwir_core::os_path::find_program(&try_exec).is_none()
    {
        return None;
    }
    let only = values.get("OnlyShowIn").map(|v| keyfile::list(v));
    let not = values
        .get("NotShowIn")
        .map(|v| keyfile::list(v))
        .unwrap_or_default();
    let here = |names: &[String]| desktops.iter().any(|d| names.contains(d));
    let shown = !values.get("NoDisplay").is_some_and(|v| keyfile::is_true(v))
        && only.is_none_or(|only| here(&only))
        && !here(&not);
    Some(Application {
        id: id.to_owned(),
        name: localized("Name").unwrap_or_else(|| id.trim_end_matches(".desktop").to_owned()),
        generic_name: localized("GenericName"),
        icon: localized("Icon"),
        exec,
        terminal: values.get("Terminal").is_some_and(|v| keyfile::is_true(v)),
        working_dir: values
            .get("Path")
            .map(|p| PathBuf::from(keyfile::unescape(p)))
            .filter(|p| p.is_absolute()),
        mime_types: values
            .get("MimeType")
            .map(|v| keyfile::list(v))
            .unwrap_or_default(),
        shown,
        source: path.to_path_buf(),
        package: false,
        addresses: values
            .get("X-GIO-NoFuse")
            .is_some_and(|v| keyfile::is_true(v)),
    })
}

impl Application {
    /// Its command line, read as the desktop reads an entry's.
    #[must_use]
    pub fn line(&self) -> crate::exec::Line {
        crate::exec::Line::desktop(
            &self.exec,
            crate::exec::Entry {
                name: &self.name,
                icon: self.icon.as_deref(),
                source: &self.source,
                addresses: self.addresses,
            },
        )
    }

    /// The command lines that open `files`: one when the application takes
    /// several files at once, else one per file. Paths go in as they are,
    /// bytes and all, `%u` and `%U` too unless it asks for `file://`
    /// addresses (`X-GIO-NoFuse`, as `GLib` reads it). An `Exec` without
    /// a field code gets the file appended, as the desktop does, so a
    /// program that says nothing about files still receives the one chosen.
    #[must_use]
    pub fn command_lines(&self, files: &[PathBuf]) -> Vec<Vec<OsString>> {
        self.line().runs(files)
    }

    /// Open `files` with this application, detached. A terminal
    /// application runs in the user's terminal, which shows how it ended.
    /// The working directory is the entry's `Path`, else the folder of the
    /// first file. Where it ends badly, at once or later, `ended` is told
    /// why, on the thread that waits for every program Skwir started: a
    /// program that quits on what it is given (Mint's package installer on
    /// a file it cannot read) would else leave nothing to see. Nothing is
    /// told where it ends well, or where someone stopped it
    /// (`process::ended_in_background`).
    ///
    /// # Errors
    /// When the program cannot be started, or the entry's command line is
    /// empty.
    pub fn launch(&self, files: &[PathBuf], ended: &Ended) -> anyhow::Result<()> {
        if self.package {
            let ended = std::sync::Arc::clone(ended);
            return crate::open::open_with_package(&self.source, files, move |why| ended(why));
        }
        // One the shell named (Windows'): started through its handler for
        // the files' extension, else as its program ([`Catalog::launch`]
        // knows what else reaches it).
        #[cfg(windows)]
        if self.exec.is_empty() {
            return windows::launch(self, files, &[]);
        }
        let dir = self
            .working_dir
            .clone()
            .or_else(|| {
                files
                    .first()
                    .and_then(|f| f.parent())
                    .map(Path::to_path_buf)
            })
            .or_else(skwir_core::os_path::home)
            .unwrap_or_else(|| PathBuf::from("/"));
        for argv in self.command_lines(files) {
            let Some((program, args)) = argv.split_first() else {
                anyhow::bail!(skwir_core::words!(
                    apps_no_command = "{ $app } has no command to run",
                    app = self.name.clone(),
                    note = "An application's desktop entry gives no program to start. app: the application's name, as it names itself."
                ));
            };
            if self.terminal {
                crate::open::open_terminal_watched(&dir, &argv, |_| {})?;
                continue;
            }
            let mut command = crate::process::command(program);
            command
                .args(args)
                .current_dir(&dir)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            let name = self.name.clone();
            let ended = std::sync::Arc::clone(ended);
            crate::process::spawn_watched(&mut command, move |status| {
                if let Some(why) = status.ok().and_then(crate::process::ended_in_background) {
                    ended(skwir_core::words!(
                        apps_ended = "{ $app } failed: { $why }",
                        app = name,
                        why = why,
                        note = "An application Skwir started to open files ended badly, at once (it could not read what it was given) or later. app: the application's name, as it names itself; why: how it ended (it ended with status 1, it crashed)."
                    ));
                }
            })
            .map_err(|e| launch_failed(&self.name, e))?;
        }
        Ok(())
    }
}

/// Why the application `name` could not be started.
fn launch_failed(name: &str, error: std::io::Error) -> anyhow::Error {
    skwir_core::words!(
        apps_launch_failed = "launch { $app }: { $error }",
        app = name.to_owned(),
        error = anyhow::Error::from(error),
        note =
            "An application could not be started. app: its name, as it names itself; error: why."
    )
    .into()
}

/// The desktop file ID of Skwir's own viewer's entry (ADR-151:
/// `org.skwir.skwir.view.desktop`, which the packages install).
#[must_use]
pub fn own_viewer_id() -> String {
    format!("{}.view.desktop", skwir_core::APP_ID)
}

/// Whether `app` is Skwir's own viewer ([`own_viewer_id`]).
fn is_own_viewer(app: &Application) -> bool {
    app.id
        .strip_prefix(skwir_core::APP_ID)
        .is_some_and(|rest| rest == ".view.desktop")
}

/// The type `entry`, at `path`, is opened as: what it is when that is no
/// file (a folder is `inode/directory`, a pipe `inode/fifo`, a link that
/// leads nowhere `inode/symlink`, a package the system's type for it),
/// never read; else what [`mime::identify`]
/// says of what it opens (a link's target, by the target's name), and
/// `application/octet-stream` when nothing does. Reads the head of the
/// file: call from a worker.
pub fn type_of(entry: &skwir_core::Entry, path: &Path) -> Mime {
    let found = match entry.typed() {
        skwir_core::Typed::Name(name) => entry
            .content(path)
            .and_then(|content| mime::identify(&name, &content.path)),
        // A folder, a pipe, a package: what it is, nothing read.
        typed => mime::of_typed(&typed),
    };
    found.unwrap_or_else(|| Mime("application/octet-stream".into()))
}

// ------------------------------------------------------ the default named

/// The default the lists name for `mime`, as the desktop reads them (the
/// XDG MIME Applications specification): the first one installed, of the
/// most important list first. A choice someone made (the user, the
/// desktop's settings, the system), never an application that merely
/// says it opens the type. Reads the lists and only the entries they
/// name, not every application as [`Catalog::load`] does: call from a
/// worker.
#[cfg(target_os = "linux")]
#[must_use]
pub fn named_default(mime: &str) -> Option<Application> {
    let sources = Sources::from_env();
    named_default_in(
        &sources.app_dirs,
        &sources.lists,
        mime,
        &Locale::from_languages(&skwir_core::locale::preferred()),
        &current_desktops(),
    )
}

/// [`named_default`] among explicit directories and lists, most important
/// first.
#[cfg(target_os = "linux")]
fn named_default_in(
    app_dirs: &[PathBuf],
    lists: &[PathBuf],
    mime: &str,
    locale: &Locale,
    desktops: &[String],
) -> Option<Application> {
    let mime = canonical(mime);
    lists
        .iter()
        .filter_map(|list| crate::file::read_regular_text(list, crate::file::DESKTOP_FILE).ok())
        .flat_map(|text| {
            keyfile::entries(&text)
                .filter(|&(group, key, _)| {
                    group == "Default Applications" && canonical(key) == mime
                })
                .flat_map(|(_, _, value)| keyfile::list(value))
                .collect::<Vec<_>>()
        })
        .find_map(|id| installed(app_dirs, &id, locale, desktops))
}

/// The entry of desktop file ID `id`, as the catalog would take it: from
/// the first directory that has one under that ID (a subdirectory's `-`
/// a `/`), which a hidden entry there hides.
#[cfg(target_os = "linux")]
fn installed(
    app_dirs: &[PathBuf],
    id: &str,
    locale: &Locale,
    desktops: &[String],
) -> Option<Application> {
    let paths = id_paths(id);
    app_dirs.iter().find_map(|dir| {
        let path = paths
            .iter()
            .map(|relative| dir.join(relative))
            .find(|path| path.is_file())?;
        let text = crate::file::read_regular_text(&path, crate::file::DESKTOP_FILE).ok()?;
        // Found here, the ID is taken: a hidden entry is not looked past.
        Some(parse_entry(id, &path, &text, locale, desktops))
    })?
}

/// Where an entry of desktop file ID `id` may be, relative to an
/// applications directory: as written, then with any of its `-` a folder's
/// `/` (`kde4-okular.desktop` may be `kde4/okular.desktop`). An ID with
/// more than a few is looked for as written alone.
#[cfg(target_os = "linux")]
fn id_paths(id: &str) -> Vec<PathBuf> {
    const DASHES: usize = 4;
    let dashes: Vec<usize> = id.match_indices('-').map(|(at, _)| at).collect();
    if dashes.is_empty() || dashes.len() > DASHES {
        return vec![PathBuf::from(id)];
    }
    (0..1u32 << dashes.len())
        .map(|folders| {
            let mut path = id.as_bytes().to_vec();
            for (n, at) in dashes.iter().enumerate() {
                if folders & (1 << n) != 0 {
                    path[*at] = b'/';
                }
            }
            PathBuf::from(String::from_utf8(path).unwrap_or_else(|_| id.to_owned()))
        })
        .collect()
}

// ------------------------------------------------------ choosing a default

/// What one type's lines say in one `mimeapps.list`, as data: what a
/// command writes, and what [`edit_associations`] hands back to take it
/// back. Each is the value after `=` (`org.gnome.Loupe.desktop;`), `None`
/// for no line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssociationEdit {
    pub file: PathBuf,
    pub mime: String,
    /// `[Default Applications]`.
    pub default: Option<String>,
    /// `[Added Associations]`.
    pub added: Option<String>,
    /// `[Removed Associations]`.
    pub removed: Option<String>,
}

/// Make the application at `app` (a Mac's bundle) the system's default
/// for `mime`, as Finder's Change All does: a Mac keeps no lists of
/// defaults (`AssociationEdit`). Waits for the system: call from a worker.
///
/// # Errors
/// When the system refuses it, knows no such type, or does not answer.
#[cfg(target_os = "macos")]
pub fn set_system_default(mime: &str, app: &Path) -> anyhow::Result<()> {
    mac::set_default(mime, app)
}

/// Hand `file` to Windows' own Open with dialog, where the user chooses
/// what opens the files named with its extension (a program cannot
/// choose a default since Windows 8): with `open`, the file opens with
/// what is chosen, which is the default only where the user ticks Always
/// there; else what is chosen is the default, and nothing opens. Shown
/// over `owner`, the window it was asked from, where it is still there.
/// False where the dialog was closed with no choice. Waits for the
/// dialog: call from a worker.
///
/// # Errors
/// When the shell could not show it.
#[cfg(windows)]
pub fn choose_system_default(
    file: &Path,
    open: bool,
    owner: Option<Owner>,
) -> anyhow::Result<bool> {
    windows::choose_default(file, open, owner)
}

/// The lists in `$XDG_CONFIG_HOME`, the only ones a default is written to:
/// the desktop's own first, then `mimeapps.list`.
#[cfg(target_os = "linux")]
pub fn user_lists() -> Vec<PathBuf> {
    Sources::from_env().user_lists
}

const DEFAULTS: &str = "Default Applications";
const ADDED: &str = "Added Associations";
const REMOVED: &str = "Removed Associations";

impl AssociationEdit {
    /// The edit that makes `app` the default for `mime` in the user's
    /// lists: in the one of `$XDG_CONFIG_HOME` that already names a default
    /// for it (a desktop's own list is read first and would win), else in
    /// `mimeapps.list`. As the desktop does, the application is also added
    /// to the type's associations and taken out of its removals, so it is
    /// recommended for the type from then on. Reads the lists: call from a
    /// worker.
    ///
    /// # Errors
    /// When there is no configuration directory, or a list cannot be read.
    #[cfg(target_os = "linux")]
    pub fn make_default(mime: &str, app: &str) -> anyhow::Result<Self> {
        Self::make_default_in(&user_lists(), mime, app)
    }

    /// [`AssociationEdit::make_default`] among explicit `lists`, most
    /// important first.
    ///
    /// # Errors
    /// When there is no `mimeapps.list` among them, or one cannot be read.
    pub fn make_default_in(lists: &[PathBuf], mime: &str, app: &str) -> anyhow::Result<Self> {
        let mut texts = Vec::new();
        for list in lists {
            let text = match crate::file::read_regular_text(list, crate::file::DESKTOP_FILE) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(e) => return Err(anyhow::anyhow!("{}: {e}", list.display())),
            };
            texts.push(text);
        }
        let index = texts
            .iter()
            .position(|text| line(text, DEFAULTS, mime).is_some())
            .or_else(|| {
                lists
                    .iter()
                    .position(|l| l.file_name().is_some_and(|n| n == "mimeapps.list"))
            })
            .ok_or_else(|| {
                anyhow::Error::from(skwir_core::words!(
                    apps_no_config_dir = "no configuration directory",
                    note = "Why a default application cannot be chosen: the user has no configuration folder to write the choice in."
                ))
            })?;
        Ok(Self::making_default(
            lists[index].clone(),
            &texts[index],
            mime,
            app,
        ))
    }

    /// [`AssociationEdit::make_default`] in `file`, whose text is `text`.
    fn making_default(file: PathBuf, text: &str, mime: &str, app: &str) -> Self {
        let ids = |value: Option<String>| -> Vec<String> {
            value.as_deref().map(keyfile::list).unwrap_or_default()
        };
        let joined = |ids: Vec<String>| {
            (!ids.is_empty()).then(|| {
                ids.iter()
                    .flat_map(|id| [id.as_str(), ";"])
                    .collect::<String>()
            })
        };
        let mut added = ids(line(text, ADDED, mime));
        added.retain(|id| id != app);
        added.insert(0, app.to_owned());
        let mut removed = ids(line(text, REMOVED, mime));
        removed.retain(|id| id != app);
        AssociationEdit {
            file,
            mime: mime.to_owned(),
            default: Some(format!("{app};")),
            added: joined(added),
            removed: joined(removed),
        }
    }
}

/// The value of `key` in `group`, the first if written twice.
fn line(text: &str, group: &str, key: &str) -> Option<String> {
    keyfile::entries(text)
        .find(|&(g, k, _)| g == group && k == key)
        .map(|(_, _, v)| v.trim_end().to_owned())
}

/// Set `key` in `group` to `value`, or remove it for `None`. Other lines,
/// comments and blank lines stay as written; a missing group is added at
/// the end.
fn set_line(lines: &mut Vec<String>, group: &str, key: &str, value: Option<&str>) {
    let header = format!("[{group}]");
    let is_header = |l: &str| l.trim_start().starts_with('[');
    let Some(start) = lines.iter().position(|l| l.trim() == header) else {
        if let Some(value) = value {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(header);
            lines.push(format!("{key}={value}"));
        }
        return;
    };
    let end = lines[start + 1..]
        .iter()
        .position(|l| is_header(l))
        .map_or(lines.len(), |i| start + 1 + i);
    let existing = (start + 1..end).find(|&i| {
        let l = lines[i].trim_start();
        !l.starts_with('#') && l.split_once('=').is_some_and(|(k, _)| k.trim_end() == key)
    });
    match (existing, value) {
        (Some(i), Some(value)) => lines[i] = format!("{key}={value}"),
        (Some(i), None) => {
            lines.remove(i);
        }
        (None, Some(value)) => {
            // After the group's last line, before the blank lines that
            // separate it from the next.
            let at = (start + 1..end)
                .rev()
                .find(|&i| !lines[i].trim().is_empty())
                .map_or(start + 1, |i| i + 1);
            lines.insert(at, format!("{key}={value}"));
        }
        (None, None) => {}
    }
}

/// Apply `edit` to the text of a `mimeapps.list`: the new text and the edit
/// that reverts it, or `None` when the lines already say that.
fn edit_list_text(text: &str, edit: &AssociationEdit) -> Option<(String, AssociationEdit)> {
    let groups = [
        (DEFAULTS, &edit.default),
        (ADDED, &edit.added),
        (REMOVED, &edit.removed),
    ];
    let before: Vec<Option<String>> = groups
        .iter()
        .map(|(group, _)| line(text, group, &edit.mime))
        .collect();
    if groups
        .iter()
        .zip(&before)
        .all(|((_, want), have)| *want == have)
    {
        return None;
    }
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    for (group, value) in groups {
        set_line(&mut lines, group, &edit.mime, value.as_deref());
    }
    let mut updated = lines.join("\n");
    updated.push('\n');
    let mut before = before.into_iter();
    let inverse = AssociationEdit {
        file: edit.file.clone(),
        mime: edit.mime.clone(),
        default: before.next().flatten(),
        added: before.next().flatten(),
        removed: before.next().flatten(),
    };
    Some((updated, inverse))
}

/// Write `edit` into its list. Returns the edit that reverts it, or `None`
/// when the list already said that. A link is followed and a read-only list
/// refused ([`crate::file::rewrite_words`]). Writes a file: call from a worker.
///
/// # Errors
/// When the list cannot be read or written.
pub fn edit_associations(edit: &AssociationEdit) -> anyhow::Result<Option<AssociationEdit>> {
    let read_only = skwir_core::words!(
        apps_list_read_only =
            "the list of default applications is read-only; change it where it is managed",
        note = "Why a default application was not chosen: the desktop's list of them (mimeapps.list) is a link to a file that cannot be written, as a configuration managed elsewhere (Nix's Home Manager) makes it."
    );
    crate::file::rewrite_words(&edit.file, read_only, |text| edit_list_text(text, edit))
}

#[cfg(test)]
// Helpers of the tests that run on Linux alone (ADR-035).
#[cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, text: &str) {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn app(exec: &str) -> Application {
        Application {
            id: "x.desktop".into(),
            name: "X".into(),
            generic_name: None,
            icon: Some("x-icon".into()),
            exec: exec.into(),
            terminal: false,
            working_dir: None,
            mime_types: Vec::new(),
            shown: true,
            source: "/apps/x.desktop".into(),
            package: false,
            addresses: false,
        }
    }

    fn lines(app: &Application, files: &[&str]) -> Vec<Vec<String>> {
        let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        app.command_lines(&files)
            .into_iter()
            .map(|argv| argv.into_iter().map(|a| a.into_string().unwrap()).collect())
            .collect()
    }

    // Unix's paths.
    #[cfg(unix)]
    #[test]
    fn field_codes_expand_per_the_spec() {
        let files = ["/d/it's a b.txt", "/d/ünï.txt"];
        assert_eq!(
            lines(&app("viewer --new %F"), &files),
            [vec!["viewer", "--new", "/d/it's a b.txt", "/d/ünï.txt"]],
            "%F: one run with every file"
        );
        assert_eq!(
            lines(&app("viewer %u"), &files),
            [
                vec!["viewer", "/d/it's a b.txt"],
                vec!["viewer", "/d/ünï.txt"]
            ],
            "%u: one run per file, a path as GLib gives it"
        );
        let addresses = Application {
            addresses: true,
            ..app("viewer %u")
        };
        assert_eq!(
            lines(&addresses, &files),
            [
                vec!["viewer", "file:///d/it's%20a%20b.txt"],
                vec!["viewer", "file:///d/%C3%BCn%C3%AF.txt"]
            ],
            "%u where the entry asks for addresses (X-GIO-NoFuse): a URI"
        );
        assert_eq!(
            lines(&app("game"), &files[..1]),
            [vec!["game", "/d/it's a b.txt"]],
            "no field code: the file is appended"
        );
        assert_eq!(
            lines(&app("tool --title=%c %i --file=%f %d %%"), &files[..1]),
            [vec![
                "tool",
                "--title=X",
                "--icon",
                "x-icon",
                "--file=/d/it's a b.txt",
                "%"
            ]],
        );
        assert_eq!(
            lines(&app(r#"sh -c "echo \"%f\" \$HOME" %f"#), &files[..1]),
            [vec!["sh", "-c", r#"echo "%f" $HOME"#, "/d/it's a b.txt"]],
            "quoted arguments keep their characters and are not expanded"
        );
    }

    /// An application that quits on what it was given (Mint's package
    /// installer on an address) is said, not left silent; one that ends
    /// well says nothing.
    #[cfg(unix)]
    #[test]
    fn an_application_that_ends_badly_is_told() {
        // The program starts in the file's folder, which must be there.
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a.deb");
        let told = |exec: &str| {
            let (tell, heard) = std::sync::mpsc::channel();
            let tell = std::sync::Mutex::new(tell);
            let ended: Ended = std::sync::Arc::new(move |why| {
                let _ = tell.lock().unwrap().send(why.english());
            });
            app(exec)
                .launch(std::slice::from_ref(&file), &ended)
                .unwrap();
            // Only the program's end holds the sender now: one that ends
            // well drops it, telling nothing.
            drop(ended);
            heard.recv_timeout(std::time::Duration::from_secs(10))
        };
        let why = told("sh -c 'exit 3' %f").expect("told");
        assert!(why.starts_with("X failed: ") && why.contains('3'), "{why}");
        assert!(told("true %f").is_err(), "ended well: nothing told");
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_is_not_utf8_reaches_the_program_as_it_is() {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::OsStr::from_bytes(b"/d/caf\xe9.txt");
        let argv = app("viewer %f").command_lines(&[PathBuf::from(name)]);
        assert_eq!(argv[0][1].as_bytes(), name.as_bytes());
    }

    /// A profile switched to another store path changes no time (the
    /// store dates every folder 1970), only where the link leads: the
    /// catalog is read again all the same.
    #[cfg(unix)]
    #[test]
    fn a_profile_switched_to_another_folder_changes_the_stamp() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("store-a"), tmp.path().join("store-b"));
        for dir in [&a, &b] {
            std::fs::create_dir(dir).unwrap();
            std::fs::File::open(dir)
                .unwrap()
                .set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1))
                .unwrap();
        }
        let profile = tmp.path().join("applications");
        std::os::unix::fs::symlink(&a, &profile).unwrap();
        let before = Stamp::of(std::slice::from_ref(&profile), &[]);
        std::fs::remove_file(&profile).unwrap();
        std::os::unix::fs::symlink(&b, &profile).unwrap();
        assert_ne!(Stamp::of(std::slice::from_ref(&profile), &[]), before);
    }

    #[test]
    fn an_entry_s_languages_are_read_as_tags() {
        assert_eq!(language_tag("zh_TW").as_deref(), Some("zh-TW"));
        assert_eq!(language_tag("sr@latin").as_deref(), Some("sr-Latn"));
        assert_eq!(language_tag("sr_RS@latin").as_deref(), Some("sr-Latn-RS"));
        assert_eq!(language_tag("ca@valencia").as_deref(), Some("ca-valencia"));
        assert_eq!(language_tag("pt_BR").as_deref(), Some("pt-BR"));
        assert_eq!(language_tag("zh-Hant-TW").as_deref(), Some("zh-Hant-TW"));
        assert_eq!(language_tag("fr").as_deref(), Some("fr"));
        assert_eq!(language_tag("en@shaw"), None, "no English");
    }

    /// An entry is given its files as paths, `%u` and `%U` too, as `GLib`
    /// gives them (Mint's package installer, `captain %u`, quit on an
    /// address), and as addresses where it asks (`X-GIO-NoFuse`).
    #[cfg(unix)]
    #[test]
    fn an_entry_takes_paths_unless_it_asks_for_addresses() {
        let lines = |extra: &str| {
            let text = format!("[Desktop Entry]\nType=Application\nExec=captain %u\n{extra}");
            parse_entry(
                "captain.desktop",
                Path::new("/usr/share/applications/captain.desktop"),
                &text,
                &Locale::default(),
                &[],
            )
            .unwrap()
            .command_lines(&[PathBuf::from("/d/a b.deb")])
        };
        let given = |extra: &str| -> Vec<String> {
            lines(extra)[0]
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(given(""), ["captain", "/d/a b.deb"]);
        assert_eq!(given("X-GIO-NoFuse=false\n"), ["captain", "/d/a b.deb"]);
        assert_eq!(
            given("X-GIO-NoFuse=true\n"),
            ["captain", "file:///d/a%20b.deb"]
        );
    }

    /// A desktop entry's name in the first of the user's languages it has
    /// one in, found by script and region; the untranslated one, English's,
    /// where English comes first or nothing else is found.
    #[test]
    fn an_entry_is_named_in_the_closest_of_its_languages() {
        let text = "[Desktop Entry]\nType=Application\nExec=viewer %F\nName=Viewer\n\
            Name[zh_CN]=简\nName[zh_TW]=繁\nName[sr]=Ћир\nName[sr@latin]=Lat\n\
            Name[pt_BR]=Visualizador\nName[fr]=Visionneuse\nName[ar]=عارض\n\
            Name[en_GB]=Viewer (GB)\nGenericName=Image viewer\nGenericName[fr]=Visionneuse d’images\n";
        let name = |languages: &[&str]| {
            let languages: Vec<String> = languages.iter().map(|l| (*l).to_owned()).collect();
            let app = parse_entry(
                "viewer.desktop",
                Path::new("/usr/share/applications/viewer.desktop"),
                text,
                &Locale::from_languages(&languages),
                &[],
            )
            .unwrap();
            (app.name, app.generic_name.unwrap_or_default())
        };
        let named = |languages: &[&str]| name(languages).0;
        assert_eq!(named(&["zh-HK", "en"]), "繁", "Hong Kong reads Taiwan's");
        assert_eq!(named(&["zh-SG", "en"]), "简");
        assert_eq!(named(&["sr-Latn-RS", "en"]), "Lat");
        assert_eq!(named(&["sr-RS", "en"]), "Ћир");
        assert_eq!(named(&["pt-PT", "en"]), "Visualizador");
        assert_eq!(named(&["fr-CA", "en"]), "Visionneuse");
        assert_eq!(named(&["en-GB", "fr"]), "Viewer (GB)");
        assert_eq!(named(&["en", "fr-FR"]), "Viewer", "English chosen first");
        assert_eq!(named(&["de", "en", "fr"]), "Viewer");
        assert_eq!(
            named(&["ar-XB", "en"]),
            "Viewer",
            "a pseudo-language reaches none"
        );
        assert_eq!(named(&[]), "Viewer");
        assert_eq!(
            name(&["fr-FR", "en"]),
            ("Visionneuse".to_owned(), "Visionneuse d’images".to_owned())
        );
        assert_eq!(name(&["zh-TW", "en"]).1, "Image viewer", "untranslated");
    }

    // The free desktops' files (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn catalog_reads_entries_and_lists_in_precedence() {
        let tmp = tempfile::tempdir().unwrap();
        let user = tmp.path().join("user/applications");
        let system = tmp.path().join("system/applications");
        let entry = |name: &str, mime: &str, extra: &str| {
            format!(
                "[Desktop Entry]\nType=Application\nName={name}\nName[fr]={name} (fr)\nExec={name} %F\nMimeType={mime}\n{extra}\n[Desktop Action new]\nName=Other\nExec=other\n"
            )
        };
        write(
            &system,
            "viewer.desktop",
            &entry("viewer", "image/png;", ""),
        );
        write(
            &system,
            "editor.desktop",
            &entry("editor", "image/png;text/plain;", ""),
        );
        write(&system, "gone.desktop", &entry("gone", "image/png;", ""));
        write(
            &user,
            "gone.desktop",
            "[Desktop Entry]\nType=Application\nHidden=true\n",
        );
        write(
            &system,
            "hidden-helper.desktop",
            &entry("helper", "image/png;", "NoDisplay=true"),
        );
        write(
            &system,
            "missing.desktop",
            &entry("missing", "image/png;", "TryExec=/nonexistent/bin"),
        );
        write(&system, "kde/sub.desktop", &entry("sub", "text/plain;", ""));
        write(
            &system,
            "link.desktop",
            "[Desktop Entry]\nType=Link\nURL=https://example.org\n",
        );
        let user_list = tmp.path().join("config/mimeapps.list");
        write(
            tmp.path(),
            "config/mimeapps.list",
            "[Default Applications]\nimage/png=absent.desktop;editor.desktop;\n\n[Removed Associations]\nimage/png=viewer.desktop;\n",
        );
        let system_list = system.join("mimeapps.list");
        write(
            &system,
            "mimeapps.list",
            "[Default Applications]\nimage/png=viewer.desktop\n[Added Associations]\nimage/png=kde-sub.desktop;viewer.desktop;\n",
        );
        let catalog = Catalog::read(
            &[user, system],
            &[user_list, system_list],
            &Locale::from_languages(&["fr-FR".to_owned(), "en".to_owned()]),
            &[],
        );
        let ids =
            |apps: Vec<&Application>| apps.into_iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        assert!(
            catalog.get("gone.desktop").is_none(),
            "hidden by the user's entry"
        );
        assert!(
            catalog.get("missing.desktop").is_none(),
            "TryExec not installed"
        );
        assert!(catalog.get("link.desktop").is_none(), "not an application");
        assert_eq!(catalog.get("kde-sub.desktop").unwrap().name, "sub (fr)");
        assert!(!catalog.get("hidden-helper.desktop").unwrap().shown);
        assert_eq!(
            catalog.get("viewer.desktop").unwrap().exec,
            "viewer %F",
            "the action's Exec does not replace the entry's"
        );
        assert_eq!(
            catalog.default_for("image/png").unwrap().id,
            "editor.desktop",
            "the first installed default of the most important list"
        );
        assert_eq!(
            ids(catalog.for_type("image/png")),
            ["editor.desktop", "kde-sub.desktop", "hidden-helper.desktop"],
            "default, added, then declared; the user's removal wins over the system's addition"
        );
        assert_eq!(
            ids(catalog.for_type("text/plain")),
            ["editor.desktop", "kde-sub.desktop"]
        );
        let lineage = [Mime("text/x-csrc".into()), Mime("text/plain".into())];
        assert_eq!(
            catalog.default_for_lineage(&lineage).unwrap().id,
            "editor.desktop",
            "no default named: the first application of the nearest type that has one"
        );
    }

    #[test]
    fn the_default_is_the_one_named_else_the_first_associated() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path().join("applications");
        let entry = |name: &str, mime: &str| {
            format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec={name} %F\nMimeType={mime}\n"
            )
        };
        write(&apps, "aviewer.desktop", &entry("aviewer", "image/png;"));
        write(&apps, "gallery.desktop", &entry("gallery", "image/png;"));
        write(
            &apps,
            "hex.desktop",
            &entry("hex", "application/octet-stream;"),
        );
        write(&apps, "cc.desktop", &entry("cc", "text/x-csrc;"));
        write(&apps, "notes.desktop", &entry("notes", "text/plain;"));
        write(&apps, "player.desktop", &entry("player", ""));
        let list = tmp.path().join("mimeapps.list");
        write(
            tmp.path(),
            "mimeapps.list",
            "[Added Associations]\nimage/png=gallery.desktop;\nvideo/mp4=player.desktop;\n\n\
             [Default Applications]\ntext/plain=notes.desktop;\n",
        );
        let catalog = Catalog::from_paths(&[apps], &[list]);
        let default = |types: &[&str]| {
            let lineage: Vec<Mime> = types.iter().map(|t| Mime((*t).into())).collect();
            catalog.default_for_lineage(&lineage).map(|a| a.id.clone())
        };
        assert_eq!(
            default(&["image/png", "application/octet-stream"]).as_deref(),
            Some("gallery.desktop"),
            "no default named: the list's addition before the entries that declare the type"
        );
        assert_eq!(
            default(&["video/mp4", "application/octet-stream"]).as_deref(),
            Some("player.desktop"),
            "added by a list only"
        );
        assert_eq!(
            default(&["text/x-csrc", "text/plain", "application/octet-stream"]).as_deref(),
            Some("notes.desktop"),
            "a parent's named default before the type's own associations"
        );
        assert_eq!(
            default(&["application/x-thing", "application/octet-stream"]).as_deref(),
            Some("hex.desktop"),
            "what opens any stream of bytes, as the desktop would"
        );
        assert_eq!(default(&["inode/directory"]), None, "nothing opens it");
    }

    /// Skwir's own viewer takes any stream of bytes (ADR-151), and is no
    /// fallback for Open (issue #29): a program nothing opens is opened by
    /// nothing, not shown in it. A list naming it the default for a file's
    /// own type is the user's choice, kept; Open With lists it.
    #[test]
    fn skwir_s_own_viewer_is_no_fallback() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path().join("applications");
        let viewer = own_viewer_id();
        write(
            &apps,
            &viewer,
            "[Desktop Entry]\nType=Application\nName=skwir view\nExec=skwir view %F\nMimeType=application/octet-stream;\n",
        );
        let list = tmp.path().join("mimeapps.list");
        write(
            tmp.path(),
            "mimeapps.list",
            &format!(
                "[Default Applications]\ntext/markdown={viewer};\napplication/octet-stream={viewer};\n"
            ),
        );
        let catalog = Catalog::from_paths(&[apps], &[list]);
        let default = |types: &[&str]| {
            let lineage: Vec<Mime> = types.iter().map(|t| Mime((*t).into())).collect();
            catalog.default_for_lineage(&lineage).map(|a| a.id.clone())
        };
        assert_eq!(
            default(&["application/x-executable", "application/octet-stream"]),
            None,
            "neither declared nor named for a parent: no fallback"
        );
        assert_eq!(
            default(&["text/markdown", "text/plain", "application/octet-stream"]).as_deref(),
            Some(viewer.as_str()),
            "named the default for the file's own type"
        );
        assert_eq!(
            default(&["application/octet-stream"]).as_deref(),
            Some(viewer.as_str()),
            "named for a file of no known type"
        );
        assert_eq!(
            catalog
                .for_type("application/octet-stream")
                .iter()
                .map(|a| a.id.as_str())
                .collect::<Vec<_>>(),
            [viewer.as_str()],
            "listed among what opens it"
        );
    }

    /// The default named for folders, as `named_default` reads it: the
    /// first installed of the most important list, a hidden entry hiding
    /// one further on, an entry in a subfolder found by its ID; an
    /// application that merely declares the type is no default.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_default_named_is_the_first_installed_the_lists_name() {
        let tmp = tempfile::tempdir().unwrap();
        let (user, system) = (tmp.path().join("user"), tmp.path().join("system"));
        let entry = |name: &str| {
            format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec={name} %f\nMimeType=inode/directory;\n"
            )
        };
        write(&system, "files.desktop", &entry("files"));
        write(&system, "kde4/browser.desktop", &entry("browser"));
        write(&system, "hidden.desktop", &entry("hidden"));
        write(
            &user,
            "hidden.desktop",
            "[Desktop Entry]\nType=Application\nName=hidden\nExec=hidden\nHidden=true\n",
        );
        let named = |lists: &[&str]| {
            let paths: Vec<PathBuf> = lists
                .iter()
                .enumerate()
                .map(|(n, text)| {
                    let name = format!("{n}-mimeapps.list");
                    write(tmp.path(), &name, text);
                    tmp.path().join(name)
                })
                .collect();
            named_default_in(
                &[user.clone(), system.clone()],
                &paths,
                "inode/directory",
                &Locale::default(),
                &[],
            )
            .map(|app| app.id)
        };
        assert_eq!(
            named(&[
                "[Default Applications]\ninode/directory=gone.desktop;hidden.desktop;files.desktop;\n",
                "[Default Applications]\ninode/directory=kde4-browser.desktop;\n",
            ])
            .as_deref(),
            Some("files.desktop"),
            "one not installed and one hidden passed over, in the first list"
        );
        assert_eq!(
            named(&[
                "[Added Associations]\ninode/directory=files.desktop;\n",
                "[Default Applications]\ninode/directory=kde4-browser.desktop;\n",
            ])
            .as_deref(),
            Some("kde4-browser.desktop"),
            "a list naming none passed over; a subfolder's entry by its ID"
        );
        assert_eq!(
            named(&["[Default Applications]\ntext/plain=files.desktop;\n"]),
            None,
            "entries that declare folders are no default"
        );
    }

    #[test]
    fn a_default_is_written_among_the_lines_others_wrote_and_undone_exactly() {
        let text = "# managed by hand\n[Default Applications]\ntext/plain=editor.desktop\nimage/png=old.desktop;\n\n[Added Associations]\nimage/png=other.desktop;viewer.desktop;\n\n[Removed Associations]\nimage/png=viewer.desktop;gone.desktop;\n";
        let edit =
            AssociationEdit::making_default("/list".into(), text, "image/png", "viewer.desktop");
        assert_eq!(edit.default.as_deref(), Some("viewer.desktop;"));
        assert_eq!(
            edit.added.as_deref(),
            Some("viewer.desktop;other.desktop;"),
            "added first, once"
        );
        assert_eq!(
            edit.removed.as_deref(),
            Some("gone.desktop;"),
            "no longer removed"
        );
        let (updated, inverse) = edit_list_text(text, &edit).unwrap();
        assert_eq!(
            updated,
            "# managed by hand\n[Default Applications]\ntext/plain=editor.desktop\nimage/png=viewer.desktop;\n\n[Added Associations]\nimage/png=viewer.desktop;other.desktop;\n\n[Removed Associations]\nimage/png=gone.desktop;\n"
        );
        assert!(
            edit_list_text(&updated, &edit).is_none(),
            "applying again changes nothing"
        );
        let (restored, redo) = edit_list_text(&updated, &inverse).unwrap();
        assert_eq!(restored, text);
        assert_eq!(redo, edit);
    }

    #[test]
    fn a_first_default_creates_its_groups_and_its_undo_removes_the_lines() {
        let text = "[Added Associations]\ntext/plain=editor.desktop;\n";
        let edit = AssociationEdit::making_default(
            "/list".into(),
            text,
            "inode/directory",
            "files.desktop",
        );
        let (updated, inverse) = edit_list_text(text, &edit).unwrap();
        assert_eq!(
            updated,
            "[Added Associations]\ntext/plain=editor.desktop;\ninode/directory=files.desktop;\n\n[Default Applications]\ninode/directory=files.desktop;\n"
        );
        assert_eq!(inverse.default, None);
        let (restored, _) = edit_list_text(&updated, &inverse).unwrap();
        assert_eq!(
            restored,
            "[Added Associations]\ntext/plain=editor.desktop;\n\n[Default Applications]\n",
            "the lines go; an empty group is harmless"
        );
        let (empty, _) = edit_list_text("", &edit).unwrap();
        assert_eq!(
            empty,
            "[Default Applications]\ninode/directory=files.desktop;\n\n[Added Associations]\ninode/directory=files.desktop;\n"
        );
    }

    #[test]
    fn a_default_written_to_a_file_is_what_the_catalog_reads() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path().join("applications");
        write(
            &apps,
            "viewer.desktop",
            "[Desktop Entry]\nType=Application\nName=Viewer\nExec=viewer %f\n",
        );
        let list = tmp.path().join("config/mimeapps.list");
        let edit = AssociationEdit::making_default(list.clone(), "", "image/png", "viewer.desktop");
        let inverse = edit_associations(&edit).unwrap().unwrap();
        let catalog = Catalog::from_paths(std::slice::from_ref(&apps), std::slice::from_ref(&list));
        assert_eq!(
            catalog.default_for("image/png").unwrap().id,
            "viewer.desktop"
        );
        assert_eq!(catalog.for_type("image/png")[0].id, "viewer.desktop");
        edit_associations(&inverse).unwrap().unwrap();
        let catalog = Catalog::from_paths(&[apps], &[list]);
        assert!(catalog.default_for("image/png").is_none());
    }

    /// Where the system says what opens a type (a Mac's, issue #39), it
    /// is asked once a type, on a worker: its applications found where
    /// they are listed, or by their identifier where it names them by
    /// another path; one it names that is not listed left out; the
    /// type's own default whatever its lineage. Asked again once a
    /// default changed; never on the window's thread, where a type not
    /// asked yet has none, and one asked is answered from memory.
    #[test]
    fn what_the_system_answers_is_asked_once_a_type() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        fn at(path: &str, id: Option<&str>) -> Handler {
            Handler {
                path: path.into(),
                id: id.map(str::to_owned),
                app: None,
            }
        }
        fn ask(mime: &str) -> Handlers {
            ASKED.fetch_add(1, Ordering::SeqCst);
            match mime {
                "image/png" => Handlers {
                    apps: vec![
                        at("/Applications/Preview.app", Some("com.apple.Preview")),
                        at("/elsewhere/Unlisted.app", Some("org.example.Unlisted")),
                        at("/System/Cryptexes/Photos.app", Some("com.apple.Photos")),
                        at("/Applications/Preview.app", Some("com.apple.Preview")),
                    ],
                    default: Some(at("/Applications/Preview.app", None)),
                },
                _ => Handlers::default(),
            }
        }
        let asked = || ASKED.load(Ordering::SeqCst);
        let bundle = |id: &str, path: &str| Application {
            id: id.into(),
            name: id.rsplit('.').next().unwrap().into(),
            generic_name: None,
            icon: Some(path.into()),
            exec: String::new(),
            terminal: false,
            working_dir: None,
            mime_types: Vec::new(),
            shown: true,
            source: path.into(),
            package: true,
            addresses: false,
        };
        let catalog = Catalog::from_system(
            vec![
                bundle("com.apple.Preview", "/Applications/Preview.app"),
                bundle("com.apple.Photos", "/Applications/Photos.app"),
                bundle("com.apple.Preview", "/Users/me/Applications/Preview.app"),
            ],
            ask,
        );
        let names = |apps: Vec<&Application>| -> Vec<String> {
            apps.iter().map(|app| app.name.clone()).collect()
        };
        let on_the_windows_thread = |check: &(dyn Fn() + Sync)| {
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    let scheduler = skwir_core::scheduler::Scheduler::new(1);
                    skwir_core::scheduler::mark_window_thread(&scheduler);
                    check();
                });
            });
        };
        // Two copies of one application: the first listed.
        assert_eq!(catalog.all().len(), 2);
        on_the_windows_thread(&|| {
            assert!(catalog.for_type("image/png").is_empty());
            assert!(catalog.default_for("image/png").is_none());
        });
        assert_eq!(asked(), 0, "nothing asked on the window's thread");
        assert!(!catalog.knows("image/png"));
        assert_eq!(names(catalog.for_type("image/png")), ["Preview", "Photos"]);
        let lineage = [
            Mime("image/png".into()),
            Mime("application/octet-stream".into()),
        ];
        assert_eq!(
            catalog
                .default_for_lineage(&lineage)
                .map(|app| app.id.as_str()),
            Some("com.apple.Preview")
        );
        assert_eq!(asked(), 1, "asked once a type");
        assert!(catalog.knows("image/png"));
        on_the_windows_thread(&|| {
            assert_eq!(names(catalog.for_type("image/png")), ["Preview", "Photos"]);
        });
        assert_eq!(asked(), 1);
        // A default changed: asked again.
        catalog.forget_answers();
        assert!(!catalog.knows("image/png"));
        assert!(catalog.default_for("text/plain").is_none());
        assert_eq!(catalog.for_type("image/png").len(), 2);
        assert_eq!(asked(), 3);
        // The desktop's entries and lists are known without asking.
        assert!(Catalog::default().knows("image/png"));
    }

    /// Where the system lists no applications ahead and names each as it
    /// answers (Windows'), the catalog keeps those it names, once each,
    /// found by their ID from then on, after its own.
    #[test]
    fn applications_the_system_names_late_are_kept() {
        fn named(id: &str, name: &str) -> Handler {
            Handler {
                path: id.into(),
                id: Some(id.into()),
                app: Some(Application {
                    id: id.into(),
                    name: name.into(),
                    generic_name: None,
                    icon: None,
                    exec: String::new(),
                    terminal: false,
                    working_dir: None,
                    mime_types: Vec::new(),
                    shown: true,
                    source: id.into(),
                    package: false,
                    addresses: false,
                }),
            }
        }
        fn ask(mime: &str) -> Handlers {
            let viewer = named(r"C:\Apps\viewer.exe", "Viewer");
            match mime {
                "image/png" => Handlers {
                    apps: vec![viewer.clone(), named(r"C:\Apps\paint.exe", "Paint")],
                    default: Some(viewer),
                },
                "image/jpeg" => Handlers {
                    apps: vec![named(r"C:\Apps\paint.exe", "Paint")],
                    default: None,
                },
                _ => Handlers::default(),
            }
        }
        let catalog = Catalog::from_system(Vec::new(), ask);
        let names = |apps: Vec<&Application>| -> Vec<String> {
            apps.iter().map(|app| app.name.clone()).collect()
        };
        assert!(
            catalog.get(r"C:\Apps\paint.exe").is_none(),
            "none named yet"
        );
        assert_eq!(names(catalog.for_type("image/png")), ["Viewer", "Paint"]);
        assert_eq!(
            catalog
                .default_for("image/png")
                .map(|app| app.name.as_str()),
            Some("Viewer")
        );
        assert_eq!(names(catalog.for_type("image/jpeg")), ["Paint"]);
        assert_eq!(
            catalog
                .get(r"C:\Apps\paint.exe")
                .map(|app| app.name.as_str()),
            Some("Paint"),
            "found by its ID once named"
        );
        assert_eq!(
            catalog.system.as_ref().unwrap().late.named.lock().0,
            2,
            "each once"
        );
        assert!(catalog.all().is_empty(), "none listed ahead");
    }

    /// A default changed while the system was asked of a type: what it
    /// answered then is given to its asker, never kept, so the next
    /// asker hears the new default.
    #[test]
    fn an_answer_asked_as_a_default_changes_is_not_kept() {
        use std::sync::Barrier;
        use std::sync::atomic::{AtomicBool, Ordering};
        static CHANGED: AtomicBool = AtomicBool::new(false);
        static MEANWHILE: Barrier = Barrier::new(2);
        fn ask(_: &str) -> Handlers {
            let changed = CHANGED.load(Ordering::SeqCst);
            if !changed {
                // Asked; the default changes before the answer is back.
                MEANWHILE.wait();
                MEANWHILE.wait();
            }
            let path = if changed {
                "/Applications/New.app"
            } else {
                "/Applications/Old.app"
            };
            Handlers {
                apps: Vec::new(),
                default: Some(Handler {
                    path: path.into(),
                    id: None,
                    app: None,
                }),
            }
        }
        let bundle = |id: &str| Application {
            id: format!("org.example.{id}"),
            name: id.into(),
            generic_name: None,
            icon: None,
            exec: String::new(),
            terminal: false,
            working_dir: None,
            mime_types: Vec::new(),
            shown: true,
            source: format!("/Applications/{id}.app").into(),
            package: true,
            addresses: false,
        };
        let catalog = Catalog::from_system(vec![bundle("Old"), bundle("New")], ask);
        let default = || catalog.default_for("image/png").map(|app| app.name.clone());
        std::thread::scope(|scope| {
            let asked = scope.spawn(default);
            MEANWHILE.wait();
            CHANGED.store(true, Ordering::SeqCst);
            catalog.forget_answers();
            MEANWHILE.wait();
            assert_eq!(asked.join().unwrap().as_deref(), Some("Old"));
        });
        assert!(!catalog.knows("image/png"), "the old answer not kept");
        assert_eq!(default().as_deref(), Some("New"));
    }

    /// Windows reads a name's extension from its last dot, a name that
    /// starts with one included, a space after it ending it.
    #[test]
    fn an_extension_is_read_as_windows_reads_it() {
        let of = |name: &str| extension_of_name(std::ffi::OsStr::new(name));
        assert_eq!(of("Holiday.JPEG").as_deref(), Some(".jpeg"));
        assert_eq!(of("archive.tar.gz").as_deref(), Some(".gz"));
        assert_eq!(of(".gitignore").as_deref(), Some(".gitignore"));
        assert_eq!(of("Café.Ñ").as_deref(), Some(".ñ"));
        assert_eq!(of("Makefile"), None);
        assert_eq!(of("notes."), None);
        assert_eq!(of("v1.2 final"), None);
    }

    /// Where the system goes by names (Windows'), a file's own extension
    /// is asked, as Explorer asks (`.jpeg`, not JPEG images' `.jpg`), and
    /// its default is that extension's; a type is asked by the extension
    /// its files are named by, and a file without one by its type. What
    /// named an application is kept, the first first, to reach it again.
    /// A system that goes by types (a Mac's) asks the type whatever the
    /// name.
    #[test]
    fn a_system_that_goes_by_names_is_asked_a_files_own_extension() {
        fn at(id: &str) -> Handler {
            Handler {
                path: id.into(),
                id: Some(id.into()),
                app: Some(Application {
                    id: id.into(),
                    name: id.into(),
                    source: id.into(),
                    ..app("")
                }),
            }
        }
        fn ask(extension: &str) -> Handlers {
            let (apps, default) = match extension {
                ".jpg" => (vec!["photos.exe"], Some("photos.exe")),
                ".jpeg" => (vec!["paint.exe", "photos.exe"], Some("paint.exe")),
                ".txt" => (vec!["notepad.exe"], Some("notepad.exe")),
                ".rs" => (vec!["code.exe"], None),
                _ => (Vec::new(), None),
            };
            Handlers {
                apps: apps.into_iter().map(at).collect(),
                default: default.map(at),
            }
        }
        fn extension_of(mime: &str) -> Option<String> {
            match mime {
                "image/jpeg" => Some(".jpg".into()),
                "text/plain" => Some(".txt".into()),
                _ => None,
            }
        }
        fn by_type(mime: &str) -> Handlers {
            ask(&extension_of(mime).unwrap_or_default())
        }
        let ids = |apps: Vec<&Application>| -> Vec<String> {
            apps.iter().map(|app| app.id.clone()).collect()
        };
        let named = |mime: &str, name: &str| {
            FileType::named(&Mime(mime.into()), std::ffi::OsStr::new(name))
        };
        let catalog = Catalog::from_system_by_names(Vec::new(), ask, extension_of);
        let jpeg = named("image/jpeg", "Holiday.JPEG");
        assert!(!catalog.knows_file(&jpeg));
        assert_eq!(ids(catalog.for_file(&jpeg)), ["paint.exe", "photos.exe"]);
        assert!(catalog.knows_file(&jpeg));
        assert!(!catalog.knows("image/jpeg"), "the type is asked apart");
        assert_eq!(
            catalog.default_for_file(&jpeg).map(|app| app.id.as_str()),
            Some("paint.exe")
        );
        assert_eq!(
            catalog.default_for("image/jpeg").map(|app| app.id.as_str()),
            Some("photos.exe"),
            "JPEG images are named .jpg"
        );
        let source = named("text/rust", "main.rs");
        assert_eq!(ids(catalog.for_file(&source)), ["code.exe"]);
        assert!(
            catalog.default_for_file(&source).is_none(),
            "none of its own: plain text's is not borrowed"
        );
        assert_eq!(ids(catalog.for_type("text/plain")), ["notepad.exe"]);
        assert_eq!(
            ids(catalog.for_file(&named("text/plain", "Makefile"))),
            ["notepad.exe"],
            "no extension: by its type"
        );
        let reached = |id: &str| catalog.reached_by(catalog.get(id).unwrap());
        assert_eq!(reached("notepad.exe"), [".txt"]);
        assert_eq!(reached("photos.exe"), [".jpeg", ".jpg"], "the first first");
        let by_types = Catalog::from_system(Vec::new(), by_type);
        assert_eq!(ids(by_types.for_file(&jpeg)), ["photos.exe"]);
        assert!(by_types.knows("image/jpeg"));
        assert!(
            by_types
                .reached_by(by_types.get("photos.exe").unwrap())
                .is_empty()
        );
    }

    /// An application the system named by an extension is looked for by
    /// the files' own, then by what named it, each once; where none names
    /// it, it is started as its program, where it is one.
    #[test]
    fn an_application_named_by_an_extension_is_reached_again() {
        let reached = [".txt".to_owned(), ".log".to_owned(), ".TXT".to_owned()];
        assert_eq!(ways_in(Some(".rs"), &reached), [".rs", ".txt", ".log"]);
        assert_eq!(ways_in(Some(".txt"), &reached), [".txt", ".log"]);
        assert!(ways_in(None, &[]).is_empty());
        let program = std::env::temp_dir().join("notepad.exe");
        let named = |source: &Path| Application {
            source: source.to_path_buf(),
            ..app("")
        };
        assert_eq!(program_of(&named(&program)), Some(program.as_path()));
        assert_eq!(
            program_of(&named(Path::new(
                "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"
            ))),
            None,
            "a Store application is no program"
        );
    }
}
