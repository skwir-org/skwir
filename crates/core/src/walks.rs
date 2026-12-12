//! What a walk below a folder leaves out (ADR-125): counting a folder's
//! tags (the tags plugin), searching it (the query plugin), dating it (the
//! timeline). A hidden entry is walked like any other; whether it is shown
//! is the pane's (`ListingSpec::show_hidden`).
//!
//! - **The exclusions kept from searches** (`exclusions`, the Folders
//!   page): names anywhere, paths, globs, regexes, a name beside the file
//!   that says which tool made it, a folder holding a marker (a signed
//!   `CACHEDIR.TAG`).
//! - **Always:** a network mount (ADR-077, [`mounts_below`]) and a trash,
//!   whatever the rules say: the Trash is a place of its own.
//! - **A snapshot** (ADR-125, 14), a read-only btrfs subvolume, told by
//!   what it is ([`Below::passes_over`]), but with `excluded:yes`.
//! - **The kernel's own filesystems** (ADR-125, 15), where the rules name
//!   them (a category of the Exclusions page): told by their type in the
//!   mount table, wherever mounted ([`Below::named`]).
//!
//! A package (ADR-158), a folder shown and opened as one file (a Mac's
//! application), is found as that file and never entered
//! ([`Below::is_package`], [`Below::package_above`]): it is no folder left
//! out, never counted as one, and `excluded:yes` does not open it.
//!
//! Only what is below a walk's root is left out ([`Below`]): a search or a
//! count asked of a folder the rules name walks it, and one asked of a
//! package (Show Package Contents) walks what it holds.
//!
//! A walk keeps nothing of the folders it finds, each asked once: what it
//! remembers is what it read of the folders above the paths it is handed
//! without walking (an index's answers, [`Below::stops_above`]), [`KEPT`]
//! at most, so a walk of a million folders weighs what one of ten does.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::Mutex;

use crate::exclusions::{Held, Matcher, Names, Rule};
use crate::fs::reach;

pub use crate::exclusions::{CACHEDIR_TAG, is_cache, tags_a_cache};

/// Changed when what is always left out changes (the trash's rule; a
/// snapshot, 2026-11-23): what was counted under another is counted
/// again.
const ALWAYS: u64 = 2;

/// Set in the fingerprint of the rules that pass no snapshot over
/// (`excluded:yes`): what was made of a walk under one is not taken for
/// the other's.
const SNAPSHOTS_WALKED: u64 = 1 << 17;

/// Set in the fingerprint where the system has packages
/// (`package::known`), which no walk enters: what was made of a walk that
/// entered them is made again, and nothing is where none are.
const PACKAGES_PASSED: u64 = 1 << 18;

/// How many folders above the paths a walk is handed it remembers what it
/// read of ([`Below::stops_above`]), all forgotten once more are: an
/// index's answers, in its order, share the folders above them.
const KEPT: usize = 4096;

/// What a walk leaves out, as the settings said it when read.
#[derive(Clone, Debug, Default)]
pub struct LeftOut {
    rule: Rule,
    /// Skwir's own trash and, where the login shell moves the data folder,
    /// the one what starts from a terminal uses.
    trash: Vec<PathBuf>,
    /// Whether a snapshot is passed over (all but `excluded:yes`).
    snapshots: bool,
    fingerprint: u64,
}

