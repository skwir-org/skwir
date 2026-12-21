//! skwir's own folders, where each system keeps an application's: its
//! settings, its state (the window as it was left), the user's data (what
//! they made in skwir) and its throwaway cache (ADR-035). On Linux the XDG base
//! directories, read one way (`crate::xdg`); on macOS
//! `~/Library/Application Support` and `~/Library/Caches`; on Windows the
//! roaming and the local application data (`%APPDATA%`,
//! `%LOCALAPPDATA%`). What other applications share (the desktop's
//! bookmarks, its trash, its thumbnails) is not skwir's and keeps its
//! own place.
//!
//! What a running skwir keeps for the session alone (its sockets, the
//! marker of the one that takes launches, its mount points) is in
//! [`runtime`], every folder there made through [`private`].
//!
//! What a package carries beside skwir's programs (its helpers, the type
//! database, the licences, the fonts; a helper's own libraries) is looked
//! for from the folder of the running program, [`program`], its links
//! followed: never from `current_exe`'s parent.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The folder skwir's settings are kept in (`…/skwir`).
pub fn config() -> Option<PathBuf> {
    configuration().map(|dir| dir.join("skwir"))
}

/// The folder each system keeps its applications' settings in, the
/// user's: `$XDG_CONFIG_HOME` (`~/.config`) on Linux, `~/Library/Application
/// Support` on macOS, the roaming application data (`%APPDATA%`) on
/// Windows.
pub fn configuration() -> Option<PathBuf> {
    #[cfg(any(target_os = "macos", windows))]
    let dir = dirs::config_dir();
    #[cfg(not(any(target_os = "macos", windows)))]
    let dir = crate::xdg::config_home();
    dir
}

/// The folder skwir keeps its state in (`…/skwir`): the window as it was
/// left, apart from the settings (ADR-056). `$XDG_STATE_HOME` on Linux;
/// beside the settings on macOS, which has no folder of the kind; the
/// local application data on Windows, state being this machine's.
pub fn state() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let dir = config();
    #[cfg(windows)]
    let dir = dirs::data_local_dir().map(|dir| dir.join("skwir"));
    #[cfg(not(any(target_os = "macos", windows)))]
    let dir = crate::xdg::state_home().map(|dir| dir.join("skwir"));
    dir
}

/// The folder skwir keeps what the user made in it in (`…/skwir`): saved
/// searches, pinned tags, tags' colours, apart from the settings
/// (ADR-057). `$XDG_DATA_HOME` on Linux; the settings' own folder on macOS
/// and Windows, whose application data is one folder.
pub fn data() -> Option<PathBuf> {
    #[cfg(any(target_os = "macos", windows))]
    let dir = config();
    #[cfg(not(any(target_os = "macos", windows)))]
    let dir = crate::xdg::data_home().map(|dir| dir.join("skwir"));
    dir
}

/// Skwir's bookmarks on Windows, its own, kept with its settings
/// ([`config`]) in GTK's format: GTK's file is GIMP's and Inkscape's where
/// they share it, and Explorer's Quick Access is another list
/// (`docs/PORTING.md`). Kept until 0.9.3 in Linux's folder for GTK's
/// (`~\.config\gtk-3.0`), moved from as Skwir starts (`move_earlier`), or
/// copied where `XDG_CONFIG_HOME` names it ([`Kind::SharedBookmarks`]).
#[cfg(windows)]
pub fn bookmarks() -> Option<PathBuf> {
    config().map(|dir| dir.join(BOOKMARKS))
}

/// The name of Skwir's bookmarks file on Windows, GTK's ([`bookmarks`]).
#[cfg(windows)]
const BOOKMARKS: &str = "bookmarks";

/// The grammars' folder (`…/skwir/grammars`): the user's grammars'
/// repositories, built here or not, and `languages.toml`
/// (`skwir_platform::grammars::folder`), none of which Skwir can make
/// again. With what is installed ([`installed`]): built for this machine,
/// never in a folder a roaming profile carries to another. On Windows
/// until 0.9.3 in the roaming application data, moved from as Skwir
/// starts (`move_earlier`).
pub fn grammars() -> Option<PathBuf> {
    installed().map(|dir| dir.join(GRAMMARS))
}

/// The name of the grammars' folder ([`grammars`]).
const GRAMMARS: &str = "grammars";

/// The folder skwir keeps what is installed into it in (`…/skwir`): model
/// packs, plugins from outside, the map's places, each a folder of its own
/// there (`models`, `plugins`, `places`). Large, and this machine's:
/// `$XDG_DATA_HOME/skwir` on Linux, as [`data`]; on macOS its data folder
/// (`~/Library/Application Support/skwir`); on Windows the local
/// application data (`%LOCALAPPDATA%\skwir`), which no roaming profile
/// carries to another machine.
pub fn installed() -> Option<PathBuf> {
    #[cfg(windows)]
    let dir = dirs::data_local_dir().map(|dir| dir.join("skwir"));
    #[cfg(not(windows))]
    let dir = data();
    dir
}

/// What [`installed`] holds, each a folder of its own.
#[cfg(any(not(target_os = "linux"), test))]
const INSTALLED: [&str; 3] = ["models", "plugins", "places"];

/// What an earlier Skwir kept off Linux where this one keeps it no more:
/// the folder it was in, its names there, the folder they go to, and how
/// they come there.
#[cfg(not(target_os = "linux"))]
struct Earlier {
    old: PathBuf,
    names: &'static [&'static str],
    new: PathBuf,
    kind: Kind,
}

/// What an earlier Skwir kept, which says how it comes where this one
/// keeps it ([`move_names`]). Nothing is ever replaced; what is in use
/// (Windows: a file open, a folder holding one) stays and is moved at a
/// later start, by itself.
#[cfg(any(not(target_os = "linux"), test))]
#[cfg_attr(
    all(target_os = "macos", not(test)),
    allow(dead_code, reason = "bookmarks and grammars move on Windows alone")
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// What is installed: moved, a folder name by name into one there;
    /// what stays is said. The old folder, Skwir's alone, goes once
    /// emptied.
    Installed,
    /// Windows' bookmarks file, Skwir's alone (`~\.config\gtk-3.0`, where
    /// no program of the system's reads GTK's): moved, or where Skwir
    /// keeps one already, merged into it line by line, a folder's line
    /// it has kept where it is, and the old one removed.
    Bookmarks,
    /// GTK's bookmarks file where `XDG_CONFIG_HOME` is set, which GTK's
    /// programs on Windows (GIMP, Inkscape) read there too: copied, once,
    /// where Skwir keeps none yet, and left to them.
    SharedBookmarks,
    /// The grammars' folder, the user's own (repositories,
    /// `languages.toml`), which nothing makes again: moved as what is
    /// installed is, name by name, nothing removed, what stays said. The
    /// old folder keeps Skwir's settings, and stays.
    Grammars,
}

#[cfg(any(not(target_os = "linux"), test))]
impl Kind {
    /// Whether the old folder is Skwir's alone, to go once emptied.
    fn alone(self) -> bool {
        matches!(self, Kind::Installed | Kind::Bookmarks)
    }
}

