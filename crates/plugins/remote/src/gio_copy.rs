//! gio, for a batch of copies to or from an SFTP folder of GVfs
//! (ADR-078): eight `gio copy` at once, which GVfs's daemon serves
//! together, where through its FUSE bridge the kernel makes the names of
//! a folder one at a time. 100 files of 16 KiB onto a server 20 ms away:
//! 11.6 s through the bridge, eight at a time; 9.0 s by one `gio copy`;
//! 1.2 s by eight (2026-10-21).
//!
//! The same through GVfs's other network kinds (2026-10-21, the same
//! way): WebDAV 25.6–26.1 s through the bridge, 1.5 by eight `gio`; FTP
//! 139.8 s, 9.2–9.4; SMB (Samba) 28.1–28.2 s, 15.4: its backend takes a
//! request at a time, the bridge's own cost is spared still. FTPS and
//! WebDAV over TLS are the same backends.
//!
//! NFS and AFP (2026-10-22, the same way, against unfs3 and netatalk on
//! this machine, each run twice): NFS up 23.7–23.8 s through the bridge,
//! 11.6 by eight `gio`; down 9.2 (sixteen at once), 3.7; within the
//! mount 23.9–24.0, 10.3; removed 23.0 one by one, 0.74–0.77. AFP up
//! 15.5, 4.1; within 15.5, 1.0 (its server copies); removed 4.3, 0.45–
//! 0.50; but down 0.98 through the bridge, sixteen at once, against 1.87:
//! AFP is not served down. A file of 64 MiB went up as fast either way.
//!
//! A file alone (2026-10-22): its step's own copy through the bridge
//! (which would go on from a copy cut short, ADR-080) costs a batch of one
//! as many round trips, but the bridge reads 128 KiB at a time, and AFP's
//! and NFS's daemons serve a read at a time, so eight ranges at once are
//! no faster. 64 MiB down from AFP: 11.5 s through the bridge, 11.3 in
//! eight ranges, 5.6 by `gio`; from NFS (NFS-Ganesha in memory: unfs3
//! splits a reply over 64 KiB, which GVfs's NFS client never reads), 11.5,
//! 11.6–12.3, 5.6. Up, as fast either way: the step's own copy keeps it.
//!
//! A phone over MTP (a Pixel 5 on USB 2, twice): up 204–209 s through the
//! bridge, 84–90 by eight `gio`; down 1.9–2.1, 0.84–0.90; within the
//! phone 154–174, 58–60; removed 8.3–9.6, 5.4–7.2; a file of 64 MiB up
//! 4.2–4.8, 2.5–2.7, down 6.8–8.2 (6.2–8.4 in eight ranges), 2.3–2.5:
//! `gio` serves it every way, a file alone too. Its bridge keeps no modes
//! (`chmod` is refused).
//!
//! The same phone as a camera, through GVfs's gphoto2 backend (PTP;
//! 2026-10-22, the same way, once): up 18.1 s through the bridge, 11.6 by
//! eight `gio`; down 0.96, 0.88; within the phone 18.7, 16.5; removed
//! 43.0, 42.2; a file of 32 MiB down 1.13, 1.04. And up through the
//! bridge, `cp` returned before the phone held the file: the backend sends
//! a file as it is released, after `close` returned (32 MiB: none of it
//! there as `cp` returned, all of it a second later), so a refusal there
//! is never told. `gio` takes every copy up, a file alone too, and
//! within (an upload too); down as fast either way: a batch by `gio`, a
//! file alone by its step.
//!
//! An iPhone (AFC), counted rather than timed (2026-10-22): GVfs's AFC
//! backend sends one request at a time over its one connection, each a
//! round trip over USB on a device, so the way that asks fewer requests
//! for the same bytes is the faster on any iPhone. Against a stand-in
//! device on this machine (`tools/test/afc-standin.py`), 100 files of
//! 16 KiB: up 706 requests through the bridge (four file infos a file),
//! 308 by eight `gio`; down 702, 902 (`gio` reads each file again for its
//! end); within 1403, 1210; removed 204, 202; 32 MiB down 264, 137 (`gio`
//! reads 256 KiB at a time, the bridge 128), up 134, 132. Its bridge's
//! `close` comes after the file is written. So `gio` up, within and
//! removed, and a file alone down; down in batches through the bridge.
//!
//! `gio` maps a path of the bridge to its mount's address itself. With
//! `-i` and nothing on its input it never replaces a file: without it,
//! `gio copy` and `gio move` do. It asks on its output of each name it
//! finds taken, and goes on (`overwrite “…”?`, read by `asked_of`): such
//! a name is never told its own. Folders, which `gio copy` does not copy,
//! are made through the bridge first and given their times last
//! (`transfer::Layout`). A server that refuses some files at once (an FTP
//! server's few data ports) has what is missing copied again, by one
//! `gio`. A run that failed went on past the file it failed in, and may
//! have left a part of it (`gio` does where a write is refused): each
//! name of its own (not asked of) is copied again whatever is there, and,
//! where a batch writes in place (a camera, a phone, ADR-083), told begun
//! once all ended, for a failure to take it back.

