//! rsync, for a batch of copies to or from an sshfs mount Skwir made
//! (ADR-078): one stream through the ssh connection sshfs holds, where
//! the mount costs eight round trips a file. 100 files of 16 KiB from an
//! SFTP server 20 ms away: 16.6 s through the mount, 0.7 with rsync, its
//! start included (2026-10-21).
//!
//! rsync reaches the server as `ssh_mount` says: through the connection
//! sshfs holds for a mount Skwir made, the user's own ssh for one they
//! made, asking nothing either way. It is taken for a mount once a dry run
//! of what it is asked there, up, down or a removal, does what Skwir asks
//! of it (`first_taken`), by the first rsync of this machine's that does
//! (a Mac's own, openrsync, refuses options Homebrew's takes); what none
//! does so is remembered for its mount and use, whose copies then go by
//! sftp (`sftp`), else through the mount.
//!
//! It removes the originals of moves from such a mount too, at the plan's
//! end (`ssh_mount::remove_beside`): one rsync from an empty folder of
//! this machine's, each name a deletion asked (`--delete-missing-args`,
//! a folder whole with `--force`, a link as a link), nothing ever written
//! (`--existing --ignore-existing`). 100 files of 16 KiB moved down from a
//! server 20 ms away: their removal took 1.9 s through the mount.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use parking_lot::Mutex;
use skwir_core::cancel::CancelToken;
use skwir_core::op::transfer::{Aside, Control, NotServed, Told, Transfer};
use skwir_core::words;
use skwir_core::words::Words;

use crate::ssh_mount::Mount;

/// rsync through sshfs's connection.
#[derive(Default)]
pub struct Rsync {
    /// ssh options given beside the plugin's (a test's), as sshfs has them.
    pub ssh_options: Vec<String>,
    /// An ssh configuration file in place of the user's (a test's).
    pub ssh_config: Option<PathBuf>,
    /// Of each mount point and use, the rsync of this machine's taken for
    /// it, or none: asked once (`Rsync::taken`).
    taken: Mutex<HashMap<(PathBuf, Use), Option<PathBuf>>>,
    /// The batches it copied.
    made: AtomicUsize,
    /// The folders it removed moved originals in.
    removed: AtomicUsize,
}

impl Rsync {
    /// rsync with ssh given `ssh_options` and `ssh_config` beside the
    /// plugin's, as sshfs's is.
    pub fn with(ssh_options: Vec<String>, ssh_config: Option<PathBuf>) -> Self {
        Rsync {
            ssh_options,
            ssh_config,
            ..Rsync::default()
        }
    }

    /// The batches it copied (a test asks).
    pub fn made(&self) -> usize {
        self.made.load(Ordering::Relaxed)
    }

    /// The folders it removed moved originals in (a test asks).
    pub fn removed(&self) -> usize {
        self.removed.load(Ordering::Relaxed)
    }

    /// Whether rsync may serve `mount` for `use_`: one is installed here,
    /// and the mount was not found to take none so. Asked of what is in
    /// memory.
    fn may_serve(&self, mount: &Mount, use_: Use) -> bool {
        !programs().is_empty() && self.taken.lock().get(&(mount.point.clone(), use_)) != Some(&None)
    }

    /// The rsync of this machine's that serves `mount` for `use_`, asked
    /// once of its server (`first_taken`): `command` makes rsync's command
    /// as it will be run, `--dry-run` where asked. None where none serves,
    /// remembered; also where it could not be asked, which the next batch
    /// asks again.
    ///
    /// # Errors
    /// Cancelled.
    fn taken(
        &self,
        mount: &Mount,
        use_: Use,
        command: &dyn Fn(&Path, bool) -> std::process::Command,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<PathBuf>> {
        self.taken_among(programs(), mount, use_, command, cancel)
    }

    /// [`Rsync::taken`] among the programs `installed`.
    fn taken_among(
        &self,
        installed: &[PathBuf],
        mount: &Mount,
        use_: Use,
        command: &dyn Fn(&Path, bool) -> std::process::Command,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<PathBuf>> {
        let key = (mount.point.clone(), use_);
        if let Some(known) = self.taken.lock().get(&key) {
            return Ok(known.clone());
        }
        // A copy's bar, and what a batch cut short keeps, are read from
        // what rsync says as it goes.
        let empty = match use_ {
            Use::Up | Use::Down => match Empty::new() {
                Ok(empty) => Some(empty),
                Err(error) => {
                    tracing::warn!("no empty folder to ask rsync's progress in: {error}");
                    return Ok(None);
                }
            },
            Use::Removal => None,
        };
        let found = first_taken(
            installed,
            command,
            empty.as_ref().map(|empty| empty.0.as_path()),
            mount.control.is_some(),
            cancel,
        );
        anyhow::ensure!(!cancel.is_cancelled(), crate::connector::cancelled());
        let taken = match found {
            Found::Taken(rsync) => Some(rsync),
            Found::Refused => {
                tracing::info!(point = %mount.point.display(), ?use_, "no rsync here serves the server so: it goes another way");
                None
            }
            Found::Unknown => return Ok(None),
        };
        self.taken.lock().insert(key, taken.clone());
        Ok(taken)
    }

    /// No rsync serves `mount` for `use_` after all: the server's went.
    fn refused(&self, mount: &Mount, use_: Use) {
        self.taken.lock().insert((mount.point.clone(), use_), None);
    }

    /// The ssh rsync runs, as one argument rsync splits with its own grammar,
    /// asking nothing: through the control socket of Skwir's mount, the
    /// user's own otherwise.
    fn ssh(&self, mount: &Mount) -> String {
        let mut words = vec!["ssh".to_owned()];
        if let Some(config) = &self.ssh_config {
            words.extend(["-F".to_owned(), config.display().to_string()]);
        }
        for option in mount.ssh_options(&self.ssh_options) {
            words.extend(["-o".to_owned(), option]);
        }
        if let Some(port) = mount.port {
            words.extend(["-p".to_owned(), port.to_string()]);
        }
        words
            .iter()
            .map(|w| quoted(w))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// An empty folder of this machine's, private, for rsync to send nothing
/// from: gone with it.
struct Empty(PathBuf);

impl Empty {
    fn new() -> std::io::Result<Empty> {
        // Windows has no runtime folder: the user's own temporary one.
        let parent = skwir_core::folders::runtime().unwrap_or_else(std::env::temp_dir);
        skwir_core::folders::private(&parent)?;
        let path = parent.join(crate::ssh_mount::unique("empty-"));
        std::fs::create_dir(&path)?;
        Ok(Empty(path))
    }
}

impl Drop for Empty {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.0);
    }
}

/// What begins a line of rsync's naming what it made, once whole
/// (`--out-format`, logged after each transfer as it names `%b`): the
/// bytes it moved, then the path.
const PLACED: &str = "skwir-placed:";

/// What rsync is asked to say as it copies, read by `copied_of`, `made_of`
/// and `placed_of`: its bytes in all on a progress line as it goes, in
/// digits, and names as they are, not escaped past ASCII (what it made is
/// told by its name), but for what it escapes whatever it is asked, read
/// back (`unescaped`). A test holds the rsync installed to it
/// (`what_the_installed_rsync_says_is_read`).
const SAYS: [&str; 3] = ["--no-human-readable", "--info=progress2", "--8-bit-output"];

/// The path a line of rsync's names as made (`PLACED`), after its bytes.
fn made_of(line: &[u8]) -> Option<Cow<'_, [u8]>> {
    let rest = line.strip_prefix(PLACED.as_bytes())?;
    let at = rest.iter().position(|&b| b == b':')?;
    rest[..at]
        .iter()
        .all(u8::is_ascii_digit)
        .then(|| unescaped(&rest[at + 1..]))
}

/// The bytes and the path of a line of rsync's naming what it made
/// (`PLACED`).
fn placed_of(line: &[u8]) -> Option<(u64, Cow<'_, [u8]>)> {
    let rest = line.strip_prefix(PLACED.as_bytes())?;
    let at = rest.iter().position(|&b| b == b':')?;
    let bytes = std::str::from_utf8(&rest[..at]).ok()?.parse().ok()?;
    Some((bytes, unescaped(&rest[at + 1..])))
}

/// A path as rsync said it, read back to its bytes: whatever
/// `--8-bit-output` asks, rsync writes each control character but a tab
/// (a new line, as `\#012`) as `\#` and its byte in three octal digits,
/// and so a backslash that comes before `#` and three digits (rsync's
/// `filtered_fwrite`), so a name it says cannot be another's.
fn unescaped(said: &[u8]) -> Cow<'_, [u8]> {
    const MARK: &[u8] = b"\\#";
    let byte = |digits: &[u8]| -> Option<u8> {
        digits
            .iter()
            .try_fold(0u16, |n, &d| {
                (b'0'..=b'7')
                    .contains(&d)
                    .then(|| n * 8 + u16::from(d - b'0'))
            })
            .and_then(|n| u8::try_from(n).ok())
    };
    if !said.windows(MARK.len()).any(|w| w == MARK) {
        return Cow::Borrowed(said);
    }
    let mut path = Vec::with_capacity(said.len());
    let mut at = 0;
    while at < said.len() {
        if said[at..].starts_with(MARK)
            && let Some(b) = said.get(at + 2..at + 5).and_then(byte)
        {
            path.push(b);
            at += 5;
        } else {
            path.push(said[at]);
            at += 1;
        }
    }
    Cow::Owned(path)
}