/// Each of [`Earlier`], all kept until 0.9.3: model packs, plugins from
/// outside and the map's places, in Linux's folder (`~/.local/share/skwir`,
/// `xdg::until_moved`), go into [`installed`], as the system keeps them;
/// on Windows, the bookmarks, in Linux's folder for GTK's
/// (`~\.config\gtk-3.0`), go with Skwir's settings ([`bookmarks`]), GTK's
/// own copied where `XDG_CONFIG_HOME` names it ([`Kind::SharedBookmarks`]),
/// and the grammars' folder, in the roaming application data with them,
/// goes with what is installed ([`grammars`]). A Mac keeps its
/// grammars where it did: its application data is one folder.
#[cfg(not(target_os = "linux"))]
fn earlier() -> Vec<Earlier> {
    let mut moves = Vec::new();
    if let (Some(old), Some(new)) = (
        crate::xdg::until_moved::data_home().map(|dir| dir.join("skwir")),
        installed(),
    ) {
        moves.push(Earlier {
            old,
            names: &INSTALLED,
            new,
            kind: Kind::Installed,
        });
    }
    #[cfg(windows)]
    if let (Some(old), Some(new)) = (
        crate::xdg::until_moved::config_home().map(|dir| dir.join("gtk-3.0")),
        config(),
    ) {
        moves.push(Earlier {
            old,
            names: &[BOOKMARKS],
            new,
            kind: if crate::xdg::until_moved::config_home_set() {
                Kind::SharedBookmarks
            } else {
                Kind::Bookmarks
            },
        });
    }
    #[cfg(windows)]
    if let (Some(old), Some(new)) = (config(), installed()) {
        moves.push(Earlier {
            old,
            names: &[GRAMMARS],
            new,
            kind: Kind::Grammars,
        });
    }
    moves
}

/// Move what an earlier Skwir kept off Linux where this one keeps it no
/// more ([`earlier`]). Called as Skwir starts (`skwir::at_start`: every
/// start that adds plugins, with a window or without), before the plugins
/// from outside are looked for and anything reads what was moved: once
/// moved, the old folders are gone, and each start asks no more than
/// whether each is there. Nothing is replaced nor removed: what could not
/// be moved is left where it was, and said ([`Left`]).
/// To be let go of at 0.11.0.
#[cfg(not(target_os = "linux"))]
pub fn move_earlier() -> Vec<Left> {
    earlier()
        .iter()
        .filter_map(|earlier| {
            move_names(
                &earlier.old,
                earlier.names,
                &earlier.new,
                earlier.kind,
                &|from, to| crate::op::sys::rename_noreplace(from, to),
            )
        })
        .collect()
}

/// What a move as Skwir starts left where an earlier Skwir kept it
/// ([`move_earlier`]): the folder it stayed in, which its notice offers to
/// show ([`Left::show`]), and what of it stayed, as named in that folder
/// (`plugins/hex`).
#[cfg(any(not(target_os = "linux"), test))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Left {
    /// Where an earlier Skwir kept it.
    pub folder: PathBuf,
    /// Where Skwir keeps it now.
    pub to: PathBuf,
    /// What stayed because where Skwir keeps it now holds its name
    /// already.
    pub taken: Vec<PathBuf>,
    /// What could not be moved at all: another volume, or refused.
    pub unmoved: Vec<PathBuf>,
    /// What is in use (Windows: a file open, a folder holding one): moved
    /// at a later start, by itself.
    pub in_use: Vec<PathBuf>,
}

#[cfg(any(not(target_os = "linux"), test))]
impl Left {
    /// What its notice says, a sentence for each reason with its level:
    /// the names taken, then what could not be moved, each a warning (the
    /// user must act), then what is in use, a note (the next start moves
    /// it). Names, never the two folders' paths: Show opens the one, and
    /// the other is said only where the user must move something there.
    pub fn said(&self) -> Vec<(crate::app::NotifyLevel, crate::words::Words)> {
        use crate::app::NotifyLevel::{Info, Warning};
        let mut said = Vec::new();
        if !self.taken.is_empty() {
            said.push((Warning, crate::words!(
                folders_left_taken = "{ $count ->
                    [1] { $names } stayed where an earlier Skwir kept it: where Skwir keeps it now already holds one of that name. Move or remove it yourself.
                   *[other] { $names } stayed where an earlier Skwir kept them: where Skwir keeps them now already holds one of each name. Move or remove them yourself.
                }",
                names = listed(&self.taken),
                count = self.taken.len(),
                note = "A notice as Skwir starts on macOS or Windows, with a Show button that opens the folder they stayed in: an earlier version kept model packs, plugins from outside, the map's places, Windows' bookmarks or the grammars' folder elsewhere, and these could not be moved to where Skwir keeps them now, a file or folder of the same name being there already. names: the files and folders left, each as named in the folder they stayed in (plugins/hex), the last maybe how many more."
            )));
        }
        if !self.unmoved.is_empty() {
            said.push((Warning, crate::words!(
                folders_left_unmoved = "{ $count ->
                    [1] { $names } stayed where an earlier Skwir kept it: it could not be moved to { $to }, where Skwir keeps it now. Move it there yourself to keep using it.
                   *[other] { $names } stayed where an earlier Skwir kept them: they could not be moved to { $to }, where Skwir keeps them now. Move them there yourself to keep using them.
                }",
                names = listed(&self.unmoved),
                count = self.unmoved.len(),
                to = &self.to,
                note = "A notice as Skwir starts on macOS or Windows, with a Show button that opens the folder they stayed in: an earlier version kept model packs, plugins from outside, the map's places, Windows' bookmarks or the grammars' folder elsewhere, and these could not be moved at all (another drive, or the system refused). names: the files and folders left, each as named in the folder they stayed in (plugins), the last maybe how many more. to: the path of the folder they go to."
            )));
        }
        if !self.in_use.is_empty() {
            said.push((Info, crate::words!(
                folders_left_in_use = "{ $count ->
                    [1] { $names } stayed where an earlier Skwir kept it: it is in use. Skwir moves it at its next start.
                   *[other] { $names } stayed where an earlier Skwir kept them: they are in use. Skwir moves them at its next start.
                }",
                names = listed(&self.in_use),
                count = self.in_use.len(),
                note = "A notice as Skwir starts on macOS or Windows, with a Show button that opens the folder they stayed in: an earlier version kept model packs, plugins from outside, the map's places, Windows' bookmarks or the grammars' folder elsewhere, and these could not be moved where Skwir keeps them now because a program has a file of them open (an earlier Skwir still running, maybe). Nothing to do: the next start moves them. names: the files and folders left, each as named in the folder they stayed in (plugins/hex), the last maybe how many more."
            )));
        }
        said
    }

    /// The button of its notice, which opens the folder it stayed in.
    pub fn show_label() -> crate::words::Words {
        crate::words!(
            folders_left_show = "Show",
            note = "The button of the notice of files an earlier version kept elsewhere and Skwir could not move: opens, in Skwir, the folder they stayed in."
        )
    }

    /// Open the folder it stayed in, in Skwir: what its notice's button
    /// runs.
    pub fn show(&self) -> crate::command::Invocation {
        crate::command::Invocation::with_args(
            "navigate",
            &serde_json::json!({ "location": crate::os_path::PathArg::from(self.folder.as_path()) }),
        )
    }
}

/// `names` as a notice gives them, joined in the reader's language: at
/// most [`NAMED`], the first ones then how many more past that.
#[cfg(any(not(target_os = "linux"), test))]
fn listed(names: &[PathBuf]) -> crate::words::List {
    use crate::words::Arg;
    if names.len() <= NAMED {
        return crate::words::List::and(names.iter().map(PathBuf::as_path));
    }
    let shown = NAMED - 1;
    let mut items: Vec<Arg> = names[..shown].iter().map(Arg::from).collect();
    items.push(
        crate::words!(
            folders_left_more = "{ $count } more",
            count = names.len() - shown,
            note = "The last of the files and folders a notice names, those not named: how many."
        )
        .into(),
    );
    crate::words::List::and(items)
}

