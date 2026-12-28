//! What the connectors that mount through FUSE themselves share (sshfs,
//! rclone): a mount point of Skwir's per address, the tool run until it
//! has mounted and left running after, a mount let go of, and the socket
//! through which ssh asks the window (ADR-077).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use skwir_core::cancel::CancelToken;
use skwir_core::words;
use skwir_core::words::{Name, Words};

use crate::address::Address;
use crate::connector::{self, Ask, Recognised, Secret};

/// The mount point of `top` for `connector`, made if missing: an empty
/// folder of Skwir's, or one where the tool's mount is gone (a server
/// that went away while it was mounted, a FUSE program killed), which is
/// let go of first.
///
/// # Errors
/// When the user has no runtime folder, or the folder cannot be made.
pub fn point_for(connector: &str, top: &Address) -> anyhow::Result<PathBuf> {
    let folder = connector::mounts_folder().ok_or_else(|| {
        anyhow::anyhow!(words!(
            remote_mounter_no_runtime_folder = "there is no runtime folder to mount in"
        ))
    })?;
    skwir_core::folders::private(&folder)?;
    let point = folder.join(connector::point_name(connector, top));
    if skwir_core::fs::reach::of(&point).is_some_and(|remote| remote.point == point) {
        // Mounted already. A mount whose program died answers nothing and
        // is let go of; a live one is never taken from under what uses it
        // (connections to one address wait their turn, `Remotes::reach`).
        match std::fs::symlink_metadata(&point) {
            Err(error) if error.kind() == std::io::ErrorKind::NotConnected => {
                let _ = force_unmount(&point);
                skwir_core::fs::reach::changed();
            }
            _ => anyhow::bail!(words!(
                remote_mounter_connected_already = "it is connected already"
            )),
        }
    }
    match std::fs::create_dir(&point) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error.into()),
    }
    Ok(point)
}

/// `folder` and the folders above it, made where missing with only the
/// user allowed in: the user's `~/.ssh`, which is not skwir's to close or
/// refuse. What skwir keeps in its runtime folder is made with
/// `folders::private`, which does (AGENTS.md).
pub(crate) fn make_private(folder: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(folder)
}

/// Whether `point` is a mount of Skwir's made by `connector`, and of what.
pub fn ours(connector: &str, point: &Path) -> Option<Recognised> {
    let folder = connector::mounts_folder()?;
    if point.parent() != Some(folder.as_path()) {
        return None;
    }
    let (by, address) = connector::of_point_name(point.file_name()?.to_str()?)?;
    (by == connector).then(|| Recognised {
        label: address.label(),
        address: Some(address),
        ours: true,
        device: None,
    })
}

/// The token of one attempt to connect, below the connection's: the user
/// refusing a question ends it (`Askpass`), and what it ended says so.
pub fn attempt(cancel: &CancelToken) -> CancelToken {
    cancel.child()
}

/// Why an attempt ended: the user's refusal, said as such, else `error`.
pub fn ended(
    attempt: &CancelToken,
    connection: &CancelToken,
    error: anyhow::Error,
) -> anyhow::Error {
    if attempt.is_cancelled() && !connection.is_cancelled() {
        anyhow::anyhow!(words!(
            remote_mounter_you_cancelled = "you cancelled",
            note = "Why a connection was not made: the user cancelled a question it asked."
        ))
    } else {
        error
    }
}

/// What a tool wrote on failing (its standard error), as it wrote it: the
/// one error a connector reads, to say it in the user's words where it can
/// tell what it means ([`told`]). Skwir's own errors (a tool that could not
/// start, was stopped as it ran past its time, mounted nothing) are never
/// this: they go on as they are, said where they are shown in the reader's
/// language, never read back (words.md, "Nothing reads words back").
#[derive(Debug)]
pub struct ToolSaid(pub String);

impl std::fmt::Display for ToolSaid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ToolSaid {}

/// Skwir's own error where a tool ran past its patience ([`mount`]), the
/// timeout's error inside, said as it is. What a tool hangs on while it
/// connects is nearly always a server that does not answer: [`told`] says
/// so ([`no_answer`]) where the tool is a server's.
#[derive(Debug)]
pub struct Unanswered(pub anyhow::Error);

impl std::fmt::Display for Unanswered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for Unanswered {}

/// `error`, which ended a tool run since `started` with `patience`, as an
/// [`Unanswered`] where the patience ran out, as the time it took says,
/// never what the error says; else as it is.
pub fn past_patience(
    error: anyhow::Error,
    started: Instant,
    patience: Duration,
    cancel: &CancelToken,
) -> anyhow::Error {
    if !cancel.is_cancelled() && started.elapsed() >= patience {
        anyhow::Error::new(Unanswered(error))
    } else {
        error
    }
}