use std::collections::{BTreeMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use parking_lot::Mutex;
use skwir_core::op::transfer::{Aside, Control, Layout, NotServed, Told, Transfer};

use crate::gvfs_spec::Spec;

/// How many `gio` run at once: eight copied a hundred small files in an
/// eighth of the time one did (2026-10-21).
const AT_ONCE: usize = 8;

/// The most names one `gio` is given.
const MOST: usize = 64;

/// What `gio` serves of a GVfs mount of kind `kind` (module
/// documentation).
fn ways_of(kind: &str) -> Option<Ways> {
    let all = Ways {
        down: true,
        alone_up: false,
        alone_down: false,
    };
    match kind {
        "sftp" | "ftp" | "ftps" | "dav" | "smb-share" => Some(all),
        "nfs" => Some(Ways {
            alone_down: true,
            ..all
        }),
        // AFP's down was slower by `gio`; AFC's asks the device more requests.
        "afp-volume" | "afc" => Some(Ways {
            down: false,
            alone_down: true,
            ..all
        }),
        "mtp" => Some(Ways {
            alone_up: true,
            alone_down: true,
            ..all
        }),
        "gphoto2" => Some(Ways {
            alone_up: true,
            ..all
        }),
        _ => None,
    }
}

/// Whether a batch of copies from a mount `gio` serves `from` into one
/// it serves `into` (`None`: no mount of the bridge's, or a kind not
/// served) is its, by the ways alone.
fn takes(from: Option<Ways>, into: Option<Ways>) -> bool {
    match (from, into) {
        (Some(ways), None) => ways.down,
        (None | Some(_), Some(_)) => true,
        (None, None) => false,
    }
}

/// Whether a file alone, copied from a mount `gio` serves `from` onto
/// this machine or up into one it serves `into`, is its. Within a mount,
/// a file alone goes as a batch does (`takes`).
fn takes_alone(from: Option<Ways>, into: Option<Ways>) -> bool {
    match (from, into) {
        (Some(ways), None) => ways.alone_down,
        (None, Some(ways)) => ways.alone_up,
        _ => false,
    }
}

/// What `gio` serves of a GVfs mount's kind: copies up and within it and
/// removals in it always.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ways {
    /// Copies down onto this machine: not AFP's, whose bridge, sixteen
    /// files at once, was faster.
    down: bool,
    /// A file alone up, faster than Skwir's own copy through the bridge
    /// (MTP).
    alone_up: bool,
    /// A file alone down (NFS, AFP, MTP).
    alone_down: bool,
}

/// `gio copy` and `gio move` through this session's GVfs.
#[derive(Default)]
pub struct GioCopy {
    /// Variables `gio` runs with beside skwir's own (`Gvfs::env`).
    env: Vec<(OsString, OsString)>,
    /// The runtime folder of the bridge, when not the user's (`Gvfs::runtime`).
    runtime: Option<PathBuf>,
    /// The batches it copied.
    made: AtomicUsize,
    /// The batches of moved originals it removed.
    removed: AtomicUsize,
    /// The `gio` a test runs in place of the system's.
    #[cfg(test)]
    program: Option<PathBuf>,
}

/// A run of `gio`: the folder it copies into, and each file with its bytes.
type GioRun = (PathBuf, Vec<(PathBuf, u64)>);