/// The most names a notice gives ([`listed`]).
#[cfg(any(not(target_os = "linux"), test))]
const NAMED: usize = 5;

/// How [`move_names`] renames, never replacing: the system's
/// (`op::sys::rename_noreplace`), or a test's.
#[cfg(any(not(target_os = "linux"), test))]
type Rename = dyn Fn(&Path, &Path) -> std::io::Result<()>;

/// Bring `names` from the folder `old` into `new` as their `kind` says,
/// each moved by `rename`; `old` removed once emptied where it was
/// Skwir's alone. What stayed and is said, if anything is.
#[cfg(any(not(target_os = "linux"), test))]
fn move_names(old: &Path, names: &[&str], new: &Path, kind: Kind, rename: &Rename) -> Option<Left> {
    // The one question asked at each start once moved.
    if std::fs::symlink_metadata(old).is_err() || same_folder(old, new) {
        return None;
    }
    let mut left = Left {
        folder: old.to_path_buf(),
        to: new.to_path_buf(),
        ..Left::default()
    };
    for name in names {
        let from = old.join(name);
        let to = new.join(name);
        if std::fs::symlink_metadata(&from).is_err()
            // GTK's, copied once: Skwir's own is kept from then on.
            || (kind == Kind::SharedBookmarks && std::fs::symlink_metadata(&to).is_ok())
        {
            continue;
        }
        let item = Path::new(name);
        if let Err(error) = std::fs::create_dir_all(new) {
            stayed(&error, &from, &to, item, &mut left);
            continue;
        }
        match kind {
            Kind::Installed | Kind::Grammars => moved(&from, &to, item, rename, &mut left),
            Kind::Bookmarks => merged(&from, &to, item, rename, &mut left),
            Kind::SharedBookmarks => {
                if let Err(error) = copied(&from, &to, rename) {
                    stayed(&error, &from, &to, item, &mut left);
                }
            }
        }
    }
    // Gone once it holds nothing more: anything else in it stays.
    if kind.alone() {
        remove_emptied(old);
    }
    left.taken.sort();
    left.unmoved.sort();
    left.in_use.sort();
    (!left.taken.is_empty() || !left.unmoved.is_empty() || !left.in_use.is_empty()).then_some(left)
}

/// Note in `left` that `from`, named `named`, stayed where it was to go
/// to `to`, for `error`: in use, or not to be moved at all.
#[cfg(any(not(target_os = "linux"), test))]
fn stayed(error: &std::io::Error, from: &Path, to: &Path, named: &Path, left: &mut Left) {
    if in_use(error, from, to) {
        left.in_use.push(named.to_path_buf());
    } else {
        left.unmoved.push(named.to_path_buf());
    }
}

/// Whether `error`, moving `from` to `to`, says it is in use, which a
/// later start moves: on Windows a file open without sharing
/// (`ERROR_SHARING_VIOLATION`, `ERROR_LOCK_VIOLATION`), or a refusal of
/// access (`ERROR_ACCESS_DENIED`) that its own open to be deleted tells is
/// one ([`refusal_in_use`]); elsewhere busy (a mount point). A refusal
/// that lasts (access control, an antivirus, Controlled Folder Access) is
/// none: never promised to move at the next start.
#[cfg(any(not(target_os = "linux"), test))]
fn in_use(error: &std::io::Error, from: &Path, to: &Path) -> bool {
    if cfg!(windows) {
        match error.raw_os_error() {
            Some(32 | 33) => return true,
            Some(5) => {
                return refusal_in_use(opened_to_delete(from), || {
                    to.parent().is_some_and(|into| {
                        tempfile::Builder::new()
                            .prefix(".skwir-")
                            .tempdir_in(into)
                            .is_ok()
                    })
                });
            }
            _ => {}
        }
    }
    error.kind() == std::io::ErrorKind::ResourceBusy
}

/// What Windows' refusal to move an item as it refuses access
/// (`ERROR_ACCESS_DENIED`) means, as its own open to be deleted went
/// (`opened`: whether it is a folder): in use where that open is refused
/// as shared (`ERROR_SHARING_VIOLATION`, `ERROR_LOCK_VIOLATION`: a program
/// has it open and lets no one delete it), or where it is a folder that
/// opens so and where it goes `takes` a folder (Windows refuses a
/// folder's move as access while a file in it is open). Else a refusal
/// that lasts: access control, an antivirus, Controlled Folder Access.
#[cfg(any(not(target_os = "linux"), test))]
fn refusal_in_use(opened: std::io::Result<bool>, takes: impl FnOnce() -> bool) -> bool {
    match opened {
        Err(error) => matches!(error.raw_os_error(), Some(32 | 33)),
        Ok(folder) => folder && takes(),
    }
}

