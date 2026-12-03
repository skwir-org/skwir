//! Connect at login (ADR-087): a remote the user picks is mounted when they
//! log in, by the system's own service manager, never a daemon of Skwir's:
//! a systemd user unit on Linux, a launch agent on macOS, a Task Scheduler
//! logon task on Windows. It runs the mount command Skwir runs, in the
//! foreground, at the point Skwir mounts the address at
//! (`connector::mounts_folder`, `point_name`): Skwir knows the mount as its
//! own (`mounter::ours`), and Eject lets go of it as of any other. Nothing
//! is kept but the service manager's file.
//!
//! The entry and its manager are the platform's
//! (`skwir_platform::service_entry`): what is the remote's here is what
//! its entry runs and names, and when its point is kept.
//!
//! What would need an answer at login is refused: nobody is there to give
//! it. An SFTP address is logged in to once, as the unit's ssh will
//! (`BatchMode`), and refused where the server wants a password or a key's
//! passphrase, or ssh does not know its identity yet; rclone's remotes
//! where its configuration is encrypted.
//!
//! Before it runs, and once it ends, what a run that died left is let go
//! of, as Skwir lets go of it before mounting (`mounter::point_for`): a
//! mount whose program is gone, its sockets. Turned off, the entry is
//! removed and its manager forgets it; a mount it carries stays until Eject
//! or the end of the session, and one that keeps failing is stopped. Its
//! manager forgets the running entry's own commands with its file (systemd
//! reloads a unit whose file is gone as not found): such a mount is then
//! as one Skwir made. Eject lets go of it and its point; let go of
//! otherwise, what it leaves is let go of by the next mount there.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use skwir_core::cancel::CancelToken;
use skwir_core::words;
use skwir_core::words::Name;
use skwir_platform::service_entry::{self, Entry, Schedule, Step};

use crate::address::{Address, Scheme};
use crate::connector::{self, Connector as _};
use crate::options::MountOptions;

/// What the remote plugin's entries are, among the service manager's
/// (`skwir-remote-….service`, `org.skwir.skwir.remote.…`,
/// `Skwir\remote-…`).
const KIND: &str = "remote";

/// What runs at login: a remote's mount command as Skwir runs it, in the
/// foreground, its service manager waiting on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtLogin {
    /// Names it among the others ([`id_of`]: `rclone/rclone://gdrive/`).
    pub id: String,
    /// What the user calls the remote (`Address::label`), in English: the
    /// service manager's entry, which other programs show, says it.
    pub title: String,
    /// The program, found on `PATH` as it was made.
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Where it mounts: made before it runs, removed once it ends.
    pub point: PathBuf,
    /// Other folders made before it runs: its sockets'.
    pub folders: Vec<PathBuf>,
    /// What a run that died leaves (its sockets): removed before the next
    /// and after it ends, where its mount died with it.
    pub leftovers: Vec<PathBuf>,
    /// It tells its manager once mounted (`sd_notify`: rclone does).
    pub notifies: bool,
    /// What its program exits with, besides 0, when its manager's SIGTERM
    /// stops it (its mount's unmount refused, a program holding it): a
    /// stop, never a failure (systemd's `SuccessExitStatus`). rclone: 143,
    /// 128 and the signal, once its own handler let go of the mount.
    /// sshfs: none, it exits 1 then as when its connection is lost, which
    /// must start it again.
    pub stopped_with: &'static [u8],
    /// The login its remote control serves behind, kept beside the mounts
    /// as long as the entry is (`winfsp`: on Windows, where rclone is
    /// given nothing in its environment).
    pub control: Option<crate::rc::Login>,
}

/// What names the entry of `connector` mounting `address` at login: the
/// connector and the address's top (`rclone/rclone://gdrive/`), one entry
/// per mount point.
pub fn id_of(connector: &str, address: &Address) -> String {
    format!("{connector}/{}", address.top())
}

/// Where `connector` mounts `address`'s top, as Skwir does
/// (`mounter::point_for`), at login too: not made here.
///
/// # Errors
/// Where the user has no runtime folder.
pub fn point_of(connector: &str, address: &Address) -> anyhow::Result<PathBuf> {
    let folder = connector::mounts_folder().ok_or_else(|| {
        anyhow::anyhow!(words!(
            remote_login_no_runtime = "there is no runtime folder to mount in",
            note = "The folder a session keeps what it runs in ($XDG_RUNTIME_DIR)."
        ))
    })?;
    Ok(folder.join(connector::point_name(connector, &address.top())))
}