/// Why a connection was not made where its server did not answer: what
/// ssh says of it ("Connection timed out", `sshfs::words`), and a tool that
/// ran past its patience ([`Unanswered`]).
pub fn no_answer() -> Words {
    words!(remote_sshfs_no_answer = "the server did not answer")
}

/// `error` in the user's words: what the tool wrote ([`ToolSaid`]) read by
/// `words`, a tool past its patience as a server that did not answer
/// ([`Unanswered`]), each told by its kind; any other error as it is.
pub fn told(error: anyhow::Error, words: impl FnOnce(&str) -> Words) -> anyhow::Error {
    if let Some(said) = error.downcast_ref::<ToolSaid>() {
        return words(&said.0).into();
    }
    if error.is::<Unanswered>() {
        return no_answer().into();
    }
    error
}

/// Run `command`, a tool that mounts at `point` and then runs on its own
/// (sshfs daemonizes, `rclone mount --daemon`), until it has mounted: its
/// exit, then the mount in the table. Cancelled or too long, the tool and
/// what it started are stopped; mounted, nothing it left running is
/// touched (the ssh it started carries the mount).
///
/// # Errors
/// What the tool wrote when it failed, a [`ToolSaid`]; an [`Unanswered`]
/// where it ran past `patience`; else Skwir's own error (it could not
/// start, mounted nothing).
pub fn mount(
    command: &mut Command,
    point: &Path,
    cancel: &CancelToken,
    patience: Duration,
) -> anyhow::Result<()> {
    let started = Instant::now();
    let finished =
        skwir_platform::process::run_leaving(command, cancel, patience).map_err(|error| {
            let _ = remove_point(point);
            past_patience(error, started, patience, cancel)
        })?;
    if !finished.status.success() {
        let _ = remove_point(point);
        let said = finished.stderr.trim();
        if said.is_empty() {
            anyhow::bail!(words!(
                remote_mounter_ended = "it ended ({ $status })",
                status = finished.status.to_string(),
                note = "Why a mount failed: its program ended; status: how, as the system says \
                        it (exit status: 1)."
            ));
        }
        // What the tool said, as it said it.
        return Err(ToolSaid(said.to_owned()).into());
    }
    // A daemon may say it is ready a moment before the kernel lists it
    // (`connector::appears`).
    let mounted = crate::connector::appears(cancel, || {
        skwir_core::fs::reach::of(point)
            .filter(|remote| remote.point == point)
            .map(|_| ())
    });
    if mounted.is_none() {
        let _ = remove_point(point);
        // Stopped while it was waited for: said as every connector says it.
        anyhow::ensure!(!cancel.is_cancelled(), connector::cancelled());
        anyhow::bail!(words!(
            remote_mounter_nothing_mounted = "it said it mounted, but nothing is mounted there"
        ));
    }
    Ok(())
}

/// Let go of the FUSE mount at `point`; with `ours`, its folder too.
///
/// # Errors
/// When the system refused: a program still uses it.
pub fn unmount(point: &Path, ours: bool, cancel: &CancelToken) -> anyhow::Result<()> {
    let mut command = unmount_command(point, false);
    let finished =
        skwir_platform::process::run_to_exit(&mut command, None, cancel, Duration::from_secs(30))?;
    skwir_core::fs::reach::changed();
    if !finished.status.success() && mounted(point) {
        let said = finished.stderr.trim();
        if !said.contains("busy") {
            anyhow::bail!("{said}");
        }
        when_busy(point, || force_unmount(point))?;
    }
    if ours {
        let _ = remove_point(point);
    }
    Ok(())
}

/// The system refused to unmount `point` as busy, which it says for a
/// watch too (GVfs's trash watches the top of every mount): where no other
/// program reads, writes or works there (`process::using`), it is let go
/// of at once by `lazily`, which ends the watches; else Eject names what
/// uses it. Skwir itself is no such program: Eject left the folders it
/// showed there and refused while an action of its own was under way
/// there (`Remotes::disconnect`), so what it still holds is a read given
/// up on, waiting for a server that does not answer.
///
/// # Errors
/// What uses it, or what `lazily` met.
pub(crate) fn when_busy(
    point: &Path,
    lazily: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    match skwir_platform::process::using(point) {
        Some(users) if users.is_empty() => lazily(),
        Some(users) => anyhow::bail!(in_use(&users)),
        None => anyhow::bail!(used_by_another()),
    }
}

/// What Eject says when another program uses a mount, not known which.
pub(crate) fn used_by_another() -> Words {
    words!(remote_mounter_used_by_another = "another program is using it")
}