/// `path` opened to be deleted (`DELETE`), shared with everyone, the link
/// itself, a folder too: whether it is a folder, or why it cannot be.
#[cfg(windows)]
fn opened_to_delete(path: &Path) -> std::io::Result<bool> {
    use std::os::windows::fs::OpenOptionsExt as _;
    use windows_sys::Win32::Storage::FileSystem as fs;
    // Not `file::open_regular`: a folder too, opened to tell why it was
    // refused, nothing read.
    let file = std::fs::OpenOptions::new()
        .access_mode(fs::DELETE | fs::FILE_READ_ATTRIBUTES)
        .share_mode(fs::FILE_SHARE_READ | fs::FILE_SHARE_WRITE | fs::FILE_SHARE_DELETE)
        .custom_flags(fs::FILE_FLAG_BACKUP_SEMANTICS | fs::FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    Ok(file.metadata()?.is_dir())
}

/// Windows alone refuses a move as it refuses access, and asks this.
#[cfg(all(not(windows), any(not(target_os = "linux"), test)))]
fn opened_to_delete(_: &Path) -> std::io::Result<bool> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// The most of a bookmarks file read: GTK's are a few lines.
#[cfg(any(not(target_os = "linux"), test))]
const BOOKMARKS_READ: u64 = 16 << 20;

/// Move the bookmarks file `from` to `to`, or where `to` is a file already
/// (a newer Skwir started before), merge it there line by line
/// ([`merged_lines`]) and remove it. What stays is noted in `left`.
#[cfg(any(not(target_os = "linux"), test))]
fn merged(from: &Path, to: &Path, named: &Path, rename: &Rename, left: &mut Left) {
    let error = match rename(from, to) {
        Ok(()) => return,
        Err(error) if went(&error, from) => return,
        Err(error) => error,
    };
    if !std::fs::symlink_metadata(to).is_ok_and(|meta| meta.is_file()) {
        if std::fs::symlink_metadata(to).is_ok() {
            left.taken.push(named.to_path_buf());
        } else {
            stayed(&error, from, to, named, left);
        }
        return;
    }
    let text = |path: &Path| crate::fs::file::read_regular_text(path, BOOKMARKS_READ);
    let merge = || -> std::io::Result<()> {
        let kept = text(to)?;
        let lines = merged_lines(&kept, &text(from)?);
        if lines != kept {
            let parent = to.parent().unwrap_or(Path::new("."));
            let mut staged = tempfile::Builder::new()
                .prefix(".skwir-")
                .tempfile_in(parent)?;
            std::io::Write::write_all(&mut staged, lines.as_bytes())?;
            crate::fs::file::take_place(staged, to)?;
        }
        std::fs::remove_file(from)
    };
    // Another Skwir starting at once merged it first: done.
    if let Err(error) = merge()
        && !went(&error, from)
    {
        stayed(&error, from, to, named, left);
    }
}

/// The lines of the bookmarks `kept`, then those of `earlier` naming a
/// folder (its first word, a URI) `kept` does not: a folder kept in both
/// keeps the line and the place `kept` gives it.
#[cfg(any(not(target_os = "linux"), test))]
fn merged_lines(kept: &str, earlier: &str) -> String {
    let folder = |line: &str| line.split(' ').next().unwrap_or_default().to_owned();
    let mut known: std::collections::HashSet<String> = kept
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(folder)
        .collect();
    let mut merged = kept.to_owned();
    for line in earlier.lines().filter(|line| !line.trim().is_empty()) {
        if known.insert(folder(line)) {
            if !merged.is_empty() && !merged.ends_with('\n') {
                merged.push('\n');
            }
            merged.push_str(line);
            merged.push('\n');
        }
    }
    merged
}

/// Copy the file `from` to `to`, where nothing is: written beside, then
/// put there by `rename`, never replacing (another Skwir starting at once
/// copied it first).
#[cfg(any(not(target_os = "linux"), test))]
fn copied(from: &Path, to: &Path, rename: &Rename) -> std::io::Result<()> {
    let bytes = crate::fs::file::read_regular(from, BOOKMARKS_READ)?;
    let parent = to.parent().unwrap_or(Path::new("."));
    let mut staged = tempfile::Builder::new()
        .prefix(".skwir-")
        .tempfile_in(parent)?;
    std::io::Write::write_all(&mut staged, &bytes)?;
    let staged = staged.into_temp_path();
    match rename(&staged, to) {
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        done => done,
    }
}

/// Whether `a` and `b` name one folder: alike, or one file however each
/// names it (a link above one of them; a name in another case, where the
/// volume ignores case). Not where `b` is not there yet.
#[cfg(any(not(target_os = "linux"), test))]
fn same_folder(a: &Path, b: &Path) -> bool {
    let id = |path: &Path| {
        std::fs::metadata(path)
            .ok()
            .and_then(|meta| crate::fs::stat::identity(path, &meta))
    };
    a == b || id(a).is_some_and(|a| id(b) == Some(a))
}

/// Move `from`, named `named` in the old folder, to `to`: whole where `to`
/// is not there; else, `to` a folder and `from` one, what it holds, name by
/// name, a name `to` has already kept where it is; else (a file there, a
/// link that leads nowhere) its name is taken. What stays is noted in
/// `left`.
#[cfg(any(not(target_os = "linux"), test))]
fn moved(from: &Path, to: &Path, named: &Path, rename: &Rename, left: &mut Left) {
    match rename(from, to) {
        Ok(()) => return,
        // Another skwir starting at once moved it first.
        Err(error) if went(&error, from) => return,
        // In use, another volume, or refused: left, moved at a later
        // start or by the user.
        Err(error) if std::fs::symlink_metadata(to).is_err() => {
            stayed(&error, from, to, named, left);
            return;
        }
        Err(_) => {}
    }
    if !std::fs::symlink_metadata(from).is_ok_and(|meta| meta.is_dir())
        || !std::fs::metadata(to).is_ok_and(|meta| meta.is_dir())
    {
        left.taken.push(named.to_path_buf());
        return;
    }
    let read = match std::fs::read_dir(from) {
        Ok(read) => read,
        Err(error) if went(&error, from) => return,
        Err(error) => {
            stayed(&error, from, to, named, left);
            return;
        }
    };
    for entry in read.flatten() {
        let into = to.join(entry.file_name());
        match rename(&entry.path(), &into) {
            Ok(()) => {}
            Err(error) if went(&error, &entry.path()) => {}
            // What Finder or Explorer left goes with the folder.
            Err(_) if is_litter(&entry) => {}
            // Where `to` has the name already, the one there stays.
            Err(_) if std::fs::symlink_metadata(&into).is_ok() => {
                left.taken.push(named.join(entry.file_name()));
            }
            Err(error) => stayed(
                &error,
                &entry.path(),
                &into,
                &named.join(entry.file_name()),
                left,
            ),
        }
    }
    remove_emptied(from);
}

/// Whether a rename of `from` failed with `error` because `from` went
/// meanwhile (another skwir starting at once moved it first): nothing
/// found, and nothing at `from` now. Nothing found where it goes (a link
/// there that leads nowhere; on Windows, a name under a file) moved
/// nothing.
#[cfg(any(not(target_os = "linux"), test))]
fn went(error: &std::io::Error, from: &Path) -> bool {
    error.kind() == std::io::ErrorKind::NotFound && std::fs::symlink_metadata(from).is_err()
}

/// What Finder writes into a folder it showed (`.DS_Store`), and Explorer
/// into one whose look was customised, its icon or picture
/// (`desktop.ini`): nothing of Skwir's, so never a name left in both nor
/// what keeps a folder moved from.
#[cfg(any(not(target_os = "linux"), test))]
const LITTER: [&str; 2] = [".DS_Store", "desktop.ini"];

/// Whether `entry` is a file of [`LITTER`].
#[cfg(any(not(target_os = "linux"), test))]
fn is_litter(entry: &std::fs::DirEntry) -> bool {
    let name = entry.file_name();
    LITTER.iter().any(|litter| {
        name.as_encoded_bytes()
            .eq_ignore_ascii_case(litter.as_bytes())
    }) && entry.file_type().is_ok_and(|kind| kind.is_file())
}

/// Remove the folder `folder` where it holds nothing but [`LITTER`], that
/// with it.
#[cfg(any(not(target_os = "linux"), test))]
fn remove_emptied(folder: &Path) {
    let mut litter = Vec::new();
    if let Ok(read) = std::fs::read_dir(folder) {
        for entry in read.flatten() {
            if !is_litter(&entry) {
                return;
            }
            litter.push(entry.path());
        }
    }
    for file in litter {
        let _ = std::fs::remove_file(file);
    }
    let _ = std::fs::remove_dir(folder);
}

/// The folder of skwir's throwaway cache: `…/skwir` on Linux and macOS,
/// `%LOCALAPPDATA%\skwir\cache` on Windows, whose local application data
/// is every application's folder of its own.
pub fn cache() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let dir = dirs::cache_dir().map(|dir| dir.join("skwir"));
    #[cfg(windows)]
    let dir = dirs::cache_dir().map(|dir| dir.join("skwir").join("cache"));
    #[cfg(not(any(target_os = "macos", windows)))]
    let dir = crate::xdg::cache_home().map(|dir| dir.join("skwir"));
    dir
}

/// The folder holding the running program, its links followed: the one
/// place what its package carries is looked for from (the module's
/// header), by skwir and by its helpers alike. On macOS `current_exe` is
/// the path the program was started by, so an app started through a link
/// on `PATH` (Homebrew's cask links `skwir` into its `bin`) finds its
/// bundle only so; Linux's is the program's own already. The path as the
/// system gave it where it cannot be followed, and on Windows, where a
/// followed path is a verbatim one (`\\?\`) and the program's own
/// already. Read once, from the disk: the first call is off the window's
/// thread.
pub fn program() -> Option<&'static Path> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| program_of(&std::env::current_exe().ok()?))
        .as_deref()
}

/// The folder holding `program`, as [`program`] finds the running one's:
/// for a test, given the path a program was started by.
pub fn program_of(program: &Path) -> Option<PathBuf> {
    #[cfg(unix)]
    if let Ok(followed) = std::fs::canonicalize(program) {
        return followed.parent().map(Path::to_path_buf);
    }
    program.parent().map(Path::to_path_buf)
}