impl AtLogin {
    /// A remote of rclone's configuration (`rclone://gdrive/`), mounted as
    /// the rclone connector mounts it, with the `options` chosen for it, in
    /// the foreground: rclone tells its manager once mounted. The
    /// configuration is named (`--config`): the one Skwir reads, whatever
    /// the manager's environment says. Reads the configuration: on a
    /// worker.
    ///
    /// # Errors
    /// For an address of another kind (Skwir gives a server's password,
    /// and is not there at login), a configuration that is encrypted or
    /// names no such remote, or no rclone.
    pub fn rclone(
        with: &crate::rclone::Rclone,
        address: &Address,
        options: &MountOptions,
        cancel: &CancelToken,
    ) -> anyhow::Result<AtLogin> {
        let (program, config, top) = rclone_checked(with, address, cancel)?;
        #[cfg(unix)]
        {
            rclone_on_unix(with, program, config, &top, options)
        }
        #[cfg(windows)]
        {
            rclone_on_windows(with, program, config, &top, options, cancel)
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = (program, config, top, options);
            Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                words!(
                    remote_login_rclone_not_yet =
                        "Mounting rclone's remotes is not available on { $system } yet",
                    system = skwir_core::system::NAME,
                    note = "system: Linux, macOS or Windows."
                ),
            )
            .into())
        }
    }

    /// An SFTP address mounted by sshfs as the sshfs connector mounts it,
    /// with the `options` chosen for it, in the foreground, its ssh asking
    /// nothing (`BatchMode`): a key ssh's agent holds, or one with no
    /// passphrase. Logs in to the server once to know it asks nothing: on a
    /// worker.
    ///
    /// # Errors
    /// Where the server wants a password or a passphrase, ssh does not know
    /// its identity yet, it was not reached, or sshfs is missing.
    pub fn sshfs(
        with: &crate::sshfs::Sshfs,
        address: &Address,
        options: &MountOptions,
        cancel: &CancelToken,
    ) -> anyhow::Result<AtLogin> {
        let top = address.top();
        anyhow::ensure!(
            top.scheme == Scheme::Sftp,
            words!(remote_login_sshfs_sftp_only = "sshfs connects SFTP addresses alone")
        );
        top.ssh_user()?;
        if let Some(why) = with.unavailable() {
            anyhow::bail!(why);
        }
        let program = skwir_core::os_path::find_program("sshfs")
            .ok_or_else(|| anyhow::anyhow!(connector::not_installed("sshfs")))?;
        logs_in_alone(with, &top, cancel)?;
        let point = point_of(with.id(), &top)?;
        let control = crate::ssh_mount::control_path(&point);
        let mut args = crate::sshfs::arguments(&top, &point, control.as_deref());
        // What the user chose for it, as the connector gives it.
        if let Some(chosen) = crate::options::sshfs_options(options) {
            args.push("-o".into());
            args.push(chosen.into());
        }
        for option in &with.ssh_options {
            args.push("-o".into());
            args.push(option.into());
        }
        if let Some(config) = &with.ssh_config {
            args.push("-F".into());
            args.push(config.into());
        }
        // In the foreground, its manager waiting on it; nobody to answer.
        args.extend(["-f", "-o", "BatchMode=yes"].map(OsString::from));
        AtLogin {
            id: id_of(with.id(), &top),
            title: top.label().english(),
            program,
            args,
            point,
            folders: control
                .iter()
                .filter_map(|c| c.parent().map(Path::to_path_buf))
                .collect(),
            leftovers: control.into_iter().collect(),
            notifies: false,
            stopped_with: &[],
            control: None,
        }
        .checked()
    }

    /// `self`, where every part is text a service manager's file holds:
    /// UTF-8, no control character but a tab or a new line.
    fn checked(self) -> anyhow::Result<AtLogin> {
        let paths = [&self.program, &self.point]
            .into_iter()
            .chain(&self.folders)
            .chain(&self.leftovers)
            .map(|path| path.as_os_str());
        for part in paths.chain(self.args.iter().map(OsString::as_os_str)) {
            service_entry::readable(part)?;
        }
        Ok(self)
    }

    /// Its entry as the Task Scheduler runs it: its mount command alone,
    /// from each login, kept running; nothing runs before or after it.
    fn entry(&self) -> Entry {
        Entry {
            kind: KIND,
            id: self.id.clone(),
            description: description(self),
            comment: format!(
                "Made by Skwir: {} connects at login. Turned off in Skwir, it is removed.",
                self.title
            ),
            program: self.program.clone(),
            args: self.args.clone(),
            schedule: Schedule::AtLogin,
            notifies: self.notifies,
            stopped_with: self.stopped_with.to_vec(),
            after_network: true,
            ..Entry::default()
        }
    }

    /// Its entry as systemd runs it ([`systemd_unit`]): what a run that
    /// died left let go of first (`GONE`), the folders made; on stopping,
    /// its mount let go of, then what it left and its point.
    fn unit_entry(&self) -> Entry {
        let helpers = Helpers::found();
        let point = OsString::from(&self.point);
        let mut gone: Vec<OsString> = vec![
            "-c".into(),
            GONE.into(),
            helpers.rm.into(),
            point.clone(),
            helpers.unmount.clone().into(),
            helpers.rmdir.into(),
            helpers.stat.into(),
        ];
        gone.extend(self.leftovers.iter().map(OsString::from));
        let gone = Step {
            program: PathBuf::from("/bin/sh"),
            args: gone,
            may_fail: true,
        };
        let mut made: Vec<OsString> = ["-p", "-m", "700", "--"].map(OsString::from).to_vec();
        made.push(point.clone());
        made.extend(self.folders.iter().map(OsString::from));
        Entry {
            before: vec![
                gone.clone(),
                Step {
                    program: helpers.mkdir,
                    args: made,
                    may_fail: false,
                },
            ],
            stop: vec![Step {
                program: helpers.unmount,
                args: vec!["-u".into(), point],
                may_fail: true,
            }],
            after: vec![gone],
            ..self.entry()
        }
    }

    /// Its entry as launchd runs it ([`launch_agent`]): through `/bin/sh`,
    /// which lets go of what a run that died left and makes the folders
    /// (`agent_script`), then runs the mount command in its place.
    fn agent_entry(&self) -> Entry {
        let mut args: Vec<OsString> = vec![
            "-c".into(),
            agent_script(self).into(),
            self.program.clone().into(),
        ];
        args.extend(self.args.iter().cloned());
        Entry {
            program: PathBuf::from("/bin/sh"),
            args,
            ..self.entry()
        }
    }

    /// Its entry as this system's manager runs it.
    fn system_entry(&self) -> Entry {
        #[cfg(target_os = "linux")]
        {
            self.unit_entry()
        }
        #[cfg(target_os = "macos")]
        {
            self.agent_entry()
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            self.entry()
        }
    }
}

