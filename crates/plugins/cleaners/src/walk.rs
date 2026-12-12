//! A walk below a folder, as every cleaner reads one: each folder entered
//! once, through core's folder seam (`fs::Dir`), never through a link,
//! never into a private folder (`App::privacy`, ADR-044), nor into one the
//! exclusions keep from searches (`App::left_out`, ADR-125: what is always
//! left out too, a trash and a network mount below the root). What is
//! hidden below the root (`Entry::is_hidden`: a dot names it, Windows
//! marks it, a Mac flags it) is met, never looked in nor taken: an
//! application's folders (`~/.local/share/fonts`, `~/.config`), whose
//! files a cleaner would take for copies or empty, and Windows'
//! `desktop.ini`, alike in many folders. A root inside a hidden folder
//! (asked of `~/.cache` itself) is looked through whole; a volume's root
//! is no hidden folder, though NTFS marks every drive's so. A walk keeps
//! nothing of the folders it found beyond what its caller keeps of what it
//! met: linear in what is below the root.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use skwir_core::cancel::CancelToken;
use skwir_core::entry::{Entry, EntryId, EntryKind};
use skwir_core::fs::dir::Listed;
use skwir_core::fs::{Dir, stat_entry, stat_path};
use skwir_core::op::Look;
use skwir_core::permissions::Privacy;
use skwir_core::scheduler::{self, Lane};
use skwir_core::walks::LeftOut;
use skwir_core::words;

/// What a walk leaves out, read from the settings when the command was
/// asked: taking it reads nothing.
pub(crate) struct Scope {
    pub left_out: Arc<LeftOut>,
    pub privacy: Privacy,
    /// Whether a remote holds the root, a link on the way followed, its
    /// own too (`fs::reach::holding`, asked once by the command): nothing
    /// is probed there (`LeftOut::below`).
    pub remote: bool,
}

impl Scope {
    /// The same, for a root a remote holds or not (`remote`).
    pub(crate) fn reached(self, remote: bool) -> Self {
        Scope { remote, ..self }
    }
}

/// What a walk stats besides the folders it lists.
#[derive(Clone, Copy)]
pub(crate) struct Stats {
    /// Each regular file (`Met::File`).
    pub files: bool,
    /// Each folder below the root, before it is listed (`Met::Folder`'s
    /// `look`): what a plan made of it is held to (`op::seen`).
    pub folders: bool,
}

/// What a walk meets, a folder before what it holds.
pub(crate) enum Met<'a> {
    /// A folder entered and listed, the root first (no `parent`). Folders
    /// are told in the order they are entered: the one told after `n`
    /// others is the folder `n` a `parent` names.
    Folder {
        parent: Option<usize>,
        path: &'a Path,
        dir: &'a Dir,
        /// What a stat of it by the folder holding it saw before it was
        /// listed, where the walk stats folders (never the root's).
        look: Option<Look>,
    },
    /// A regular file of the folder `parent`, stat-ed (only where the walk
    /// stats files).
    File { path: PathBuf, entry: Box<Entry> },
    /// Anything else the folder `parent` holds: a link, a special file, a
    /// file not stat-ed, left out or hidden, a folder not entered (left
    /// out, private, hidden, or one that could not be listed).
    Other { parent: usize },
}