/// How far rsync has come with each name it was given (ADR-135), from what
/// it says: it copies them in its order (their names' bytes), a folder's
/// line said as it begins it and its files after it, each file said once
/// whole with its bytes; what it copied in all and has not said whole is
/// the file it copies now, of the name it is in, else the next one not
/// made. Each line is told in constant time whatever the names' number:
/// a name found by a map, the next one not made by a union-find.
struct Writing {
    order: Vec<OsString>,
    /// Where each name is in `order`, by its bytes.
    index: HashMap<Vec<u8>, usize>,
    /// Of each name, the bytes rsync said whole.
    whole: Vec<u64>,
    /// Of each place of `order` (and one past its end), where to look on
    /// for a name given alone not made yet: itself while it is not.
    next: Vec<usize>,
    /// Which of `order` it copies now.
    now: Option<usize>,
    /// The bytes it said whole, in all.
    said: u64,
}

impl Writing {
    fn new(names: &[OsString]) -> Self {
        let mut order = names.to_vec();
        order.sort_by(|a, b| a.as_encoded_bytes().cmp(b.as_encoded_bytes()));
        let index = order
            .iter()
            .enumerate()
            .map(|(at, name)| (name.as_encoded_bytes().to_vec(), at))
            .collect();
        Writing {
            now: (!order.is_empty()).then_some(0),
            index,
            whole: vec![0; order.len()],
            next: (0..=order.len()).collect(),
            order,
            said: 0,
        }
    }

    /// The name `path` is in, given to rsync, and whether it is that name
    /// itself.
    fn name_of(&self, path: &[u8]) -> Option<(usize, bool)> {
        let (top, rest) = match path.iter().position(|&b| b == b'/') {
            Some(at) => (&path[..at], &path[at + 1..]),
            None => (path, &[][..]),
        };
        let at = *self.index.get(top)?;
        Some((at, rest.is_empty() && !path.ends_with(b"/")))
    }

    /// The first place from `from` on whose name is not made: `order`'s
    /// length past the last.
    fn not_made_from(&mut self, from: usize) -> usize {
        let mut at = from;
        while self.next[at] != at {
            // Halved as it is walked: each walk shortens the next.
            self.next[at] = self.next[self.next[at]];
            at = self.next[at];
        }
        at
    }

    /// rsync said `path` whole, `bytes` of it: how far its name has come.
    fn placed(&mut self, bytes: u64, path: &[u8]) -> Option<(OsString, u64)> {
        let (at, alone) = self.name_of(path)?;
        self.whole[at] = self.whole[at].saturating_add(bytes);
        let so_far = self.whole[at];
        self.said = self.said.saturating_add(bytes);
        if alone {
            self.next[at] = at + 1;
            let next = self.not_made_from(at + 1);
            self.now = (next < self.order.len()).then_some(next);
        } else {
            self.now = Some(at);
        }
        Some((self.order[at].clone(), so_far))
    }

    /// rsync copied `total` bytes in all: how far the name it copies now
    /// has come.
    fn copied(&self, total: u64) -> Option<(OsString, u64)> {
        let now = self.now?;
        let name = self.order.get(now)?;
        Some((
            name.clone(),
            self.whole[now].saturating_add(total.saturating_sub(self.said)),
        ))
    }
}

/// The entry of its own a path rsync says it made names, once it is whole:
/// a file or a link given to it (no `/` in its path). A folder's own line
/// comes as rsync makes it, before what it holds, and recursing as it
/// goes (`--recursive` from rsync 3), it may copy those after the entries
/// that follow: a folder is told once its run returns.
fn whole_entry(path: &[u8]) -> Option<&[u8]> {
    (!path.is_empty() && !path.contains(&b'/')).then_some(path)
}

/// `word` in single quotes, as rsync's own splitting of `-e` reads them:
/// a quote inside is doubled. Backslashes are literal, not shell escapes.
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', "''"))
}