/// rclone, the whole path of its configuration and `address`'s top, where
/// its mount may run at login: a remote of a configuration kept plain,
/// which names it. Reads the configuration.
fn rclone_checked(
    with: &crate::rclone::Rclone,
    address: &Address,
    cancel: &CancelToken,
) -> anyhow::Result<(PathBuf, PathBuf, Address)> {
    let top = address.top();
    anyhow::ensure!(
        top.scheme == Scheme::Rclone,
        words!(
            remote_login_rclone_remotes_only = "only a remote of rclone's configuration (rclone://name/) connects at login through rclone: nobody is there to give a server's password"
        )
    );
    if let Some(why) = with.unavailable() {
        anyhow::bail!(why);
    }
    let program = skwir_core::os_path::find_program("rclone")
        .ok_or_else(|| anyhow::anyhow!(connector::not_installed("rclone")))?;
    let config = std::path::absolute(crate::rclone_config::config_file(&program, with, cancel)?)?;
    let named = crate::rclone::Rclone::with_config(config.clone());
    if crate::rclone_config::encrypted(&program, &named, cancel)? {
        anyhow::bail!(words!(
            remote_login_rclone_encrypted = "rclone's configuration is encrypted: at login, nobody is there to give its password"
        ));
    }
    let mut listing = crate::rclone::command(&program, Some(&config));
    listing.args(["listremotes", "--ask-password=false"]);
    let listed = skwir_platform::process::run(&mut listing, cancel, Duration::from_secs(10))?;
    let name = format!("{}:", top.host);
    anyhow::ensure!(
        String::from_utf8_lossy(&listed)
            .lines()
            .any(|line| line.trim() == name),
        words!(
            remote_login_rclone_no_remote = "rclone's configuration names no remote { $remote }",
            remote = Name(top.host.clone()),
            note = "remote: the name of one of rclone's remotes."
        )
    );
    Ok((program, config, top))
}

#[cfg(unix)]
fn rclone_on_unix(
    with: &crate::rclone::Rclone,
    program: PathBuf,
    config: PathBuf,
    top: &Address,
    options: &MountOptions,
) -> anyhow::Result<AtLogin> {
    let remote = crate::rclone::remote_of(top)?;
    let point = point_of(with.id(), top)?;
    let mut args: Vec<OsString> = vec!["--config".into(), config.into()];
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut mount = crate::rclone::mount_arguments(&remote, &point);
    // macOS without macFUSE or FUSE-T: served over NFS on this machine, as
    // the connector mounts it (`nfsmount`).
    #[cfg(target_os = "macos")]
    if !crate::sshfs::fuse_on_macos() {
        mount[0] = "nfsmount".into();
    }
    args.extend(foreground(mount));
    // What the user chose for it: after Skwir's own, so it wins.
    args.extend(
        crate::options::rclone_arguments(options)
            .into_iter()
            .map(OsString::from),
    );
    // Its remote control, as the connector gives it (`rclone_copy`).
    let (mut folders, mut leftovers) = (Vec::new(), Vec::new());
    if let Some(socket) = crate::rclone_copy::socket_for(&point) {
        let mut at = OsString::from("unix://");
        at.push(&socket);
        args.extend(["--rc".into(), "--rc-no-auth".into(), "--rc-addr".into(), at]);
        folders.extend(socket.parent().map(Path::to_path_buf));
        leftovers.push(socket);
    }
    AtLogin {
        id: id_of(with.id(), top),
        title: top.label().english(),
        program,
        args,
        point,
        folders,
        leftovers,
        notifies: true,
        stopped_with: RCLONE_STOPPED,
        control: None,
    }
    .checked()
}

/// On Windows, through `WinFsp`, its remote control behind a login of its
/// own, its port said in its log (`winfsp`). rclone's log kept from
/// growing where the installed rclone rotates it.
#[cfg(windows)]
fn rclone_on_windows(
    with: &crate::rclone::Rclone,
    program: PathBuf,
    config: PathBuf,
    top: &Address,
    options: &MountOptions,
    cancel: &CancelToken,
) -> anyhow::Result<AtLogin> {
    let remote = crate::rclone::remote_of(top)?;
    let point = point_of(with.id(), top)?;
    let mut flags = crate::rclone::command(&program, None);
    flags.args(["help", "flags"]);
    let rotates = skwir_platform::process::run(&mut flags, cancel, Duration::from_secs(10))
        .is_ok_and(|said| String::from_utf8_lossy(&said).contains("--log-file-max-size"));
    let mut args: Vec<OsString> = vec!["--config".into(), config.into()];
    args.extend(
        crate::winfsp::at_login_arguments(&remote, &point, rotates).ok_or_else(|| {
            anyhow::anyhow!(words!(
                remote_login_no_folder = "there is no folder to mount in"
            ))
        })?,
    );
    // What the user chose for it: after Skwir's own, so it wins.
    args.extend(
        crate::options::rclone_arguments(options)
            .into_iter()
            .map(OsString::from),
    );
    AtLogin {
        id: id_of(with.id(), top),
        title: top.label().english(),
        program,
        args,
        folders: point.parent().map(|f| f.join(".rc")).into_iter().collect(),
        point,
        leftovers: Vec::new(),
        notifies: false,
        stopped_with: RCLONE_STOPPED,
        control: Some(crate::rc::Login::made()?),
    }
    .checked()
}

/// `rclone mount`'s arguments as Skwir gives them, less what sends it into
/// the background: its manager waits on it.
#[cfg(unix)]
fn foreground(args: Vec<OsString>) -> Vec<OsString> {
    let mut kept = Vec::with_capacity(args.len());
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--daemon-wait" | "--daemon-timeout") => {
                args.next();
            }
            Some(flag) if flag.starts_with("--daemon") => {}
            _ => kept.push(arg),
        }
    }
    kept
}