/// What is told of each run of `gio` that began, as it ends.
type GioEnds<'a> = &'a (dyn Fn(&GioRun, &crate::runs::Ended<'_>) + Sync);

impl GioCopy {
    pub fn new(env: Vec<(OsString, OsString)>, runtime: Option<PathBuf>) -> Self {
        GioCopy {
            env,
            runtime,
            made: AtomicUsize::new(0),
            removed: AtomicUsize::new(0),
            #[cfg(test)]
            program: None,
        }
    }

    /// The batches of moved originals it removed (a test asks).
    pub fn removed(&self) -> usize {
        self.removed.load(Ordering::Relaxed)
    }

    /// The batches it copied (a test asks).
    pub fn made(&self) -> usize {
        self.made.load(Ordering::Relaxed)
    }

    /// How `gio` serves the mount of this session's GVfs bridge holding
    /// `path`, by its kind (module documentation), read from the bridge
    /// folder's name, never from a server; `None` for a kind it does not
    /// serve, or a path of no mount of its.
    fn served(&self, path: &Path) -> Option<Ways> {
        let bridge = crate::gvfs::bridge_in(self.runtime.clone())?;
        let mount = path.strip_prefix(&bridge).ok()?.components().next()?;
        let spec = mount.as_os_str().to_str().and_then(Spec::parse)?;
        ways_of(&spec.kind)
    }

    /// Whether `path` is in a mount `gio` serves (module documentation).
    fn on_served(&self, path: &Path) -> bool {
        self.served(path).is_some()
    }

    /// Whether `gio` copies between `from` and `into`, served so: this
    /// machine's own folders and a mount, or two folders of one mount,
    /// whose daemon copies there, the bytes never through the bridge.
    fn between(
        &self,
        from: &Path,
        into: &Path,
        ways_from: Option<Ways>,
        ways_into: Option<Ways>,
    ) -> bool {
        match (ways_from, ways_into) {
            (Some(_), None) => skwir_core::fs::reach::of(into).is_none(),
            (None, Some(_)) => skwir_core::fs::reach::of(from).is_none(),
            _ => self
                .mount_of(from)
                .is_some_and(|m| Some(m) == self.mount_of(into)),
        }
    }

    /// The folder of the bridge the GVfs mount holding `path` is.
    fn mount_of(&self, path: &Path) -> Option<PathBuf> {
        let bridge = crate::gvfs::bridge_in(self.runtime.clone())?;
        let mount = path.strip_prefix(&bridge).ok()?.components().next()?;
        Some(bridge.join(mount))
    }

    /// `gio` with `words`, then `names`, then `into` as a folder.
    fn gio(&self, gio: &Path, words: &[&str], names: &[&Path], into: &Path) -> Command {
        let mut command = self.gio_on(gio, words, names);
        let mut folder = into.as_os_str().to_owned();
        folder.push("/");
        command.arg(folder);
        command
    }

    /// `gio` with `words`, then `names`.
    fn gio_on(&self, gio: &Path, words: &[&str], names: &[&Path]) -> Command {
        let mut command = skwir_platform::process::command(gio);
        crate::gvfs::english(&mut command);
        command.envs(self.env.iter().map(|(k, v)| (k, v)));
        command.args(words).arg("--").args(names);
        command
    }

    /// Run `gio` on each of `runs` (names going into a folder),
    /// [`AT_ONCE`] at a time, telling `ran` of each one ended well.
    fn each(
        &self,
        words: &[&str],
        runs: &[GioRun],
        ran: crate::runs::Ran<'_>,
        control: &Control,
    ) -> anyhow::Result<()> {
        let ended = |_: &GioRun, ended: &crate::runs::Ended<'_>| {
            if ended.well {
                ran(ended.bytes, ended.makes);
            }
        };
        self.each_at(words, runs, AT_ONCE, (&ended, None), None, control)
    }

    /// [`GioCopy::each`], `at_once` at a time, telling `ended` how each run
    /// that began ended, with what it said.
    fn each_at(
        &self,
        words: &[&str],
        runs: &[GioRun],
        at_once: usize,
        (ended, following): (GioEnds<'_>, Option<&crate::following::Following<'_>>),
        makes_in: Option<&Path>,
        control: &Control,
    ) -> anyhow::Result<()> {
        #[cfg(test)]
        let gio = self
            .program
            .as_deref()
            .or_else(|| program().map(PathBuf::as_path));
        #[cfg(not(test))]
        let gio = program().map(PathBuf::as_path);
        let gio =
            gio.ok_or_else(|| anyhow::anyhow!(crate::connector::not_installed("gio (GLib)")))?;
        // What a run into `makes_in` makes whole: its files.
        let makes = |into: &Path, names: &[(PathBuf, u64)]| -> Vec<OsString> {
            if makes_in != Some(into) {
                return Vec::new();
            }
            names
                .iter()
                .filter_map(|(path, _)| path.file_name().map(std::ffi::OsStr::to_os_string))
                .collect()
        };
        let given = runs;
        let runs = runs
            .iter()
            .map(|(into, names)| {
                let paths: Vec<&Path> = names.iter().map(|(p, _)| p.as_path()).collect();
                crate::runs::Run {
                    command: self.gio(gio, words, &paths, into),
                    input: None,
                    bytes: names.iter().map(|(_, bytes)| bytes).sum(),
                    makes: makes(into, names),
                }
            })
            .collect();
        let ended = |end: &crate::runs::Ended<'_>| ended(&given[end.at], end);
        crate::runs::at_once_ending("gio", runs, at_once, (&ended, true), following, control)
    }
}

/// The names `gio copy -i` said it found taken, and left: it asks on its
/// output (`copy: overwrite “file:///…/it%E2%80%99s%20a.jpg”? `) and reads
/// nothing on its input. Each address's last part, read back from its
/// escapes. `None` where it said what is not that: none of what it was
/// given is then known its own.
fn asked_of(said: &[u8]) -> Option<HashSet<OsString>> {
    const OPEN: &[u8] = "“".as_bytes();
    const CLOSE: &[u8] = "”?".as_bytes();
    let find = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).position(|w| w == needle);
    let mut asked = HashSet::new();
    let mut rest = said;
    while let Some(at) = find(rest, OPEN) {
        let address = &rest[at + OPEN.len()..];
        let end = find(address, CLOSE)?;
        let last = address[..end].rsplit(|b| *b == b'/').next()?;
        asked.insert(skwir_core::os_path::from_bytes(unescaped(last)?));
        rest = &address[end + CLOSE.len()..];
    }
    (!asked.is_empty() || said.iter().all(u8::is_ascii_whitespace)).then_some(asked)
}