/// What Eject says when `users` (programs' names) use a mount.
fn in_use(users: &[String]) -> Words {
    if users.is_empty() {
        return used_by_another();
    }
    words!(
        remote_mounter_used_by = "{ $count ->
            [1] { $programs } is using it
           *[other] { $programs } are using it
        }",
        count = users.len(),
        programs = skwir_core::words::List::and(users.iter().cloned().map(Name)),
        note = "What keeps a mount from being let go of: programs, by the names they run \
                under, a list; count: how many."
    )
}

/// Let go of the mount at `point` whatever holds it (a lazy unmount: the
/// kernel detaches it now), and what still uses it sees it gone: on Linux
/// its FUSE connection is cut first (`abort`), so a call waiting for a
/// server that does not answer returns at once; macOS's `umount -f` cuts
/// it itself. For a mount whose program died, or a server that no longer
/// answers. Its connection cut, rclone lets go of its mount itself, maybe
/// before Skwir does ([`mounted`]).
///
/// # Errors
/// When the system refused.
pub fn force_unmount(point: &Path) -> anyhow::Result<()> {
    #[cfg(target_os = "linux")]
    abort(point);
    let mut command = unmount_command(point, true);
    let finished = skwir_platform::process::run_to_exit(
        &mut command,
        None,
        &CancelToken::new(),
        Duration::from_secs(30),
    )?;
    skwir_core::fs::reach::changed();
    anyhow::ensure!(
        finished.status.success() || !mounted(point),
        "{}",
        finished.stderr.trim()
    );
    Ok(())
}

/// Whether a mount is still at `point`, asked of the table just said to
/// have changed. Asked when the system refused to let go of it: a mount
/// let go of meanwhile (by its program, which ended or was told to, or by
/// the user) is let go of, as asked, not an error.
fn mounted(point: &Path) -> bool {
    skwir_core::fs::reach::of(point).is_some_and(|remote| remote.point == point)
}

/// Cut the FUSE connection mounted at `point` (the kernel's way for one
/// whose server does not answer: `/sys/fs/fuse/connections/<n>/abort`,
/// the user's own for a mount of theirs): every call waiting on it fails
/// at once (its program may still wait for its own call to the server:
/// `rclone::quit`). Only a mount at `point` itself, never
/// the bridge a folder is in (GVfs's holds every mount of the session);
/// cut before it is let go of, while the number still names it. Where
/// fusectl is not mounted, what waits keeps waiting for its server.
#[cfg(target_os = "linux")]
fn abort(point: &Path) {
    let Ok(table) = std::fs::read("/proc/self/mountinfo") else {
        return;
    };
    let Some(number) = skwir_core::fs::volume::mountinfo(&table)
        .iter()
        .rev()
        .find(|m| m.point == point && m.fstype.starts_with("fuse"))
        .and_then(skwir_core::fs::volume::Mounted::kernel_device)
    else {
        return;
    };
    let at = format!("/sys/fs/fuse/connections/{number}/abort");
    if let Err(error) = std::fs::write(&at, "1") {
        tracing::debug!("{at}: {error}");
    }
}

fn unmount_command(point: &Path, lazy: bool) -> Command {
    #[cfg(target_os = "linux")]
    {
        let fusermount = ["fusermount3", "fusermount"]
            .into_iter()
            .find(|p| skwir_core::os_path::find_program(p).is_some())
            .unwrap_or("fusermount3");
        let mut command = skwir_platform::process::command(fusermount);
        command.arg(if lazy { "-uz" } else { "-u" }).arg(point);
        command
    }
    #[cfg(not(target_os = "linux"))]
    {
        let mut command = skwir_platform::process::command("umount");
        if lazy {
            command.arg("-f");
        }
        command.arg(point);
        command
    }
}

/// Remove an empty mount point of Skwir's.
fn remove_point(point: &Path) -> std::io::Result<()> {
    std::fs::remove_dir(point)
}

/// A socket ssh's questions reach the window through while a connection
/// is made: the `skwir` executable is ssh's `SSH_ASKPASS`, and asks here
/// (`skwir_platform::askpass`). Removed when dropped.
pub struct Askpass {
    server: skwir_platform::askpass::Server,
    program: PathBuf,
    /// The attempt it answers for: ended as it is dropped, so a question
    /// the window still shows is withdrawn once the tool is done.
    attempt: CancelToken,
}

impl Drop for Askpass {
    fn drop(&mut self) {
        self.attempt.cancel();
    }
}

impl Askpass {
    /// Answer through `ask` until dropped.
    ///
    /// # Errors
    /// When the socket cannot be made.
    pub fn serve(ask: &Arc<dyn Ask>, cancel: &CancelToken) -> anyhow::Result<Askpass> {
        Askpass::serve_with(std::env::current_exe()?, ask, cancel)
    }