/// Whether ssh logs in to `top` asking nothing, as the unit's will at
/// login (`BatchMode`): once, now, with sshfs's options, sharing no
/// connection, asking the server for SFTP as sshfs does.
fn logs_in_alone(
    with: &crate::sshfs::Sshfs,
    top: &Address,
    cancel: &CancelToken,
) -> anyhow::Result<()> {
    let ssh = skwir_core::os_path::find_program("ssh")
        .ok_or_else(|| anyhow::anyhow!(connector::not_installed("ssh")))?;
    let mut command = skwir_platform::process::command(ssh);
    command.args([
        "-o",
        "BatchMode=yes",
        "-o",
        "ConnectTimeout=20",
        "-o",
        "ControlPath=none",
    ]);
    for option in &with.ssh_options {
        command.arg("-o").arg(option);
    }
    if let Some(config) = &with.ssh_config {
        command.arg("-F").arg(config);
    }
    if let Some(port) = top.port {
        command.arg("-p").arg(port.to_string());
    }
    let mut destination = String::new();
    if let Some(user) = &top.user {
        destination.push_str(user);
        destination.push('@');
    }
    destination.push_str(top.bare_host());
    command.arg("-s").arg(destination).arg("sftp");
    let finished =
        skwir_platform::process::run_to_exit(&mut command, None, cancel, Duration::from_secs(60))?;
    if finished.status.success() {
        return Ok(());
    }
    let said = finished.stderr;
    // ssh's own words, read in English.
    if said.contains("Permission denied") {
        anyhow::bail!(words!(
            remote_login_needs_password = "the server wants a password or a key's passphrase: at login, nobody is there to give it (a key ssh's agent holds, or one with no passphrase, logs in alone)"
        ));
    }
    if said.contains("Host key verification failed") || said.contains("host key is known") {
        anyhow::bail!(words!(
            remote_login_unknown_host =
                "ssh does not know the server's identity yet: connect to it once first"
        ));
    }
    anyhow::bail!(words!(
        remote_login_not_reached = "it was not reached, to know it logs in alone: { $why }",
        why = crate::sshfs::words(&said),
        note = "it: the server; why: what ssh said."
    ))
}

/// The programs a unit runs beside its mount's, found on `PATH` as it is
/// written: systemd looks for none there.
struct Helpers {
    mkdir: PathBuf,
    rm: PathBuf,
    rmdir: PathBuf,
    /// What lets go of a FUSE mount: fusermount3, else fusermount.
    unmount: PathBuf,
    /// What asks a mount whether its program answers (`stat -f`, GONE).
    stat: PathBuf,
}

impl Helpers {
    fn found() -> Helpers {
        let find = |names: &[&str]| {
            names
                .iter()
                .find_map(skwir_core::os_path::find_program)
                .unwrap_or_else(|| PathBuf::from(names[0]))
        };
        Helpers {
            mkdir: find(&["mkdir"]),
            rm: find(&["rm"]),
            rmdir: find(&["rmdir"]),
            unmount: find(&["fusermount3", "fusermount"]),
            stat: find(&["stat"]),
        }
    }
}

/// What `rclone mount` exits with once SIGTERM stopped it: 128 and the
/// signal (its handler unmounts, then exits so).
const RCLONE_STOPPED: &[u8] = &[143];

/// What lets go of what a run left, run by `/bin/sh` with the remover as
/// `$0`, then the point, the unmounter, the folder remover, the asker of
/// a mount and the leftovers. The point is removed where it is an empty
/// folder. Where it then still answers (a mount alive: Skwir's, never one
/// this unit's program left, which is gone), nothing else is done; else a
/// mount whose program is gone is let go of, lazily, the point removed,
/// and the leftovers. Whether it answers is asked of its file system
/// (`stat -f`, statfs), which FUSE never answers from a cache: a mount
/// whose program is gone says so at once (`ENOTCONN`), where a look at the
/// point (`[ -e ]`) is answered from its attributes, kept a second after
/// its program ended, and would leave it mounted. Its cost: a live mount
/// whose server hangs may hold the question, until the unit's stop
/// timeout ends it, leaving the mount where it is, the safe side. Run
/// before its program starts (a point Skwir's window holds stays, and
/// the program then fails) and after it ended.
const GONE: &str = r#""$3" "$1" 2>/dev/null; "$4" -f "$1" >/dev/null 2>&1 && exit 0; "$2" -uz "$1" 2>/dev/null; "$3" "$1" 2>/dev/null; shift 4; exec "$0" -f -- "$@""#;

/// The systemd user unit that runs `at` at login (`systemd.service`): its
/// mount command in the foreground (`Type=notify` where it tells once
/// mounted, else `exec`), what a run that died left let go of first, the
/// folders made, then on stopping its mount let go of and its point
/// removed; started again when it fails, its program's exit once its
/// manager's SIGTERM stopped it a stop (`AtLogin::stopped_with`), wanted by
/// `default.target`. Every word is quoted as systemd reads it back exactly
/// (`service_entry::systemd_unit`).
///
/// Most user managers have no `network-online.target`: wanting it orders
/// the unit after the network where one does, and failing to reach its
/// server, it tries again ten seconds later.
pub fn systemd_unit(at: &AtLogin) -> String {
    service_entry::systemd_unit(&at.unit_entry())
}

/// The systemd unit of `id`: `skwir-remote-rclone-rclone:--gdrive-.service`
/// (`service_entry::unit_name`).
pub fn unit_name(id: &str) -> String {
    service_entry::unit_name(KIND, id)
}

/// The launch agent's label of `id`, its file's name too (`<label>.plist`):
/// `org.skwir.skwir.remote.` and the id escaped as a unit's name is.
pub fn agent_label(id: &str) -> String {
    service_entry::agent_label(KIND, id)
}

/// The logon task's name of `id`, in Skwir's folder of the Task Scheduler
/// (`Skwir\remote-rclone-rclone_x3a--gdrive-`).
pub fn task_name(id: &str) -> String {
    service_entry::task_name(KIND, id)
}