impl LeftOut {
    /// Only these, names, paths (`~` the home folder) or patterns: for
    /// tests.
    pub fn listed<'a>(folders: impl IntoIterator<Item = &'a str>) -> LeftOut {
        let matchers: Vec<Matcher> = folders
            .into_iter()
            .map(|text| Matcher::Pattern {
                text: text.trim().to_owned(),
                beside: None,
                names: Names::Folders,
            })
            .collect();
        LeftOut::ruled(Rule::of(&matchers))
    }

    /// Nothing of the rules (`excluded:yes`): only what is always left
    /// out, a trash and a network mount; a snapshot is walked.
    pub fn none() -> LeftOut {
        let all = LeftOut::ruled(Rule::default());
        LeftOut {
            snapshots: false,
            fingerprint: all.fingerprint ^ SNAPSHOTS_WALKED,
            ..all
        }
    }

    /// What `rule` leaves out, and what is always left out.
    pub fn ruled(rule: Rule) -> LeftOut {
        let packages = if crate::package::known() {
            PACKAGES_PASSED
        } else {
            0
        };
        let fingerprint = rule.fingerprint() ^ ALWAYS.rotate_left(32) ^ packages;
        LeftOut {
            rule,
            trash: trash_folders(),
            snapshots: true,
            fingerprint,
        }
    }

    /// Which rules, and which version of what is always left out, these
    /// are: what was made of a walk under others is made again.
    pub fn fingerprint(&self) -> u64 {
        self.fingerprint
    }

    /// The rules kept from searches.
    pub fn rule(&self) -> &Rule {
        &self.rule
    }

    /// Whether the rules, or the rule for a trash, name the folder `dir` by
    /// its name, its path or what is mounted there (`Rule::names`): nothing
    /// of it is read.
    pub fn names(&self, dir: &Path) -> bool {
        self.names_written(dir) || self.rule.names(dir)
    }

    /// [`names`](Self::names) by its name or its path alone: for what
    /// tests many folders below one root and asked the mount table once
    /// what is mounted there (a walk's `Below::named`, the tags index's
    /// counts), as `names` asks it of each folder.
    pub fn names_written(&self, dir: &Path) -> bool {
        dir.file_name().is_some_and(is_trash)
            || self.trash.iter().any(|trash| trash == dir)
            || self.rule.names_written(dir)
    }

    /// Whether the rules name the file `path`: nothing is read. A walk
    /// that knows the rules name no file asks nothing (`Rule::names_files`).
    pub fn names_file(&self, path: &Path) -> bool {
        self.rule.names_file(path)
    }

    /// What a walk of `root` leaves out below it; a marker or a sibling
    /// looked up only when `probe` (never on a remote, where it would ask
    /// the server for every folder: `docs/invariants/remote.md`).
    pub fn below(self: &Arc<Self>, root: &Path, probe: bool) -> Below {
        Below {
            rule: Arc::clone(self),
            root: root.to_owned(),
            mounts: mounts_below(root).into_iter().collect(),
            kernel: if self.rule.kernel() {
                reach::kernel_points_below(root).into_iter().collect()
            } else {
                HashSet::new()
            },
            probe,
            // Asked once a walk: no stat of a folder where no btrfs is.
            btrfs: probe && self.snapshots && crate::fs::snapshot::may_hold(root),
            above: Mutex::default(),
        }
    }
}

/// The trash folders of the user's data folders, Skwir's own first:
/// freedesktop's home trash, Linux's alone. A Mac's trashes and Windows'
/// Recycle Bins are left out by their names ([`is_trash`]).
#[cfg(not(target_os = "linux"))]
fn trash_folders() -> Vec<PathBuf> {
    Vec::new()
}

/// The trash folders of the user's data folders, Skwir's own first.
#[cfg(target_os = "linux")]
fn trash_folders() -> Vec<PathBuf> {
    let own = crate::xdg::data_home();
    let shell = crate::xdg::in_the_shell("XDG_DATA_HOME");
    let mut folders: Vec<PathBuf> = own.into_iter().map(|data| data.join("Trash")).collect();
    if let Some(trash) = shell.map(|data| data.join("Trash"))
        && !folders.contains(&trash)
    {
        folders.push(trash);
    }
    folders
}

/// A trash, by its name: freedesktop's on a volume (`.Trash`,
/// `.Trash-1000`), a Mac's (`.Trash`, `.Trashes`), Windows' (`$RECYCLE.BIN`,
/// `RECYCLER`).
fn is_trash(name: &OsStr) -> bool {
    let name = name.as_encoded_bytes();
    name == b".Trash"
        || name == b".Trashes"
        || name.starts_with(b".Trash-")
        || name.eq_ignore_ascii_case(b"$RECYCLE.BIN")
        || name.eq_ignore_ascii_case(b"RECYCLER")
}