/// The folder a running skwir keeps what is the session's alone in:
/// `$XDG_RUNTIME_DIR/skwir`, where the session has a runtime folder; else,
/// on Unix, one of the user's in the temporary folder: macOS's own
/// `$TMPDIR/skwir` (the user's alone), elsewhere `/tmp/skwir-<uid>`, a
/// name no other user's skwir takes. None on Windows, which has none.
/// Anything there may be a socket another program of the user's connects
/// to, so what makes it, or a folder in it, makes it with [`private`]: one
/// made with the default mode is open to all, and a socket made there
/// reachable by them. Every part of skwir names it through here, so all
/// agree on one folder.
///
/// The folder it is in is named as the mount table names what is in it,
/// once ([`session_runtime`], the temporary folder likewise): a mount's
/// point made there is found where it was made (`fs::reach::of`), and
/// known for skwir's. macOS's `$TMPDIR` (`/var/folders/…`) is
/// `/private/var/folders/…` there, `/var` being a link. Not `skwir`
/// itself: a link in its place is refused, never followed ([`private`]).
pub fn runtime() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            #[cfg(unix)]
            {
                Some(runtime_of(session_runtime()))
            }
            #[cfg(not(unix))]
            {
                session_runtime().map(|dir| dir.join("skwir"))
            }
        })
        .clone()
}

/// Where what must not be in the cache is written in the clear for a
/// while (what is taken out of an encrypted volume's files, a decrypted
/// file shown or edited: `sealed`): [`runtime`], in memory on Linux. On
/// Windows, which has none, `skwir` in the user's own temporary folder
/// (`%LOCALAPPDATA%\Temp`, closed to other users), on a disk as a Mac's
/// is. Nothing listens there. Made with [`private`].
pub fn in_clear() -> PathBuf {
    runtime().unwrap_or_else(|| std::env::temp_dir().join("skwir"))
}

/// The session's runtime folder (`$XDG_RUNTIME_DIR`, `xdg::runtime_dir`)
/// as the mount table names what is mounted in it: its links resolved
/// (`fs::reach::as_listed`), read once. skwir's mounts are made there
/// ([`runtime`]), GVfs and kio-fuse mount their bridges there, and each
/// is found by its point's text, which the kernel keeps resolved: a
/// runtime folder reached through a link (`/var/run/user/…`, a sandbox's)
/// would find none of them otherwise. A few stats of the session's own
/// folder, a `tmpfs`, the first time it is asked.
pub fn session_runtime() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| crate::xdg::runtime_dir().map(|dir| crate::fs::reach::as_listed(&dir)))
        .clone()
}

/// [`runtime`] on Unix, the session's runtime folder being `session`,
/// named as the mount table names it already.
#[cfg(unix)]
fn runtime_of(session: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = session {
        return dir.join("skwir");
    }
    let temporary = crate::fs::reach::as_listed(&std::env::temp_dir());
    #[cfg(target_os = "macos")]
    {
        temporary.join("skwir")
    }
    #[cfg(not(target_os = "macos"))]
    {
        temporary.join(format!("skwir-{}", rustix::process::getuid().as_raw()))
    }
}

/// `folder` made the user's alone: made where it is missing, with any
/// folder above it that is missing (mode 0700 on Unix), and refused unless
/// it is a folder of the user's (a link to one is refused). One of the
/// user's that is open to others, as a plain `create_dir_all` made
/// [`runtime`] before 0.4.0, is closed to them: only the user could have
/// put anything in it. On Windows, made where it is missing: the
/// folders skwir keeps there are the user's own already.
///
/// # Errors
/// When it cannot be made or closed, or is not the user's folder.
pub fn private(folder: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        let metadata = std::fs::symlink_metadata(folder)?;
        if !metadata.is_dir() || metadata.uid() != rustix::process::getuid().as_raw() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                crate::words!(
                    folders_not_private = "{ $path } is not the user's alone",
                    path = folder.display().to_string(),
                    note = "Why Skwir will not keep its session's files (its sockets, its mounts) in a folder: someone else owns it. The folder's path."
                ),
            ));
        }
        if metadata.mode() & 0o077 != 0 {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok(())
}

// The move off Linux, tried on every system: Windows' renames under Wine
// (`just test-windows`), a Mac's on GitHub's runner.
#[cfg(test)]
mod moving {
    use std::path::{Path, PathBuf};

    use super::{INSTALLED, Kind, Left, move_names, refusal_in_use};