/// Walk `root` depth first, telling `visit` what it meets; files and
/// folders are stat-ed as `stats` says. Runs where it is called: in `root`'s
/// lane (its remote's, ADR-077), a remote's job saying at each folder that
/// its server answers ([`read_on`]). On a remote (`Scope::remote`), no
/// folder rule's marker or sibling is looked up
/// (`docs/invariants/remote.md`).
///
/// # Errors
/// When `root` is private, cannot be listed, or `cancel` stops the walk.
pub(crate) fn walk(
    scope: &Scope,
    root: &Path,
    stats: Stats,
    cancel: &CancelToken,
    visit: &mut dyn FnMut(Met<'_>),
) -> anyhow::Result<()> {
    let mut privacy = scope.privacy.checker();
    anyhow::ensure!(
        !privacy.holds(root),
        words!(
            cleaners_root_private = "{ $root } is private: nothing in it is looked through",
            root = root,
            note = "An error: a cleaner (duplicates, similar pictures, empty folders, old downloads) was asked of a folder the Exclusions page keeps private. root: the folder's path."
        )
    );
    let below = scope.left_out.below(root, !scope.remote);
    // Asked of a hidden folder, or one inside one, what is hidden in it
    // is what was asked.
    let hidden_too = within_hidden(root);
    let files_named = scope.privacy.rule().names_files();
    let root_dir = Dir::open(root).map_err(|error| not_read(root, &error))?;
    // A folder to enter, the index of the one holding it, the root opened
    // already, and what its stat saw.
    let mut folders: Vec<(PathBuf, Option<usize>, Option<Dir>, Option<Look>)> =
        vec![(root.to_owned(), None, Some(root_dir), None)];
    let mut entered = 0;
    while let Some((folder, parent, opened, look)) = folders.pop() {
        anyhow::ensure!(!cancel.is_cancelled(), cancelled());
        read_on();
        let read = opened
            .map_or_else(|| Dir::open(&folder), Ok)
            .and_then(|dir| Ok((dir.read()?, dir)));
        let (names, dir) = match read {
            Ok(read) => read,
            Err(error) => {
                let Some(parent) = parent else {
                    return Err(not_read(root, &error));
                };
                tracing::debug!(%error, "a folder below a cleaner's root not listed");
                visit(Met::Other { parent });
                continue;
            }
        };
        let index = entered;
        entered += 1;
        visit(Met::Folder {
            parent,
            path: &folder,
            dir: &dir,
            look,
        });
        for listed in names {
            let Ok(listed) = listed else {
                visit(Met::Other { parent: index });
                continue;
            };
            let path = folder.join(&listed.name);
            match listed.kind {
                EntryKind::Directory => {
                    // A package is a file as shown (ADR-158): met, never
                    // entered.
                    if below.leaves_out(&path)
                        || below.is_package(&path)
                        || privacy.holds(&path)
                        || (!hidden_too && is_hidden(&dir, &listed))
                    {
                        visit(Met::Other { parent: index });
                    } else if !stats.folders {
                        folders.push((path, Some(index), None, None));
                    } else {
                        // Seen before it is listed: what changes in it
                        // after its listing changes its time.
                        let mut entry =
                            Entry::new(EntryId::UNKNOWN, listed.name, EntryKind::Directory);
                        match stat_entry(&dir, &mut entry)
                            .then(|| Look::of(&entry))
                            .flatten()
                            .filter(|_| entry.kind == EntryKind::Directory)
                        {
                            Some(look) => folders.push((path, Some(index), None, Some(look))),
                            // Not seen, nothing of it is vouched for.
                            None => visit(Met::Other { parent: index }),
                        }
                    }
                }
                EntryKind::File if stats.files => {
                    if below.leaves_out_file(&path)
                        || (files_named && scope.privacy.rule().names_file(&path))
                    {
                        visit(Met::Other { parent: index });
                        continue;
                    }
                    let mut entry = Entry::new(EntryId::UNKNOWN, listed.name, EntryKind::File);
                    // Windows' mark, as its listing says; a Mac's, as the
                    // stat does.
                    entry.hidden = listed.hidden;
                    if stat_entry(&dir, &mut entry)
                        && entry.kind == EntryKind::File
                        && (hidden_too || !entry.is_hidden())
                    {
                        visit(Met::File {
                            path,
                            entry: Box::new(entry),
                        });
                    } else {
                        visit(Met::Other { parent: index });
                    }
                }
                // A link's own entry is never followed, nor a special file
                // read; a file not stat-ed is something the folder holds.
                _ => visit(Met::Other { parent: index }),
            }
        }
    }
    Ok(())
}

/// Whether the folder `listed` in `dir` is hidden, as core says of an
/// entry (`Entry::is_hidden`): a dot names it, Windows marks it (its
/// listing says so), a Mac flags it (a stat says so, there alone).
fn is_hidden(dir: &Dir, listed: &Listed) -> bool {
    let mut entry = Entry::new(EntryId::UNKNOWN, listed.name.clone(), listed.kind);
    entry.hidden = listed.hidden;
    if cfg!(target_os = "macos") && !entry.is_hidden() {
        stat_entry(dir, &mut entry);
    }
    entry.is_hidden()
}

/// Whether `root` or a folder holding it is hidden (`Entry::is_hidden`),
/// a stat each, from the root up: a few. A volume's root is left out
/// ([`hidden_below_volumes`]).
fn within_hidden(root: &Path) -> bool {
    let up: Vec<Option<Up>> = root
        .ancestors()
        .map(|folder| {
            stat_path(folder).map(|entry| Up {
                hidden: entry.is_hidden(),
                volume: entry.file().dev,
            })
        })
        .collect();
    hidden_below_volumes(&up)
}

/// What a stat says of a folder holding a root: whether it is hidden, and
/// its volume.
#[derive(Clone, Copy)]
pub(crate) struct Up {
    pub hidden: bool,
    pub volume: u64,
}

/// Whether a folder of `up` (the root's, then each holding it, to the
/// system's root; `None` where one could not be stat-ed) is hidden, a
/// volume's root left out: the last (nothing holds it) and any whose
/// volume is not the one holding it's (a volume mounted there). A volume's
/// mark says nothing of what the user hides: NTFS marks every drive's root
/// hidden (`C:\`), which would let every walk there look through what is
/// hidden. A folder whose holder could not be stat-ed is not counted.
pub(crate) fn hidden_below_volumes(up: &[Option<Up>]) -> bool {
    up.windows(2).any(|pair| match pair {
        [Some(folder), Some(holder)] => folder.hidden && folder.volume == holder.volume,
        _ => false,
    })
}

/// A read below the root came back. In a remote's lane, its job says so
/// (`scheduler::progress`): a long scan whose reads come back is no server
/// that stopped answering (`Scheduler::stalled`). Nowhere else: a scan
/// is no job serving requests in turn, and the pool stands in for a worker
/// one holds long (`scheduler::STUCK`); a scan asked in a window runs on
/// a thread of its own, outside any job.
pub(crate) fn read_on() {
    if scheduler::running_lane().is_some_and(|lane| lane != Lane::SHARED) {
        scheduler::progress();
    }
}

/// The error of a folder that could not be listed.
fn not_read(folder: &Path, error: &std::io::Error) -> anyhow::Error {
    anyhow::Error::from(words!(
        cleaners_root_not_read = "{ $folder } could not be read: { $error }",
        folder = folder,
        error = error.to_string(),
        note = "An error: a cleaner could not list the folder it was asked to look through. folder: its path; error: what the system said."
    ))
}

/// The error of a walk stopped before its end.
pub(crate) fn cancelled() -> skwir_core::words::Words {
    words!(
        cleaners_cancelled = "stopped before the end",
        note = "An error: a cleaner (duplicates, similar pictures, empty folders, old downloads) was stopped while it looked through a folder, by the user or as Skwir closed."
    )
}