/// What one walk of a folder leaves out below it: shared by the walk's
/// threads. What a folder holds, what is beside it and what it is are
/// read as it is found, never kept; those above the paths handed without
/// walking are read once while remembered ([`KEPT`]).
pub struct Below {
    rule: Arc<LeftOut>,
    root: PathBuf,
    mounts: HashSet<PathBuf>,
    /// Where the kernel's own filesystems are mounted below the root, where
    /// the rules name them.
    kernel: HashSet<PathBuf>,
    probe: bool,
    /// Whether the walk may meet a snapshot: it reads folders, passes a
    /// snapshot over, and btrfs holds its root or is mounted below it.
    btrfs: bool,
    /// What was read of the folders above the paths [`Below::stops_above`]
    /// was asked of: whether it leaves each out, [`KEPT`] at most.
    above: Mutex<HashMap<PathBuf, bool>>,
}

impl Below {
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn rule(&self) -> &LeftOut {
        &self.rule
    }

    /// Whether `dir`, a folder found below the root, is left out: a network
    /// mount, named by the rules, holding a marker or beside a sibling
    /// that says so, a snapshot (its inode read, where btrfs may hold
    /// one), each read as it is asked: a walk asks each folder once. The
    /// root itself never is.
    pub fn leaves_out(&self, dir: &Path) -> bool {
        if dir == self.root || !dir.starts_with(&self.root) {
            return false;
        }
        self.named(dir) || self.read_out(dir)
    }

    /// Whether what `dir` holds, what is beside it or what it is leaves it
    /// out, read: a marker or a sibling where the walk probes, a snapshot
    /// where btrfs may hold one.
    fn read_out(&self, dir: &Path) -> bool {
        (self.probe && self.looked_up(dir)) || self.passes_over(dir, None)
    }

    /// Whether [`read_out`](Self::read_out) may find anything: where not,
    /// nothing is read nor remembered.
    fn reads(&self) -> bool {
        let rule = self.rule.rule();
        (self.probe && (!rule.markers().is_empty() || rule.has_beside())) || self.btrfs
    }

    /// Whether `dir`, a folder found below the root, is a snapshot the
    /// walk passes over (ADR-125, 14): a read-only btrfs subvolume, told by
    /// its inode (`ino`, as a stat says it, never a listing, which names a
    /// subvolume by its id; `None`: read here) and btrfs asked only of a
    /// subvolume's top folder. Only where btrfs holds the root or is
    /// mounted below it, where the walk reads what a folder holds (never
    /// on a remote), never with `excluded:yes`: elsewhere nothing is read.
    pub fn passes_over(&self, dir: &Path, ino: Option<u64>) -> bool {
        if !self.btrfs
            || dir == self.root
            || !dir.starts_with(&self.root)
            || ino.is_some_and(|ino| ino != crate::fs::snapshot::SUBVOLUME_ROOT)
        {
            return false;
        }
        crate::fs::snapshot::is_snapshot(dir, ino)
    }

    /// Whether the file `path` found below the root is left out.
    pub fn leaves_out_file(&self, path: &Path) -> bool {
        self.rule.rule().names_files() && path.starts_with(&self.root) && self.rule.names_file(path)
    }

    /// Whether the rules name any file: when not, a walk asks nothing of
    /// the files it finds.
    pub fn names_files(&self) -> bool {
        self.rule.rule().names_files()
    }

    /// [`leaves_out_file`](Self::leaves_out_file) of a path whose kind is
    /// not known (an index's answer): looked at only where its name says
    /// it may be.
    pub fn leaves_out_path(&self, path: &Path) -> bool {
        self.leaves_out_file(path) && !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
    }

    /// Whether the rules name `dir` (a network mount, one of the kernel's
    /// filesystems, a trash, a name, a path, a pattern): what is known
    /// without reading.
    pub fn named(&self, dir: &Path) -> bool {
        dir != self.root
            && (self.mounts.contains(dir)
                || self.kernel.contains(dir)
                || self.rule.names_written(dir))
    }

    /// Whether the walk looks up markers and siblings.
    pub fn probes(&self) -> bool {
        self.probe
    }

    /// Whether a beside rule leaves out the folder `dir`, its parent's
    /// names known (`siblings`, as its walk read them): for a walk that
    /// reads them.
    pub fn beside_among(&self, dir: &Path, siblings: &Held) -> bool {
        dir != self.root
            && self.probe
            && dir.file_name().is_some_and(|name| {
                self.rule
                    .rule()
                    .beside(name)
                    .any(|sibling| siblings.has(sibling))
            })
    }