    /// A folder of its own under the tests' (`~/.cache/skwir-tests`).
    fn root() -> tempfile::TempDir {
        let tests = dirs::home_dir().unwrap().join(".cache").join("skwir-tests");
        std::fs::create_dir_all(&tests).unwrap();
        tempfile::tempdir_in(tests).unwrap()
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    /// [`move_names`] of what is installed, by the system's renames.
    fn installed(old: &Path, new: &Path) -> Option<Left> {
        move_names(old, &INSTALLED, new, Kind::Installed, &|from, to| {
            crate::op::sys::rename_noreplace(from, to)
        })
    }

    /// What stayed of `old`, on its way to `new`.
    fn left(old: &Path, new: &Path, taken: &[PathBuf], unmoved: &[PathBuf]) -> Left {
        Left {
            folder: old.to_path_buf(),
            to: new.to_path_buf(),
            taken: taken.to_vec(),
            unmoved: unmoved.to_vec(),
            in_use: Vec::new(),
        }
    }

    /// What earlier versions kept in Linux's folder off Linux moves into
    /// the system's, whole where nothing is there, name by name where
    /// something is; nothing there is replaced, and what stays is named.
    /// What Finder and Explorer leave in a folder they showed is no name
    /// in both, and keeps no folder. The old folder goes once empty; a
    /// start after asks nothing more.
    #[test]
    fn what_was_kept_as_on_linux_moves_into_the_systems_folder() {
        let root = root();
        let old = root.path().join("local").join("share").join("skwir");
        let new = root.path().join("Application Support").join("skwir");
        write(&old.join("models").join("pack a").join("model.toml"), "a");
        // The places' folder is there already, only Explorer's file in both.
        write(&old.join("places").join("geonames.bin"), "p");
        write(&old.join("places").join("desktop.ini"), "old");
        write(&new.join("places").join("desktop.ini"), "new");
        // The plugins' folder is there already, one name in both.
        write(&old.join("plugins").join("hex").join("plugin.toml"), "old");
        std::fs::create_dir_all(old.join("plugins").join("netpbm")).unwrap();
        write(&new.join("plugins").join("hex").join("plugin.toml"), "new");
        // Finder showed the old folder.
        write(&old.join(".DS_Store"), "");

        assert_eq!(
            installed(&old, &new),
            Some(left(&old, &new, &[Path::new("plugins").join("hex")], &[])),
            "the name in both is left, and named; Explorer's file is no name"
        );
        assert_eq!(
            read(&new.join("models").join("pack a").join("model.toml")),
            "a"
        );
        assert_eq!(read(&new.join("places").join("geonames.bin")), "p");
        assert_eq!(read(&new.join("places").join("desktop.ini")), "new");
        assert!(new.join("plugins").join("netpbm").is_dir());
        assert_eq!(
            read(&new.join("plugins").join("hex").join("plugin.toml")),
            "new"
        );
        assert_eq!(
            read(&old.join("plugins").join("hex").join("plugin.toml")),
            "old"
        );
        assert!(!old.join("models").exists() && !old.join("places").exists());

        // Once what was left is moved by hand, the old folder goes, with
        // what Finder left in it.
        std::fs::remove_dir_all(old.join("plugins")).unwrap();
        assert_eq!(installed(&old, &new), None);
        assert!(!old.exists());
        assert_eq!(installed(&old, &new), None, "nothing to ask");
    }

    /// What cannot be renamed into the system's folder (it is on another
    /// volume) is left whole where it was, and named; nothing is copied.
    #[test]
    fn what_another_volume_holds_is_left_and_said() {
        let root = root();
        let old = root.path().join("old");
        let new = root.path().join("new");
        write(&old.join("models").join("pack").join("model.toml"), "a");
        write(&old.join("plugins").join("hex").join("plugin.toml"), "a");
        write(&new.join("plugins").join("netpbm").join("plugin.toml"), "b");
        let elsewhere = |_: &Path, _: &Path| -> std::io::Result<()> {
            Err(std::io::ErrorKind::CrossesDevices.into())
        };

        assert_eq!(
            move_names(&old, &INSTALLED, &new, Kind::Installed, &elsewhere),
            Some(left(
                &old,
                &new,
                &[],
                &[PathBuf::from("models"), Path::new("plugins").join("hex")]
            ))
        );
        assert_eq!(
            read(&old.join("models").join("pack").join("model.toml")),
            "a"
        );
        assert_eq!(
            read(&old.join("plugins").join("hex").join("plugin.toml")),
            "a"
        );
        assert!(!new.join("models").exists(), "nothing copied");
    }

    /// A rename that finds nothing is a move only where what was to move
    /// went (another skwir starting at once moved it first): where it is
    /// still, what was not found is where it goes, and it stays, said.
    #[test]
    fn nothing_found_is_moved_only_where_it_went() {
        let root = root();
        let (old, new) = (root.path().join("old"), root.path().join("new"));
        write(&old.join("models").join("pack").join("model.toml"), "a");
        let lost = |_: &Path, _: &Path| -> std::io::Result<()> {
            Err(std::io::ErrorKind::NotFound.into())
        };
        assert_eq!(
            move_names(&old, &INSTALLED, &new, Kind::Installed, &lost),
            Some(left(&old, &new, &[], &[PathBuf::from("models")]))
        );
        let first = |from: &Path, to: &Path| -> std::io::Result<()> {
            std::fs::rename(from, to)?;
            Err(std::io::ErrorKind::NotFound.into())
        };
        assert_eq!(
            move_names(&old, &INSTALLED, &new, Kind::Installed, &first),
            None
        );
        assert_eq!(
            read(&new.join("models").join("pack").join("model.toml")),
            "a"
        );
    }

    /// A name where it goes held by what is no folder (a file; a link that
    /// leads nowhere, its drive unplugged) is taken: what would go in it
    /// stays, and is said.
    #[test]
    fn a_name_held_by_what_is_no_folder_is_taken() {
        let root = root();
        let (old, new) = (root.path().join("old"), root.path().join("new"));
        write(&old.join("models").join("pack").join("model.toml"), "a");
        write(&old.join("plugins").join("hex").join("plugin.toml"), "a");
        write(&new.join("plugins"), "a file");
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.path().join("unplugged"), new.join("models")).unwrap();
        let taken: &[PathBuf] = if cfg!(unix) {
            &[PathBuf::from("models"), PathBuf::from("plugins")]
        } else {
            &[PathBuf::from("plugins")]
        };
        assert_eq!(installed(&old, &new), Some(left(&old, &new, taken, &[])));
        assert_eq!(
            read(&old.join("plugins").join("hex").join("plugin.toml")),
            "a"
        );
        if cfg!(unix) {
            assert_eq!(
                read(&old.join("models").join("pack").join("model.toml")),
                "a"
            );
        }
    }

    /// Two starts at once (the window and `skwir view`): bookmarks the
    /// first merged and removed meanwhile are done for the second, never
    /// said as left.
    #[test]
    fn bookmarks_another_start_merged_are_done() {
        let root = root();
        let (old, new) = (root.path().join("old"), root.path().join("new"));
        write(&old.join("bookmarks"), "file:///a\n");
        write(&new.join("bookmarks"), "file:///b\n");
        let first = |from: &Path, _: &Path| -> std::io::Result<()> {
            std::fs::remove_file(from)?;
            Err(std::io::ErrorKind::AlreadyExists.into())
        };
        assert_eq!(
            move_names(&old, &["bookmarks"], &new, Kind::Bookmarks, &first),
            None
        );
        assert_eq!(read(&new.join("bookmarks")), "file:///b\n");
    }

    /// Windows' bookmarks, Skwir's alone, move whole where Skwir keeps
    /// none; where it keeps some already (a newer Skwir started before),
    /// the earlier ones are merged in line by line, a folder in both kept
    /// as the newer file has it, and the old file goes with its folder.
    #[test]
    fn bookmarks_move_or_are_merged_line_by_line() {
        let root = root();
        let rename = |from: &Path, to: &Path| crate::op::sys::rename_noreplace(from, to);
        let (old, new) = (root.path().join("gtk"), root.path().join("skwir"));
        write(&old.join("bookmarks"), "file:///a A\n");
        assert_eq!(
            move_names(&old, &["bookmarks"], &new, Kind::Bookmarks, &rename),
            None
        );
        assert_eq!(read(&new.join("bookmarks")), "file:///a A\n");
        assert!(!old.exists(), "Skwir's alone, gone once emptied");

        write(&new.join("bookmarks"), "file:///a Kept\nfile:///c");
        write(
            &old.join("bookmarks"),
            "file:///b It's B\n\nfile:///a Earlier\nfile:///d%20e\n",
        );
        assert_eq!(
            move_names(&old, &["bookmarks"], &new, Kind::Bookmarks, &rename),
            None,
            "nothing left to say"
        );
        assert_eq!(
            read(&new.join("bookmarks")),
            "file:///a Kept\nfile:///c\nfile:///b It's B\nfile:///d%20e\n"
        );
        assert!(!old.exists());
    }

    /// GTK's bookmarks, where `XDG_CONFIG_HOME` names the folder GIMP and
    /// Inkscape keep them in too, are copied once where Skwir keeps none,
    /// and left to them: never removed, never merged again, never said.
    #[test]
    fn gtk_s_shared_bookmarks_are_copied_once_and_left() {
        let root = root();
        let rename = |from: &Path, to: &Path| crate::op::sys::rename_noreplace(from, to);
        let (gtk, new) = (root.path().join("gtk-3.0"), root.path().join("skwir"));
        write(&gtk.join("bookmarks"), "file:///a GIMP's\n");
        let shared = |rename: &super::Rename| {
            move_names(&gtk, &["bookmarks"], &new, Kind::SharedBookmarks, rename)
        };
        assert_eq!(shared(&rename), None);
        assert_eq!(read(&new.join("bookmarks")), "file:///a GIMP's\n");
        assert_eq!(read(&gtk.join("bookmarks")), "file:///a GIMP's\n", "left");

        // Skwir's changed since, GTK's too: each keeps its own.
        write(&new.join("bookmarks"), "file:///b\n");
        write(&gtk.join("bookmarks"), "file:///c Inkscape's\n");
        assert_eq!(shared(&rename), None);
        assert_eq!(read(&new.join("bookmarks")), "file:///b\n");
        assert_eq!(read(&gtk.join("bookmarks")), "file:///c Inkscape's\n");
        assert!(
            std::fs::read_dir(&new)
                .unwrap()
                .all(|entry| entry.unwrap().file_name() == "bookmarks"),
            "nothing staged left beside"
        );
    }

