//! rclone (ADR-077): the remotes of its configuration (`rclone://gdrive/`,
//! seventy kinds of storage), and SFTP, SMB, WebDAV and FTP addresses
//! (SFTP through the user's own ssh). Mounted with the cache the user
//! chose for the server, else Automatic's (ADR-102): `full`, which keeps
//! what is read and written on this disk an hour and sends a file a few
//! seconds after it is closed, but `minimal` on the local network and for
//! a remote that encrypts or wraps others (`options::automatic`). A copy is
//! done when the server has it whatever the cache: a mount that sends
//! later is asked to send what a plan wrote, and waited for
//! (`uploads`). rclone's own cache folder holds what it keeps, bounded.
//!
//! A server's password (ADR-082): rclone cannot ask, and a WebDAV mount
//! checks nothing until it is read. So an SMB, WebDAV or FTP address is
//! listed once before it is mounted: with the password the keyring keeps,
//! else none, and a refused login asks (`Ask::password`: GVfs's kept one,
//! then the window), three times at most. rclone takes the password
//! obscured (`rclone obscure -`, given it through a pipe) in its
//! environment alone (`RCLONE_SMB_PASS`…), never on a command line.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use skwir_core::cancel::CancelToken;
use skwir_core::fs::reach::Remote;
use skwir_core::words;
use skwir_core::words::Words;

use crate::address::{Address, Scheme};
use crate::connector::{Ask, Connected, Connector, Recognised, Server};
use crate::mounter;

/// Its type in the mount table.
pub const FSTYPE: &str = "fuse.rclone";

/// How long connecting may take: a cloud's first listing, a password.
const PATIENCE: Duration = Duration::from_secs(120);

/// rclone, through the user's own configuration, or the one a test names.
#[derive(Clone, Default)]
pub struct Rclone {
    /// The configuration rclone is given (`--config`): `None` for its own
    /// default, the user's.
    pub config: Option<std::path::PathBuf>,
    /// What rclone runs to ask its configuration's password: `None` for
    /// this executable (a test names Skwir's).
    pub askpass: Option<std::path::PathBuf>,
    /// Where the password of an encrypted configuration is kept, when the
    /// user asked (ADR-086): the desktop's keyring where `None`.
    pub keyring: Option<Arc<dyn crate::passwords::Keyring>>,
}

impl std::fmt::Debug for Rclone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rclone")
            .field("config", &self.config)
            .field("askpass", &self.askpass)
            .finish_non_exhaustive()
    }
}

impl Rclone {
    /// rclone given the configuration at `config` (a test's own).
    pub fn with_config(config: std::path::PathBuf) -> Self {
        Rclone {
            config: Some(config),
            ..Rclone::default()
        }
    }

    /// The keyring the configuration's password is kept in.
    pub fn keyring(&self) -> Arc<dyn crate::passwords::Keyring> {
        self.keyring
            .clone()
            .unwrap_or_else(|| Arc::new(crate::passwords::Desktop))
    }

    /// The program rclone runs to ask its configuration's password.
    ///
    /// # Errors
    /// When this executable cannot be found.
    pub fn askpass_program(&self) -> std::io::Result<std::path::PathBuf> {
        match &self.askpass {
            Some(program) => Ok(program.clone()),
            None => std::env::current_exe(),
        }
    }

    /// The configuration it is given, `None` for rclone's own.
    pub fn config(&self) -> Option<&Path> {
        self.config.as_deref()
    }
}

/// Which rclone, given which configuration (`None`: its own).
type ListedKey = (PathBuf, Option<PathBuf>);

/// A configuration file's length and date, `None` where there is none.
type Stamp = Option<(u64, Option<SystemTime>)>;

/// The stamp of the file at `path`, and whether it was written long enough
/// ago ([`SETTLED`]) for what names it to be kept.
fn stamp_of(path: &Path) -> (Stamp, bool) {
    match std::fs::metadata(path) {
        Ok(meta) => {
            let modified = meta.modified().ok();
            let settled = modified
                .and_then(|m| m.elapsed().ok())
                .is_some_and(|age| age >= SETTLED);
            (Some((meta.len(), modified)), settled)
        }
        Err(_) => (None, true),
    }
}

/// What `rclone listremotes` last said of a configuration: where its file
/// is, as rclone said, and the servers it named while the file had a
/// stamp. Asked again only once the file changed, or when told to forget
/// (`forget_listed`, F5's `remote.refresh`): each refresh of the sidebar
/// started rclone, a program, whatever had changed.
#[derive(Default)]
struct Listed {
    file: Option<PathBuf>,
    said: Option<(Stamp, Vec<Server>)>,
    /// What it last said, the file settled or not, F5 or not: what a
    /// listing that fails (a run timed out, a configuration it could not
    /// open) gives meanwhile, the sidebar keeping its servers until the
    /// next refresh asks again.
    last: Option<Vec<Server>>,
    /// Whether what the last start left ([`Recalled`]) was looked at: once
    /// a run, so that F5 asks rclone.
    recalled: bool,
}

/// What rclone said of its own configuration, kept in the cache for the
/// next start: without it every start ran rclone twice (where its file is,
/// what the file names), about half of the CPU a start took. It is what
/// `listremotes --long` printed, names and types; good only for the very
/// file it was read from and the very rclone that read it, and never kept
/// of an encrypted configuration, whose names are not to be written in
/// the clear (ADR-086).
#[derive(serde::Serialize, serde::Deserialize)]
struct Recalled {
    program: (PathBuf, Stamp),
    file: PathBuf,
    stamp: Stamp,
    said: String,
}

/// Which rclone a [`Recalled`] was read with: its file, followed to the
/// end (a package's update moves it), and that file's stamp.
fn program_of(rclone: &Path) -> (PathBuf, Stamp) {
    let real = std::fs::canonicalize(rclone).unwrap_or_else(|_| rclone.to_path_buf());
    let stamp = stamp_of(&real).0;
    (real, stamp)
}

/// Where a [`Recalled`] of `key` is kept, by what decides which file
/// rclone reads besides the key: its variable and the user's folders.
fn recalled_key(key: &ListedKey) -> Vec<u8> {
    format!(
        "{key:?}\0{:?}\0{:?}",
        std::env::var_os("RCLONE_CONFIG"),
        // rclone's own on every system.
        skwir_platform::xdg::tools::config_home()
    )
    .into_bytes()
}

/// The cache's corner for [`Recalled`], `None` where the environment
/// names remotes of its own (`RCLONE_CONFIG_NAS_TYPE`): no file's stamp
/// tells when those change.
fn recalled_slot() -> Option<skwir_core::cache::CacheSlot> {
    let names_remotes = std::env::vars_os().any(|(name, _)| {
        name != "RCLONE_CONFIG_PASS" && name.as_encoded_bytes().starts_with(b"RCLONE_CONFIG_")
    });
    (!names_remotes).then(|| crate::cache().namespace(crate::ID).within("rclone-listed"))
}