    /// Whether a marker held by `dir` (its names known: `held`) leaves it
    /// out, a `CACHEDIR.TAG` read for its signature: for a walk that reads
    /// them.
    pub fn marked_among(&self, dir: &Path, held: &Held) -> bool {
        dir != self.root && self.probe && self.rule.rule().marked_among(dir, held)
    }

    /// The topmost folder below the root, holding `path`, that the walk
    /// leaves out: what a path named without walking (an index's
    /// candidate, plocate's answer, a change arriving) would have been
    /// left out under. `path` itself is not asked: a folder left out is
    /// still found itself. What is read of a folder on the way is
    /// remembered for the paths after ([`KEPT`] folders).
    pub fn stops_above(&self, path: &Path) -> Option<PathBuf> {
        let rest = path.strip_prefix(&self.root).ok()?;
        let reads = self.reads();
        let mut at = self.root.clone();
        let mut components = rest.components().peekable();
        while let Some(component) = components.next() {
            if components.peek().is_none() {
                break;
            }
            at.push(component);
            if self.named(&at) || (reads && self.read_above(&at)) {
                return Some(at);
            }
        }
        None
    }

    /// Whether `dir`, a folder found below the root, is a package
    /// (ADR-158): found as the file it is shown as, never entered, and no
    /// folder left out (never counted as one, whatever `excluded:yes`
    /// says). Its name alone is asked. The root itself never is: a walk
    /// asked of a package walks what it holds.
    pub fn is_package(&self, dir: &Path) -> bool {
        dir != self.root
            && dir.starts_with(&self.root)
            && dir.file_name().is_some_and(crate::package::named)
    }

    /// The topmost package below the root holding `path`: what a path
    /// named without walking (an index's answer, a change arriving) lies
    /// in, where a walk, not entering it, would not have found it. `path`
    /// itself is not asked: a package is still found itself. The names on
    /// the way alone are asked, nothing read.
    pub fn package_above(&self, path: &Path) -> Option<PathBuf> {
        crate::package::above(&self.root, path)
    }

    /// [`read_out`](Self::read_out) of `dir`, a folder above a path asked,
    /// read once while remembered: [`KEPT`] folders, all forgotten once
    /// more are asked.
    fn read_above(&self, dir: &Path) -> bool {
        if let Some(known) = self.above.lock().get(dir) {
            return *known;
        }
        let out = self.read_out(dir);
        let mut above = self.above.lock();
        if above.len() >= KEPT {
            above.clear();
        }
        above.insert(dir.to_owned(), out);
        out
    }

    /// Whether a marker or a sibling leaves out `dir`, looked up.
    fn looked_up(&self, dir: &Path) -> bool {
        let rule = self.rule.rule();
        (!rule.markers().is_empty() && rule.marked(dir))
            || (rule.has_beside() && rule.beside_found(dir))
    }
}