    /// The grammars' folder is the user's (repositories, `languages.toml`),
    /// which nothing makes again: moved as what is installed is, name by
    /// name, nothing removed, a name taken where they go said, as what
    /// could not be moved at all (the roaming folder on a server). The
    /// roaming folder they leave keeps Skwir's settings, and stays.
    #[test]
    fn grammars_move_name_by_name_and_what_stays_is_said() {
        let root = root();
        let rename = |from: &Path, to: &Path| crate::op::sys::rename_noreplace(from, to);
        let (roaming, local) = (root.path().join("roaming"), root.path().join("local"));
        let grammars = |folder: &Path| folder.join("grammars");
        let grammar = |folder: &Path, name: &str| grammars(folder).join(name).join("grammar.dll");
        write(&roaming.join("settings.toml"), "kept");
        write(&grammar(&roaming, "rust"), "earlier");
        write(&grammar(&roaming, "toml"), "earlier");
        write(&grammars(&roaming).join("languages.toml"), "mine");
        write(&grammar(&local, "rust"), "built");
        assert_eq!(
            move_names(&roaming, &["grammars"], &local, Kind::Grammars, &rename),
            Some(left(
                &roaming,
                &local,
                &[Path::new("grammars").join("rust")],
                &[]
            ))
        );
        assert_eq!(read(&grammar(&local, "rust")), "built");
        assert_eq!(
            read(&grammar(&roaming, "rust")),
            "earlier",
            "nothing removed"
        );
        assert_eq!(read(&grammar(&local, "toml")), "earlier");
        assert_eq!(read(&grammars(&local).join("languages.toml")), "mine");
        assert_eq!(read(&roaming.join("settings.toml")), "kept");

        // Where they go is a file: all of them stay, said.
        let (roaming, local) = (
            root.path().join("a").join("roaming"),
            root.path().join("a").join("local"),
        );
        write(&grammar(&roaming, "rust"), "earlier");
        write(&grammars(&local), "a file");
        assert_eq!(
            move_names(&roaming, &["grammars"], &local, Kind::Grammars, &rename),
            Some(left(&roaming, &local, &[PathBuf::from("grammars")], &[]))
        );
        assert_eq!(read(&grammar(&roaming, "rust")), "earlier");

        // Never moved (another volume): they stay, said, a warning.
        let (roaming, local) = (
            root.path().join("b").join("roaming"),
            root.path().join("b").join("local"),
        );
        write(&grammar(&roaming, "rust"), "earlier");
        let elsewhere = |_: &Path, _: &Path| -> std::io::Result<()> {
            Err(std::io::ErrorKind::CrossesDevices.into())
        };
        let stayed = move_names(&roaming, &["grammars"], &local, Kind::Grammars, &elsewhere);
        assert_eq!(
            stayed,
            Some(left(&roaming, &local, &[], &[PathBuf::from("grammars")]))
        );
        assert_eq!(
            stayed.unwrap().said()[0].0,
            crate::app::NotifyLevel::Warning
        );
        assert_eq!(read(&grammar(&roaming, "rust")), "earlier");
    }

    /// Windows refuses a move as it refuses access for a refusal that
    /// lasts (access control, an antivirus, Controlled Folder Access) and
    /// for a folder holding a file open: the item's own open to be deleted
    /// tells them apart, and only what is in use is said to move at the
    /// next start.
    #[test]
    fn a_refusal_is_in_use_only_where_the_item_is_held() {
        let refused = |code| Err(std::io::Error::from_raw_os_error(code));
        let never = || -> bool { unreachable!("a folder opened alone asks where it goes") };
        assert!(refusal_in_use(refused(32), never), "open without sharing");
        assert!(refusal_in_use(refused(33), never), "locked");
        assert!(!refusal_in_use(refused(5), never), "a refusal that lasts");
        assert!(
            refusal_in_use(Ok(true), || true),
            "a file in the folder open"
        );
        assert!(!refusal_in_use(Ok(true), || false), "where it goes refuses");
        assert!(
            !refusal_in_use(Ok(false), never),
            "a file refused elsewhere"
        );
    }