/// A part of an address read back from its `%` escapes; `None` where a
/// `%` is no escape.
fn unescaped(part: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(part.len());
    let mut at = 0;
    while at < part.len() {
        if part[at] == b'%' {
            let hex = part.get(at + 1..at + 3)?;
            if !hex.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            bytes.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
            at += 3;
        } else {
            bytes.push(part[at]);
            at += 1;
        }
    }
    Some(bytes)
}

/// What copies with `gio`: never over anything (`-i`, nothing on its
/// input), modes and times kept, links as links.
const COPY: &[&str] = &["copy", "-i", "--preserve", "--no-dereference"];

/// `gio`, found once.
fn program() -> Option<&'static PathBuf> {
    static FOUND: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    FOUND
        .get_or_init(|| skwir_core::os_path::find_program("gio"))
        .as_ref()
}

/// `files` (each with its bytes) grouped by the folder each goes into,
/// in runs of at most [`MOST`], about as many as [`AT_ONCE`] runs hold.
fn runs(files: Vec<(PathBuf, PathBuf, u64)>) -> Vec<(PathBuf, Vec<(PathBuf, u64)>)> {
    let size = files.len().div_ceil(AT_ONCE).clamp(1, MOST);
    let mut by_folder: BTreeMap<PathBuf, Vec<(PathBuf, u64)>> = BTreeMap::new();
    for (src, into, bytes) in files {
        by_folder.entry(into).or_default().push((src, bytes));
    }
    let mut runs = Vec::new();
    for (into, names) in by_folder {
        for run in names.chunks(size) {
            runs.push((into.clone(), run.to_vec()));
        }
    }
    runs
}

impl Transfer for GioCopy {
    /// Each name it copies to or from this machine, by the file `gio`
    /// reads or writes here (`following`), where the system says what
    /// another process has open; between two servers it reads none here.
    fn tells_each(&self, from: &Path, into: &Path) -> bool {
        skwir_platform::process::OPEN_FILES_READ
            && (skwir_core::fs::reach::of(from).is_none()
                || skwir_core::fs::reach::of(into).is_none())
    }