/// The rsyncs of this machine, found once, in the order a start finds
/// them (`os_path::find_programs`): each tried in turn where one does not
/// serve (`first_taken`).
fn programs() -> &'static [PathBuf] {
    static FOUND: OnceLock<Vec<PathBuf>> = OnceLock::new();
    FOUND.get_or_init(|| skwir_core::os_path::find_programs("rsync"))
}

/// What rsync is asked to do with a mount's server, each asked of it once
/// (`Rsync::taken`): a server may take one and not another (an rsync
/// before 3.1 has no `--delete-missing-args`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Use {
    /// Copy to the server.
    Up,
    /// Copy from it.
    Down,
    /// Remove there.
    Removal,
}

/// Which rsync of this machine's serves a mount so (`first_taken`).
#[derive(Debug, PartialEq, Eq)]
enum Found {
    Taken(PathBuf),
    /// None of them does.
    Refused,
    /// One could not be asked: not answering in time, or the connection
    /// a mount of Skwir's shares gone.
    Unknown,
}

/// How long a dry run may take: a login, and nothing copied.
const CHECK_PATIENCE: std::time::Duration = std::time::Duration::from_secs(30);

/// Of the rsyncs `installed`, the first that does what Skwir asks of it:
/// its dry run of `command` (with nothing to copy or remove, it changes
/// nothing and costs a login) succeeds, and for a copy (`empty`, a folder
/// of this machine's with nothing in it) what it says as it goes is read
/// (`progress_read`). One that refuses an option Skwir gives it, here or
/// on the server (a Mac's openrsync; Samba's 2.6.9; before 3.1, no
/// `--delete-missing-args`), or says its bytes otherwise, is never taken,
/// whatever it calls itself: its copies go another way. On a connection
/// a mount of Skwir's shares (`shared`), ssh's failure says it is gone,
/// not that the server refuses.
fn first_taken(
    installed: &[PathBuf],
    command: &dyn Fn(&Path, bool) -> std::process::Command,
    empty: Option<&Path>,
    shared: bool,
    cancel: &CancelToken,
) -> Found {
    let said = |command: &mut std::process::Command| {
        skwir_platform::process::run_to_exit(command, Some(&[][..]), cancel, CHECK_PATIENCE).ok()
    };
    let mut unknown = false;
    for rsync in installed {
        if cancel.is_cancelled() {
            return Found::Unknown;
        }
        // It says how far it came on this machine, whichever way it
        // copies; down from a server, a dry run of nothing says nothing.
        if let Some(empty) = empty {
            match said(&mut progress_command(rsync, empty)) {
                Some(finished) if finished.status.success() && progress_read(&finished.stdout) => {}
                Some(finished) => {
                    tracing::info!(rsync = %rsync.display(), said = %finished.stderr.trim(), "rsync's progress is not read");
                    continue;
                }
                None => {
                    unknown = true;
                    continue;
                }
            }
        }
        let Some(finished) = said(&mut command(rsync, true)) else {
            unknown = true;
            continue;
        };
        if finished.status.success() {
            return Found::Taken(rsync.clone());
        }
        if shared && finished.status.code() == Some(255) {
            unknown = true;
            continue;
        }
        tracing::info!(rsync = %rsync.display(), said = %finished.stderr.trim(), "rsync does not serve the server so");
    }
    if unknown {
        Found::Unknown
    } else {
        Found::Refused
    }
}

/// rsync's dry run of the empty folder `empty` on this machine, saying
/// what it would copy as a copy says it (`SAYS`).
fn progress_command(rsync: &Path, empty: &Path) -> std::process::Command {
    let mut from = empty.as_os_str().to_owned();
    from.push("/");
    let mut command = skwir_platform::process::command(rsync);
    command
        .env("LC_ALL", "C")
        .args(["--dry-run", "--recursive", "--files-from=-", "--from0"])
        .args(SAYS)
        .arg(&from)
        .arg(&from);
    command
}

/// Whether the last line of rsync's progress in `said` is read
/// (`copied_of`): of the lines whose second word is a percent, the last.
/// None said is none read.
fn progress_read(said: &[u8]) -> bool {
    said.split(|&b| b == b'\r' || b == b'\n')
        .rfind(|line| {
            line.split(u8::is_ascii_whitespace)
                .filter(|word| !word.is_empty())
                .nth(1)
                .is_some_and(|word| word.ends_with(b"%"))
        })
        .is_some_and(|line| copied_of(line).is_some())
}

/// rsync's copy of a batch, to or from a mount's server: its command made
/// alike for its dry run (`first_taken`) and its run.
struct Copying {
    /// The ssh it runs (`Rsync::ssh`).
    ssh: String,
    /// To the server.
    upward: bool,
    /// The folder of this machine's, with its `/`.
    local: OsString,
    /// The server's folder (`Mount::spec`).
    remote: String,
    /// Where a file it was writing when cut short is kept, on the
    /// receiving side.
    partial: Option<String>,
    /// Where a file placed beside what is there is written until whole,
    /// on the receiving side.
    temp: Option<String>,
}

impl Copying {
    fn command(&self, rsync: &Path, dry: bool) -> std::process::Command {
        let mut command = skwir_platform::process::command(rsync);
        command.env("LC_ALL", "C");
        if dry {
            command.arg("--dry-run");
        }
        command
            .args([
                "--recursive",
                "--links",
                "--perms",
                "--times",
                "--protect-args",
                "--files-from=-",
                "--from0",
            ])
            .args(SAYS)
            .arg("-e")
            .arg(&self.ssh);
        if let Some(partial) = &self.partial {
            command.arg(format!("--partial-dir={partial}"));
        }
        // Each thing it made said on a line of its own once whole: those
        // placed, the entries made.
        command.arg(format!("--out-format={PLACED}%b:%n"));
        // Beside what is there: nothing replaced, a file written in the
        // staging folder until whole (on the destination's side).
        if let Some(temp) = &self.temp {
            command
                .arg("--ignore-existing")
                .arg(format!("--temp-dir={temp}"));
        }
        if self.upward {
            command.arg(&self.local).arg(&self.remote);
        } else {
            command.arg(&self.remote).arg(&self.local);
        }
        command
    }
}

/// rsync's removal of names of a mount's server's folder: from an empty
/// folder of this machine's, each name a deletion asked, nothing ever
/// written. Made alike for its dry run and its run.
struct Removing {
    /// The ssh it runs (`Rsync::ssh`).
    ssh: String,
    /// The empty folder, with its `/`.
    from: OsString,
    /// The server's folder (`Mount::spec`).
    remote: String,
}