    /// Windows tells a file held open by another, which lets no one delete
    /// it, from one that is not, and a folder from a file, as the move's
    /// refusal is read ([`opened_to_delete`]).
    #[cfg(windows)]
    #[test]
    fn an_item_held_open_is_told_by_its_open_to_be_deleted() {
        use super::opened_to_delete;
        use std::os::windows::fs::OpenOptionsExt as _;
        let root = root();
        let file = root.path().join("held.toml");
        write(&file, "a");
        assert!(!opened_to_delete(&file).unwrap(), "a file");
        assert!(opened_to_delete(root.path()).unwrap(), "a folder");
        // FILE_SHARE_READ alone: no one else may delete it.
        let _held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&file)
            .unwrap();
        assert_eq!(
            opened_to_delete(&file).unwrap_err().raw_os_error(),
            Some(32)
        );
    }

    /// What is in use stays, said as moved at the next start, which moves
    /// it: a folder whole or a name in it, a bookmarks file.
    #[test]
    fn what_is_in_use_stays_and_moves_at_the_next_start() {
        let root = root();
        let (old, new) = (root.path().join("old"), root.path().join("new"));
        write(&old.join("models").join("pack").join("model.toml"), "a");
        write(&old.join("plugins").join("hex").join("plugin.toml"), "a");
        write(&new.join("plugins").join("netpbm").join("plugin.toml"), "b");
        let busy = |_: &Path, _: &Path| -> std::io::Result<()> {
            Err(std::io::ErrorKind::ResourceBusy.into())
        };
        assert_eq!(
            move_names(&old, &INSTALLED, &new, Kind::Installed, &busy),
            Some(Left {
                in_use: vec![PathBuf::from("models"), Path::new("plugins").join("hex")],
                ..left(&old, &new, &[], &[])
            })
        );
        assert_eq!(installed(&old, &new), None, "the next start moves them");
        assert_eq!(
            read(&new.join("plugins").join("hex").join("plugin.toml")),
            "a"
        );

        let (gtk, skwir) = (root.path().join("gtk"), root.path().join("skwir"));
        write(&gtk.join("bookmarks"), "file:///a\n");
        assert_eq!(
            move_names(&gtk, &["bookmarks"], &skwir, Kind::Bookmarks, &busy),
            Some(Left {
                in_use: vec![PathBuf::from("bookmarks")],
                ..left(&gtk, &skwir, &[], &[])
            })
        );
        assert_eq!(read(&gtk.join("bookmarks")), "file:///a\n");
    }

    /// What moves at start, from where to where, and which old folder goes
    /// once emptied: Linux's data folder is Skwir's alone, so is GTK's
    /// folder on Windows, where only Skwir kept bookmarks; Windows' roaming
    /// folder keeps Skwir's settings. Nothing is read or moved.
    #[cfg(not(target_os = "linux"))]
    #[test]
    fn what_moves_at_start_goes_to_the_systems_folders() {
        let moves: Vec<(&[&str], PathBuf, PathBuf, Kind)> = super::earlier()
            .into_iter()
            .map(|earlier| (earlier.names, earlier.old, earlier.new, earlier.kind))
            .collect();
        let until_moved = crate::xdg::until_moved::data_home().unwrap();
        #[allow(unused_mut, reason = "Windows' moves are added")]
        let mut expected: Vec<(&[&str], PathBuf, PathBuf, Kind)> = vec![(
            &INSTALLED[..],
            until_moved.join("skwir"),
            super::installed().unwrap(),
            Kind::Installed,
        )];
        #[cfg(windows)]
        {
            let config = super::config().unwrap();
            assert_ne!(config, super::installed().unwrap(), "roaming, local");
            assert_eq!(super::bookmarks(), Some(config.join("bookmarks")));
            assert_eq!(
                super::grammars(),
                Some(super::installed().unwrap().join("grammars"))
            );
            let gtk = crate::xdg::until_moved::config_home()
                .unwrap()
                .join("gtk-3.0");
            // GTK's own, GIMP's too, where the variable is set.
            let bookmarks = if crate::xdg::until_moved::config_home_set() {
                Kind::SharedBookmarks
            } else {
                Kind::Bookmarks
            };
            expected.push((&["bookmarks"][..], gtk, config.clone(), bookmarks));
            expected.push((
                &["grammars"][..],
                config,
                super::installed().unwrap(),
                Kind::Grammars,
            ));
        }
        #[cfg(target_os = "macos")]
        assert_eq!(
            super::grammars(),
            super::data().map(|data| data.join("grammars")),
            "a Mac's grammars stay where they were"
        );
        assert_eq!(moves, expected);
    }

    /// One folder named two ways (a link above Linux's folder leading to
    /// the system's) is not moved onto itself, nor said left at each start.
    #[cfg(unix)]
    #[test]
    fn one_folder_named_two_ways_is_not_moved_onto_itself() {
        let root = root();
        let system = root.path().join("Application Support");
        let new = system.join("skwir");
        write(&new.join("models").join("pack").join("model.toml"), "a");
        std::fs::create_dir_all(root.path().join("local")).unwrap();
        std::os::unix::fs::symlink(&system, root.path().join("local").join("share")).unwrap();
        let old = root.path().join("local").join("share").join("skwir");

        assert_eq!(installed(&old, &new), None, "nothing left");
        assert_eq!(
            read(&new.join("models").join("pack").join("model.toml")),
            "a"
        );
    }

    /// The notice names what stayed, never the two folders' paths, at
    /// most five names, the last how many more; what could not be moved
    /// says where it goes. What the user must act on is a warning, what
    /// the next start moves a note. Its button shows the folder it stayed
    /// in.
    #[test]
    fn the_notice_names_what_stayed_and_shows_its_folder() {
        use crate::app::NotifyLevel::{self, Info, Warning};
        let names = |names: &[&str]| -> Vec<PathBuf> { names.iter().map(PathBuf::from).collect() };
        let old = PathBuf::from("old folder");
        let new = PathBuf::from("new folder");
        let one = Left {
            folder: old.clone(),
            to: new.clone(),
            taken: names(&["hex"]),
            unmoved: Vec::new(),
            in_use: Vec::new(),
        };
        let said = |left: &Left| -> Vec<(NotifyLevel, String)> {
            left.said()
                .iter()
                .map(|(level, said)| (*level, said.english()))
                .collect()
        };
        assert_eq!(
            said(&one),
            [(
                Warning,
                "hex stayed where an earlier Skwir kept it: where Skwir keeps it now already holds one of that name. Move or remove it yourself.".to_owned()
            )]
        );
        let many = Left {
            taken: names(&["a", "b", "c", "d", "e", "f", "g"]),
            unmoved: names(&["models", "places"]),
            in_use: names(&["bookmarks"]),
            ..one.clone()
        };
        // What the user must act on warns; what the next start moves is a
        // note.
        assert_eq!(
            said(&many),
            [
                (
                    Warning,
                    "a, b, c, d, and 3 more stayed where an earlier Skwir kept them: where Skwir keeps them now already holds one of each name. Move or remove them yourself.".to_owned()
                ),
                (
                    Warning,
                    "models and places stayed where an earlier Skwir kept them: they could not be moved to new folder, where Skwir keeps them now. Move them there yourself to keep using them.".to_owned()
                ),
                (
                    Info,
                    "bookmarks stayed where an earlier Skwir kept it: it is in use. Skwir moves it at its next start.".to_owned()
                ),
            ]
        );
        assert_eq!(
            one.show(),
            crate::command::Invocation::with_args(
                "navigate",
                &serde_json::json!({ "location": "old folder" })
            )
        );
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::{private, program_of, runtime_of};

    /// A program started through a link is in the folder of the file the
    /// link names, not the link's: a Mac's app linked into Homebrew's
    /// `bin` is in its bundle's `MacOS`. A path that cannot be followed is
    /// taken as given.
    #[test]
    fn a_program_started_through_a_link_is_in_its_own_folder() {
        let root = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(root.path()).unwrap();
        let macos = root.join("skwir.app/Contents/MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::write(macos.join("skwir"), "").unwrap();
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::os::unix::fs::symlink(macos.join("skwir"), bin.join("skwir")).unwrap();
        assert_eq!(program_of(&bin.join("skwir")), Some(macos.clone()));
        assert_eq!(program_of(&macos.join("skwir")), Some(macos));
        assert_eq!(program_of(&bin.join("gone/skwir")), Some(bin.join("gone")));
    }

    /// The session's runtime folder holds skwir's; where it has none, the
    /// user's own in the temporary folder, named for the user on Linux, as
    /// the mount table names it (macOS's `$TMPDIR`, `/var/folders/…`, is
    /// `/private/var/…` in its mount table). skwir's own folder a link:
    /// not followed, refused.
    #[test]
    fn the_runtime_folder_is_the_session_s_else_the_user_s_own() {
        let root = tempfile::tempdir().unwrap();
        let session = std::fs::canonicalize(root.path()).unwrap();
        assert_eq!(runtime_of(Some(session.clone())), session.join("skwir"));
        std::os::unix::fs::symlink(session.join("elsewhere"), session.join("skwir")).unwrap();
        assert_eq!(runtime_of(Some(session.clone())), session.join("skwir"));
        assert!(private(&session.join("skwir")).is_err());
        let fallback = runtime_of(None);
        assert_eq!(
            fallback.parent(),
            Some(
                std::fs::canonicalize(std::env::temp_dir())
                    .unwrap()
                    .as_path()
            )
        );
        #[cfg(not(target_os = "macos"))]
        assert_eq!(
            fallback.file_name().and_then(|n| n.to_str()),
            Some(format!("skwir-{}", rustix::process::getuid().as_raw()).as_str())
        );
    }

    fn mode(path: &std::path::Path) -> u32 {
        std::fs::symlink_metadata(path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777
    }

    #[test]
    fn a_private_folder_is_made_the_users_alone_with_the_folders_above_it() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("skwir").join("rc");
        private(&folder).unwrap();
        assert_eq!(mode(&folder), 0o700);
        assert_eq!(mode(&root.path().join("skwir")), 0o700);
        // Made again: nothing to do.
        private(&folder).unwrap();
        assert_eq!(mode(&folder), 0o700);
    }

    #[test]
    fn a_folder_of_the_users_made_open_to_others_is_closed() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("skwir");
        // As `create_dir_all` makes it, under the usual umask.
        std::fs::create_dir(&folder).unwrap();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(folder.join("running-test"), "1\n").unwrap();
        private(&folder).unwrap();
        assert_eq!(mode(&folder), 0o700);
        assert!(folder.join("running-test").exists(), "what it held stays");
    }

    #[test]
    fn a_link_or_a_file_is_refused_and_left_alone() {
        let root = tempfile::tempdir().unwrap();
        let elsewhere = root.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o755)).unwrap();
        let link = root.path().join("skwir");
        std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
        assert!(private(&link).is_err());
        assert_eq!(mode(&elsewhere), 0o755, "the link's target is not closed");
        let file = root.path().join("file");
        std::fs::write(&file, "").unwrap();
        assert!(private(&file).is_err());
    }
}