    fn name(&self) -> &'static str {
        "gio"
    }

    /// Its daemon serves the bridge too: what `gio remove` removes, the
    /// bridge says gone at once.
    fn removes(&self, folder: &Path) -> bool {
        program().is_some() && self.on_served(folder)
    }

    fn remove(&self, folder: &Path, names: &[OsString], control: &Control) -> anyhow::Result<()> {
        let Some(gio) = program().filter(|_| self.on_served(folder)) else {
            return Err(NotServed.into());
        };
        let (mut files, mut folders) = (Vec::new(), Vec::new());
        for name in names {
            crate::runs::tree(&folder.join(name), 0, &mut files, &mut folders)?;
        }
        let runs = |paths: &[PathBuf]| -> Vec<crate::runs::Run> {
            paths
                .chunks(paths.len().div_ceil(AT_ONCE).clamp(1, MOST))
                .map(|chunk| {
                    let chunk: Vec<&Path> = chunk.iter().map(PathBuf::as_path).collect();
                    crate::runs::Run {
                        command: self.gio_on(gio, &["remove"], &chunk),
                        input: None,
                        bytes: 0,
                        makes: Vec::new(),
                    }
                })
                .collect()
        };
        crate::runs::at_once("gio", runs(&files), AT_ONCE, &|_, _| {}, control)?;
        // `gio remove` takes an empty folder alone: the deepest first.
        folders.sort_by_key(|(depth, _)| std::cmp::Reverse(*depth));
        for level in folders.chunk_by(|a, b| a.0 == b.0) {
            let paths: Vec<PathBuf> = level.iter().map(|(_, path)| path.clone()).collect();
            crate::runs::at_once("gio", runs(&paths), AT_ONCE, &|_, _| {}, control)?;
        }
        self.removed.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn serves(&self, from: &Path, into: &Path) -> bool {
        program().is_some() && {
            let (ways_from, ways_into) = (self.served(from), self.served(into));
            takes(ways_from, ways_into) && self.between(from, into, ways_from, ways_into)
        }
    }

    /// Without `temp` it makes the folders in `into` and copies each file
    /// under its name there, `-i` replacing nothing: given a camera's
    /// folder itself, it writes in place (ADR-083).
    fn writes_in_place(&self, into: &Path) -> bool {
        self.on_served(into)
    }

    fn serves_alone(&self, from: &Path, into: &Path) -> bool {
        program().is_some() && {
            let (ways_from, ways_into) = (self.served(from), self.served(into));
            takes_alone(ways_from, ways_into) && self.between(from, into, ways_from, ways_into)
        }
    }

    fn copy(
        &self,
        from: &Path,
        names: &[OsString],
        into: &Path,
        aside: &Aside<'_>,
        told: &Told<'_>,
        control: &Control,
    ) -> anyhow::Result<()> {
        let (copied, placed, temp) = (told.copied, told.placed, aside.temp);
        let layout = match temp {
            Some(_) => Layout::files(from, names, into),
            None => Layout::made(from, names, into, aside)?,
        };
        // Beside what is there, each is copied into `temp` first.
        let files: Vec<(PathBuf, PathBuf, u64)> = layout
            .files
            .iter()
            .map(|(src, dst)| {
                let folder = temp.map_or_else(
                    || dst.parent().unwrap_or(into).to_path_buf(),
                    Path::to_path_buf,
                );
                let bytes = std::fs::symlink_metadata(src).map_or(0, |m| m.len());
                (src.clone(), folder, bytes)
            })
            .collect();
        let total = AtomicU64::new(0);
        let in_place = aside.writes_in_place();
        // What runs that failed made of their own, whole or in part (one
        // cut short may look whole on a phone): made again. Written in
        // place, those names are told begun once all ended, for a failure
        // to take them back, but one a later run found taken (another
        // made it meanwhile).
        let again_too: Mutex<Vec<(PathBuf, PathBuf, u64)>> = Mutex::default();
        let begun: Mutex<HashSet<OsString>> = Mutex::default();
        // The folders laid out here in which `gio` found a name taken
        // (another's): never told made.
        let asked_in: Mutex<HashSet<OsString>> = Mutex::default();
        let ended = |(folder, given): &GioRun, end: &crate::runs::Ended<'_>| {
            // What `gio` found taken, and left, is never its own; what it
            // said, unread, leaves none of the run's known its own.
            let names: HashSet<&OsStr> = given
                .iter()
                .filter_map(|(src, _)| src.file_name())
                .collect();
            let asked = asked_of(end.said)
                .filter(|asked| asked.iter().all(|name| names.contains(name.as_os_str())));
            let own = |name: &OsStr| asked.as_ref().is_some_and(|asked| !asked.contains(name));
            if asked.as_ref().is_none_or(|asked| !asked.is_empty())
                && let Some(top) = folder
                    .strip_prefix(into)
                    .ok()
                    .and_then(|below| below.components().next())
            {
                asked_in.lock().insert(top.as_os_str().to_owned());
            }
            {
                let mut begun = begun.lock();
                for name in end.makes {
                    if !own(name.as_os_str()) {
                        begun.remove(name);
                    } else if !end.well {
                        begun.insert(name.clone());
                    }
                }
            }
            if end.well {
                copied(total.fetch_add(end.bytes, Ordering::Relaxed) + end.bytes);
                for name in end.makes.iter().filter(|name| own(name.as_os_str())) {
                    (told.made)(name);
                }
            } else {
                let mut again = again_too.lock();
                for (src, bytes) in given {
                    if src.file_name().is_some_and(own) {
                        again.push((src.clone(), folder.clone(), *bytes));
                    }
                }
            }
        };
        // A file it copies into the folder copied into, or beside it into
        // `temp`, is whole as its run ends (its time kept): told made (said
        // only); a folder made in place once all is copied, last.
        let makes_in = Some(temp.unwrap_or(into));
        // `gio` says nothing of each until it ends: how far each name came
        // is read from what it has open (ADR-135). Written in place, that
        // tells nothing begun: `gio` opens the source of a name it then
        // finds taken, and leaves it.
        let quiet = |_: &OsStr, _: u64| {};
        let followed = Told {
            writing: if in_place { &quiet } else { told.writing },
            ..*told
        };
        let following = crate::following::Following::new(
            [Some(from), Some(into), temp]
                .into_iter()
                .flatten()
                .map(Path::to_path_buf),
            names,
            &followed,
        );
        let ran = || -> anyhow::Result<()> {
            let Err(error) = self.each_at(
                COPY,
                &runs(files.clone()),
                AT_ONCE,
                (&ended, Some(&following)),
                makes_in,
                control,
            ) else {
                return Ok(());
            };
            if control.is_cancelled() || !error.is::<crate::runs::Failed>() {
                return Err(error);
            }
            // What a run that failed made, whole or in part, is made
            // again: it is missing too.
            let made_there = std::mem::take(&mut *again_too.lock());
            for (src, folder, _) in made_there {
                if let Some(name) = src.file_name() {
                    match std::fs::remove_file(folder.join(name)) {
                        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                            return Err(e.into());
                        }
                        _ => {}
                    }
                }
            }
            // A server that refused some at once: what is missing, by one
            // `gio` a folder.
            let missing: Vec<(PathBuf, PathBuf, u64)> = files
                .iter()
                .filter(|(src, folder, _)| {
                    src.file_name()
                        .is_none_or(|name| std::fs::symlink_metadata(folder.join(name)).is_err())
                })
                .cloned()
                .collect();
            tracing::debug!(
                missing = missing.len(),
                "gio copies again what was refused: {error:#}"
            );
            let mut by_folder: BTreeMap<PathBuf, Vec<(PathBuf, u64)>> = BTreeMap::new();
            for (src, folder, bytes) in missing {
                by_folder.entry(folder).or_default().push((src, bytes));
            }
            let again: Vec<GioRun> = by_folder.into_iter().collect();
            self.each_at(
                COPY,
                &again,
                1,
                (&ended, Some(&following)),
                makes_in,
                control,
            )
        };
        let ran = ran();
        if in_place {
            for name in begun.into_inner() {
                (told.writing)(&name, 0);
            }
        }
        ran?;
        layout.finish()?;
        if temp.is_none() {
            let asked_in = asked_in.into_inner();
            for name in layout
                .folders_in(into)
                .filter(|name| !asked_in.contains(*name))
            {
                (told.made)(name);
            }
        }
        if let Some(temp) = temp {
            let made: Vec<(PathBuf, PathBuf)> = layout
                .files
                .iter()
                .filter_map(|(_, dst)| Some((temp.join(dst.file_name()?), dst.clone())))
                .collect();
            if self.on_served(into) {
                // Moved on the server, never over what is there: a name
                // taken meanwhile is left to its step.
                let moves = made
                    .iter()
                    .map(|(made, _)| (made.clone(), into.to_path_buf(), 0))
                    .collect();
                let outcome = self.each(&["move", "-i"], &runs(moves), &|_, _| {}, control);
                // What left the folder of its own, only `gio move` takes:
                // placed.
                let left: std::collections::HashSet<std::ffi::OsString> = std::fs::read_dir(temp)?
                    .flatten()
                    .map(|e| e.file_name())
                    .collect();
                for (made, _) in &made {
                    if let Some(name) = made.file_name().filter(|n| !left.contains(*n)) {
                        placed(name);
                    }
                }
                outcome?;
            } else {
                for (made, dst) in made {
                    match skwir_core::op::transfer::place(&made, &dst) {
                        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                        Ok(()) => placed(dst.file_name().unwrap_or_default()),
                        Err(e) => return Err(e.into()),
                    }
                }
            }
        }
        self.made.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfs_is_served_every_way_afp_but_down_and_a_file_alone_where_faster() {
        let (nfs, afp, mtp) = (ways_of("nfs"), ways_of("afp-volume"), ways_of("mtp"));
        let camera = ways_of("gphoto2");
        let phone = ways_of("afc");
        // Up, down, within.
        assert!(takes(None, nfs) && takes(nfs, None) && takes(nfs, nfs));
        assert!(takes(None, afp) && !takes(afp, None) && takes(afp, afp));
        assert!(takes(None, mtp) && takes(mtp, None) && takes(mtp, mtp));
        assert!(takes(None, camera) && takes(camera, None) && takes(camera, camera));
        assert!(takes(None, phone) && !takes(phone, None) && takes(phone, phone));
        assert!(!takes(None, None));
        // A file alone: up, down; within as a batch.
        assert!(!takes_alone(None, nfs) && takes_alone(nfs, None));
        assert!(!takes_alone(None, afp) && takes_alone(afp, None));
        assert!(takes_alone(None, mtp) && takes_alone(mtp, None));
        // A camera's bridge sends a file after its close: up by `gio`.
        assert!(takes_alone(None, camera) && !takes_alone(camera, None));
        // An iPhone: fewer requests down for a file alone by `gio`.
        assert!(!takes_alone(None, phone) && takes_alone(phone, None));
        assert!(!takes_alone(mtp, mtp) && !takes_alone(None, None));
    }

    #[test]
    fn files_go_in_runs_by_folder_about_eight_in_all() {
        let files: Vec<(PathBuf, PathBuf, u64)> = (0..100)
            .map(|i| (PathBuf::from(format!("/a/{i}")), PathBuf::from("/b"), 1))
            .chain([(PathBuf::from("/a/x/1"), PathBuf::from("/b/x"), 1)])
            .collect();
        let runs = runs(files);
        assert_eq!(
            runs.len(),
            9,
            "a hundred in eight runs, the other folder's in its own"
        );
        assert!(runs.iter().all(|(_, names)| names.len() <= 13));
        assert_eq!(runs.iter().map(|(_, n)| n.len()).sum::<usize>(), 101);
        let gio = GioCopy::default().gio(
            Path::new("gio"),
            &["copy", "-i"],
            &[Path::new("-a file")],
            Path::new("/b"),
        );
        let args: Vec<&OsStr> = gio.get_args().collect();
        assert_eq!(
            args,
            ["copy", "-i", "--", "-a file", "/b/"],
            "a name is never an option"
        );
    }

    /// What `gio copy -i` says of a name it finds taken, read back: the
    /// name; nothing said, none; what is not that, unread.
    #[test]
    fn the_names_gio_finds_taken_are_read_from_what_it_asks() {
        let said = "copy: overwrite “file:///tmp/a%20camera/it%E2%80%99s%20a.jpg”? \
                    copy: overwrite “mtp://phone/Internal%20storage/100%25.jpg”? ";
        let asked = asked_of(said.as_bytes()).unwrap();
        let mut asked: Vec<_> = asked
            .iter()
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        asked.sort();
        assert_eq!(asked, ["100%.jpg", "it’s a.jpg"]);
        assert_eq!(asked_of(b""), Some(HashSet::new()));
        assert_eq!(asked_of(b"\n"), Some(HashSet::new()));
        assert_eq!(asked_of(b"something else"), None);
        assert_eq!(asked_of("overwrite “file:///a%2”? ".as_bytes()), None);
        assert_eq!(asked_of("overwrite “file:///cut".as_bytes()), None);
    }

    /// A stand-in for `gio copy` (its words, `--`, the sources, the
    /// folder): each source copied by the system's `gio`
    /// (`SKWIR_TEST_GIO`), but one whose name says `theirs`, whose name
    /// another writer takes first (the system's `gio` asks, and leaves
    /// it), and one whose name says `fails`, of which a part is left and
    /// it fails, as a phone pulled out leaves it, or a write refused (the
    /// system's `gio` leaves a part then too, and goes on). Both put there
    /// by a link (`SKWIR_TEST_THEIRS`, `SKWIR_TEST_PART`), no file held
    /// open: what it has open says nothing of them. With
    /// `SKWIR_TEST_ONCE`, the file it names made, it fails only once.
    #[cfg(target_os = "linux")]
    fn stand_in(dir: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("gio");
        std::fs::write(
            &path,
            r#"#!/bin/sh
shift 5
status=0
for into; do :; done
while [ $# -gt 1 ]; do
  name=$(basename "$1")
  case $name in *theirs*) ln "$SKWIR_TEST_THEIRS" "$into$name";; esac
  case $name in
    *fails*)
      if [ -z "$SKWIR_TEST_ONCE" ] || [ ! -e "$SKWIR_TEST_ONCE" ]; then
        if [ -n "$SKWIR_TEST_ONCE" ]; then : > "$SKWIR_TEST_ONCE"; fi
        ln "$SKWIR_TEST_PART" "$into$name"; status=1
      else
        "$SKWIR_TEST_GIO" copy -i --preserve --no-dereference -- "$1" "$into" || status=1
      fi;;
    *) "$SKWIR_TEST_GIO" copy -i --preserve --no-dereference -- "$1" "$into" || status=1;;
  esac
  shift