/// The servers the last start listed of `key`, where nothing has changed
/// since. What no longer holds is deleted, so that a configuration
/// encrypted since leaves no names behind it.
fn recalled(key: &ListedKey, slot: &skwir_core::cache::CacheSlot) -> Option<Vec<Server>> {
    let first = with_listed(key, |listed| !std::mem::replace(&mut listed.recalled, true));
    if !first {
        return None;
    }
    let stored = recalled_key(key);
    let record = slot.ours().get(&stored)?;
    let record = serde_json::from_slice::<Recalled>(&record)
        .ok()
        .filter(|r| r.program == program_of(&key.0) && r.stamp == stamp_of(&r.file).0);
    let Some(record) = record else {
        if let Err(error) = slot.ours().remove(&stored) {
            tracing::debug!(%error, "forgetting what rclone listed");
        }
        return None;
    };
    let servers = remotes(&record.said);
    with_listed(key, |listed| {
        listed.file = Some(record.file);
        listed.said = Some((record.stamp, servers.clone()));
        listed.last = Some(servers.clone());
    });
    Some(servers)
}

/// Keep what rclone `said` of `key`'s `file` for the next start, unless
/// the file is encrypted (or cannot be told not to be).
fn remember(
    key: &ListedKey,
    slot: &skwir_core::cache::CacheSlot,
    file: &Path,
    stamp: Stamp,
    said: &str,
) {
    let stored = recalled_key(key);
    let done = if matches!(crate::rclone_config::file_encrypted(file), Ok(false)) {
        let record = Recalled {
            program: program_of(&key.0),
            file: file.to_path_buf(),
            stamp,
            said: said.to_owned(),
        };
        serde_json::to_vec(&record)
            .map_err(std::io::Error::other)
            .and_then(|record| slot.ours().put(&stored, &record))
    } else {
        slot.ours().remove(&stored)
    };
    if let Err(error) = done {
        tracing::debug!(%error, "keeping what rclone listed");
    }
}

/// What `rclone listremotes` said, by rclone and configuration: the last
/// few (a test's each).
static LISTED: parking_lot::Mutex<Vec<(ListedKey, Listed)>> = parking_lot::Mutex::new(Vec::new());

/// Configurations whose servers are kept.
const LISTED_KEPT: usize = 4;

/// A file written this recently may be written again within its date's
/// granularity, its stamp the same: what it names then is not kept.
const SETTLED: Duration = Duration::from_secs(2);

/// Forget what rclone listed: the next refresh asks it again (what it last
/// said stays, for a listing that fails then).
pub(crate) fn forget_listed() {
    for (_, listed) in LISTED.lock().iter_mut() {
        listed.file = None;
        listed.said = None;
    }
}

/// The servers of the configuration `key` names: kept while its file is
/// as it was when listed, else `list`ed and kept. Its file is found once
/// (`file`, which may ask rclone). A listing that failed is not kept, nor
/// one of a file written just now; one of a file rclone cannot place is
/// asked every time, as before. A listing that fails gives the servers
/// last listed (`Listed::last`): asked again at the next refresh. With
/// `across_starts`, what the last start listed is used where it still
/// holds, and what is listed kept for the next ([`Recalled`]).
fn servers_listed(
    key: &ListedKey,
    file: impl FnOnce() -> Option<PathBuf>,
    list: impl FnOnce() -> Option<String>,
    across_starts: Option<&skwir_core::cache::CacheSlot>,
) -> Vec<Server> {
    if let Some(servers) = across_starts.and_then(|slot| recalled(key, slot)) {
        return servers;
    }
    let known = LISTED
        .lock()
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, listed)| listed.file.clone());
    let Some(path) = known.or_else(|| {
        let found = file()?;
        with_listed(key, |listed| listed.file = Some(found.clone()));
        Some(found)
    }) else {
        return or_last(key, list().as_deref().map(remotes));
    };
    let (stamp, settled) = stamp_of(&path);
    let kept = LISTED
        .lock()
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, listed)| listed.said.as_ref())
        .filter(|(at, _)| *at == stamp)
        .map(|(_, servers)| servers.clone());
    if let Some(servers) = kept {
        return servers;
    }
    let said = list();
    let servers = said.as_deref().map(remotes);
    with_listed(key, |listed| {
        listed.said = servers
            .as_ref()
            .filter(|_| settled)
            .map(|servers| (stamp, servers.clone()));
    });
    if let (Some(slot), Some(said), true) = (across_starts, said.as_deref(), settled) {
        remember(key, slot, &path, stamp, said);
    }
    or_last(key, servers)
}

/// The servers `listed` named for the configuration `key`, kept as what it
/// last said; where the listing failed, what it last said.
fn or_last(key: &ListedKey, listed: Option<Vec<Server>>) -> Vec<Server> {
    let mut all = LISTED.lock();
    let kept = all.iter_mut().find(|(k, _)| k == key).map(|(_, l)| l);
    match (listed, kept) {
        (Some(servers), Some(kept)) => {
            kept.last = Some(servers.clone());
            servers
        }
        (Some(servers), None) => {
            drop(all);
            with_listed(key, |kept| kept.last = Some(servers.clone()));
            servers
        }
        (None, kept) => kept.and_then(|kept| kept.last.clone()).unwrap_or_default(),
    }
}

/// Change what is kept of the configuration `key` names, made if none is.
fn with_listed<R>(key: &ListedKey, change: impl FnOnce(&mut Listed) -> R) -> R {
    let mut all = LISTED.lock();
    let at = if let Some(at) = all.iter().position(|(k, _)| k == key) {
        at
    } else {
        if all.len() >= LISTED_KEPT {
            all.remove(0);
        }
        all.push((key.clone(), Listed::default()));
        all.len() - 1
    };
    change(&mut all[at].1)
}

/// `rclone` run with `config` where one is named.
pub(crate) fn command(rclone: &Path, config: Option<&Path>) -> Command {
    let mut command = skwir_platform::process::command(rclone);
    if let Some(config) = config {
        command.arg("--config").arg(config);
    }
    command
}