impl Removing {
    fn command(&self, rsync: &Path, dry: bool) -> std::process::Command {
        let mut command = skwir_platform::process::command(rsync);
        command.env("LC_ALL", "C");
        if dry {
            command.arg("--dry-run");
        }
        command
            .args([
                "--recursive",
                "--existing",
                "--ignore-existing",
                "--delete-missing-args",
                "--force",
                "--protect-args",
                "--files-from=-",
                "--from0",
                "-e",
            ])
            .arg(&self.ssh)
            .arg(&self.from)
            .arg(&self.remote);
        command
    }
}

/// The bytes rsync says it has copied, from a line of
/// `--info=progress2`: its first word, digits alone without
/// `--human-readable` (from rsync 3.5.2 on, with the unit of bytes after
/// them, `1048576B`), once the percent after it says the word is whole.
/// Unread, nothing is told of a batch's bytes: no bar moves, and a batch
/// cut short keeps nothing for its retry to go on from (`KEEP_FROM`).
/// rsync begins each such line with `\r`, which ends the one before: a
/// line is read as it comes, not when the next one begins a second later.
fn copied_of(line: &[u8]) -> Option<u64> {
    let line = std::str::from_utf8(line).ok()?;
    let mut words = line.split_whitespace();
    let word = words.next()?;
    let count = word.strip_suffix('B').unwrap_or(word);
    let digits: String = count.chars().filter(char::is_ascii_digit).collect();
    if digits.is_empty()
        || !count
            .chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
        || !words.next().is_some_and(|percent| percent.ends_with('%'))
    {
        return None;
    }
    digits.parse().ok()
}