done
exit $status
"#,
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// A batch written in place (a camera, a phone, ADR-083) by `gio`: a
    /// file it copies whole, and a folder once all of it is, are told
    /// made; a name another took before `gio` came to it (`gio` asks, and
    /// leaves it) is told neither made nor begun. A run that fails within
    /// a file, saying nothing of it, has each name of its own told begun,
    /// the whole and the part alike, for the batch's failure to take back
    /// what it wrote (a part may look whole on a phone), and is copied
    /// again; the other's file is never among them. Seventeen files, three
    /// to a run: the first run holds the three.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_gio_writes_in_place_is_told_its_own_and_nothing_else() {
        use skwir_core::op::transfer::{GoesOn, MadeHere};
        let Some(gio) = program() else {
            eprintln!("gio is not installed: not tried");
            return;
        };
        for fails in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let from = tmp.path().join("from");
            std::fs::create_dir_all(from.join("a folder")).unwrap();
            let third = if fails {
                "it fails.jpg"
            } else {
                "it’s b.jpg"
            };
            let more: Vec<String> = (1..=13).map(|n| format!("more {n:02}.jpg")).collect();
            let names: Vec<OsString> = ["it’s a.jpg", "it’s theirs.jpg", third, "a folder"]
                .into_iter()
                .map(OsString::from)
                .chain(more.iter().map(OsString::from))
                .collect();
            for name in names.iter().filter(|name| *name != "a folder") {
                std::fs::write(from.join(name), "whole").unwrap();
            }
            std::fs::write(from.join("a folder/inside.jpg"), "inside").unwrap();
            let into = tmp.path().join("a camera");
            std::fs::create_dir(&into).unwrap();
            let (theirs, part) = (tmp.path().join("theirs"), tmp.path().join("part"));
            std::fs::write(&theirs, "theirs").unwrap();
            std::fs::write(&part, "part").unwrap();
            let gio_copy = GioCopy {
                program: Some(stand_in(tmp.path())),
                ..GioCopy::new(
                    vec![
                        ("SKWIR_TEST_GIO".into(), gio.into()),
                        ("SKWIR_TEST_THEIRS".into(), theirs.into()),
                        ("SKWIR_TEST_PART".into(), part.into()),
                        ("GIO_USE_VFS".into(), "local".into()),
                    ],
                    None,
                )
            };
            let (made, begun) = (Mutex::new(Vec::new()), Mutex::new(Vec::new()));
            let said = |list: &Mutex<Vec<String>>, name: &OsStr| {
                list.lock().push(name.to_string_lossy().into_owned());
            };
            let told = Told {
                copied: &|_| {},
                placed: &|_| {},
                made: &|name| said(&made, name),
                writing: &|name, _| said(&begun, name),
                untold: &|| {},
            };
            let (goes_on, made_here) = (GoesOn::default(), MadeHere::default());
            let partial = tmp.path().join("partial");
            let aside = Aside::in_place(&partial, &goes_on, &made_here);
            let control = Control::unpaused(skwir_core::CancelToken::new());
            let copied = gio_copy.copy(&from, &names, &into, &aside, &told, &control);
            let (mut made, mut begun) = (made.into_inner(), begun.into_inner());
            made.sort();
            begun.sort();
            begun.dedup();
            assert_eq!(
                std::fs::read(into.join("it’s theirs.jpg")).unwrap(),
                b"theirs",
                "{fails}"
            );
            if fails {
                copied.unwrap_err();
                assert_eq!(made, more, "the runs that ended well");
                assert_eq!(begun, ["it fails.jpg", "it’s a.jpg"]);
            } else {
                copied.unwrap();
                let mut ours: Vec<String> = names
                    .iter()
                    .filter(|name| *name != "it’s theirs.jpg")
                    .map(|name| name.to_string_lossy().into_owned())
                    .collect();
                ours.sort();
                assert_eq!(made, ours, "all but the other's");
                assert!(begun.is_empty(), "{begun:?}");
                assert_eq!(
                    std::fs::read(into.join("a folder/inside.jpg")).unwrap(),
                    b"inside"
                );
            }
        }
    }

    /// Into a folder of the batch's own (staged, ADR-078), a run that
    /// failed within a file is copied again whole: the part `gio` left
    /// there (it leaves one where a write is refused, and goes on) is
    /// never taken for the copy, though the name is there.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_part_a_failed_gio_left_is_copied_again() {
        use skwir_core::op::transfer::GoesOn;
        let Some(gio) = program() else {
            eprintln!("gio is not installed: not tried");
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let from = tmp.path().join("from");
        std::fs::create_dir(&from).unwrap();
        let names: Vec<OsString> = vec!["it’s a.jpg".into(), "it fails.jpg".into()];
        for name in &names {
            std::fs::write(from.join(name), "whole").unwrap();
        }
        let into = tmp.path().join("batch");
        std::fs::create_dir(&into).unwrap();
        let part = tmp.path().join("part");
        std::fs::write(&part, "part").unwrap();
        let gio_copy = GioCopy {
            program: Some(stand_in(tmp.path())),
            ..GioCopy::new(
                vec![
                    ("SKWIR_TEST_GIO".into(), gio.into()),
                    ("SKWIR_TEST_PART".into(), part.into()),
                    ("SKWIR_TEST_ONCE".into(), tmp.path().join("once").into()),
                    ("GIO_USE_VFS".into(), "local".into()),
                ],
                None,
            )
        };
        let made = Mutex::new(Vec::new());
        let told = Told {
            copied: &|_| {},
            placed: &|_| {},
            made: &|name| made.lock().push(name.to_owned()),
            writing: &|_, _| {},
            untold: &|| {},
        };
        let goes_on = GoesOn::default();
        let partial = tmp.path().join("partial");
        let aside = Aside::staged(&partial, &goes_on);
        let control = Control::unpaused(skwir_core::CancelToken::new());
        gio_copy
            .copy(&from, &names, &into, &aside, &told, &control)
            .unwrap();
        for name in &names {
            assert_eq!(
                std::fs::read(into.join(name)).unwrap(),
                b"whole",
                "{name:?}"
            );
        }
        let mut made = made.into_inner();
        made.sort();
        assert_eq!(made, ["it fails.jpg", "it’s a.jpg"]);
    }
}