    /// [`Askpass::serve`], ssh running `program` to ask: a test's.
    ///
    /// # Errors
    /// When the socket cannot be made.
    pub fn serve_with(
        program: PathBuf,
        ask: &Arc<dyn Ask>,
        cancel: &CancelToken,
    ) -> anyhow::Result<Askpass> {
        use skwir_platform::askpass::Kind;
        let folder = connector::mounts_folder()
            .and_then(|f| f.parent().map(Path::to_path_buf))
            .ok_or_else(|| {
                anyhow::anyhow!(words!(
                    remote_mounter_no_runtime_folder_at_all = "there is no runtime folder"
                ))
            })?;
        skwir_core::folders::private(&folder)?;
        let attempt = cancel.clone();
        let (ask, cancel) = (Arc::clone(ask), cancel.clone());
        let server = skwir_platform::askpass::Server::start(&folder, move |question| {
            // ssh's question, as ssh wrote it.
            let prompt = question
                .prompt
                .as_deref()
                .map(|prompt| prompt.trim().trim_end_matches(':').trim());
            let said = Words::as_written(prompt.unwrap_or_default().to_owned());
            let connect = connector::connect_button();
            let answer = match (question.kind, prompt) {
                // Asked with no prompt (rclone's password command): the
                // asker knows whose password it is (`Ask::unprompted`).
                (Kind::Secret, None) => ask.unprompted(&connect, &cancel),
                // A server's password may be kept (ADR-082); a key's
                // passphrase, a code, rclone's configuration's are not.
                (Kind::Secret, Some(prompt)) if crate::passwords::is_server_password(prompt) => {
                    ask.password(&said, &connect, &cancel).map(|p| p.text)
                }
                (Kind::Secret, Some(_)) => ask.secret(&said, &connect, &cancel),
                (Kind::Confirm, _) => ask
                    .confirm(
                        &words!(remote_mounter_trust = "Connect to this server?"),
                        &said,
                        &cancel,
                    )
                    .then(|| Secret::new("yes".to_owned())),
                (Kind::Notice, _) => return None,
            };
            // Cancelled: the attempt ends, rather than ssh asking again (a
            // refused password counts as a wrong one).
            if answer.is_none() {
                cancel.cancel();
            }
            answer
        })?;
        Ok(Askpass {
            server,
            program,
            attempt,
        })
    }

    /// Have `command`'s ssh ask here.
    pub fn give(&self, command: &mut Command) {
        command
            .env("SSH_ASKPASS", &self.program)
            .env("SSH_ASKPASS_REQUIRE", "force")
            .env(skwir_platform::askpass::SOCKET_VAR, self.server.path());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eject_names_what_uses_a_mount() {
        let names = |n: &[&str]| n.iter().map(|&n| n.to_owned()).collect::<Vec<_>>();
        assert_eq!(in_use(&names(&["vim"])).english(), "“vim” is using it");
        assert_eq!(
            in_use(&names(&["fish", "less", "vim"])).english(),
            "“fish”, “less”, and “vim” are using it"
        );
        assert_eq!(in_use(&[]).english(), "another program is using it");
    }

    /// What a tool wrote is read for what it means; Skwir's own error (the
    /// tool stopped as it ran past its time) is never read back, whatever
    /// its words say: told by its kind, a server that did not answer.
    #[cfg(unix)]
    #[test]
    fn only_what_a_tool_wrote_is_read() {
        let folder = tempfile::tempdir().unwrap();
        let point = folder.path().join("point");
        let mount = |script: &str, patience: Duration| {
            std::fs::create_dir_all(&point).unwrap();
            let mut command = skwir_platform::process::command("sh");
            command.args(["-c", script]);
            mount(&mut command, &point, &CancelToken::new(), patience).unwrap_err()
        };
        let said = mount(
            "echo 'ssh: connect to host h port 22: Connection timed out' >&2; exit 255",
            Duration::from_secs(30),
        );
        assert!(said.downcast_ref::<ToolSaid>().is_some());
        assert_eq!(
            told(said, crate::sshfs::words).to_string(),
            "the server did not answer"
        );
        let stopped = mount("sleep 30", Duration::from_millis(200));
        assert!(stopped.downcast_ref::<ToolSaid>().is_none());
        assert!(stopped.is::<Unanswered>(), "{stopped:#}");
        let past = mount("sleep 30", Duration::from_millis(200));
        assert_eq!(
            Words::of_error(past).english(),
            "sh timed out",
            "a tool no server's says its own timeout"
        );
        assert_eq!(
            told(stopped, crate::sshfs::words).to_string(),
            "the server did not answer"
        );
        let silent = mount("exit 3", Duration::from_secs(30));
        assert!(silent.downcast_ref::<ToolSaid>().is_none());
        assert!(!point.exists(), "a mount that failed leaves no point");
    }
}