/// What its manager says it is: "Connect gdrive at login (Skwir)".
fn description(at: &AtLogin) -> String {
    format!("Connect {} at login (Skwir)", at.title)
}

/// The launch agent that runs `at` at login (`launchd.plist`): through
/// `/bin/sh`, which lets go of what a run that died left, makes the
/// folders, then runs the mount command in its place, its arguments the
/// script's; at load, again when it fails (`KeepAlive`), ten seconds
/// apart at least.
pub fn launch_agent(at: &AtLogin) -> String {
    service_entry::launch_agent(&at.agent_entry())
}

/// The script a launch agent runs `at` through: macOS's own programs, the
/// paths quoted for the shell, the mount command its arguments.
fn agent_script(at: &AtLogin) -> String {
    let quoted = |path: &Path| sh_quoted(&path.to_string_lossy());
    // As `GONE`: an empty point removed, then one that does not answer let
    // go of, with what its run left.
    let mut script = format!(
        "p={}; /bin/rmdir \"$p\" 2>/dev/null; [ -e \"$p\" ] || \
         {{ /sbin/umount -f \"$p\"; /bin/rmdir \"$p\"",
        quoted(&at.point)
    );
    if !at.leftovers.is_empty() {
        script.push_str("; /bin/rm -f --");
        for leftover in &at.leftovers {
            script.push(' ');
            script.push_str(&quoted(leftover));
        }
    }
    script.push_str("; } 2>/dev/null; /bin/mkdir -p -m 700 -- \"$p\"");
    for folder in &at.folders {
        script.push(' ');
        script.push_str(&quoted(folder));
    }
    script.push_str(" && exec \"$0\" \"$@\"");
    script
}

/// `text` as one word of the shell: in single quotes, each of its own
/// written `'\''`.
fn sh_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The Task Scheduler's task that runs `at` when `user` (`DOMAIN\name`)
/// logs in: hidden, no time limit, started again when it fails, never a
/// second at once (`service_entry::scheduled_task`). Registered by
/// `schtasks /Create /XML`.
pub fn logon_task(at: &AtLogin, user: &str) -> String {
    service_entry::scheduled_task(&at.entry(), user)
}

/// Whether something is mounted at `point` now: a mount Skwir made there,
/// or the unit's own.
fn mounted(point: &Path) -> bool {
    skwir_core::fs::reach::of(point).is_some_and(|remote| remote.point == point)
}

/// The service manager entries go to, and the program it is asked
/// through, as the platform's (`service_entry::Manager`) asked for
/// remotes: the user's own ([`Manager::user`]), or one a test names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manager {
    /// Where its entries' files are: systemd's
    /// `$XDG_CONFIG_HOME/systemd/user`, launchd's `~/Library/LaunchAgents`;
    /// on Windows, where a task's file is written for `schtasks` to read.
    pub folder: PathBuf,
    /// What it is asked through: `systemctl`, `launchctl`, `schtasks`.
    pub program: PathBuf,
    /// On Linux, the runtime folder `systemctl --user` finds its manager
    /// in, its environment holding nothing else: a manager of a test's
    /// own. `None`: as Skwir's environment says, the user's.
    pub runtime: Option<PathBuf>,
}

/// Set `at` up to connect at each login, and connect it now where nothing
/// is mounted at its point: with the user's own service manager
/// ([`Manager::install`]).
///
/// # Errors
/// As [`Manager::install`].
pub fn install(at: &AtLogin, cancel: &CancelToken) -> anyhow::Result<()> {
    Manager::user()?.install(at, cancel)
}

/// Stop connecting `id` at login ([`Manager::uninstall`]).
///
/// # Errors
/// As [`Manager::uninstall`].
pub fn uninstall(id: &str, point: &Path, cancel: &CancelToken) -> anyhow::Result<()> {
    Manager::user()?.uninstall(id, point, cancel)
}

/// Whether `id` connects at login ([`Manager::installed`]).
pub fn installed(id: &str) -> bool {
    Manager::user().is_ok_and(|manager| manager.installed(id))
}

impl Manager {
    /// The user's own: systemd's user manager, launchd's agents of the
    /// user's session, the Task Scheduler.
    ///
    /// # Errors
    /// Where the system has none Skwir asks, or its program is missing.
    pub fn user() -> anyhow::Result<Manager> {
        let service_entry::Manager {
            folder,
            program,
            runtime,
        } = service_entry::Manager::user()?;
        Ok(Manager {
            folder,
            program,
            runtime,
        })
    }

    /// The platform's manager this one is.
    fn entries(&self) -> service_entry::Manager {
        service_entry::Manager {
            folder: self.folder.clone(),
            program: self.program.clone(),
            runtime: self.runtime.clone(),
        }
    }

    /// Set `at` up to connect at each login, then connect it now where
    /// nothing is mounted at its point (systemd waits until it is mounted,
    /// or failed); where something is (Skwir's own mount), it takes over at
    /// the next login. Writes files and waits on its manager: on a worker.
    ///
    /// # Errors
    /// What its manager said: then nothing is left set up.
    pub fn install(&self, at: &AtLogin, cancel: &CancelToken) -> anyhow::Result<()> {
        self.set_up(at, true, cancel)
    }

    /// Write `at`'s entry again, one installed: what it runs changed (the
    /// server's mount options). Nothing is started or stopped: a mount it
    /// carries stays as it was made, the next login's made anew.
    ///
    /// # Errors
    /// What its manager said: then nothing is left set up.
    pub fn renew(&self, at: &AtLogin, cancel: &CancelToken) -> anyhow::Result<()> {
        self.set_up(at, false, cancel)
    }