impl Transfer for Rsync {
    /// Each name, from what rsync says of it (`rsync::Writing`).
    fn tells_each(&self, _from: &Path, _into: &Path) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "rsync"
    }

    /// An sshfs mount: it reads the folder from the server again.
    fn show(&self, folder: &Path) -> bool {
        let shown = Mount::of(folder).is_some();
        if shown {
            crate::ssh_mount::shown_again(folder);
        }
        shown
    }

    /// A mount whose server was not found to take no removal.
    fn removes(&self, folder: &Path) -> bool {
        Mount::of(folder).is_some_and(|mount| self.may_serve(&mount, Use::Removal))
    }

    fn remove(&self, folder: &Path, names: &[OsString], control: &Control) -> anyhow::Result<()> {
        let Some(mount) = Mount::of(folder).filter(|mount| self.may_serve(mount, Use::Removal))
        else {
            return Err(NotServed.into());
        };
        let at = mount
            .on_server(folder)
            .ok_or_else(|| anyhow::anyhow!(unnamed(folder)))?;
        let empty = Empty::new()?;
        let mut from = empty.0.as_os_str().to_owned();
        from.push("/");
        let removing = Removing {
            ssh: self.ssh(&mount),
            from,
            remote: mount.spec(&at),
        };
        let asked = |rsync: &Path, dry: bool| removing.command(rsync, dry);
        let Some(rsync) = self.taken(&mount, Use::Removal, &asked, control.cancel())? else {
            return Err(NotServed.into());
        };
        crate::ssh_mount::remove_beside(folder, names, |beside| {
            // Each file's name, and the folder of Skwir's whole.
            let mut list = Vec::new();
            let trees = (!beside.trees.is_empty()).then_some(beside.scratch);
            for path in beside.files.iter().map(PathBuf::as_path).chain(trees) {
                list.extend_from_slice(path.file_name().unwrap_or_default().as_encoded_bytes());
                list.push(0);
            }
            let finished = skwir_platform::process::run_watching(
                &mut removing.command(&rsync, false),
                Some(&list),
                control.cancel(),
                &|| control.is_paused(),
                &mut |_: &[u8]| {},
            )?;
            anyhow::ensure!(finished.status.success(), failed(&finished));
            Ok(())
        })?;
        self.removed.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn serves(&self, from: &Path, into: &Path) -> bool {
        match (Mount::of(from), Mount::of(into)) {
            (Some(mount), None) => {
                skwir_core::fs::reach::of(into).is_none() && self.may_serve(&mount, Use::Down)
            }
            (None, Some(mount)) => {
                skwir_core::fs::reach::of(from).is_none() && self.may_serve(&mount, Use::Up)
            }
            _ => false,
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
        let (copied, placed, made, temp) = (told.copied, told.placed, told.made, aside.temp);
        let mut writing = Writing::new(names);
        let (mount, local_side, upward) = match (Mount::of(from), Mount::of(into)) {
            (None, Some(mount)) => (mount, from, true),
            (Some(mount), None) => (mount, into, false),
            _ => anyhow::bail!(words!(
                remote_rsync_between = "rsync copies between this machine and a server"
            )),
        };
        let use_ = if upward { Use::Up } else { Use::Down };
        let remote_path = if upward { into } else { from };
        let at = mount
            .on_server(remote_path)
            .ok_or_else(|| anyhow::anyhow!(unnamed(remote_path)))?;
        let mut local = local_side.as_os_str().to_owned();
        local.push("/");
        // A folder of the staging folder, as the receiving side names it.
        let receiving = |path: &Path| -> anyhow::Result<String> {
            let said = if upward {
                mount.on_server(path)
            } else {
                path.to_str().map(str::to_owned)
            };
            said.ok_or_else(|| anyhow::anyhow!(unnamed(path)))
        };
        // A file it was writing when cut short is kept there, and gone on
        // from by its retry (ADR-080): the basis of its delta copy, whose
        // checksums say what is the same, the file made checked whole.
        // Absolute only: rsync takes a relative one as a folder in each
        // file's own (a server's path below its login's home is one).
        let partial = Some(receiving(aside.partial)?).filter(|partial| partial.starts_with('/'));
        let copying = Copying {
            ssh: self.ssh(&mount),
            upward,
            local,
            remote: mount.spec(&at),
            partial,
            temp: temp.map(receiving).transpose()?,
        };
        let asked = |rsync: &Path, dry: bool| copying.command(rsync, dry);
        let Some(rsync) = self.taken(&mount, use_, &asked, control.cancel())? else {
            return Err(NotServed.into());
        };
        let mut command = copying.command(&rsync, false);
        let mut list = Vec::new();
        for name in names {
            list.extend_from_slice(name.as_encoded_bytes());
            list.push(0);
        }
        let mut line = Vec::new();
        let finished = skwir_platform::process::run_watching(
            &mut command,
            Some(&list),
            control.cancel(),
            // Paused, rsync and its ssh are held where they are.
            &|| control.is_paused(),
            &mut |bytes: &[u8]| {
                for &b in bytes {
                    if b == b'\r' || b == b'\n' {
                        if let Some((bytes, path)) = placed_of(&line)
                            && let Some((name, so_far)) = writing.placed(bytes, &path)
                        {
                            (told.writing)(&name, so_far);
                        }
                        if let Some(path) = made_of(&line) {
                            // Beside what is there, files alone: each
                            // placed. In a folder of its own, the files
                            // given alone; a folder once its run returns.
                            if temp.is_some() {
                                placed(&skwir_core::os_path::from_bytes_ref(&path));
                            } else if let Some(entry) = whole_entry(&path) {
                                made(&skwir_core::os_path::from_bytes_ref(entry));
                            }
                        } else if let Some(n) = copied_of(&line) {
                            copied(n);
                            if let Some((name, so_far)) = writing.copied(n) {
                                (told.writing)(&name, so_far);
                            }
                        }
                        line.clear();
                    } else {
                        line.push(b);
                    }
                }
                // A progress line ends only as the next begins: read as it
                // stands, its count whole once its percent follows (what
                // it said again at its end counts no more).
                if let Some(n) = copied_of(&line) {
                    copied(n);
                    if let Some((name, so_far)) = writing.copied(n) {
                        (told.writing)(&name, so_far);
                    }
                }
            },
        )?;
        if finished.status.success() {
            self.made.fetch_add(1, Ordering::Relaxed);
            return Ok(());
        }
        // rsync's "remote command not found", or the shell's.
        let missing = finished.status.code() == Some(127)
            || finished.stderr.contains("command not found")
            || finished.stderr.contains("rsync: not found");
        // The user's ssh, which asks nothing, did not reach the server.
        let unreached = mount.control.is_none() && finished.status.code() == Some(255);
        if missing || unreached {
            tracing::info!(point = %mount.point.display(), "rsync does not reach the server: copies go through the mount");
            self.refused(&mount, use_);
        }
        anyhow::bail!(failed(&finished))
    }
}

/// `path` has a name rsync cannot be given, said.
fn unnamed(path: &Path) -> Words {
    words!(
        remote_rsync_unnamed = "{ $path } has a name rsync cannot be given",
        path = skwir_core::words::Arg::from(path),
        note = "path: a file's or a folder's path."
    )
}

/// rsync failed, said with what it said.
fn failed(finished: &skwir_platform::process::Finished) -> Words {
    words!(
        remote_rsync_failed = "rsync failed ({ $status }): { $said }",
        status = finished.status.to_string(),
        said = finished.stderr.clone(),
        note = "status: how rsync ended, as the system says it (exit status: 23); said: what \
                rsync printed, in English."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What rsync copies next is the first name after the one it made
    /// that is not made yet, however out of their order it made them; a
    /// batch of 100,000 names told so, each line in constant time.
    #[test]
    fn rsync_s_next_name_is_the_first_not_made_after_the_one_it_made() {
        let names: Vec<OsString> = ["a", "b", "c", "d"].map(OsString::from).to_vec();
        let mut writing = Writing::new(&names);
        let now = |w: &Writing| {
            w.copied(0)
                .map(|(name, _)| name.to_string_lossy().into_owned())
        };
        writing.placed(1, b"c");
        assert_eq!(now(&writing).as_deref(), Some("d"));
        writing.placed(1, b"b");
        assert_eq!(now(&writing).as_deref(), Some("d"), "c is made already");
        writing.placed(1, b"a");
        assert_eq!(now(&writing).as_deref(), Some("d"));
        writing.placed(1, b"d");
        assert_eq!(now(&writing), None, "all made");
        // Many, made in the reverse of their order.
        let names: Vec<OsString> = (0..100_000)
            .map(|n| OsString::from(format!("{n:06}")))
            .collect();
        let mut writing = Writing::new(&names);
        for name in names.iter().rev() {
            writing.placed(1, name.as_encoded_bytes());
        }
        assert_eq!(writing.said, 100_000);
        assert_eq!(now(&writing), None);
    }

    /// What rsync says as it goes, its order the names' (a folder's line
    /// as it begins it, each file once whole, its bytes in all on the
    /// progress lines between): each name's bytes so far, the one it copies
    /// now carrying what is not said whole yet.
    #[test]
    fn how_far_rsync_has_come_with_each_name_is_told_from_what_it_says() {
        let names: Vec<OsString> = ["b.bin", "tree", "a.bin"].map(OsString::from).to_vec();
        let mut writing = Writing::new(&names);
        let said = |w: &Option<(OsString, u64)>| {
            w.as_ref()
                .map(|(name, bytes)| (name.to_string_lossy().into_owned(), *bytes))
        };
        // a.bin first: its name's order.
        assert_eq!(
            said(&writing.copied(32_768)),
            Some(("a.bin".into(), 32_768))
        );
        assert_eq!(
            said(&writing.placed(2_097_447, b"a.bin")),
            Some(("a.bin".into(), 2_097_447))
        );
        // Then b.bin, carrying what is not said whole.
        assert_eq!(
            said(&writing.copied(4_292_608)),
            Some(("b.bin".into(), 2_195_161))
        );
        assert_eq!(
            said(&writing.placed(3_146_151, b"b.bin")),
            Some(("b.bin".into(), 3_146_151))
        );
        // The folder: its line as it begins, its files said whole in it.
        assert_eq!(said(&writing.placed(0, b"tree/")), Some(("tree".into(), 0)));
        assert_eq!(
            said(&writing.copied(5_767_168)),
            Some(("tree".into(), 523_570))
        );
        assert_eq!(
            said(&writing.placed(1_048_743, b"tree/x.bin")),
            Some(("tree".into(), 1_048_743))
        );
        assert_eq!(
            said(&writing.placed(1_048_743, b"tree/y.bin")),
            Some(("tree".into(), 2_097_486))
        );
        assert_eq!(
            writing.placed(1, b"elsewhere.bin"),
            None,
            "not a name given"
        );
    }

    #[test]
    fn what_rsync_made_is_told_by_its_entry_once_whole() {
        assert_eq!(
            made_of(b"skwir-placed:41948199:it's a: name.bin").as_deref(),
            Some(&b"it's a: name.bin"[..])
        );
        assert_eq!(made_of(b"skwir-placed:x:y"), None);
        assert_eq!(made_of(b"      1048576  45%"), None);
        // Files of their own at once; a folder's lines never, its files
        // coming after the entries that follow it as rsync recurses.
        assert_eq!(whole_entry(b"a.bin"), Some(&b"a.bin"[..]));
        assert_eq!(whole_entry(b"tree/"), None);
        assert_eq!(whole_entry(b"z.bin"), Some(&b"z.bin"[..]));
        assert_eq!(whole_entry(b"tree/y.bin"), None);
        assert_eq!(whole_entry(b"tree/sub/"), None);
        assert_eq!(whole_entry(b""), None);
    }

    /// rsync escapes a control character in a name (but a tab) whatever
    /// `--8-bit-output` says, and a backslash that looks like its escape:
    /// each read back, so a name with a new line is found among those
    /// given, and told made.
    #[test]
    fn a_name_rsync_escapes_is_read_back() {
        let line = b"skwir-placed:5:a new\\#012line.bin";
        assert_eq!(made_of(line).as_deref(), Some(&b"a new\nline.bin"[..]));
        let names = [OsString::from("a new\nline.bin"), OsString::from("z.bin")];
        let mut writing = Writing::new(&names);
        let (bytes, path) = placed_of(line).unwrap();
        assert_eq!(
            writing.placed(bytes, &path),
            Some((names[0].clone(), 5)),
            "found among those given"
        );
        for (said, name) in [
            (&b"lit\\#134#012eral"[..], &b"lit\\#012eral"[..]),
            (&b"c\\#001\t\\#177"[..], &b"c\x01\t\x7f"[..]),
            (&b"in\\#012/side/"[..], &b"in\n/side/"[..]),
            // Never said by rsync: kept as it is.
            (&b"a\\#01"[..], &b"a\\#01"[..]),
            (&b"a\\#400"[..], &b"a\\#400"[..]),
            (&b"a\\#08x"[..], &b"a\\#08x"[..]),
            ("é ü".as_bytes(), "é ü".as_bytes()),
        ] {
            assert_eq!(&*unescaped(said), name, "{}", String::from_utf8_lossy(said));
        }
        assert!(matches!(unescaped(b"plain/name"), Cow::Borrowed(_)));
    }

    #[test]
    fn rsync_says_how_far_it_went_in_digits() {
        assert_eq!(
            copied_of(b"      1048576  45%  1.23MB/s  0:00:01 (xfr#3, to-chk=7/10)"),
            Some(1_048_576)
        );
        assert_eq!(copied_of(b"1,234,567  12%"), Some(1_234_567));
        // From rsync 3.5.2 on, with their unit, `--no-human-readable` too.
        assert_eq!(
            copied_of(b"       21626880B  72%  20507228B/s    0:00:00  "),
            Some(21_626_880)
        );
        assert_eq!(copied_of(b"782,448B 63% 113KB/s 0:00:04"), Some(782_448));
        // Human units are no count of bytes.
        assert_eq!(copied_of(b"  1.23M  45%"), None);
        assert_eq!(copied_of(b"  1.23MB  45%"), None);
        assert_eq!(copied_of(b"  B  45%"), None);
        assert_eq!(copied_of(b"sending incremental file list"), None);
        assert_eq!(copied_of(b""), None);
        // A line come in part: its count once whole, never a part of it.
        assert_eq!(copied_of(b"      10485"), None);
        assert_eq!(copied_of(b"      1048576  4"), None);
        assert_eq!(copied_of(b"      1048576B"), None);
        assert_eq!(copied_of(b"      1048576  45%"), Some(1_048_576));
    }

    /// A program of the shell at `path`.
    #[cfg(unix)]
    fn script(path: &Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
    }

    /// Folders to copy between and remove in as rsync would with a
    /// server's, the server's side run here: what stands in for ssh runs,
    /// in its stead, the rsync `SKWIR_TEST_SERVER_RSYNC` names. No server
    /// is contacted.
    #[cfg(unix)]
    struct Bench {
        tmp: tempfile::TempDir,
        mount: Mount,
    }

    #[cfg(unix)]
    impl Bench {
        fn new() -> Bench {
            let tmp = tempfile::tempdir().unwrap();
            for folder in ["bin", "from", "into", "empty"] {
                std::fs::create_dir(tmp.path().join(folder)).unwrap();
            }
            script(
                &tmp.path().join("bin").join("ssh"),
                "while [ $# -gt 0 ]; do\n  case \"$1\" in -o|-p|-F) shift 2 ;; -*) shift ;; *) break ;; esac\ndone\n# The server, then the program it runs there.\nshift 2\nexec \"$SKWIR_TEST_SERVER_RSYNC\" \"$@\"\n",
            );
            let mount = Mount {
                point: tmp.path().join("mount"),
                login: "example.test".to_owned(),
                port: None,
                root: "/".to_owned(),
                control: None,
                links_shown: true,
            };
            Bench { tmp, mount }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.tmp.path().join(name)
        }

        /// The server's folder `name`, as rsync is given it.
        fn remote(&self, name: &str) -> String {
            self.mount.spec(self.path(name).to_str().unwrap())
        }

        /// This machine's folder `name`, as rsync is given it.
        fn local(&self, name: &str) -> OsString {
            let mut local = self.path(name).into_os_string();
            local.push("/");
            local
        }

        /// A copy of `from` into `into`, up to the server or down from it.
        fn copying(&self, upward: bool) -> Copying {
            let (local, remote) = if upward {
                ("from", "into")
            } else {
                ("into", "from")
            };
            Copying {
                ssh: Rsync::default().ssh(&self.mount),
                upward,
                local: self.local(local),
                remote: self.remote(remote),
                partial: None,
                temp: None,
            }
        }

        fn removing(&self) -> Removing {
            Removing {
                ssh: Rsync::default().ssh(&self.mount),
                from: self.local("empty"),
                remote: self.remote("into"),
            }
        }

        /// `command` run with the server's side by `server`.
        fn served(
            &self,
            mut command: std::process::Command,
            server: &Path,
        ) -> std::process::Command {
            let mut paths = vec![self.path("bin")];
            paths.extend(std::env::split_paths(
                &std::env::var_os("PATH").unwrap_or_default(),
            ));
            command
                .env("PATH", std::env::join_paths(paths).unwrap())
                .env("SKWIR_TEST_SERVER_RSYNC", server);
            command
        }

        /// What `copy` or `remove` would take of `installed` for `use_`,
        /// the server's rsync `server`.
        fn found(&self, installed: &[PathBuf], server: &Path, use_: Use) -> Found {
            let (copying, removing) = (self.copying(use_ == Use::Up), self.removing());
            let command = |rsync: &Path, dry: bool| {
                self.served(
                    match use_ {
                        Use::Removal => removing.command(rsync, dry),
                        Use::Up | Use::Down => copying.command(rsync, dry),
                    },
                    server,
                )
            };
            let empty = self.path("empty");
            let progress = (use_ != Use::Removal).then_some(empty.as_path());
            first_taken(installed, &command, progress, false, &CancelToken::new())
        }
    }

    /// Every use.
    #[cfg(unix)]
    const USES: [Use; 3] = [Use::Up, Use::Down, Use::Removal];

    /// The first rsync installed taken for every use, the server running
    /// it too: what the stand-ins below are set beside.
    #[cfg(unix)]
    fn serving() -> Option<PathBuf> {
        let bench = Bench::new();
        programs()
            .iter()
            .find(|rsync| {
                USES.iter().all(|&use_| {
                    bench.found(std::slice::from_ref(rsync), rsync, use_)
                        == Found::Taken((*rsync).clone())
                })
            })
            .cloned()
    }

    /// What each rsync installed says as it copies, asked what `copy`
    /// asks (`SAYS`, its lines of what it made), is read where it is taken:
    /// its bytes in all as it goes, each file once whole with its bytes,
    /// by its name, which rsync escapes where it holds a control
    /// character or what looks like its escape (`unescaped`).
    /// rsync 3.5.2 gave its count a unit, which went unread: no bar moved,
    /// and a batch cut short kept nothing to go on from. One not taken does
    /// not copy as asked: a Mac's own, openrsync, refuses `--protect-args`.
    /// Its remote side is run here, as ssh would run it: no server is
    /// contacted.
    #[cfg(unix)]
    #[test]
    fn what_the_installed_rsync_says_is_read() {
        if programs().is_empty() {
            eprintln!("rsync is not installed: what it says was not read");
            return;
        }
        for rsync in programs() {
            let bench = Bench::new();
            let from = bench.path("from");
            std::fs::create_dir(from.join("it's a folder")).unwrap();
            let files = [
                ("a first.bin", 3 << 20),
                ("it's a folder/b é.bin", 70_001),
                ("a new\nline.bin", 5),
                ("it's a folder/c\u{1}\t\\#012.bin", 7),
            ];
            for (name, len) in files {
                let bytes: Vec<u8> = (0..len).map(|at: u32| (at % 251) as u8).collect();
                std::fs::write(from.join(name), bytes).unwrap();
            }
            let taken = bench.found(std::slice::from_ref(rsync), rsync, Use::Up);
            let finished = skwir_platform::process::run_to_exit(
                &mut bench.served(bench.copying(true).command(rsync, false), rsync),
                Some(&b"a first.bin\0it's a folder\0a new\nline.bin\0"[..]),
                &CancelToken::new(),
                std::time::Duration::from_secs(60),
            )
            .unwrap();
            if taken != Found::Taken(rsync.clone()) {
                assert!(
                    !(finished.status.success() && progress_read(&finished.stdout)),
                    "{} copies as asked, yet is not taken: {taken:?}",
                    rsync.display()
                );
                eprintln!("{} is not taken: {}", rsync.display(), finished.stderr);
                continue;
            }
            assert!(finished.status.success(), "{}", finished.stderr);
            let (mut counts, mut placed) = (Vec::new(), HashMap::new());
            for line in finished.stdout.split(|&b| b == b'\r' || b == b'\n') {
                if let Some((bytes, path)) = placed_of(line) {
                    assert_eq!(made_of(line).as_deref(), Some(&*path));
                    placed.insert(String::from_utf8_lossy(&path).into_owned(), bytes);
                } else if let Some(n) = copied_of(line) {
                    counts.push(n);
                }
            }
            let total: u64 = files.iter().map(|&(_, len)| u64::from(len)).sum();
            assert_eq!(
                counts.last(),
                Some(&total),
                "its bytes in all, read from: {}",
                String::from_utf8_lossy(&finished.stdout)
            );
            assert!(counts.is_sorted(), "{counts:?}");
            // Each file once whole, with what it sent of it: its bytes and
            // more (the stream's own); the folder as it began it.
            for (name, len) in files {
                assert!(
                    placed.get(name).is_some_and(|&b| b >= u64::from(len)),
                    "{name}: {placed:?}"
                );
            }
            assert_eq!(placed.get("it's a folder/"), Some(&0), "{placed:?}");
        }
    }

    /// An rsync that refuses an option Skwir gives it (a Mac's openrsync,
    /// `--protect-args`) is never taken, whatever it says of itself: the
    /// next installed is, Homebrew's after the system's.
    #[cfg(unix)]
    #[test]
    fn an_rsync_that_refuses_skwirs_options_is_passed_over() {
        let bench = Bench::new();
        let openrsync = bench.path("openrsync");
        script(
            &openrsync,
            "case \"$1\" in --version) echo 'openrsync: protocol version 29'; echo 'rsync version 2.6.9 compatible'; exit 0 ;; esac\nfor arg; do\n  case \"$arg\" in --protect-args) echo \"rsync: unrecognized option \\`$arg'\" >&2; exit 1 ;; esac\ndone\nprintf '\\r              0 100%%    0.00kB/s    0:00:00 (xfr#0, to-chk=0/0)\\n'\n",
        );
        for use_ in USES {
            assert_eq!(
                bench.found(std::slice::from_ref(&openrsync), &openrsync, use_),
                Found::Refused,
                "{use_:?}"
            );
        }
        let Some(rsync) = serving() else {
            eprintln!("no rsync installed serves Skwir: the next one was not tried");
            return;
        };
        for use_ in USES {
            assert_eq!(
                bench.found(&[openrsync.clone(), rsync.clone()], &rsync, use_),
                Found::Taken(rsync.clone()),
                "{use_:?}"
            );
        }
    }

    /// A server whose rsync refuses Skwir's options leaves its mount's
    /// copies and removals to another way.
    #[cfg(unix)]
    #[test]
    fn a_server_that_refuses_skwirs_options_is_not_served() {
        let Some(rsync) = serving() else {
            eprintln!("no rsync installed serves Skwir: no server was stood in for");
            return;
        };
        let bench = Bench::new();
        let server = bench.path("openrsync");
        script(
            &server,
            "echo \"rsync: unrecognized option \\`--protect-args'\" >&2\nexit 1\n",
        );
        for use_ in USES {
            assert_eq!(
                bench.found(std::slice::from_ref(&rsync), &server, use_),
                Found::Refused,
                "{use_:?}"
            );
        }
    }

    /// Each use is asked apart: an rsync without `--delete-missing-args`
    /// (before 3.1) copies, and removes nothing.
    #[cfg(unix)]
    #[test]
    fn an_rsync_without_a_removals_option_copies_and_removes_not() {
        let Some(rsync) = serving() else {
            eprintln!("no rsync installed serves Skwir: none was stood in for");
            return;
        };
        let bench = Bench::new();
        let older = bench.path("rsync-3.0");
        script(
            &older,
            &format!(
                "for arg; do\n  case \"$arg\" in --delete-missing-args) echo \"rsync: $arg: unknown option\" >&2; exit 1 ;; esac\ndone\nexec '{}' \"$@\"\n",
                rsync.display()
            ),
        );
        let installed = std::slice::from_ref(&older);
        assert_eq!(
            bench.found(installed, &rsync, Use::Up),
            Found::Taken(older.clone())
        );
        assert_eq!(
            bench.found(installed, &rsync, Use::Down),
            Found::Taken(older.clone())
        );
        assert_eq!(bench.found(installed, &rsync, Use::Removal), Found::Refused);
    }

    /// An rsync whose bytes are said otherwise than `copied_of` reads them
    /// (a unit of its own choosing) is not taken to copy: no bar would
    /// move, and a batch cut short would keep nothing to go on from.
    #[cfg(unix)]
    #[test]
    fn an_rsync_whose_bytes_are_not_read_does_not_copy() {
        let bench = Bench::new();
        let human = bench.path("human");
        script(
            &human,
            "printf '\\r          0.00kB 100%%    0.00kB/s    0:00:00 (xfr#0, to-chk=0/0)\\n'\n",
        );
        for use_ in [Use::Up, Use::Down] {
            assert_eq!(
                bench.found(std::slice::from_ref(&human), &human, use_),
                Found::Refused,
                "{use_:?}"
            );
        }
        if let Some(rsync) = serving() {
            assert_eq!(
                bench.found(&[human, rsync.clone()], &rsync, Use::Up),
                Found::Taken(rsync)
            );
        }
    }

    /// What a mount's server was found to take is kept for the mount and
    /// the use, asked once; a check that could not ask (the connection of
    /// Skwir's mount gone: ssh's 255) keeps nothing, and is asked again.
    #[cfg(unix)]
    #[test]
    fn what_a_server_takes_is_asked_once_and_a_check_cut_short_again() {
        let bench = Bench::new();
        let runs = bench.path("runs");
        let (gone, refusing, taking) = (
            bench.path("gone"),
            bench.path("refusing"),
            bench.path("taking"),
        );
        let counted = |code: u8| format!("echo run >> '{}'\nexit {code}\n", runs.display());
        script(&gone, &counted(255));
        script(&refusing, &counted(1));
        script(&taking, &counted(0));
        let asked = || {
            std::fs::read_to_string(&runs)
                .unwrap_or_default()
                .lines()
                .count()
        };
        let ours = Mount {
            control: Some(bench.path("socket")),
            ..Bench::new().mount
        };
        let rsync = Rsync::default();
        let command = |program: &Path, _: bool| skwir_platform::process::command(program);
        let cancel = CancelToken::new();
        let key = (ours.point.clone(), Use::Removal);
        let taken = |installed: &PathBuf| {
            rsync
                .taken_among(
                    std::slice::from_ref(installed),
                    &ours,
                    Use::Removal,
                    &command,
                    &cancel,
                )
                .unwrap()
        };
        assert_eq!(taken(&gone), None);
        assert!(!rsync.taken.lock().contains_key(&key), "asked again");
        assert_eq!(taken(&refusing), None);
        assert_eq!(rsync.taken.lock().get(&key), Some(&None));
        assert_eq!(asked(), 2);
        assert_eq!(taken(&taking), None, "kept: not asked again");
        assert_eq!(asked(), 2);
        let up = (ours.point.clone(), Use::Up);
        assert!(!rsync.taken.lock().contains_key(&up), "each use its own");
        rsync.taken.lock().clear();
        assert_eq!(taken(&taking), Some(taking.clone()));
        assert_eq!(taken(&taking), Some(taking.clone()));
        assert_eq!(asked(), 3, "asked once");
        // Not Skwir's mount: the user's ssh not reaching the server is
        // the server's answer, kept.
        let shared = false;
        assert_eq!(
            first_taken(std::slice::from_ref(&gone), &command, None, shared, &cancel),
            Found::Refused
        );
    }

    #[test]
    fn its_ssh_is_quoted_as_rsync_splits_it() {
        let ours = Mount {
            point: PathBuf::from("/run/user/1000/skwir/remote/x"),
            login: "me@example.com".to_owned(),
            port: Some(2222),
            root: "/".to_owned(),
            control: Some(PathBuf::from("/run/user/1000/skwir/ssh/0123")),
            links_shown: true,
        };
        let rsync = Rsync::default();
        let ssh = rsync.ssh(&ours);
        assert!(ssh.starts_with("'ssh' "));
        assert!(ssh.contains("'ControlPath=/run/user/1000/skwir/ssh/0123'"));
        assert!(ssh.contains("'BatchMode=yes'"));
        assert!(ssh.ends_with("'-p' '2222'"));
    }

    /// Exercise rsync's parser, not another implementation of its grammar.
    /// The transport only records arguments: no server is contacted.
    #[cfg(unix)]
    #[test]
    fn rsync_passes_ssh_arguments_with_quotes_and_whitespace_unchanged() {
        use std::os::unix::fs::PermissionsExt;

        let Some(rsync) = programs().first() else {
            eprintln!("rsync is not installed: its argument parser was not exercised");
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let ssh = tmp.path().join("ssh");
        std::fs::write(
            &ssh,
            "#!/bin/sh\nprintf '%s\\0' \"$@\" > \"$SKWIR_TEST_SSH_ARGS\"\nexit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o700)).unwrap();
        let captured = tmp.path().join("arguments");
        let config = tmp.path().join("it's a café \"config\"\\file");
        let control = tmp.path().join("it's a café \"socket\"\\file");
        let ours = Mount {
            point: tmp.path().join("mount"),
            login: "example.test".to_owned(),
            port: Some(2222),
            root: "/".to_owned(),
            control: Some(control.clone()),
            links_shown: true,
        };
        let transfer = Rsync::with(Vec::new(), Some(config.clone()));
        let mut paths = vec![tmp.path().to_owned()];
        paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        let mut command = std::process::Command::new(rsync);
        command
            .env("PATH", std::env::join_paths(paths).unwrap())
            .env("SKWIR_TEST_SSH_ARGS", &captured)
            .arg("-e")
            .arg(transfer.ssh(&ours))
            .arg(tmp.path().join("source"))
            .arg(ours.spec("/target"));
        let finished = skwir_platform::process::run_to_exit(
            &mut command,
            None,
            &skwir_core::CancelToken::new(),
            std::time::Duration::from_secs(5),
        )
        .unwrap();
        assert!(!finished.status.success(), "the transport offers no server");
        let received = std::fs::read(&captured)
            .unwrap_or_else(|error| panic!("ssh was not invoked: {error}; {}", finished.stderr));
        let received: Vec<&[u8]> = received
            .strip_suffix(&[0])
            .expect("the transport terminates each argument")
            .split(|&b| b == 0)
            .collect();
        let expected = [
            OsString::from("-F"),
            config.into_os_string(),
            OsString::from("-o"),
            OsString::from(format!("ControlPath={}", control.display())),
            OsString::from("-o"),
            OsString::from("ControlMaster=no"),
            OsString::from("-o"),
            OsString::from("BatchMode=yes"),
            OsString::from("-p"),
            OsString::from("2222"),
            OsString::from("example.test"),
        ];
        let expected: Vec<&[u8]> = expected.iter().map(|arg| arg.as_encoded_bytes()).collect();
        assert!(received.starts_with(&expected), "{received:?}");
    }
}