impl Connector for Rclone {
    fn id(&self) -> &'static str {
        "rclone"
    }

    fn title(&self) -> Words {
        Words::as_written("rclone")
    }

    fn schemes(&self) -> &'static [Scheme] {
        &[
            Scheme::Rclone,
            Scheme::S3,
            Scheme::Sftp,
            Scheme::Smb,
            Scheme::Dav,
            Scheme::Davs,
            Scheme::Ftp,
            Scheme::Ftps,
        ]
    }

    fn unavailable(&self) -> Option<Words> {
        if skwir_core::os_path::find_program("rclone").is_none() {
            return Some(crate::connector::not_installed("rclone"));
        }
        #[cfg(target_os = "linux")]
        if ["fusermount3", "fusermount"]
            .iter()
            .all(|p| skwir_core::os_path::find_program(p).is_none())
        {
            return Some(crate::connector::not_installed("FUSE (fusermount3)"));
        }
        // Without macFUSE or FUSE-T, rclone mounts over NFS (`nfsmount`).
        #[cfg(windows)]
        if !crate::winfsp::installed() {
            return Some(words!(
                remote_winfsp_missing =
                    "WinFsp is not installed: rclone mounts through it on Windows"
            ));
        }
        None
    }

    fn connect(
        &self,
        address: &Address,
        ask: &Arc<dyn Ask>,
        cancel: &CancelToken,
    ) -> anyhow::Result<Connected> {
        self.connect_with(
            address,
            &crate::options::MountOptions::default(),
            ask,
            cancel,
        )
    }

    fn connect_with(
        &self,
        address: &Address,
        options: &crate::options::MountOptions,
        ask: &Arc<dyn Ask>,
        cancel: &CancelToken,
    ) -> anyhow::Result<Connected> {
        let top = address.top();
        let rclone = skwir_core::os_path::find_program("rclone")
            .ok_or_else(|| anyhow::anyhow!(crate::connector::not_installed("rclone")))?;
        let remote = remote_of(&top)?;
        let password = match password_variable(top.scheme) {
            Some(variable) => {
                logged_in(&rclone, self.config(), &remote, &top, variable, ask, cancel)?
                    .map(|password| (variable, password))
            }
            None => None,
        };
        #[cfg(windows)]
        return self.mount_on_windows(
            &rclone,
            &remote,
            &top,
            options,
            password.as_ref(),
            ask,
            cancel,
        );
        #[cfg(not(windows))]
        self.mount_on_unix(
            &rclone,
            &remote,
            top,
            options,
            password.as_ref(),
            ask,
            cancel,
        )
    }

    fn recognises(&self, remote: &Remote) -> Option<Recognised> {
        // macOS's `nfsmount` is the system's NFS: Skwir's by its folder.
        if cfg!(target_os = "macos") && remote.fstype == "nfs" {
            return mounter::ours(self.id(), &remote.point);
        }
        if remote.fstype != FSTYPE {
            return None;
        }
        if let Some(ours) = mounter::ours(self.id(), &remote.point) {
            return Some(ours);
        }
        // Mounted by the user: `gdrive:Photos`, or `:sftp{hash}:` for an
        // address, whose parts rclone does not say.
        let source = remote.source.to_string_lossy();
        let address = source
            .split_once(':')
            .filter(|(name, _)| !name.is_empty())
            .and_then(|(name, path)| {
                let path = format!("/{}", path.trim_start_matches('/'));
                Address::rclone(name, path.as_bytes()).ok()
            });
        Some(Recognised {
            label: Words::as_written(remote.point.file_name().map_or_else(
                || source.clone().into_owned(),
                |name| name.to_string_lossy().into_owned(),
            )),
            address,
            ours: false,
            device: None,
        })
    }

    fn disconnect(
        &self,
        remote: &Remote,
        recognised: &Recognised,
        cancel: &CancelToken,
    ) -> anyhow::Result<()> {
        #[cfg(windows)]
        let unmounted = {
            let _ = recognised;
            unmount_on_windows(&remote.point, cancel)
        };
        #[cfg(not(windows))]
        let unmounted = mounter::unmount(&remote.point, recognised.ours, cancel);
        #[cfg(unix)]
        if unmounted.is_ok() && recognised.ours {
            quit(&remote.point, cancel);
        }
        unmounted
    }

    /// Cut, and its rclone told to quit as when let go of: cut while it
    /// waits for a server, it would wait on, and ending later unmount a
    /// mount made at its point meanwhile.
    fn force_disconnect(
        &self,
        remote: &Remote,
        recognised: &Recognised,
        cancel: &CancelToken,
    ) -> anyhow::Result<()> {
        let cut = mounter::force_unmount(&remote.point);
        #[cfg(unix)]
        if recognised.ours {
            quit(&remote.point, cancel);
        }
        #[cfg(not(unix))]
        let _ = (recognised, cancel);
        cut
    }

    /// Copies within one mount Skwir made, by rclone on the server
    /// (`rclone_copy`), and what a mount sends after a file is closed,
    /// waited for before a plan ends (`uploads`), on every system.
    fn transfers(&self) -> Vec<Arc<dyn skwir_core::op::transfer::Transfer>> {
        vec![
            crate::rclone_copy::shared() as Arc<dyn skwir_core::op::transfer::Transfer>,
            Arc::new(crate::uploads::RcloneSends::default()),
        ]
    }

    fn servers(&self, cancel: &CancelToken) -> crate::connector::Named {
        let Some(rclone) = skwir_core::os_path::find_program("rclone") else {
            return crate::connector::Named::default();
        };
        let key = (rclone.clone(), self.config.clone());
        let servers = servers_listed(
            &key,
            || crate::rclone_config::config_file(&rclone, self, cancel).ok(),
            || self.listed(&rclone, cancel),
            // The user's own: what a start reads. One a test or a form
            // names is listed when it asks.
            self.config.is_none().then(recalled_slot).flatten().as_ref(),
        );
        // Its file, where rclone placed it: one not made yet is followed
        // too, `rclone config` making it.
        let file = with_listed(&key, |listed| listed.file.clone());
        crate::connector::Named {
            servers,
            from: file
                .map(crate::connector::Source::File)
                .into_iter()
                .collect(),
        }
    }
}

impl Rclone {
    /// What `rclone listremotes` prints, `None` where it failed.
    fn listed(&self, rclone: &Path, cancel: &CancelToken) -> Option<String> {
        // An encrypted configuration is opened with the password the
        // keyring keeps for it, where the user asked (ADR-086); never asked
        // of the window: nobody asked to see it.
        let listed = |password: Option<&str>| {
            let mut command = command(rclone, self.config());
            command
                .args(["listremotes", "--long", "--ask-password=false"])
                .env_remove("RCLONE_CONFIG_PASS");
            if let Some(password) = password {
                command.env("RCLONE_CONFIG_PASS", password);
            }
            // As long as it takes: the next read of the servers cancels it
            // (`Connector::servers`).
            skwir_platform::process::run_to_exit(&mut command, None, cancel, Duration::MAX)
        };
        let finished = match listed(None) {
            Ok(finished) if !finished.status.success() && needs_password(&finished.stderr) => {
                match self.keyring().own(crate::rclone_config::KEYRING_KEY) {
                    Some(password) => listed(Some(&password)),
                    None => Ok(finished),
                }
            }
            other => other,
        };
        match finished {
            Ok(finished) if finished.status.success() => {
                Some(String::from_utf8_lossy(&finished.stdout).into_owned())
            }
            Ok(finished) => {
                tracing::debug!("rclone listremotes: {}", finished.stderr.trim());
                None
            }
            Err(error) => {
                tracing::debug!("rclone listremotes: {error:#}");
                None
            }
        }
    }
}

/// Whether what rclone said is its configuration needing a password it
/// was not given.
pub(crate) fn needs_password(said: &str) -> bool {
    said.contains("unable to decrypt configuration")
        || said.contains("not allowed to ask for password")
}