    /// Set `at` up, and connect it now where `start`.
    fn set_up(&self, at: &AtLogin, start: bool, cancel: &CancelToken) -> anyhow::Result<()> {
        // Its remote control's login, which its rclone reads as it starts.
        #[cfg(windows)]
        if let Some(login) = &at.control {
            crate::winfsp::keep_at_login(&at.point, login)?;
        }
        let set_up =
            self.entries()
                .install(&at.system_entry(), start && !mounted(&at.point), cancel);
        #[cfg(windows)]
        if set_up.is_err() && at.control.is_some() && !mounted(&at.point) {
            crate::winfsp::forget_at_login(&at.point);
        }
        set_up
    }

    /// Stop connecting `id` at login: its entry removed and forgotten. A
    /// mount it carries at `point` stays until Eject or the session's end,
    /// as a mount Skwir made: its manager forgot the entry's own commands
    /// (letting go of its point, starting it again) with its file. Where
    /// none is, it is stopped too (a run failing again and again).
    ///
    /// # Errors
    /// What its manager said.
    pub fn uninstall(&self, id: &str, point: &Path, cancel: &CancelToken) -> anyhow::Result<()> {
        let keep = mounted(point);
        self.entries().uninstall(KIND, id, !keep, cancel)?;
        // On Windows, a mount it carries is let go of through its remote
        // control, whose login goes with it (Eject).
        #[cfg(windows)]
        if !keep {
            crate::winfsp::forget_at_login(point);
        }
        Ok(())
    }

    /// Whether `id` connects at login: its file is there, enabled (on
    /// Linux, wanted by `default.target`), or its task registered (asked of
    /// `schtasks`: briefly blocks).
    pub fn installed(&self, id: &str) -> bool {
        self.entries().installed(KIND, id)
    }

    /// Which of `ids` connect at login ([`Manager::installed`]), asked of
    /// the manager once: on Windows, one `schtasks` listing every task,
    /// not one for each (a refresh asks for every server known).
    pub fn installed_of(
        &self,
        ids: impl IntoIterator<Item = String>,
    ) -> std::collections::HashSet<String> {
        self.entries().installed_of(KIND, ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words that read differently in every grammar a unit, a plist and a
    /// task pass through.
    const HOSTILE: &[&str] = &[
        "plain",
        "two words",
        "it's",
        "say \"hi\"",
        "back\\slash",
        "trailing\\",
        "\\\"",
        "100%",
        "%%",
        "%h",
        "$HOME",
        "${HOME}",
        "$$",
        ";",
        "\\;",
        "tab\there",
        "new\nline",
        "é ü 中 🦀",
        "-dash",
        "@at",
        "&amp; <b>",
        "\\x41",
    ];

    fn hostile_at_login() -> AtLogin {
        AtLogin {
            id: "rclone/rclone://my.drive+2/".to_owned(),
            title: "my 100% drive".to_owned(),
            program: PathBuf::from("/opt/my tools/é/rclone"),
            args: HOSTILE.iter().map(OsString::from).collect(),
            point: PathBuf::from("/run/user/1000/skwir/remote/rclone rclone:%2F%2Fd%2F $x 'q'"),
            folders: vec![PathBuf::from("/run/user/1000/skwir/rc")],
            leftovers: vec![PathBuf::from("/run/user/1000/skwir/rc/0123.sock")],
            notifies: true,
            stopped_with: RCLONE_STOPPED,
            control: None,
        }
    }

    /// The words systemd reads from a command line in a unit: quoted
    /// (double or single quotes, C escapes), then `%%` as `%`, then, in an
    /// argument, `$$` as `$` (systemd.syntax, systemd.service). `None` for
    /// what it would read otherwise (a specifier, a variable, a lone `;`).
    fn systemd_words(line: &str) -> Option<Vec<String>> {
        let line = line.trim_start_matches(['-', '@', ':', '+', '!']);
        let mut words = Vec::new();
        let mut chars = line.chars().peekable();
        loop {
            while chars.next_if(|c| c.is_whitespace()).is_some() {}
            let Some(&first) = chars.peek() else { break };
            let mut word = String::new();
            let mut quote = None;
            if first == ';' {
                return None;
            }
            while let Some(c) = chars.next() {
                match (c, quote) {
                    ('"' | '\'', None) => quote = Some(c),
                    (c, Some(q)) if c == q => quote = None,
                    (c, None) if c.is_whitespace() => break,
                    ('\\', _) => match chars.next()? {
                        'n' => word.push('\n'),
                        't' => word.push('\t'),
                        'r' => word.push('\r'),
                        's' => word.push(' '),
                        'x' => {
                            let hex: String = [chars.next()?, chars.next()?].iter().collect();
                            word.push(char::from(u8::from_str_radix(&hex, 16).ok()?));
                        }
                        c @ ('\\' | '"' | '\'') => word.push(c),
                        _ => return None,
                    },
                    (c, _) => word.push(c),
                }
            }
            words.push(word);
        }
        let mut read = Vec::with_capacity(words.len());
        for (at, word) in words.into_iter().enumerate() {
            let mut out = String::new();
            let mut chars = word.chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    '%' if chars.next_if_eq(&'%').is_some() => out.push('%'),
                    '%' => return None,
                    '$' if at > 0 && chars.next_if_eq(&'$').is_some() => out.push('$'),
                    '$' if at > 0 => return None,
                    c => out.push(c),
                }
            }
            read.push(out);
        }
        Some(read)
    }