/// The network mounts below `root` (not `root` itself), from the mount
/// table in memory: what a walk of it never enters (ADR-077), and what an
/// index names under one is left out as the walk leaves it, before
/// anything there is read.
pub fn mounts_below(root: &Path) -> Vec<PathBuf> {
    reach::all()
        .iter()
        .filter(|r| r.point != root && r.point.starts_with(root))
        .map(|r| r.point.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(folders: &[&str]) -> Arc<LeftOut> {
        Arc::new(LeftOut::listed(folders.iter().copied()))
    }

    #[test]
    fn names_are_left_out_anywhere_and_paths_where_they_are() {
        let home = crate::os_path::home().unwrap();
        // A whole path as this system writes one: on Windows, one from `/`
        // names no drive.
        let (whole, at) = if cfg!(windows) {
            ("C:/srv/cache", r"C:\srv\cache")
        } else {
            ("/srv/cache", "/srv/cache")
        };
        let left = rule(&["node_modules", "~/.cargo/registry", whole, "cmake-build-*"]);
        assert!(left.names(&home.join("work/app's ü/node_modules")));
        assert!(left.names(&home.join(".cargo").join("registry")));
        assert!(!left.names(&home.join(".cargo")), "a path is one folder");
        assert!(left.names(Path::new(at)));
        assert!(left.names(&home.join("x/cmake-build-debug")));
        assert!(!left.names(&home.join("node_modules.txt/x")));
        assert!(!left.names(&home.join(".config")), "hidden is not left out");
    }

    #[test]
    fn a_trash_is_always_left_out() {
        let left = Arc::new(LeftOut::none());
        for name in [".Trash", ".Trash-1000", ".Trashes", "$RECYCLE.BIN"] {
            assert!(left.names(&Path::new("/media/disk").join(name)), "{name}");
        }
        #[cfg(target_os = "linux")]
        if let Some(data) = crate::xdg::data_home() {
            assert!(left.names(&data.join("Trash")));
        }
        assert!(!left.names(Path::new("/media/disk/Trash notes")));
    }

    #[test]
    fn only_what_is_below_the_root_is_left_out() {
        let left = rule(&["node_modules"]);
        let root = Path::new("/r/node_modules");
        let below = left.below(root, false);
        assert!(!below.leaves_out(root), "a root the rules name is walked");
        assert!(below.leaves_out(&root.join("a/node_modules")));
        assert!(!below.leaves_out(Path::new("/elsewhere/node_modules")));
        assert_eq!(
            below
                .stops_above(&root.join("a/node_modules/b/c.js"))
                .as_deref(),
            Some(root.join("a/node_modules").as_path())
        );
        assert_eq!(
            below.stops_above(&root.join("a/node_modules")),
            None,
            "found itself"
        );
        assert_eq!(below.stops_above(&root.join("a/b.js")), None);
        assert!(
            !below.is_package(&root.join("a/Mail.app")),
            "no folder is one where the system has none"
        );
        assert_eq!(below.package_above(&root.join("a/Mail.app/b")), None);
    }

    #[test]
    fn a_package_is_found_and_never_entered_nor_left_out() {
        let before = LeftOut::none().fingerprint();
        crate::package::stand_in();
        assert_ne!(
            LeftOut::none().fingerprint(),
            before,
            "what a walk that entered packages made is made again"
        );
        let root = Path::new("/r/Tools.app");
        let below = rule(&[]).below(root, false);
        let app = root.join("Apps/Mail ü.app");
        assert!(below.is_package(&app));
        assert!(!below.leaves_out(&app), "no folder left out");
        assert!(
            !below.is_package(root),
            "a package asked walks what it holds"
        );
        assert!(!below.is_package(&root.join("Apps")));
        assert_eq!(
            below
                .package_above(&app.join("Contents/Info.plist"))
                .as_deref(),
            Some(app.as_path())
        );
        assert_eq!(
            below
                .package_above(&app.join("Contents/PlugIns/Part.app/x"))
                .as_deref(),
            Some(app.as_path()),
            "the topmost"
        );
        assert_eq!(below.package_above(&app), None, "found itself");
        assert_eq!(below.package_above(&root.join("Apps/notes.txt")), None);
        assert!(
            Arc::new(LeftOut::none())
                .below(root, false)
                .is_package(&app),
            "excluded:yes opens none"
        );
    }

    #[test]
    fn a_cache_says_so_with_a_signed_tag_read_as_asked() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("built");
        let plain = tmp.path().join("plain");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::create_dir_all(&plain).unwrap();
        std::fs::write(
            cache.join(CACHEDIR_TAG),
            b"Signature: 8a477f597d28d172789f06886806bc55\n# a tool\n",
        )
        .unwrap();
        std::fs::write(plain.join(CACHEDIR_TAG), b"Signature: none").unwrap();
        let left = Arc::new(LeftOut::ruled(Rule::of(&[Matcher::Holding(
            CACHEDIR_TAG.into(),
        )])));
        let below = left.below(tmp.path(), true);
        assert!(below.leaves_out(&cache));
        assert!(!below.leaves_out(&plain), "unsigned");
        assert_eq!(
            below.stops_above(&cache.join("it's built")).as_deref(),
            Some(cache.as_path())
        );
        std::fs::remove_file(cache.join(CACHEDIR_TAG)).unwrap();
        assert_eq!(
            below.stops_above(&cache.join("built too")).as_deref(),
            Some(cache.as_path()),
            "above an index's answers, read once while remembered"
        );
        assert!(
            !below.leaves_out(&cache),
            "a folder a walk finds is read as it is found"
        );
        assert!(
            !left.below(tmp.path(), false).leaves_out(&cache),
            "not probed"
        );
        assert!(!left.below(&cache, true).leaves_out(&cache), "its own root");
    }

    #[test]
    fn a_name_beside_the_file_of_its_tool_is_left_out_there_only() {
        let tmp = tempfile::tempdir().unwrap();
        let crate_dir = tmp.path().join("it's a crate");
        let other = tmp.path().join("shooting");
        for dir in [crate_dir.join("target"), other.join("target")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(crate_dir.join("Cargo.toml"), b"[package]").unwrap();
        let left = Arc::new(LeftOut::ruled(Rule::of(&[Matcher::Pattern {
            text: "target".into(),
            beside: Some("Cargo.toml".into()),
            names: Names::Folders,
        }])));
        let below = left.below(tmp.path(), true);
        assert!(below.leaves_out(&crate_dir.join("target")));
        assert!(
            !below.leaves_out(&other.join("target")),
            "a photographer's targets"
        );
        assert!(
            !left.names(&crate_dir.join("target")),
            "known only by looking"
        );
        // A walk that read the folders asks the names it read, as the
        // system compares them: the rule keeps its name folded where the
        // system folds case (a Mac, Windows), the folder lists it as
        // written.
        let read = |dir: &Path| {
            Held::of(
                std::fs::read_dir(dir)
                    .unwrap()
                    .map(|e| e.unwrap().file_name()),
            )
        };
        assert!(below.beside_among(&crate_dir.join("target"), &read(&crate_dir)));
        assert!(!below.beside_among(&other.join("target"), &read(&other)));
        let shouted = Held::of([std::ffi::OsString::from("CARGO.TOML")]);
        assert_eq!(
            below.beside_among(&crate_dir.join("target"), &shouted),
            cfg!(any(target_os = "macos", windows)),
            "another case is the same name where the system says so"
        );
    }

    #[test]
    fn a_marker_among_the_names_read_is_one_as_the_system_compares_names() {
        let tmp = tempfile::tempdir().unwrap();
        let built = tmp.path().join("built");
        std::fs::create_dir(&built).unwrap();
        std::fs::write(
            built.join("CACHEDIR.TAG"),
            b"Signature: 8a477f597d28d172789f06886806bc55\n",
        )
        .unwrap();
        let left = Arc::new(LeftOut::ruled(Rule::of(&[]).holding("CACHEDIR.TAG")));
        let below = left.below(tmp.path(), true);
        let names = |names: &[&str]| Held::of(names.iter().map(std::ffi::OsString::from));
        assert!(below.marked_among(&built, &names(&["CACHEDIR.TAG"])));
        assert!(!below.marked_among(&built, &names(&["other"])));
        assert_eq!(
            below.marked_among(&built, &names(&["cachedir.tag"])),
            cfg!(any(target_os = "macos", windows)),
        );
    }

    #[test]
    fn a_file_named_is_left_out_and_a_folder_of_that_name_is_not() {
        let left = Arc::new(LeftOut::ruled(Rule::of(&[Matcher::Pattern {
            text: "*.log".into(),
            beside: None,
            names: Names::Files,
        }])));
        let tmp = tempfile::tempdir().unwrap();
        let below = left.below(tmp.path(), false);
        assert!(below.names_files());
        assert!(below.leaves_out_file(&tmp.path().join("a's run.log")));
        assert!(!below.leaves_out_file(&tmp.path().join("run.txt")));
        assert!(
            !below.leaves_out(&tmp.path().join("a.log")),
            "folders: not it"
        );
        // A path whose kind is not known is looked at.
        std::fs::create_dir(tmp.path().join("dir.log")).unwrap();
        assert!(!below.leaves_out_path(&tmp.path().join("dir.log")));
        assert!(below.leaves_out_path(&tmp.path().join("gone.log")));
        // Rules that name only folders ask nothing of a file.
        assert!(
            !rule(&["node_modules"])
                .below(tmp.path(), false)
                .names_files()
        );
    }

    /// A snapshot is asked of a subvolume's top alone, below the root, by a
    /// walk that reads folders, and never with `excluded:yes`: none of
    /// these opens anything (`fs::snapshot` holds what btrfs says).
    #[test]
    fn a_snapshot_is_asked_only_where_it_may_be_passed_over() {
        let root = Path::new("/fixture/root");
        let below = rule(&[]).below(root, true);
        let top = crate::fs::snapshot::SUBVOLUME_ROOT;
        assert!(
            !below.passes_over(&root.join("a"), Some(5)),
            "not a subvolume's top"
        );
        assert!(!below.passes_over(root, Some(top)), "the root itself");
        assert!(
            !below.passes_over(Path::new("/elsewhere/a"), Some(top)),
            "not below"
        );
        let remote = rule(&[]).below(root, false);
        assert!(
            !remote.passes_over(&root.join("a"), Some(top)),
            "not read there"
        );
        let all = Arc::new(LeftOut::none()).below(root, true);
        assert!(!all.passes_over(&root.join("a"), Some(top)), "excluded:yes");
        // A folder not there is none, asked once.
        assert!(!below.passes_over(&root.join("gone"), None));
        assert_ne!(
            LeftOut::none().fingerprint(),
            LeftOut::ruled(Rule::default()).fingerprint(),
            "what passes a snapshot over is not what walks it"
        );
    }

    /// A walk keeps nothing of the folders it finds, and remembers no more
    /// than `KEPT` of those above the paths it is handed: a walk of a
    /// million folders weighs what one of ten does. Where nothing could be
    /// read, nothing is remembered.
    #[test]
    fn a_walk_keeps_no_more_than_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let left = Arc::new(LeftOut::ruled(Rule::of(&[Matcher::Pattern {
            text: "target".into(),
            beside: Some("Cargo.toml".into()),
            names: Names::Folders,
        }])));
        let mut below = left.below(tmp.path(), true);
        // As though btrfs held it: each folder's inode is read.
        below.btrfs = true;
        for n in 0..2 * KEPT {
            let dir = tmp.path().join(format!("folder {n}, été"));
            assert!(!below.leaves_out(&dir));
            assert!(below.stops_above(&dir.join("deeper/it's a file")).is_none());
            assert!(below.above.lock().len() <= KEPT);
        }
        let quiet = rule(&["node_modules"]).below(tmp.path(), false);
        for n in 0..16 {
            let file = tmp.path().join(format!("folder {n}/it's a file"));
            assert!(quiet.stops_above(&file).is_none());
        }
        assert!(quiet.above.lock().is_empty(), "nothing read, nothing kept");
    }

    #[test]
    fn the_fingerprint_is_the_rules_whatever_their_order() {
        let a = LeftOut::listed(["node_modules", "~/.cargo"]);
        let b = LeftOut::listed(["~/.cargo", "node_modules", " node_modules "]);
        assert_eq!(a.fingerprint(), b.fingerprint());
        assert_ne!(
            a.fingerprint(),
            LeftOut::listed(["node_modules"]).fingerprint()
        );
        assert_ne!(a.fingerprint(), LeftOut::none().fingerprint());
    }

    /// The kernel's own filesystems are left out where the rules name them,
    /// told by the mount table wherever they are mounted, never by a name;
    /// a walk asked of one walks it.
    #[test]
    fn the_kernel_filesystems_are_left_out_where_the_rules_name_them() {
        let root = Path::new("/pretended for kernel mounts");
        let proc = root.join("chroot/proc");
        crate::fs::reach::pretend_kernel_mount(&proc);
        let named = Arc::new(LeftOut::ruled(Rule::of(&[Matcher::Mounted(
            crate::exclusions::Filesystems::Kernel,
        )])));
        assert!(named.below(root, false).leaves_out(&proc));
        assert!(
            !named
                .below(root, false)
                .leaves_out(&root.join("chroot/home/proc")),
            "a folder named so is no mount"
        );
        assert!(!named.below(&proc, false).leaves_out(&proc), "its own root");
        // Asked without walking (the tags index), the rule says so too.
        assert!(named.names(&proc));
        assert!(
            named
                .below(root, false)
                .stops_above(&proc.join("1/environ"))
                .is_some()
        );
        assert!(!named.names(&root.join("chroot/home/proc")));
        let unnamed = Arc::new(LeftOut::ruled(Rule::default()));
        assert!(!unnamed.below(root, false).leaves_out(&proc), "unticked");
        assert!(!unnamed.names(&proc), "unticked");
        assert!(!LeftOut::none().fingerprint().eq(&named.fingerprint()));
        assert_ne!(named.fingerprint(), unnamed.fingerprint());
    }
}