#[cfg(not(windows))]
impl Rclone {
    /// Mount `remote` (`top`'s) at a folder of Skwir's: `rclone mount
    /// --daemon` with FUSE, or `nfsmount` on macOS without it.
    #[allow(clippy::too_many_arguments)] // the parts of one connection
    fn mount_on_unix(
        &self,
        rclone: &Path,
        remote: &str,
        top: Address,
        options: &crate::options::MountOptions,
        password: Option<&(&'static str, String)>,
        ask: &Arc<dyn Ask>,
        cancel: &CancelToken,
    ) -> anyhow::Result<Connected> {
        let point = mounter::point_for(self.id(), &top)?;
        let mut command = command(rclone, self.config());
        #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
        let mut args = mount_arguments(remote, &point);
        // macOS without macFUSE or FUSE-T: rclone serves the remote over NFS
        // on this machine and has the system mount it (`nfsmount`).
        #[cfg(target_os = "macos")]
        if !crate::sshfs::fuse_on_macos() {
            args[0] = "nfsmount".into();
        }
        command.args(args);
        // What the user chose for it (ADR-086): after Skwir's own, so it wins.
        command.args(crate::options::rclone_arguments(options));
        // Its remote control, the user's alone, for copies made on the
        // server (`rclone_copy`).
        #[cfg(unix)]
        if let Some(socket) = crate::rclone_copy::socket_for(&point)
            && crate::rclone_copy::socket_folder().is_ok()
        {
            // One a mount gone left: rclone would not listen there.
            let _ = std::fs::remove_file(&socket);
            let mut at = std::ffi::OsString::from("unix://");
            at.push(&socket);
            command.args(["--rc", "--rc-no-auth", "--rc-addr"]).arg(at);
        }
        if let Some((variable, password)) = password {
            command.env(variable, password);
        }
        if top.scheme == Scheme::Sftp {
            // A word each, split at spaces by rclone: names checked so.
            top.ssh_user()?;
            command.arg("--sftp-ssh").arg(ssh_command(&top));
        }
        // A configuration kept encrypted asks its password of the window.
        let attempt = mounter::attempt(cancel);
        let program = self.askpass_program()?;
        let askpass = mounter::Askpass::serve_with(program.clone(), ask, &attempt)?;
        askpass.give(&mut command);
        command
            .arg("--password-command")
            .arg(password_command(&program));
        mounter::mount(&mut command, &point, &attempt, PATIENCE)
            .map_err(|error| mounter::ended(&attempt, cancel, mounter::told(error, words)))?;
        Ok(Connected {
            point,
            address: top,
        })
    }
}

#[cfg(windows)]
impl Rclone {
    /// Mount `remote` (`top`'s) through `WinFsp` in a folder of Skwir's, in
    /// the foreground with no window, its remote control on the loopback
    /// (`winfsp`): once its folder is there. What its configuration and
    /// ssh ask reaches the window, as on Unix.
    #[allow(clippy::too_many_arguments)] // the connector's, then Windows' own
    fn mount_on_windows(
        &self,
        rclone: &Path,
        remote: &str,
        top: &Address,
        options: &crate::options::MountOptions,
        password: Option<&(&'static str, String)>,
        ask: &Arc<dyn Ask>,
        cancel: &CancelToken,
    ) -> anyhow::Result<Connected> {
        let folder = crate::connector::mounts_folder().ok_or_else(|| {
            anyhow::anyhow!(words!(
                remote_rclone_no_mounts_folder = "there is no folder to mount in"
            ))
        })?;
        skwir_core::folders::private(&folder)?;
        skwir_core::fs::reach::mounts_in(folder.clone(), FSTYPE);
        let point = folder.join(crate::connector::point_name(self.id(), top));
        if skwir_core::fs::reach::of(&point).is_some_and(|r| r.point == point) {
            anyhow::bail!(words!(
                remote_rclone_connected_already = "it is connected already"
            ));
        }
        // WinFsp makes the folder itself: one left empty goes first.
        let _ = std::fs::remove_dir(&point);
        let login = crate::rc::Login::made()?;
        let log = crate::winfsp::log_file(&point)
            .ok_or_else(|| {
                anyhow::anyhow!(words!(
                    remote_rclone_no_log_folder = "no folder for its log",
                    note = "Why rclone could not mount a server on Windows: Skwir has no folder for what it writes as it runs."
                ))
            })?;
        let _ = std::fs::remove_file(&log);
        let mut command = command(rclone, self.config());
        command
            .args(crate::winfsp::mount_arguments(remote, &point, &login, &log))
            .args(crate::options::rclone_arguments(options))
            .envs(login.serving().1)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        if let Some((variable, password)) = password {
            command.env(variable, password);
        }
        if top.scheme == Scheme::Sftp {
            // Windows' own OpenSSH, its configuration and agent.
            top.ssh_user()?;
            command.arg("--sftp-ssh").arg(ssh_command(top));
        }
        // A configuration kept encrypted asks its password of the window.
        let attempt = mounter::attempt(cancel);
        let program = self.askpass_program()?;
        let askpass = mounter::Askpass::serve_with(program.clone(), ask, &attempt)?;
        askpass.give(&mut command);
        command
            .arg("--password-command")
            .arg(password_command(&program));
        let (ended_tx, ended) = crossbeam_channel::bounded(1);
        skwir_platform::process::spawn_watched(&mut command, move |status| {
            let _ = ended_tx.send(status);
        })?;
        let deadline = std::time::Instant::now() + PATIENCE;
        // Its remote control, once its log says the port it took: asked
        // nowhere else, and kept for Skwir to let go of it later.
        let mut at = None;
        loop {
            if at.is_none()
                && let Some(port) = crate::winfsp::served_in(&log)
            {
                let served = login.at(port);
                if let Err(error) = crate::winfsp::keep_login(&point, &served) {
                    let _ = crate::rc::call(
                        &served,
                        "core/quit",
                        &serde_json::json!({}),
                        &CancelToken::new(),
                    );
                    crate::winfsp::forget(&point);
                    return Err(error);
                }
                at = Some(served);
            }
            skwir_core::fs::reach::changed();
            if skwir_core::fs::reach::of(&point).is_some_and(|r| r.point == point)
                && at.as_ref().is_some_and(crate::rc::At::answers)
            {
                return Ok(Connected {
                    point,
                    address: top.clone(),
                });
            }
            if ended.try_recv().is_ok() {
                let said = std::fs::read_to_string(&log).unwrap_or_default();
                crate::winfsp::forget(&point);
                return Err(mounter::ended(
                    &attempt,
                    cancel,
                    anyhow::anyhow!(words(&said)),
                ));
            }
            if attempt.is_cancelled() || std::time::Instant::now() > deadline {
                // Not serving yet, it is given a moment to say where, to be
                // told to quit there: nothing else ends it.
                let until = std::time::Instant::now() + Duration::from_secs(2);
                while at.is_none() && std::time::Instant::now() < until {
                    at = crate::winfsp::served_in(&log).map(|port| login.at(port));
                    std::thread::sleep(Duration::from_millis(50));
                }
                if let Some(at) = &at {
                    let _ = crate::rc::call(
                        at,
                        "core/quit",
                        &serde_json::json!({}),
                        &CancelToken::new(),
                    );
                }
                crate::winfsp::forget(&point);
                return Err(mounter::ended(
                    &attempt,
                    cancel,
                    anyhow::anyhow!(words!(
                        remote_rclone_mount_late = "rclone did not mount it in time"
                    )),
                ));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Have the rclone of the mount Skwir made at `point`, let go of, end now,
/// as on Windows (`core/quit` through its remote control), and wait a
/// moment until it has. Let go of whole, it ends of itself; cut while one
/// of its calls waited for a server that does not answer
/// (`mounter::force_unmount`), it waits for that call first, minutes on
/// end, and then, ending, unmounts its point and removes its socket's
/// path: a mount made there again meanwhile would lose both.
#[cfg(unix)]
fn quit(point: &Path, cancel: &CancelToken) {
    let Some(socket) = crate::rclone_copy::socket_for(point) else {
        return;
    };
    // Ended already: nothing listens there any more.
    let at = crate::rc::At::Socket(socket.clone());
    if crate::rclone_copy::call(&at, "core/quit", &serde_json::json!({}), cancel).is_err() {
        return;
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while socket.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Let go of the mount Skwir made at `point` on Windows, or a logon task
/// did (ADR-087): rclone asked to quit through its remote control, which
/// unmounts first. The task's login is forgotten with the mount where no
/// task is there any more (turned off while it was mounted).
#[cfg(windows)]
fn unmount_on_windows(point: &Path, cancel: &CancelToken) -> anyhow::Result<()> {
    let controls = crate::winfsp::controls_of(point);
    anyhow::ensure!(
        !controls.is_empty(),
        words!(remote_rclone_not_ours = "Skwir did not mount it, so it cannot let go of it")
    );
    // A login kept from a mount gone is refused: the next is asked.
    let mut refused: Option<anyhow::Error> = None;
    let asked = controls.iter().any(|at| {
        crate::rc::call(at, "core/quit", &serde_json::json!({}), cancel)
            .map_err(|error| refused = Some(error))
            .is_ok()
    });
    if !asked {
        let unreached = words!(
            remote_rclone_not_reached = "rclone was not reached to let go of it",
            note = "Said before why: rclone's remote control did not answer."
        );
        return Err(match refused {
            Some(error) => error.context(unreached),
            None => anyhow::anyhow!(unreached),
        });
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        skwir_core::fs::reach::changed();
        if skwir_core::fs::reach::of(point).is_none_or(|r| r.point != point) {
            crate::winfsp::forget(point);
            let task = point
                .file_name()
                .and_then(|name| crate::connector::of_point_name(name.to_str()?))
                .map(|(by, address)| crate::login::id_of(by, &address));
            if task.is_none_or(|id| !crate::login::installed(&id)) {
                crate::winfsp::forget_at_login(point);
            }
            return Ok(());
        }
        anyhow::ensure!(
            std::time::Instant::now() < deadline,
            words!(remote_rclone_unmount_late = "rclone did not let go of it")
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The remotes `rclone listremotes --long` names: `gdrive: drive`.
fn remotes(listed: &str) -> Vec<Server> {
    listed
        .lines()
        .filter_map(|line| {
            let (name, kind) = line.split_once(':')?;
            let name = name.trim();
            let address = Address::rclone(name, b"/").ok()?;
            let kind = kind.trim();
            Some(Server {
                label: if kind.is_empty() {
                    Words::as_written(name.to_owned())
                } else {
                    words!(
                        remote_rclone_server_label = "{ $name } ({ $kind })",
                        name = name,
                        kind = kind,
                        note = "What a remote of rclone's configuration is called: name is its name, kind rclone's type of storage (drive, sftp), both as written."
                    )
                },
                address,
                kind: kind.to_owned(),
                kept: crate::servers::Kept::Tool(crate::servers::Keeper::Rclone),
                key: None,
            })
        })
        .collect()
}

/// What rclone mounts for `top`: a remote of its configuration, or one it
/// is given by its parts (a connection string, `:sftp,host=…:`), a value
/// quoted where it holds what would end it.
pub(crate) fn remote_of(top: &Address) -> anyhow::Result<String> {
    let path = String::from_utf8_lossy(&top.path)
        .trim_start_matches('/')
        .to_owned();
    let quoted = |value: &str| format!("'{}'", value.replace('\'', "''"));
    let mut parts = Vec::new();
    let kind = match top.scheme {
        Scheme::Rclone => return Ok(format!("{}:{path}", top.host)),
        // Through the user's own AWS configuration (its credentials,
        // region and endpoint; a profile where the address names one):
        // nothing kept of it (ADR-086). The bucket is the mount's top.
        Scheme::S3 => {
            let mut remote = ":s3,provider='AWS',env_auth='true'".to_owned();
            if let Some(profile) = &top.user {
                let _ = write!(remote, ",profile={}", quoted(profile));
            }
            return Ok(format!("{remote}:{}/{path}", top.host));
        }
        // Through the user's ssh: the host and user go to it, not here.
        Scheme::Sftp => "sftp",
        Scheme::Smb => {
            parts.push(format!("host={}", quoted(top.bare_host())));
            "smb"
        }
        Scheme::Dav | Scheme::Davs => {
            let scheme = if top.scheme == Scheme::Davs {
                "https"
            } else {
                "http"
            };
            let port = top.port.map(|p| format!(":{p}")).unwrap_or_default();
            parts.push(format!(
                "url={}",
                quoted(&format!("{scheme}://{}{port}", top.host))
            ));
            "webdav"
        }
        Scheme::Ftp | Scheme::Ftps => {
            parts.push(format!("host={}", quoted(top.bare_host())));
            if top.scheme == Scheme::Ftps {
                parts.push("tls=true".to_owned());
            }
            "ftp"
        }
        Scheme::Nfs | Scheme::Afp | Scheme::Mtp | Scheme::Gphoto2 | Scheme::Afc => {
            anyhow::bail!(words!(
                remote_rclone_scheme = "rclone does not open { $scheme } addresses",
                scheme = top.scheme.title(),
                note = "scheme: a protocol's name (NFS, AFP, MTP)."
            ))
        }
    };
    if top.scheme != Scheme::Sftp {
        if let Some(user) = &top.user {
            parts.push(format!("user={}", quoted(user)));
        }
        if let (Some(port), false) = (top.port, matches!(top.scheme, Scheme::Dav | Scheme::Davs)) {
            parts.push(format!("port={port}"));
        }
        if let Some(domain) = &top.domain {
            parts.push(format!("domain={}", quoted(domain)));
        }
    }
    let mut remote = format!(":{kind}");
    for part in parts {
        remote.push(',');
        remote.push_str(&part);
    }
    // WebDAV's path is the server's after its address. SFTP's is from
    // the server's top, as every other tool mounts it: rclone reads one
    // without a `/` from the login folder.
    let path = match top.scheme {
        Scheme::Dav | Scheme::Davs => String::from_utf8_lossy(&top.path).into_owned(),
        Scheme::Sftp => format!("/{path}"),
        _ => path,
    };
    Ok(format!("{remote}:{path}"))
}

/// The variable rclone reads the password of an address of `scheme` from,
/// obscured: `None` where it takes none (SFTP's is ssh's; a remote of its
/// configuration keeps its own).
fn password_variable(scheme: Scheme) -> Option<&'static str> {
    match scheme {
        Scheme::Smb => Some("RCLONE_SMB_PASS"),
        Scheme::Dav | Scheme::Davs => Some("RCLONE_WEBDAV_PASS"),
        Scheme::Ftp | Scheme::Ftps => Some("RCLONE_FTP_PASS"),
        Scheme::Sftp
        | Scheme::Nfs
        | Scheme::Afp
        | Scheme::Rclone
        | Scheme::S3
        | Scheme::Mtp
        | Scheme::Gphoto2
        | Scheme::Afc => None,
    }
}

/// How many times a refused login is asked again.
const TRIES: usize = 3;

/// Log in to `remote` (the address `top`'s), listing its top once: with
/// the password the keyring keeps, else none, then each refusal asking
/// (`Ask::password`), [`TRIES`] times at most. The password that served,
/// obscured for `variable`; `None` where none was needed.
fn logged_in(
    rclone: &Path,
    config: Option<&Path>,
    remote: &str,
    top: &Address,
    variable: &str,
    ask: &Arc<dyn Ask>,
    cancel: &CancelToken,
) -> anyhow::Result<Option<String>> {
    let title = crate::connector::password_for(top.label());
    let connect = crate::connector::connect_button();
    let mut password = ask.kept_password();
    let mut asked = 0;
    loop {
        let given = password
            .as_deref()
            .map(|password| obscured(rclone, password))
            .transpose()?;
        let error = match listed(rclone, config, remote, variable, given.as_deref(), cancel) {
            Ok(()) => return Ok(given),
            Err(error) => error,
        };
        // What rclone wrote is read; Skwir's own error goes on, told by
        // its kind (`mounter::told`).
        let Some(mounter::ToolSaid(said)) = error.downcast_ref() else {
            return Err(mounter::told(error, words));
        };
        match said {
            said if refused(said) && asked < TRIES => {
                asked += 1;
                let answer = ask.password(&title, &connect, cancel).ok_or_else(|| {
                    anyhow::anyhow!(words!(
                        remote_rclone_you_cancelled = "you cancelled",
                        note = "Why a connection did not go on: its password was not given."
                    ))
                })?;
                password = Some(answer.text);
            }
            said if refused(said) => {
                anyhow::bail!(words!(
                    remote_rclone_login_refused = "the server refused the login (wrong password?)"
                ))
            }
            said => anyhow::bail!(words(said)),
        }
    }
}

/// Whether rclone reaches `remote`, its top listed, given the obscured
/// `password` in `variable`.
///
/// # Errors
/// What rclone wrote where it failed, a [`mounter::ToolSaid`]; a
/// [`mounter::Unanswered`] where it ran past its patience; else Skwir's own
/// error (it could not start).
fn listed(
    rclone: &Path,
    config: Option<&Path>,
    remote: &str,
    variable: &str,
    password: Option<&str>,
    cancel: &CancelToken,
) -> anyhow::Result<()> {
    let mut command = command(rclone, config);
    command
        .args([
            "lsf",
            "--max-depth",
            "1",
            "--dirs-only",
            "--ask-password=false",
        ])
        .arg(remote)
        .env_remove(variable);
    if let Some(password) = password {
        command.env(variable, password);
    }
    let started = std::time::Instant::now();
    let finished = skwir_platform::process::run_to_exit(&mut command, None, cancel, PATIENCE)
        .map_err(|error| mounter::past_patience(error, started, PATIENCE, cancel))?;
    if finished.status.success() {
        return Ok(());
    }
    Err(mounter::ToolSaid(finished.stderr).into())
}

/// `password` obscured as rclone reads it (`rclone obscure -`), given it
/// through a pipe: never a command line, never a file.
pub(crate) fn obscured(rclone: &Path, password: &str) -> anyhow::Result<String> {
    use std::io::Write as _;
    use std::process::Stdio;
    let mut child = skwir_platform::process::command(rclone)
        .args(["obscure", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    // A password fits a pipe's buffer: written whole before it is read.
    if let Some(mut input) = child.stdin.take() {
        input.write_all(password.as_bytes())?;
        input.write_all(b"\n")?;
    }
    let out = child.wait_with_output()?;
    anyhow::ensure!(
        out.status.success(),
        words!(remote_rclone_not_obscured = "rclone did not obscure the password")
    );
    let text = String::from_utf8(out.stdout)?;
    Ok(text.trim().to_owned())
}

/// Whether what rclone said is the server refusing the login, or its
/// wanting a password it was not given.
fn refused(said: &str) -> bool {
    [
        "401 Unauthorized",
        "530 ",
        "not logged in",
        "Login incorrect",
        "LOGON_FAILURE",
        "logon failure",
        "is it obscured",
        "attempted logon is invalid",
    ]
    .iter()
    .any(|sign| said.contains(sign))
}

/// The ssh rclone runs for an SFTP address: the user's own, its
/// configuration and agent, a server gone told within a minute.
fn ssh_command(top: &Address) -> String {
    let mut ssh = String::from("ssh -o ServerAliveInterval=15 -o ServerAliveCountMax=3");
    if let Some(port) = top.port {
        let _ = write!(ssh, " -p {port}");
    }
    ssh.push(' ');
    if let Some(user) = &top.user {
        ssh.push_str(user);
        ssh.push('@');
    }
    ssh.push_str(top.bare_host());
    ssh
}

/// `rclone mount`'s arguments for `remote` at `point`.
pub(crate) fn mount_arguments(remote: &str, point: &Path) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = vec!["mount".into(), remote.into(), point.into()];
    args.extend(
        [
            "--daemon",
            "--daemon-wait",
            "60s",
            "--vfs-cache-mode",
            "minimal",
            // What a cache keeps (`writes`, `full`): an hour unread, a
            // gigabyte, and never the disk's last two. A file open or
            // waiting to be sent stays whatever the bounds.
            "--vfs-cache-max-age",
            "1h",
            "--vfs-cache-max-size",
            "1G",
            "--vfs-cache-min-free-space",
            "2G",
            // What the server changed is seen within a minute where it
            // says (and on F5 and focus everywhere).
            "--dir-cache-time",
            "1m",
            "--log-level",
            "ERROR",
        ]
        .map(std::ffi::OsString::from),
    );
    args
}

/// `program` as rclone's `--password-command` reads it: a list of words
/// split at spaces, CSV's way, so a path holding a space (a profile
/// `C:\Users\Jean Dupont`) is one word in double quotes, a quote in it
/// doubled.
pub(crate) fn password_command(program: &Path) -> std::ffi::OsString {
    let mut quoted = vec![b'"'];
    for &byte in program.as_os_str().as_encoded_bytes() {
        if byte == b'"' {
            quoted.push(b'"');
        }
        quoted.push(byte);
    }
    quoted.push(b'"');
    skwir_core::os_path::from_bytes(quoted)
}

/// What rclone wrote on failing (a [`mounter::ToolSaid`], never Skwir's own
/// words), in the user's words where it can be told, else its line as it
/// wrote it.
pub(crate) fn words(said: &str) -> Words {
    let said = said.trim();
    let line = said
        .lines()
        .rev()
        .find(|l| l.contains("CRITICAL") || l.contains("ERROR"))
        .unwrap_or_else(|| said.lines().last().unwrap_or(said));
    // `2026/10/21 00:00:00 CRITICAL: Failed to create file system for …: …`
    let line = line.split_once(": ").map_or(line, |(head, rest)| {
        if head.contains("CRITICAL") || head.contains("ERROR") {
            rest
        } else {
            line
        }
    });
    if line.contains("didn't find section in config file") {
        words!(remote_rclone_no_such_remote = "rclone's configuration names no such remote")
    } else if line.contains("connection refused") {
        words!(remote_rclone_connection_refused = "the server refused the connection")
    } else if line.contains("no such host") {
        words!(remote_rclone_no_such_host = "the server's name was not found")
    } else {
        Words::as_written(line.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// rclone is asked what its configuration names once, then again only
    /// when the file changed, a listing failed, the file was written just
    /// now, or F5 forgot it: counted, with rclone stood in for.
    #[test]
    fn rclone_is_asked_its_servers_again_only_once_its_configuration_changed() {
        use std::cell::Cell;
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("rclone.conf");
        let write = |text: &str, ago: u64| {
            std::fs::write(&config, text).unwrap();
            std::fs::File::options()
                .write(true)
                .open(&config)
                .unwrap()
                .set_modified(SystemTime::now() - Duration::from_secs(ago))
                .unwrap();
        };
        let key = (
            PathBuf::from("/stand-in/rclone-asked-again"),
            Some(config.clone()),
        );
        let (found, listed) = (Cell::new(0), Cell::new(0));
        let ask = |answer: Option<&str>| {
            servers_listed(
                &key,
                || {
                    found.set(found.get() + 1);
                    Some(config.clone())
                },
                || {
                    listed.set(listed.get() + 1);
                    answer.map(str::to_owned)
                },
                None,
            )
            .len()
        };
        write("[nas]\ntype = sftp\n", 60);
        assert_eq!(ask(Some("nas: sftp")), 1);
        assert_eq!(ask(Some("nas: sftp")), 1);
        assert_eq!((found.get(), listed.get()), (1, 1), "kept");
        write("[nas]\ntype = sftp\n[box]\ntype = s3\n", 50);
        assert_eq!(ask(Some("nas: sftp\nbox: s3")), 2);
        assert_eq!(ask(Some("nas: sftp\nbox: s3")), 2);
        assert_eq!(listed.get(), 2, "the file changed: asked once more");
        write("[nas]\ntype = sftp\n", 40);
        assert_eq!(ask(None), 2, "a failure gives what was last listed");
        assert_eq!(ask(Some("nas: sftp")), 1);
        assert_eq!(listed.get(), 4, "a failure is not kept");
        write("[box]\ntype = s3\n", 0);
        ask(Some("box: s3"));
        ask(Some("box: s3"));
        assert_eq!(listed.get(), 6, "a file written just now is not kept");
        write("[box]\ntype = s3\n[c]\ntype = s3\n", 30);
        ask(Some("box: s3\nc: s3"));
        ask(Some("box: s3\nc: s3"));
        assert_eq!(listed.get(), 7);
        forget_listed();
        ask(Some("box: s3\nc: s3"));
        assert_eq!(
            (found.get(), listed.get()),
            (2, 8),
            "forgotten: placed and asked again"
        );
    }

    /// A listing that fails (rclone's read cancelled, its configuration
    /// could not be opened) keeps the servers last listed, F5 or not, until
    /// one succeeds: asked again each time, never kept as said. A listing
    /// that says none is none.
    #[test]
    fn a_listing_that_fails_keeps_the_servers_last_listed() {
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("rclone.conf");
        std::fs::write(&config, "[nas]\ntype = sftp\n[box]\ntype = s3\n").unwrap();
        let placed = (
            PathBuf::from("/stand-in/rclone-fails"),
            Some(config.clone()),
        );
        // One whose file rclone cannot place, asked every time.
        let unplaced = (PathBuf::from("/stand-in/rclone-fails-unplaced"), None);
        for (key, file) in [(&placed, Some(config.clone())), (&unplaced, None)] {
            let listed = std::cell::Cell::new(0);
            let ask = |answer: Option<&str>| -> Vec<String> {
                servers_listed(
                    key,
                    || file.clone(),
                    || {
                        listed.set(listed.get() + 1);
                        answer.map(str::to_owned)
                    },
                    None,
                )
                .into_iter()
                .map(|server| server.address.host)
                .collect()
            };
            assert!(ask(None).is_empty(), "none listed yet: {key:?}");
            assert_eq!(ask(Some("nas: sftp\nbox: s3")), ["nas", "box"]);
            forget_listed();
            assert_eq!(ask(None), ["nas", "box"], "failed: {key:?}");
            assert_eq!(ask(None), ["nas", "box"], "again: {key:?}");
            assert_eq!(listed.get(), 4, "asked each time: {key:?}");
            forget_listed();
            assert_eq!(ask(Some("")), Vec::<String>::new(), "none: {key:?}");
            assert!(ask(None).is_empty(), "{key:?}");
        }
    }

    /// rclone's listing is waited for until its read is cancelled (the next
    /// read of the servers cancels it), never cut off by a time: one that
    /// answers late is heard, one that never answers ends once cancelled,
    /// saying nothing. rclone stood in for by a script.
    #[cfg(unix)]
    #[test]
    fn rclone_s_listing_ends_when_its_read_is_cancelled_not_at_a_time() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("rclone");
        std::fs::write(
            &program,
            "#!/bin/sh\n[ -e \"$0.never\" ] && exec sleep 600\nsleep 0.3\necho \"it's late: sftp\"\n",
        )
        .unwrap();
        std::fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        let rclone = Rclone::with_config(folder.path().join("rclone.conf"));
        assert_eq!(
            rclone.listed(&program, &CancelToken::new()).as_deref(),
            Some("it's late: sftp\n")
        );
        std::fs::write(folder.path().join("rclone.never"), "").unwrap();
        let cancel = CancelToken::new();
        let started = std::time::Instant::now();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(300));
                cancel.cancel();
            });
            assert_eq!(rclone.listed(&program, &cancel), None);
        });
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "ended by its cancel: {:?}",
            started.elapsed()
        );
    }

    /// A start runs no rclone for a configuration unchanged since the
    /// last, and asks again once the file or the program changed, after
    /// F5, and after a failure. Of an encrypted configuration nothing is
    /// kept, and what was kept before it was encrypted goes. Counted, with
    /// rclone stood in for; a new start is what this run knows forgotten.
    #[test]
    fn a_start_finds_what_the_last_one_listed_while_it_still_holds() {
        use std::cell::Cell;
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("rclone.conf");
        let program = folder.path().join("rclone");
        std::fs::write(&program, "one").unwrap();
        let write = |path: &Path, text: &str| {
            std::fs::write(path, text).unwrap();
            std::fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(SystemTime::now() - Duration::from_secs(60))
                .unwrap();
        };
        write(&config, "[nas]\ntype = sftp\n");
        let cache = skwir_core::cache::Cache::new(folder.path().join("cache"));
        let slot = cache.namespace("remote").within("rclone-listed");
        let key = (program.clone(), None);
        let new_start = || LISTED.lock().retain(|(k, _)| *k != key);
        let (found, listed) = (Cell::new(0), Cell::new(0));
        let ask = |answer: Option<&str>| -> Vec<String> {
            servers_listed(
                &key,
                || {
                    found.set(found.get() + 1);
                    Some(config.clone())
                },
                || {
                    listed.set(listed.get() + 1);
                    answer.map(str::to_owned)
                },
                Some(&slot),
            )
            .into_iter()
            .map(|server| server.address.host)
            .collect()
        };
        new_start();
        assert_eq!(ask(Some("nas: sftp")), ["nas"]);
        assert_eq!((found.get(), listed.get()), (1, 1), "the first start asks");

        new_start();
        assert_eq!(ask(None), ["nas"], "what the last start said");
        assert_eq!(ask(None), ["nas"], "and within the run");
        assert_eq!((found.get(), listed.get()), (1, 1), "no rclone run");

        forget_listed();
        assert_eq!(ask(Some("nas: sftp\nbox: s3")), ["nas", "box"]);
        assert_eq!((found.get(), listed.get()), (2, 2), "F5 asks rclone");

        new_start();
        write(
            &config,
            "[nas]\ntype = sftp\n[box]\ntype = s3\n[c]\ntype = s3\n",
        );
        assert_eq!(ask(Some("c: s3")), ["c"], "the file changed");
        assert_eq!(listed.get(), 3);

        new_start();
        write(&program, "two, an update");
        assert_eq!(ask(Some("c: s3")), ["c"], "the program changed");
        assert_eq!(listed.get(), 4);

        new_start();
        write(&config, "[only]\ntype = s3\n");
        assert_eq!(ask(None), Vec::<String>::new(), "failed, nothing to give");
        assert_eq!(listed.get(), 5);
        assert!(
            slot.ours().get(&recalled_key(&key)).is_none(),
            "what no longer holds is deleted"
        );
        new_start();
        assert_eq!(ask(Some("only: s3")), ["only"], "a failure was not kept");
        assert_eq!(listed.get(), 6);
        assert!(slot.ours().get(&recalled_key(&key)).is_some());

        // Encrypted since: what names its remotes is gone at the next
        // start, and nothing is written of it after.
        new_start();
        write(
            &config,
            "# Encrypted rclone configuration File\n\nRCLONE_ENCRYPT_V0:\nabc\n",
        );
        assert_eq!(ask(Some("secret: s3")), ["secret"]);
        assert!(
            slot.ours().get(&recalled_key(&key)).is_none(),
            "not in the clear"
        );
        new_start();
        assert_eq!(ask(Some("secret: s3")), ["secret"]);
        assert_eq!(listed.get(), 8, "asked at each start");
        assert!(slot.ours().get(&recalled_key(&key)).is_none());
    }

    /// Where rclone has no configuration yet, that is remembered too: a
    /// start asks nothing of an rclone installed and never set up, until
    /// a configuration appears.
    #[test]
    fn a_start_asks_nothing_of_an_rclone_with_no_configuration() {
        use std::cell::Cell;
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("rclone.conf");
        let slot = skwir_core::cache::Cache::new(folder.path().join("cache"))
            .namespace("remote")
            .within("rclone-listed");
        let key = (folder.path().join("no-such-rclone"), None);
        let new_start = || LISTED.lock().retain(|(k, _)| *k != key);
        let listed = Cell::new(0);
        let ask = |answer: &str| {
            servers_listed(
                &key,
                || Some(config.clone()),
                || {
                    listed.set(listed.get() + 1);
                    Some(answer.to_owned())
                },
                Some(&slot),
            )
            .len()
        };
        new_start();
        assert_eq!(ask(""), 0);
        new_start();
        assert_eq!(ask(""), 0);
        assert_eq!(listed.get(), 1, "no file, as when last asked");
        std::fs::write(&config, "[nas]\ntype = sftp\n").unwrap();
        new_start();
        assert_eq!(ask("nas: sftp"), 1, "a configuration appeared");
        assert_eq!(listed.get(), 2);
    }

    /// A password command whose path holds spaces and a quote is run
    /// whole: rclone splits the flag at spaces, CSV's way. Against the
    /// rclone installed, a script standing in for Skwir; skipped, saying
    /// why, with none.
    #[cfg(unix)]
    #[test]
    fn a_password_command_is_one_word_whatever_its_path() {
        assert_eq!(
            password_command(Path::new("/a b/say \"hi\"")),
            std::ffi::OsString::from("\"/a b/say \"\"hi\"\"\"")
        );
        let Some(rclone) = skwir_core::os_path::find_program("rclone") else {
            eprintln!("skipped: rclone is not installed");
            return;
        };
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("rclone.conf");
        std::fs::write(&config, "[kept]\ntype = memory\n").unwrap();
        let program = folder.path().join("Jean Dupont").join("say \"it\"");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "#!/bin/sh\necho the-password\n").unwrap();
        std::fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        let run = |args: &[&str]| {
            let mut command = super::command(&rclone, Some(&config));
            command
                .args(args)
                .arg("--password-command")
                .arg(password_command(&program))
                .env_remove("RCLONE_CONFIG_PASS");
            command.output().unwrap()
        };
        let set = run(&["config", "encryption", "set"]);
        assert!(set.status.success(), "{set:?}");
        assert!(
            std::fs::read_to_string(&config)
                .unwrap()
                .contains("RCLONE_ENCRYPT_V0"),
            "encrypted"
        );
        let listed = run(&["listremotes"]);
        assert!(listed.status.success(), "{listed:?}");
        assert_eq!(String::from_utf8_lossy(&listed.stdout).trim(), "kept:");
    }

    #[test]
    fn rclone_is_given_an_address_by_its_parts() {
        let top = |text: &str| Address::parse(text).unwrap().top();
        assert_eq!(
            remote_of(&top("rclone://gdrive/Photos")).unwrap(),
            "gdrive:"
        );
        assert_eq!(
            remote_of(&top("smb://WORK;me@nas/photos/2024")).unwrap(),
            ":smb,host='nas',user='me',domain='WORK':photos/"
        );
        assert_eq!(
            remote_of(&top("davs://cloud.example.com:8443/remote.php/webdav")).unwrap(),
            ":webdav,url='https://cloud.example.com:8443':/remote.php/webdav/"
        );
        assert_eq!(remote_of(&top("sftp://me@h:2222/x")).unwrap(), ":sftp:/");
        assert_eq!(
            ssh_command(&top("sftp://me@h:2222/x")),
            "ssh -o ServerAliveInterval=15 -o ServerAliveCountMax=3 -p 2222 me@h"
        );
        assert!(remote_of(&top("nfs://h/export")).is_err());
        // S3 through the user's AWS configuration, its profile named.
        assert_eq!(
            remote_of(&top("s3://bucket-one.example/a/b")).unwrap(),
            ":s3,provider='AWS',env_auth='true':bucket-one.example/"
        );
        assert_eq!(
            remote_of(&top("s3://work@bucket-one/")).unwrap(),
            ":s3,provider='AWS',env_auth='true',profile='work':bucket-one/"
        );
        assert_eq!(
            remote_of(&top("ftp://o'brien@h/")).unwrap(),
            ":ftp,host='h',user='o''brien':",
            "a quote doubled"
        );
    }

    #[test]
    fn a_refused_login_is_told_from_another_failure() {
        assert!(refused(
            "couldn't list files: 401 Unauthorized: 401 Unauthorized"
        ));
        assert!(refused(
            "failed to make FTP connection to \"h:21\": 530 \"Incorrect password, not logged in\""
        ));
        assert!(refused(
            "NewFS decrypt password: input too short when revealing password - is it obscured?"
        ));
        assert!(refused(
            "couldn't connect SMB: response error: The attempted logon is invalid. This is either due to a bad username or authentication information."
        ));
        assert!(!refused(
            "dial tcp 127.0.0.1:1: connect: connection refused"
        ));
        assert_eq!(password_variable(Scheme::Davs), Some("RCLONE_WEBDAV_PASS"));
        assert_eq!(password_variable(Scheme::Sftp), None, "ssh's");
    }

    #[test]
    fn the_configurations_remotes_are_servers() {
        let servers = remotes("gdrive:     drive\nnas:        sftp\n");
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0].address.to_string(), "rclone://gdrive/");
        assert_eq!(servers[0].label.english(), "gdrive (drive)");
    }

    #[test]
    fn rclone_mounts_minimal_unless_a_cache_is_chosen_and_bounds_what_it_keeps() {
        let args = mount_arguments("gdrive:", Path::new("/m"));
        let args: Vec<_> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let value = |flag: &str| {
            let at = args.iter().position(|a| a == flag).unwrap();
            args[at + 1].clone()
        };
        // The options' cache, Automatic's included, comes later and wins.
        assert_eq!(value("--vfs-cache-mode"), "minimal");
        assert_eq!(value("--vfs-cache-max-age"), "1h");
        assert_eq!(value("--vfs-cache-max-size"), "1G");
        assert_eq!(value("--vfs-cache-min-free-space"), "2G");
        assert_eq!(args[..3], ["mount", "gdrive:", "/m"]);
    }
}