    /// The value of each line of `unit` whose key is `key`.
    fn values<'a>(unit: &'a str, key: &str) -> Vec<&'a str> {
        unit.lines()
            .filter_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .collect()
    }

    /// Where a unit is made: its helpers (`mkdir`) are found on a Unix's
    /// `PATH`; on Windows, where no unit is made, Git's would be, under a
    /// path systemd refuses.
    #[cfg(unix)]
    #[test]
    fn a_login_unit_runs_the_mount_command_word_for_word() {
        let at = hostile_at_login();
        let unit = systemd_unit(&at);
        let start = values(&unit, "ExecStart");
        assert_eq!(start.len(), 1, "{unit}");
        let words = systemd_words(start[0]).unwrap();
        assert_eq!(words[0], "/opt/my tools/é/rclone");
        assert_eq!(&words[1..], HOSTILE, "{}", start[0]);
        assert_eq!(values(&unit, "Type"), ["notify"]);
        assert!(start[0].contains("\"100%%\"") && start[0].contains("\"$$HOME\""));
        // What it stops with lets go of the point it mounted.
        let stop = systemd_words(values(&unit, "ExecStop")[0]).unwrap();
        assert_eq!(stop[1..], ["-u".to_owned(), at.point.display().to_string()]);
        assert!(values(&unit, "ExecStop")[0].starts_with('-'));
        let made = systemd_words(values(&unit, "ExecStartPre")[1]).unwrap();
        assert_eq!(
            made[1..],
            [
                "-p",
                "-m",
                "700",
                "--",
                at.point.to_str().unwrap(),
                "/run/user/1000/skwir/rc"
            ]
        );
        // What a run that died left: the script, then its words.
        let gone = systemd_words(values(&unit, "ExecStartPre")[0]).unwrap();
        assert_eq!(gone[..3], ["/bin/sh", "-c", GONE]);
        assert_eq!(gone[4], at.point.to_string_lossy());
        assert!(gone[7].ends_with("stat"), "{gone:?}");
        assert_eq!(gone[8], "/run/user/1000/skwir/rc/0123.sock");
        assert_eq!(
            values(&unit, "ExecStopPost"),
            values(&unit, "ExecStartPre")[..1]
        );
        assert_eq!(
            values(&unit, "Description"),
            ["Connect my 100%% drive at login (Skwir)"]
        );
        assert_eq!(values(&unit, "WantedBy"), ["default.target"]);
        // Its program stopped by its manager's SIGTERM, its unmount refused:
        // rclone's exit then is a stop, its failures still started again.
        assert_eq!(values(&unit, "SuccessExitStatus"), ["143"]);
        assert_eq!(values(&unit, "Restart"), ["on-failure"]);
        // sshfs's exit then is a lost connection's: none is a stop.
        let sshfs = AtLogin {
            stopped_with: &[],
            ..hostile_at_login()
        };
        assert!(values(&systemd_unit(&sshfs), "SuccessExitStatus").is_empty());
    }

    /// systemd refuses a program's path holding a quote or a backslash: the
    /// shell runs it in its place, its path then an argument.
    #[test]
    fn a_program_systemd_refuses_runs_through_the_shell() {
        let mut at = hostile_at_login();
        at.program = PathBuf::from("/home/o'brien/bin/rc\\lone \"x\"");
        at.notifies = false;
        let unit = systemd_unit(&at);
        let words = systemd_words(values(&unit, "ExecStart")[0]).unwrap();
        assert_eq!(
            words[..4],
            [
                "/bin/sh",
                "-c",
                "exec \"$0\" \"$@\"",
                "/home/o'brien/bin/rc\\lone \"x\""
            ]
        );
        assert_eq!(&words[4..], HOSTILE);
        assert_eq!(values(&unit, "Type"), ["exec"]);
    }

    #[test]
    fn a_unit_is_named_as_systemd_escapes_its_path() {
        assert_eq!(
            unit_name("rclone/rclone://gdrive/"),
            "skwir-remote-rclone-rclone:--gdrive-.service"
        );
        assert_eq!(
            unit_name("sshfs/sftp://me@example.com:2222/"),
            "skwir-remote-sshfs-sftp:--me\\x40example.com:2222-.service"
        );
        let odd = unit_name("x/.a b-c\\d%e$f'g\"h é");
        assert_eq!(
            odd,
            "skwir-remote-x-.a\\x20b\\x2dc\\x5cd\\x25e\\x24f\\x27g\\x22h\\x20\\xc3\\xa9.service"
        );
        // Long ones are cut, told apart by a hash, never an escape cut.
        let long = |end: &str| unit_name(&format!("sshfs/sftp://{}{end}/", "é".repeat(80)));
        let (one, two) = (long("a"), long("b"));
        assert!(one.len() <= 255 && two.len() <= 255, "{one}");
        assert_ne!(one, two);
        assert!(one.ends_with(".service"));
        let kept = one.trim_end_matches(".service");
        let kept = &kept[..kept.len() - 17];
        assert!(
            kept.rsplit("\\x")
                .next()
                .is_some_and(|last| last.len() >= 2),
            "{kept}"
        );
        assert!(
            one.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b":_.\\-".contains(&b))
        );
    }

    #[test]
    fn a_task_name_holds_nothing_windows_refuses() {
        assert_eq!(
            task_name("rclone/rclone://gdrive/"),
            "Skwir\\remote-rclone-rclone_x3a--gdrive-"
        );
        let name = task_name("sshfs/sftp://o'brien@h:22/\\x*?<>|\"");
        let (folder, task) = name.split_once('\\').unwrap();
        assert_eq!(folder, "Skwir");
        assert!(
            task.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
            "{task}"
        );
        assert_ne!(task_name("a/b_c"), task_name("a/b:c"));
        assert!(task_name(&"é".repeat(300)).len() <= "Skwir\\".len() + 200);
        assert_eq!(
            agent_label("rclone/rclone://gdrive/"),
            "org.skwir.skwir.remote.rclone-rclone:--gdrive-"
        );
    }

    #[test]
    fn a_launch_agent_holds_the_mount_command_word_for_word() {
        let at = hostile_at_login();
        let plist = launch_agent(&at);
        let document = skwir_platform::inspection::xml_document(&plist).unwrap();
        let dict = document
            .root_element()
            .children()
            .find(|n| n.has_tag_name("dict"))
            .unwrap();
        let entries: Vec<_> = dict
            .children()
            .filter(roxmltree::Node::is_element)
            .collect();
        let value = |key: &str| {
            let at = entries
                .iter()
                .position(|n| n.has_tag_name("key") && n.text() == Some(key))
                .unwrap();
            entries[at + 1]
        };
        assert_eq!(
            value("Label").text(),
            Some("org.skwir.skwir.remote.rclone-rclone:--my.drive\\x2b2-")
        );
        let arguments: Vec<String> = value("ProgramArguments")
            .children()
            .filter(|n| n.has_tag_name("string"))
            .map(|n| n.text().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(arguments[..2], ["/bin/sh", "-c"]);
        assert_eq!(arguments[3], "/opt/my tools/é/rclone");
        assert_eq!(&arguments[4..], HOSTILE);
        // The point is one word of the shell, whatever it holds.
        assert!(
            arguments[2].starts_with(
                "p='/run/user/1000/skwir/remote/rclone rclone:%2F%2Fd%2F $x '\\''q'\\'''; "
            ),
            "{}",
            arguments[2]
        );
        assert!(arguments[2].ends_with("&& exec \"$0\" \"$@\""));
        assert!(value("RunAtLoad").has_tag_name("true"));
    }

    /// How Windows splits a command line into words (the C runtime's
    /// rules), as a program the task starts reads it.
    fn windows_words(line: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut chars = line.chars().peekable();
        loop {
            while chars.next_if(|c| *c == ' ' || *c == '\t').is_some() {}
            if chars.peek().is_none() {
                break;
            }
            let (mut word, mut quoted) = (String::new(), false);
            loop {
                let mut backslashes = 0;
                while chars.next_if_eq(&'\\').is_some() {
                    backslashes += 1;
                }
                match chars.peek() {
                    Some('"') => {
                        word.push_str(&"\\".repeat(backslashes / 2));
                        chars.next();
                        if backslashes % 2 == 1 {
                            word.push('"');
                        } else if quoted && chars.peek() == Some(&'"') {
                            chars.next();
                            word.push('"');
                        } else {
                            quoted = !quoted;
                        }
                    }
                    Some(&c) if !quoted && (c == ' ' || c == '\t') => {
                        word.push_str(&"\\".repeat(backslashes));
                        break;
                    }
                    Some(&c) => {
                        word.push_str(&"\\".repeat(backslashes));
                        word.push(c);
                        chars.next();
                    }
                    None => {
                        word.push_str(&"\\".repeat(backslashes));
                        break;
                    }
                }
            }
            words.push(word);
        }
        words
    }

    #[test]
    fn the_logon_tasks_are_read_from_one_listing() {
        let id = id_of("rclone", &Address::parse("rclone://gdrive/").unwrap());
        let listed = format!(
            "\"\\Microsoft\\Windows\\Defrag\\ScheduledDefrag\",\"N/A\",\"Ready\"\r\n\
             \"\\{}\",\"N/A\",\"Running\"\r\n\
             INFO: something else\r\n",
            task_name(&id)
        );
        let names = service_entry::task_names(&listed);
        assert!(names.contains(&task_name(&id)), "{names:?}");
        assert_eq!(names.len(), 2);
    }

    #[test]
    fn a_logon_task_holds_the_mount_command_word_for_word() {
        let mut at = hostile_at_login();
        at.program = PathBuf::from(r"C:\Program Files\rclone & co\rclone.exe");
        let mut args: Vec<OsString> = HOSTILE.iter().map(OsString::from).collect();
        args.push("".into());
        args.push(r"C:\trailing\".into());
        at.args = args.clone();
        let task = logon_task(&at, r"WORK\o'brien & co");
        let document = roxmltree::Document::parse(&task).unwrap();
        let text = |tag: &str| {
            document
                .descendants()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.text())
                .unwrap_or_default()
                .to_owned()
        };
        assert_eq!(text("Command"), r"C:\Program Files\rclone & co\rclone.exe");
        let words = windows_words(&text("Arguments"));
        let wanted: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(words, wanted);
        let logon = document
            .descendants()
            .find(|n| n.has_tag_name("LogonTrigger"))
            .unwrap();
        assert_eq!(
            logon
                .children()
                .find(|n| n.has_tag_name("UserId"))
                .and_then(|n| n.text()),
            Some(r"WORK\o'brien & co")
        );
        assert_eq!(text("ExecutionTimeLimit"), "PT0S");
        assert_eq!(text("Hidden"), "true");
        assert_eq!(
            text("Description"),
            "Connect my 100% drive at login (Skwir)"
        );
    }

    #[cfg(unix)]
    #[test]
    fn rclone_runs_in_the_foreground_at_login() {
        let given = crate::rclone::mount_arguments("gdrive:", Path::new("/m"));
        let kept = foreground(given.clone());
        assert!(
            !kept
                .iter()
                .any(|a| a.to_string_lossy().starts_with("--daemon"))
        );
        let wait = given.iter().position(|a| a == "--daemon-wait").unwrap();
        let mut wanted = given.clone();
        wanted.drain(wait..=wait + 1);
        wanted.retain(|a| a != "--daemon");
        assert_eq!(kept, wanted, "all else as Skwir mounts it");
        assert_eq!(
            foreground(vec!["--daemon-wait=1m".into(), "x".into()]),
            ["x"]
        );
    }

    #[test]
    fn what_a_manager_cannot_read_is_refused() {
        let mut at = hostile_at_login();
        assert!(at.clone().checked().is_ok());
        at.args.push("bell\u{7}".into());
        assert!(at.checked().is_err());
    }
}
